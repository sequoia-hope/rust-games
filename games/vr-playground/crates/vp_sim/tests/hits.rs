//! Every weapon at every kind of thing: no hit is silent. Each shot that
//! meets something ends in an `Event::Impact` (its sound) and a puff of
//! sparks; balloons pop to bullets as well as arrows; the whiteboard takes
//! a mark.

use std::collections::BTreeMap;

use vp_sim::model::Model;
use vp_sim::room::{self, PropKind};
use vp_sim::script::{FRAME, head_at, input};
use vp_sim::{Event, HitKind, Sim, Tuning, Vec3};

fn step(s: &mut Sim, secs: f32, events: &mut Vec<Event>) {
    for _ in 0..(secs / FRAME).round() as usize {
        s.advance(FRAME, &input(head_at(0), None, None));
        events.extend(s.events.iter().copied());
    }
}

/// One prop of each kind (a model counts by model).
fn one_of_each(s: &Sim) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    for (i, v) in s.prop_views().iter().enumerate() {
        if v.hidden || v.held.is_some() || v.worn {
            continue;
        }
        let key = match v.kind {
            PropKind::Model(m) => format!("{m:?}"),
            k => k.name().to_string(),
        };
        out.entry(key).or_insert(i);
    }
    out
}

const WAYS: [Vec3; 5] = [
    Vec3::new(0.0, 1.0, 0.0),
    Vec3::new(1.0, 0.25, 0.0),
    Vec3::new(-1.0, 0.25, 0.0),
    Vec3::new(0.0, 0.25, 1.0),
    Vec3::new(0.0, 0.25, -1.0),
];

/// Shoots `kind` at prop `p` from each way round until a shot reaches it
/// (others may be in the way); the events of the shot that did.
fn hit(kind: HitKind, p: usize) -> Option<(Vec<Event>, usize)> {
    for way in WAYS {
        let mut s = Sim::new(Tuning::default());
        step(&mut s, 0.1, &mut Vec::new());
        let at = s.prop_pose(p).position;
        let from = at + way.normalize() * 0.9;
        let mut events = Vec::new();
        assert!(
            s.shoot(kind, from, at - from),
            "{kind:?}: something to shoot"
        );
        events.extend(s.events.iter().copied());
        step(&mut s, 0.25, &mut events);
        let reached = events.iter().any(
            |e| matches!(e, Event::Impact { hit: Some(h), kind: k, .. } if *h == p && *k == kind),
        );
        if reached {
            let sparks = s.impact_views().len();
            return Some((events, sparks));
        }
    }
    None
}

#[test]
fn every_weapon_at_every_kind_of_thing_makes_itself_felt() {
    let s = Sim::new(Tuning::default());
    let kinds = one_of_each(&s);
    assert!(kinds.len() > 20, "{} kinds", kinds.len());
    let mut silent = Vec::new();
    let mut unreachable = Vec::new();
    for kind in HitKind::ALL {
        for (name, &p) in &kinds {
            match hit(kind, p) {
                Some((_, 0)) => silent.push(format!("{kind:?} -> {name}: no sparks")),
                Some(_) => {}
                None => unreachable.push(format!("{kind:?} -> {name}")),
            }
        }
    }
    assert!(silent.is_empty(), "silent hits: {silent:#?}");
    // The first rope arrow rides in the quiver, out of the world's
    // collisions; everything else must be reachable.
    assert!(
        unreachable.iter().all(|u| u.ends_with("-> RopeArrow")),
        "never reached: {unreachable:#?}"
    );
}

#[test]
fn every_weapon_on_the_room_itself_sparks() {
    for kind in HitKind::ALL {
        let mut s = Sim::new(Tuning::default());
        step(&mut s, 0.1, &mut Vec::new());
        let from = room::STATIONS[0].spot + Vec3::new(0.0, 1.5, 0.0);
        let mut events = Vec::new();
        assert!(s.shoot(kind, from, Vec3::new(0.1, -1.0, 0.05)));
        events.extend(s.events.iter().copied());
        step(&mut s, 0.2, &mut events);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::Impact { hit: None, .. })),
            "{kind:?} on the floor: {events:?}"
        );
        assert!(!s.impact_views().is_empty(), "{kind:?}: sparks");
    }
}

#[test]
fn bullets_pop_balloons_too() {
    let s = Sim::new(Tuning::default());
    let balloon = (0..s.prop_views().len())
        .find(|&i| s.prop_kind(i) == PropKind::Model(Model::Balloon))
        .expect("a balloon");
    let (events, _) = hit(HitKind::Bullet, balloon).expect("reached a balloon");
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Pop { balloon: b, .. } if *b == balloon)),
        "{events:?}"
    );
}

#[test]
fn a_bullet_marks_the_whiteboard() {
    let mut s = Sim::new(Tuning::default());
    step(&mut s, 0.1, &mut Vec::new());
    let before = s.strokes().len();
    let face = room::BOARD_CENTER;
    s.shoot(HitKind::Bullet, face + Vec3::new(-1.5, 0.1, 0.1), Vec3::X);
    assert!(s.strokes().len() > before, "a mark on the board");
}
