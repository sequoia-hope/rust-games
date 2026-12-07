//! Station 11: the harpoon's hook holds in the anchor plates and nowhere
//! else.

mod common;

use common::*;
use vp_sim::model::Model;
use vp_sim::room::{ANCHORS, BARE_WALL, HARPOON, TOWER, TOWER_HALF};
use vp_sim::script::head_at;
use vp_sim::{Event, Pose, Quat, RIGHT, Sim, Tuning, Vec3, facing};

/// Takes the harpoon in the right hand and holds it out aimed at `target`.
fn aimed_at(s: &mut Sim, target: Vec3) -> Hands {
    let mut hands = Hands::at(HARPOON);
    let gun = find_at(s, HARPOON, Model::Harpoon);
    hands.take(s, RIGHT, gun);
    // It stays in hand with the grip let go: aim and fire that way.
    hands.grip[RIGHT] = 0.0;
    let from = head_at(HARPOON).position + Vec3::new(-0.2, -0.3, 0.4);
    let d = (target - from).normalize();
    let r = facing(d.x.atan2(-d.z)) * Quat::from_rotation_x(d.y.asin());
    let grip = Model::Harpoon.grip(RIGHT).unwrap();
    hands.glide(s, RIGHT, Pose::new(from, r).then(grip.inverse()), 0.5);
    hands.run(s, 0.3);
    // As a player does: look where the preview says it goes, and correct.
    for _ in 0..4 {
        let p = s.prop_pose(gun);
        let mouth = p.apply(vp_sim::model::HARPOON_MUZZLE);
        let t = (target - mouth).length() / 40.0;
        let want = (target + Vec3::Y * 4.9 * t * t - mouth).normalize();
        let turn = Quat::from_rotation_arc(p.rotation * Vec3::NEG_Z, want);
        let c = hands.pose[RIGHT];
        hands.pose[RIGHT] = Pose::new(c.position, turn * c.rotation);
        hands.run(s, 0.3);
    }
    assert_eq!(s.holding(RIGHT), Some(gun), "kept with the grip open");
    hands
}

fn fire(hands: &mut Hands, s: &mut Sim) {
    hands.pull_trigger(s, RIGHT);
    hands.run(s, 0.6);
}

#[test]
fn the_hook_holds_in_each_anchor_plate() {
    for (k, a) in ANCHORS.iter().enumerate() {
        let mut s = Sim::new(Tuning::default());
        let mut hands = aimed_at(&mut s, a.plate);
        let aim = s.hook_aim(RIGHT).expect("a preview");
        assert_eq!(aim.anchor, Some(k), "the preview says it holds");
        fire(&mut hands, &mut s);
        assert_eq!(
            s.hooked(),
            Some(k),
            "{:?}",
            hands
                .events
                .iter()
                .filter(|e| matches!(e, Event::HookRefused { .. } | Event::Hooked { .. }))
                .collect::<Vec<_>>()
        );
        assert!(s.hook().unwrap().holding);
        // Let go of it: back into the tube.
        s.let_go_hook();
        hands.run(&mut s, 1.0);
        assert!(s.hook().is_none());
        assert_eq!(hands.count(|e| matches!(e, Event::Reeled)), 1);
    }
}

#[test]
fn bare_walls_refuse_the_hook() {
    let face = TOWER.z - TOWER_HALF;
    for target in [
        BARE_WALL - Vec3::Z * 0.1,
        Vec3::new(TOWER.x + 0.2, 1.5, face),
    ] {
        let mut s = Sim::new(Tuning::default());
        let mut hands = aimed_at(&mut s, target);
        assert_eq!(s.hook_aim(RIGHT).unwrap().anchor, None);
        fire(&mut hands, &mut s);
        assert!(s.hooked().is_none());
        assert_eq!(
            hands.count(|e| matches!(e, Event::HookRefused { .. })),
            1,
            "{target}"
        );
        hands.run(&mut s, 1.0);
        assert!(s.hook().is_none(), "reeled in");
    }
}

#[test]
fn a_trigger_while_the_hook_is_out_does_nothing() {
    let mut s = Sim::new(Tuning::default());
    let mut hands = aimed_at(&mut s, ANCHORS[0].plate);
    fire(&mut hands, &mut s);
    fire(&mut hands, &mut s);
    assert_eq!(hands.count(|e| matches!(e, Event::HookOut { .. })), 1);
    assert_eq!(s.hooked(), Some(0));
}
