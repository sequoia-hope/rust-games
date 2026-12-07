//! Station 9: shooting the lane's plates, and steadying the aim.

mod common;

use common::*;
use vp_sim::model::{self, Model};
use vp_sim::room::{LANE, PLATES, PropKind};
use vp_sim::script::hand;
use vp_sim::{Event, LEFT, Pose, Quat, RIGHT, Sim, Tuning, Vec3, facing};

/// The right hand's pose that holds its pistol's barrel on `target`,
/// `back` metres short of it, held upright (palm in).
fn aiming_at(target: Vec3, back: f32) -> Pose {
    let to = |d: Vec3| {
        let d = d.normalize();
        facing(d.x.atan2(-d.z))
            * Quat::from_rotation_x(d.y.asin())
            * Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2)
    };
    // The shooter stands about at the lane's spot, shoulder high.
    let eye = vp_sim::room::LANE_SPOT + Vec3::new(0.4, 1.35, 0.0);
    let r = to(target - eye);
    let grip = model::Model::Pistol.grip(RIGHT).unwrap();
    let muzzle = grip.apply(model::MUZZLE);
    let dir = r * Vec3::NEG_Z;
    Pose::new(target - dir * back - r * muzzle, r)
}

fn plates(s: &Sim) -> Vec<usize> {
    s.props_of(LANE)
        .into_iter()
        .filter(|&i| s.prop_kind(i) == PropKind::Model(Model::Plate))
        .collect()
}

fn x(s: &Sim, p: usize) -> f32 {
    s.prop_views()[p].x.unwrap()
}

#[test]
fn hits_knock_the_plates_down_and_they_come_back_up() {
    let mut s = Sim::new(Tuning::default());
    let (mut hands, _gun) = armed(&mut s);
    hands.station = LANE;
    let ps = plates(&s);
    for (k, &p) in ps.iter().enumerate() {
        hands.glide(&mut s, RIGHT, aiming_at(PLATES[k], 2.2), 0.6);
        hands.run(&mut s, 0.3);
        hands.pull_trigger(&mut s, RIGHT);
        hands.run(&mut s, 0.4);
        assert!(x(&s, p) > 1.4, "plate {k} down: {}", x(&s, p));
    }
    assert_eq!(s.lane.hits, [1; 4], "{}", s.lane.line());
    assert_eq!(s.lane.shots, [1; 4]);
    hands.run(&mut s, 2.5);
    assert_eq!(hands.count(|e| matches!(e, Event::PlatesUp)), 1);
    for &p in &ps {
        assert!(x(&s, p).abs() < 0.05);
    }
}

#[test]
fn a_miss_leaves_the_plate_up_and_counts() {
    let mut s = Sim::new(Tuning::default());
    let (mut hands, _gun) = armed(&mut s);
    hands.station = LANE;
    let ps = plates(&s);
    // A little wide of the near plate: 15 cm.
    hands.glide(
        &mut s,
        RIGHT,
        aiming_at(PLATES[0] + Vec3::Z * 0.15, 2.2),
        0.6,
    );
    hands.run(&mut s, 0.3);
    hands.pull_trigger(&mut s, RIGHT);
    hands.run(&mut s, 0.4);
    assert!(x(&s, ps[0]) < 0.05);
    assert_eq!(s.lane.shots[0], 1);
    assert_eq!(s.lane.hits[0], 0);
}

/// How much the barrel wanders while the right controller shakes.
fn wander(hands: &mut Hands, s: &mut Sim, gun: usize, at: Pose) -> f32 {
    let mut seed = 12345u32;
    let mut noise = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5
    };
    let mut dirs = Vec::new();
    for _ in 0..90 {
        let shake = Quat::from_rotation_y(0.05 * noise()) * Quat::from_rotation_x(0.05 * noise());
        hands.pose[RIGHT] = Pose::new(at.position, shake * at.rotation);
        hands.run(s, vp_sim::script::FRAME);
        dirs.push(s.prop_pose(gun).rotation * Vec3::NEG_Z);
    }
    let mean = dirs.iter().copied().sum::<Vec3>().normalize();
    (dirs
        .iter()
        .map(|d| d.angle_between(mean).powi(2))
        .sum::<f32>()
        / dirs.len() as f32)
        .sqrt()
}

#[test]
fn a_second_hand_steadies_the_aim() {
    let mut s = Sim::new(Tuning::default());
    let mut hands = Hands::new();
    let gun = find(&s, Model::Pistol);
    hands.take(&mut s, RIGHT, gun);
    aim(&mut hands, &mut s);
    let at = hands.pose[RIGHT];
    let alone = wander(&mut hands, &mut s, gun, at);
    // The left hand closes on the pistol's frame, ahead of the grip.
    let r = hand(vp_sim::room::ARMORY, Vec3::ZERO, 0.0, 0.0).rotation;
    let on = s.prop_pose(gun).apply(Vec3::new(0.0, 0.02, -0.08)) - Vec3::Y * 0.05;
    hands.glide(&mut s, LEFT, Pose::new(on - r * vp_sim::GRAB_POINT, r), 0.4);
    hands.grip[LEFT] = 1.0;
    hands.run(&mut s, 0.1);
    assert_eq!(s.holding(RIGHT), Some(gun), "still in the right hand");
    let steadied = wander(&mut hands, &mut s, gun, at);
    assert!(
        steadied < 0.6 * alone,
        "steadied {steadied:.4} rad vs {alone:.4} alone"
    );
    // Let go with the left: the right hand still holds it.
    hands.grip[LEFT] = 0.0;
    hands.run(&mut s, 0.1);
    assert_eq!(s.holding(RIGHT), Some(gun));
}
