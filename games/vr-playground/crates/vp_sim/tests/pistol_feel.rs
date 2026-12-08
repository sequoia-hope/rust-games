//! The pistol's hand feel, after the playtest: racking from any side,
//! magazines that always go in, an eject that falls clear, a second hand
//! that never shoves the pistol, a deliberate drop, passing it from hand to
//! hand, and the hip holsters.

mod common;

use common::*;
use vp_sim::model::{self, Model};
use vp_sim::room::ARMORY;
use vp_sim::script::{at, hand};
use vp_sim::{Event, LEFT, Pose, Quat, RIGHT, Sim, Tuning, Vec3};

/// The right hand holds the pistol out with a full magazine in it and
/// nothing chambered; the left hand is empty and open.
fn loaded_unchambered(s: &mut Sim) -> (Hands, usize) {
    let mut hands = Hands::new();
    let gun = find(s, Model::Pistol);
    let mag = find(s, Model::Magazine);
    hands.take(s, RIGHT, gun);
    aim(&mut hands, s);
    hands.take(s, LEFT, mag);
    insert(&mut hands, s, gun);
    assert_eq!(s.magazine_in(gun), Some(mag), "seated");
    assert!(!s.chambered(gun));
    hands.grip[LEFT] = 0.0;
    hands.run(s, 0.1);
    let away = hand(ARMORY, at(ARMORY, -0.3, 1.1, 0.2), 0.0, 0.0);
    hands.glide(s, LEFT, away, 0.3);
    (hands, gun)
}

/// The left controller at `offset` from the slide's rear (in the pistol's
/// frame), closing and pulling `pull` back along the pistol.
fn rack_from(hands: &mut Hands, s: &mut Sim, gun: usize, offset: Vec3, pull: f32, closed: bool) {
    let gp = s.prop_pose(gun);
    let r = hand(ARMORY, Vec3::ZERO, 0.0, 0.0).rotation;
    let start = gp.apply(model::SLIDE_REAR + offset);
    let to = |back: f32| {
        Pose::new(
            start + gp.rotation * Vec3::Z * back - r * vp_sim::GRAB_POINT,
            r,
        )
    };
    if closed {
        hands.grip[LEFT] = 1.0;
    }
    hands.glide(s, LEFT, to(0.0), 0.3);
    hands.grip[LEFT] = 1.0;
    hands.run(s, 0.05);
    hands.glide(s, LEFT, to(pull), 0.15);
    hands.grip[LEFT] = 0.0;
    hands.run(s, 0.1);
}

#[test]
fn the_slide_racks_from_above_behind_and_either_side_on_a_short_pull() {
    let offsets = [
        ("above", Vec3::new(0.0, 0.07, 0.0)),
        ("behind", Vec3::new(0.0, 0.02, 0.09)),
        ("left side", Vec3::new(-0.09, 0.01, -0.02)),
        ("right side", Vec3::new(0.09, 0.01, -0.02)),
        ("above and ahead", Vec3::new(0.0, 0.06, -0.05)),
    ];
    for (name, off) in offsets {
        let mut s = Sim::new(Tuning::default());
        let (mut hands, gun) = loaded_unchambered(&mut s);
        assert!(s.prop_views()[gun].needs_rack, "{name}: glows to be racked");
        rack_from(&mut hands, &mut s, gun, off, 0.03, false);
        assert!(s.chambered(gun), "{name}: {:?}", hands.events);
        assert!(!s.prop_views()[gun].needs_rack, "{name}");
        let chamber = hands.count(|e| {
            matches!(
                e,
                Event::Chamber {
                    chambered: true,
                    ..
                }
            )
        });
        assert_eq!(chamber, 1, "{name}: one round");
        assert_eq!(s.prop_views()[gun].rounds, 10, "{name}");
    }
}

#[test]
fn a_hand_already_closed_racks_as_it_comes_onto_the_slide() {
    let mut s = Sim::new(Tuning::default());
    let (mut hands, gun) = loaded_unchambered(&mut s);
    rack_from(
        &mut hands,
        &mut s,
        gun,
        Vec3::new(0.0, 0.06, 0.03),
        0.03,
        true,
    );
    assert!(s.chambered(gun), "{:?}", hands.events);
}

#[test]
fn racking_buzzes_both_hands_and_clicks() {
    let mut s = Sim::new(Tuning::default());
    let (mut hands, gun) = loaded_unchambered(&mut s);
    let gp = s.prop_pose(gun);
    let r = hand(ARMORY, Vec3::ZERO, 0.0, 0.0).rotation;
    let start = gp.apply(model::SLIDE_REAR + Vec3::new(0.0, 0.05, 0.0));
    let to = |back: f32| {
        Pose::new(
            start + gp.rotation * Vec3::Z * back - r * vp_sim::GRAB_POINT,
            r,
        )
    };
    hands.glide(&mut s, LEFT, to(0.0), 0.3);
    hands.grip[LEFT] = 1.0;
    hands.run(&mut s, 0.05);
    let mut felt = [0.0f32; 2];
    for k in 1..=10 {
        hands.pose[LEFT] = to(0.03 * k as f32 / 10.0);
        hands.run(&mut s, vp_sim::script::FRAME);
        for h in [LEFT, RIGHT] {
            felt[h] = felt[h].max(s.buzz(h));
        }
    }
    assert!(s.chambered(gun));
    assert!(felt[LEFT] >= 0.8 && felt[RIGHT] >= 0.5, "{felt:?}");
    assert!(hands.count(|e| matches!(e, Event::Chamber { .. })) >= 1);
}

