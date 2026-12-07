//! Teleport landings: where the arc may set you down.

use vp_sim::room::{self, COURSE};
use vp_sim::teleport::{MAX_SLOPE_DEG, Refusal};
use vp_sim::{Sim, Tuning, Vec3};

fn sim() -> Sim {
    Sim::new(Tuning::default())
}

/// Drops an arc straight down onto (x, z) from 1 m over `y`.
fn drop_on(s: &Sim, x: f32, y: f32, z: f32) -> vp_sim::teleport::Landing {
    s.teleport_arc(Vec3::new(x, y + 1.0, z), Vec3::NEG_Y)
        .landing
        .expect("came down")
}

#[test]
fn the_floor_takes_a_landing() {
    let s = sim();
    let l = drop_on(&s, 0.0, 0.0, 0.3);
    assert!(l.ok(), "{l:?}");
    assert!(l.at.y.abs() < 1e-3);
}

#[test]
fn the_platform_takes_one_at_its_height() {
    let s = sim();
    let l = drop_on(&s, COURSE.x, 0.3, COURSE.z);
    assert!(l.ok(), "{l:?}");
    assert!((l.at.y - 0.3).abs() < 1e-3);
}

#[test]
fn the_floor_right_beside_the_platform_does_too() {
    let s = sim();
    let l = drop_on(&s, COURSE.x, 0.0, COURSE.z + 0.65);
    assert!(l.ok(), "{l:?}");
    assert!(l.at.y.abs() < 1e-3);
}

#[test]
fn the_steep_ramp_does_not() {
    let s = sim();
    let l = drop_on(&s, COURSE.x - 1.6, 0.6, COURSE.z);
    assert_eq!(l.refusal, Some(Refusal::TooSteep), "{l:?}");
    const { assert!(room::STEEP_DEG > MAX_SLOPE_DEG) };
}

#[test]
fn there_is_no_standing_under_the_low_slab() {
    let s = sim();
    // Under it: start the arc below the slab.
    let l = s
        .teleport_arc(Vec3::new(COURSE.x, 1.0, COURSE.z + 1.7), Vec3::NEG_Y)
        .landing
        .unwrap();
    assert_eq!(l.refusal, Some(Refusal::NoHeadroom), "{l:?}");
    // Beside it, the floor is fine again.
    assert!(drop_on(&s, COURSE.x, 0.0, COURSE.z + 2.8).ok());
}

#[test]
fn tables_and_walls_are_not_floor() {
    let s = sim();
    let bench = drop_on(&s, 0.0, room::BENCH_TOP, -0.8);
    assert_eq!(bench.refusal, Some(Refusal::NotFloor));
    // Thrown level at the hand bench's wall from close by.
    let wall = s
        .teleport_arc(Vec3::new(0.0, 1.8, -0.9), Vec3::NEG_Z)
        .landing
        .unwrap();
    assert_eq!(wall.refusal, Some(Refusal::NotFloor), "{wall:?}");
}

#[test]
fn a_pointing_hand_reaches_a_few_metres() {
    let s = sim();
    // From beyond the window wall, out over the open floor, 30° up.
    let from = Vec3::new(0.0, 1.1, 3.5);
    let dir = Vec3::new(0.0, 0.5, 1.0).normalize();
    let arc = s.teleport_arc(from, dir);
    let l = arc.landing.expect("came down");
    let reach = (l.at - from).with_y(0.0).length();
    assert!((3.0..7.0).contains(&reach), "{reach} m");
    assert!(arc.points.len() > 10, "a curve, not a line");
}
