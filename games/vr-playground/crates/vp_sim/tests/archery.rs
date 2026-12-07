//! Station 10: the bow, the quiver, and the balloons.

mod common;

use common::*;
use vp_sim::model::{self, Model};
use vp_sim::room::{ARCHERY, ARCHERY_SPOT};
use vp_sim::script::{hand, head_at};
use vp_sim::{Event, LEFT, Pose, Quat, RIGHT, Sim, Tuning, Vec3, facing};

/// A rotation that points -Z along `d`, its Y as near up as it goes.
fn toward(d: Vec3) -> Quat {
    let d = d.normalize();
    facing(d.x.atan2(-d.z)) * Quat::from_rotation_x(d.y.asin())
}

/// The controller pose that holds model `m` (held in hand `h`) at `pose`.
fn holding(m: Model, h: usize, pose: Pose) -> Pose {
    pose.then(m.grip(h).unwrap().inverse())
}

/// The bow's pose, held out ahead of the eyes, aimed along `d`.
fn bow_aimed(d: Vec3) -> Pose {
    let eye = head_at(ARCHERY).position;
    let r = toward(d);
    Pose::new(eye - Vec3::Y * 0.1 + r * Vec3::new(0.0, 0.0, -0.55), r)
}

/// The left hand takes the bow and holds it out aimed along `d`; the
/// right takes an arrow from the quiver, nocks it, and draws to `draw`.
fn ready(s: &mut Sim, d: Vec3, draw: f32) -> (Hands, usize, usize) {
    let mut hands = Hands::at(ARCHERY);
    let bow = find_at(s, ARCHERY, Model::Bow);
    hands.take(s, LEFT, bow);
    hands.glide(s, LEFT, holding(Model::Bow, LEFT, bow_aimed(d)), 0.5);
    hands.run(s, 0.3);
    // Over the shoulder for an arrow.
    let r = hand(ARCHERY, Vec3::ZERO, 0.0, 0.0).rotation;
    hands.glide(s, RIGHT, over_shoulder_at(ARCHERY, RIGHT, r), 0.5);
    hands.grip[RIGHT] = 1.0;
    hands.run(s, 0.1);
    let arrow = s.holding(RIGHT).expect("an arrow from the quiver");
    assert_eq!(s.prop_kind(arrow).name(), "arrow");
    // Its nock to the string, from a little behind it.
    let bp = s.prop_pose(bow);
    let at = |back: f32| holding(Model::Arrow, RIGHT, bp.then(model::nocked(back)));
    hands.glide(s, RIGHT, at(0.15), 0.4);
    hands.glide(s, RIGHT, at(0.0), 0.3);
    assert!(
        s.nocked_on(bow)
            .is_some_and(|(a, h, _)| a == arrow && h == RIGHT),
        "nocked: {:?}",
        hands.events
    );
    hands.glide(s, RIGHT, at(draw), 0.6);
    hands.run(s, 0.2);
    (hands, bow, arrow)
}

#[test]
fn the_bow_points_where_the_fist_points() {
    let mut s = Sim::new(Tuning::default());
    let mut hands = Hands::at(ARCHERY);
    let bow = find_at(&s, ARCHERY, Model::Bow);
    hands.take(&mut s, LEFT, bow);
    hands.glide(
        &mut s,
        LEFT,
        holding(Model::Bow, LEFT, bow_aimed(Vec3::Z)),
        0.5,
    );
    hands.run(&mut s, 0.3);
    let ahead = s.prop_pose(bow).rotation * Vec3::NEG_Z;
    let up = s.prop_pose(bow).rotation * Vec3::Y;
    assert!(ahead.dot(Vec3::Z) > 0.98, "{ahead}");
    assert!(up.y > 0.98, "{up}");
}

#[test]
fn an_arrow_from_the_quiver_nocks_draws_and_flies() {
    let mut s = Sim::new(Tuning::default());
    // A little up, over the field.
    let d = Vec3::new(0.0, 0.1, 1.0);
    let (mut hands, bow, arrow) = ready(&mut s, d, 0.4);
    let (_, _, draw) = s.nocked_on(bow).unwrap();
    assert!((draw - 0.4).abs() < 0.04, "drawn {draw}");
    hands.grip[RIGHT] = 0.0;
    hands.run(&mut s, 0.05);
    let loose = hands
        .events
        .iter()
        .find_map(|e| match *e {
            Event::Loose { draw, speed, .. } => Some((draw, speed)),
            _ => None,
        })
        .expect("loosed");
    assert!((loose.1 - model::ARROW_SPEED * loose.0 / model::DRAW_MAX).abs() < 1e-3);
    assert!(s.in_flight(arrow));
    // It flies up and over, nose first, then comes down in the field.
    hands.run(&mut s, 0.3);
    let p = s.prop_pose(arrow);
    let along = p.rotation * Vec3::NEG_Z;
    assert!(along.z > 0.7, "nose first: {along}");
    hands.run(&mut s, 6.0);
    assert!(!s.in_flight(arrow));
    let landed = s.prop_pose(arrow).position;
    let range = landed.z - ARCHERY_SPOT.z;
    assert!(
        range > 15.0 && landed.y > -0.1,
        "flew {range} m, to {landed}"
    );
    assert_eq!(s.archery.arrows, 1);
    assert_eq!(s.archery.draws.len(), 1);
}