#[test]
fn a_magazine_taken_upside_down_still_goes_in() {
    let mut s = Sim::new(Tuning::default());
    let mut hands = Hands::new();
    let gun = find(&s, Model::Pistol);
    let mag = find(&s, Model::Magazine);
    hands.take(&mut s, RIGHT, gun);
    aim(&mut hands, &mut s);
    // Taken with the hand rolled well over on its side.
    let c = s.prop_pose(mag).position;
    let r = hand(ARMORY, Vec3::ZERO, 0.0, 0.0).rotation * Quat::from_rotation_z(1.2);
    let over = |up: f32| Pose::new(c + Vec3::Y * up - r * vp_sim::GRAB_POINT, r);
    hands.glide(&mut s, LEFT, over(0.12), 0.3);
    hands.glide(&mut s, LEFT, over(0.02), 0.2);
    hands.grip[LEFT] = 1.0;
    hands.run(&mut s, 0.1);
    assert_eq!(s.holding(LEFT), Some(mag));
    // Upright in the fist whatever the grab.
    let up = s.prop_pose(mag).rotation * Vec3::Y;
    let thumb = s.hand_pose(LEFT).rotation * Vec3::X;
    assert!(up.dot(thumb) > 0.95, "top out of the thumb side: {up}");
    // Brought up to the well from a little off to the side and tilted.
    let rel = hands.pose[LEFT].inverse().then(s.prop_pose(mag));
    let gp = s.prop_pose(gun);
    let seat = model::magazine_seat();
    let (_, way) = model::magazine_well();
    let tilt = Quat::from_rotation_z(0.5) * seat.rotation;
    let below =
        |d: f32, side: f32| gp.then(Pose::new(seat.position - way * d + Vec3::X * side, tilt));
    hands.glide(&mut s, LEFT, below(0.2, 0.04).then(rel.inverse()), 0.4);
    hands.glide(&mut s, LEFT, below(0.12, 0.03).then(rel.inverse()), 0.3);
    assert_eq!(s.magazine_in(gun), Some(mag), "{:?}", hands.events);
}

#[test]
fn an_ejected_magazine_drops_clear_of_the_hands_and_the_pistol() {
    let mut s = Sim::new(Tuning::default());
    let (mut hands, gun) = loaded_unchambered(&mut s);
    let mag = s.magazine_in(gun).expect("seated");
    // The left hand right under the grip, where it would catch.
    let seat = s.prop_pose(gun).then(model::magazine_seat());
    let r = hand(ARMORY, Vec3::ZERO, 0.0, 0.0).rotation;
    hands.glide(
        &mut s,
        LEFT,
        Pose::new(seat.position - Vec3::Y * 0.1 - r * vp_sim::GRAB_POINT, r),
        0.3,
    );
    hands.press(&mut s, RIGHT);
    assert_eq!(s.magazine_in(gun), None);
    hands.run(&mut s, 0.6);
    let m = s.prop_pose(mag).position;
    let g = s.prop_pose(gun).position;
    assert!(
        m.y < g.y - 0.25,
        "fell well below the pistol: mag {m}, gun {g}"
    );
}

#[test]
fn a_second_hand_does_not_shove_the_pistol() {
    let mut s = Sim::new(Tuning::default());
    let mut hands = Hands::new();
    let gun = find(&s, Model::Pistol);
    hands.take(&mut s, RIGHT, gun);
    aim(&mut hands, &mut s);
    hands.run(&mut s, 0.3);
    let before = s.hand_pose(RIGHT).inverse().then(s.prop_pose(gun));
    let held = s.prop_pose(gun).position;
    // The open left hand sweeps through the pistol, side to side.
    let r = hand(ARMORY, Vec3::ZERO, 0.0, 0.0).rotation;
    let through = |x: f32| Pose::new(held + Vec3::new(x, 0.0, 0.0) - r * vp_sim::GRAB_POINT, r);
    hands.glide(&mut s, LEFT, through(-0.2), 0.3);
    let mut worst: f32 = 0.0;
    for k in 0..=20 {
        hands.pose[LEFT] = through(-0.2 + 0.4 * k as f32 / 20.0);
        hands.run(&mut s, vp_sim::script::FRAME);
        worst = worst.max((s.prop_pose(gun).position - held).length());
    }
    let after = s.hand_pose(RIGHT).inverse().then(s.prop_pose(gun));
    assert!(worst < 0.01, "pushed {worst} m");
    assert!((after.position - before.position).length() < 0.005);
    assert_eq!(s.holding(RIGHT), Some(gun));
}

