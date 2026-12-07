//! Station 8: the pistol's reload loop, the backpack, the wrist pockets.

mod common;

use common::*;
use vp_sim::model::{self, Model};
use vp_sim::room::ARMORY;
use vp_sim::script::{at, hand};
use vp_sim::{Event, LEFT, Pose, RIGHT, Sim, Tuning, Vec3};

#[test]
fn the_pistol_snaps_into_the_hand_pointing_where_it_points() {
    let mut s = Sim::new(Tuning::default());
    let mut hands = Hands::new();
    let gun = find(&s, Model::Pistol);
    hands.take(&mut s, RIGHT, gun);
    aim(&mut hands, &mut s);
    let barrel = s.prop_pose(gun).rotation * Vec3::NEG_Z;
    let pointing = s.hand_pose(RIGHT).rotation * Vec3::NEG_Z;
    assert!(barrel.dot(pointing) > 0.99, "{barrel} vs {pointing}");
    // Empty: the trigger only clicks.
    hands.pull_trigger(&mut s, RIGHT);
    assert_eq!(hands.count(|e| matches!(e, Event::DryFire { .. })), 1);
    assert_eq!(hands.count(|e| matches!(e, Event::Shot { .. })), 0);
}

#[test]
fn the_whole_reload_loop() {
    let mut s = Sim::new(Tuning::default());
    let mut hands = Hands::new();
    let gun = find(&s, Model::Pistol);
    let mag = find(&s, Model::Magazine);
    hands.take(&mut s, RIGHT, gun);
    aim(&mut hands, &mut s);
    hands.take(&mut s, LEFT, mag);
    // In with the magazine; rack a round in.
    insert(&mut hands, &mut s, gun);
    assert_eq!(s.magazine_in(gun), Some(mag), "{:?}", hands.events);
    assert!(!s.chambered(gun));
    hands.grip[LEFT] = 0.0;
    hands.run(&mut s, 0.1);
    rack(&mut hands, &mut s, gun);
    assert!(s.chambered(gun), "racked: {:?}", hands.events);
    // Ten rounds, then the slide locks back.
    for _ in 0..10 {
        hands.pull_trigger(&mut s, RIGHT);
    }
    assert_eq!(hands.count(|e| matches!(e, Event::Shot { .. })), 10);
    assert_eq!(hands.count(|e| matches!(e, Event::Empty { .. })), 1);
    assert!(s.prop_views()[gun].x.unwrap() > 0.03, "slide back");
    // Drop the empty magazine.
    hands.press(&mut s, RIGHT);
    assert_eq!(s.magazine_in(gun), None);
    // A fresh one from over the shoulder: 10 of the backpack's 20.
    let r = hand(ARMORY, Vec3::ZERO, 0.0, 0.0).rotation;
    hands.glide(&mut s, LEFT, over_shoulder(LEFT, r), 0.5);
    hands.grip[LEFT] = 1.0;
    hands.run(&mut s, 0.1);
    let fresh = s.holding(LEFT).expect("a magazine from the backpack");
    assert_eq!(s.prop_views()[fresh].rounds, 10);
    assert_eq!(s.backpack(), 10);
    // In it goes, and the slide runs home on a round.
    insert(&mut hands, &mut s, gun);
    assert_eq!(s.magazine_in(gun), Some(fresh));
    assert!(s.chambered(gun));
    hands.pull_trigger(&mut s, RIGHT);
    assert_eq!(hands.count(|e| matches!(e, Event::Shot { .. })), 11);
    assert_eq!(
        s.prop_views()[gun].rounds,
        9,
        "8 in the magazine, 1 chambered"
    );
}

#[test]
fn a_box_of_rounds_goes_into_the_backpack() {
    let mut s = Sim::new(Tuning::default());
    let mut hands = Hands::new();
    let ammo = find(&s, Model::AmmoBox);
    hands.take(&mut s, LEFT, ammo);
    let r = s.hand_pose(LEFT).rotation;
    hands.glide(&mut s, LEFT, over_shoulder(LEFT, r), 0.6);
    hands.grip[LEFT] = 0.0;
    hands.run(&mut s, 0.1);
    assert!(s.is_stashed(ammo));
    assert!(s.prop_views()[ammo].hidden);
    assert_eq!(
        s.backpack(),
        vp_sim::BACKPACK_START + model::AMMO_BOX_ROUNDS
    );
    s.reset_station(ARMORY);
    assert!(!s.is_stashed(ammo));
    assert_eq!(s.backpack(), vp_sim::BACKPACK_START);
}

#[test]
fn a_magazine_rides_in_a_wrist_pocket() {
    let mut s = Sim::new(Tuning::default());
    let mut hands = Hands::new();
    let mag = find(&s, Model::Magazine);
    hands.take(&mut s, RIGHT, mag);
    // To the back of the left wrist, and let go.
    let left = s.hand_pose(LEFT);
    let wrist = left.apply(Vec3::new(0.0, 0.08, 0.12));
    let held = s.hand_pose(RIGHT).inverse().then(s.prop_pose(mag));
    let to = Pose::new(wrist, s.prop_pose(mag).rotation).then(held.inverse());
    hands.glide(&mut s, RIGHT, to, 0.5);
    hands.grip[RIGHT] = 0.0;
    hands.run(&mut s, 0.1);
    assert_eq!(s.pocket_of(LEFT), Some(mag), "{:?}", hands.events);
    // It goes where the left hand goes.
    hands.glide(
        &mut s,
        RIGHT,
        hand(ARMORY, at(ARMORY, 0.4, 1.0, 0.0), 0.0, 0.0),
        0.3,
    );
    let moved = Pose::new(
        hands.pose[LEFT].position + Vec3::new(0.0, 0.2, -0.2),
        hands.pose[LEFT].rotation,
    );
    hands.glide(&mut s, LEFT, moved, 0.4);
    hands.run(&mut s, 0.1);
    let off = s.hand_pose(LEFT).inverse().apply(s.prop_pose(mag).position);
    assert!((off - Vec3::new(0.0, 0.05, 0.12)).length() < 0.02, "{off}");
    // The right hand takes it back.
    hands.take(&mut s, RIGHT, mag);
    assert_eq!(s.pocket_of(LEFT), None);
}