#[test]
fn a_short_draw_drops_the_arrow() {
    let mut s = Sim::new(Tuning::default());
    let (mut hands, bow, arrow) = ready(&mut s, Vec3::Z, 0.03);
    hands.grip[RIGHT] = 0.0;
    hands.run(&mut s, 0.3);
    assert!(s.nocked_on(bow).is_none());
    assert!(!s.in_flight(arrow));
    assert_eq!(s.archery.arrows, 0);
}

#[test]
fn an_arrow_aimed_at_the_near_balloon_pops_it() {
    let mut s = Sim::new(Tuning::default());
    let (mut hands, bow, _arrow) = ready(&mut s, Vec3::Z, model::DRAW_MAX + 0.05);
    // Lead the nearest balloon: aim where it will be when the arrow gets
    // there, a little high for the drop.
    let k = 0;
    let settle = 0.6;
    let eye = head_at(ARCHERY).position;
    let flight = 6.0 / model::ARROW_SPEED;
    let mut goal = Sim::balloon_at(k, s.time() + settle + flight);
    goal.y += 0.5 * 9.81 * flight * flight;
    let d = goal - (eye - Vec3::Y * 0.1);
    let to = bow_aimed(d);
    hands.glide(&mut s, LEFT, holding(Model::Bow, LEFT, to), 0.3);
    let drawn = |s: &Sim| {
        holding(
            Model::Arrow,
            RIGHT,
            s.prop_pose(bow).then(model::nocked(model::DRAW_MAX + 0.05)),
        )
    };
    let to = drawn(&s);
    hands.glide(&mut s, RIGHT, to, 0.15);
    hands.pose[RIGHT] = drawn(&s);
    hands.run(&mut s, settle - 0.45);
    hands.grip[RIGHT] = 0.0;
    hands.run(&mut s, 0.5);
    let balloon = s
        .props_of(ARCHERY)
        .into_iter()
        .filter(|&i| s.prop_kind(i).name() == "balloon")
        .nth(k)
        .unwrap();
    let popped = hands
        .events
        .iter()
        .any(|e| matches!(*e, Event::Pop { balloon: b, .. } if b == balloon));
    assert!(
        popped,
        "{:?}; aimed at {goal}",
        hands
            .events
            .iter()
            .filter(|e| matches!(e, Event::ArrowHit { .. } | Event::Loose { .. }))
            .collect::<Vec<_>>()
    );
    assert!(s.balloon_popped(balloon));
    assert_eq!(s.archery.pops.len(), 1);
    // Back a few seconds later.
    hands.run(&mut s, 3.2);
    assert!(!s.balloon_popped(balloon));
}

#[test]
fn the_bow_stays_in_an_open_hand_and_the_arrow_comes_from_beside_the_ear() {
    let mut s = Sim::new(Tuning::default());
    let mut hands = Hands::at(ARCHERY);
    let bow = find_at(&s, ARCHERY, Model::Bow);
    hands.take(&mut s, LEFT, bow);
    hands.grip[LEFT] = 0.0;
    let d = Vec3::new(0.0, 0.1, 1.0);
    hands.glide(&mut s, LEFT, holding(Model::Bow, LEFT, bow_aimed(d)), 0.5);
    hands.run(&mut s, 0.3);
    assert_eq!(s.holding(LEFT), Some(bow), "kept with the grip open");
    // Level with the eyes, beside the right ear: not far behind the head.
    let r = hand(ARCHERY, Vec3::ZERO, 0.0, 0.0).rotation;
    let ear = head_at(ARCHERY).apply(Vec3::new(0.17, 0.0, 0.0));
    hands.glide(
        &mut s,
        RIGHT,
        Pose::new(ear - r * vp_sim::GRAB_POINT, r),
        0.5,
    );
    hands.grip[RIGHT] = 1.0;
    hands.run(&mut s, 0.1);
    let arrow = s.holding(RIGHT).expect("an arrow from the quiver");
    // Its nock brought within 10 cm of the string's middle: on it goes.
    let bp = s.prop_pose(bow);
    let off = |back: f32| {
        let p = holding(Model::Arrow, RIGHT, bp.then(model::nocked(back)));
        Pose::new(p.position + bp.rotation * Vec3::X * 0.09, p.rotation)
    };
    hands.glide(&mut s, RIGHT, off(0.2), 0.4);
    hands.glide(&mut s, RIGHT, off(0.05), 0.3);
    assert!(
        s.nocked_on(bow).is_some_and(|(a, _, _)| a == arrow),
        "nocked"
    );
    let at = |back: f32| holding(Model::Arrow, RIGHT, bp.then(model::nocked(back)));
    hands.glide(&mut s, RIGHT, at(0.4), 0.6);
    hands.grip[RIGHT] = 0.0;
    hands.run(&mut s, 0.1);
    assert_eq!(
        hands.count(|e| matches!(e, Event::Loose { .. })),
        1,
        "{:?}",
        hands.events
    );
    assert_eq!(s.holding(LEFT), Some(bow));
}