#[test]
fn a_brief_squeeze_keeps_the_pistol_and_a_held_one_lets_it_go() {
    let mut s = Sim::new(Tuning::default());
    let mut hands = Hands::new();
    let gun = find(&s, Model::Pistol);
    hands.take(&mut s, RIGHT, gun);
    hands.grip[RIGHT] = 0.0;
    hands.run(&mut s, 0.2);
    // A quick squeeze (a stray press while aiming): still held.
    hands.grip[RIGHT] = 1.0;
    hands.run(&mut s, 0.15);
    hands.grip[RIGHT] = 0.0;
    hands.run(&mut s, 0.2);
    assert_eq!(s.holding(RIGHT), Some(gun), "kept through a brief squeeze");
    // Squeezed and held: it goes.
    hands.grip[RIGHT] = 1.0;
    hands.run(&mut s, 0.6);
    assert_eq!(s.holding(RIGHT), None, "let go after a held squeeze");
    // The face button never drops it.
    let mut s = Sim::new(Tuning::default());
    let mut hands = Hands::new();
    hands.take(&mut s, RIGHT, gun);
    for _ in 0..4 {
        hands.press(&mut s, RIGHT);
    }
    assert_eq!(s.holding(RIGHT), Some(gun));
}

#[test]
fn taking_the_pistol_by_the_barrel_passes_it_to_the_other_hand() {
    let mut s = Sim::new(Tuning::default());
    let mut hands = Hands::new();
    let gun = find(&s, Model::Pistol);
    hands.take(&mut s, RIGHT, gun);
    aim(&mut hands, &mut s);
    hands.run(&mut s, 0.2);
    let gp = s.prop_pose(gun);
    let barrel = gp.apply(Vec3::new(0.0, 0.09, -0.115));
    let r = hand(ARMORY, Vec3::ZERO, 0.0, 0.0).rotation;
    hands.glide(
        &mut s,
        LEFT,
        Pose::new(barrel - r * vp_sim::GRAB_POINT, r),
        0.3,
    );
    hands.grip[LEFT] = 1.0;
    hands.run(&mut s, 0.1);
    assert_eq!(s.holding(LEFT), Some(gun), "{:?}", hands.events);
    assert_eq!(s.holding(RIGHT), None);
    // In the new hand's grip, pointing where it points.
    let barrel = s.prop_pose(gun).rotation * Vec3::NEG_Z;
    let pointing = s.hand_pose(LEFT).rotation * Vec3::NEG_Z;
    assert!(barrel.dot(pointing) > 0.99);
    // Sticky in the new hand too.
    hands.grip[LEFT] = 0.0;
    hands.run(&mut s, 0.2);
    assert_eq!(s.holding(LEFT), Some(gun));
}

#[test]
fn a_pistol_let_go_at_the_hip_rides_in_a_holster_and_draws_again() {
    let mut s = Sim::new(Tuning::default());
    let mut hands = Hands::new();
    let gun = find(&s, Model::Pistol);
    hands.take(&mut s, RIGHT, gun);
    hands.run(&mut s, 0.1);
    let hip = s.holster_pose(RIGHT);
    let offset = s.prop_pose(gun).position - hands.pose[RIGHT].position;
    let to = Pose::new(hip.position - offset, hands.pose[RIGHT].rotation);
    hands.glide(&mut s, RIGHT, to, 0.5);
    hands.grip[RIGHT] = 0.0;
    hands.run(&mut s, 0.1);
    hands.grip[RIGHT] = 1.0;
    hands.run(&mut s, 0.6);
    assert_eq!(s.holding(RIGHT), None, "let go");
    assert_eq!(s.holstered(RIGHT), Some(gun), "{:?}", hands.events);
    assert_eq!(hands.count(|e| matches!(e, Event::Holster { .. })), 1);
    hands.grip[RIGHT] = 0.0;
    // Walk about: it stays at the hip.
    let away = hand(ARMORY, at(ARMORY, 0.4, 1.2, 0.3), 0.0, 0.0);
    hands.glide(&mut s, RIGHT, away, 0.4);
    hands.run(&mut s, 1.0);
    let at_hip = s.prop_pose(gun).position;
    assert!((at_hip - s.holster_pose(RIGHT).position).length() < 0.02);
    assert!(at_hip.y > 0.5, "not on the floor: {at_hip}");
    // Draw: a hand closing on it there takes it.
    let r = hand(ARMORY, Vec3::ZERO, 0.0, 0.0).rotation;
    let onto = Pose::new(at_hip + Vec3::Y * 0.03 - r * vp_sim::GRAB_POINT, r);
    hands.glide(&mut s, RIGHT, onto, 0.4);
    hands.grip[RIGHT] = 1.0;
    hands.run(&mut s, 0.1);
    assert_eq!(s.holding(RIGHT), Some(gun));
    assert_eq!(s.holstered(RIGHT), None);
}
