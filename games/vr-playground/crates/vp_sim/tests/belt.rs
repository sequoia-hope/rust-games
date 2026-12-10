//! The rope arrow's line ends at a reel on the player's belt, not at a
//! point in the air (the owner, 2026-12-09: "the rope just sort of hovers
//! in space in front of you... I got the box just kind of dangling off of
//! the end of the rope, which is floating in the air, and that's not
//! real"). The reel comes along when the player moves, lets line out and
//! takes it in to match so that moving neither drags the load nor leaves
//! slack, and carries one line at a time.

use vp_sim::model::Model;
use vp_sim::room::{Level, Piece, PropKind, PropSpawn, Surface};
use vp_sim::{HitKind, Input, Pose, Quat, Sim, Tuning, Vec3, facing};

const DT: f32 = 1.0 / 72.0;
const CRATE_HALF: f32 = 0.25;
const CRATE_A: Vec3 = Vec3::new(0.0, CRATE_HALF + 0.002, -6.0);
const CRATE_B: Vec3 = Vec3::new(3.0, CRATE_HALF + 0.002, -6.0);

fn yard() -> (Sim, [usize; 2]) {
    yard_with(CRATE_A)
}

/// A floor that ends at z = -10, a bow, three rope arrows, two crates
/// (the first at `crate_a`).
fn yard_with(crate_a: Vec3) -> (Sim, [usize; 2]) {
    let slab = |center: Vec3, half: Vec3| Piece {
        center,
        half,
        surface: Surface::Floor,
        color: [120; 3],
        turn: Quat::IDENTITY,
    };
    let prop = |kind, at, stashed| PropSpawn {
        kind,
        at,
        yaw: 0.0,
        turn: Quat::IDENTITY,
        stashed,
        station: 0,
        color: [200, 160, 90],
    };
    let mut props = vec![
        prop(PropKind::Block(Vec3::splat(CRATE_HALF)), crate_a, false),
        prop(PropKind::Block(Vec3::splat(CRATE_HALF)), CRATE_B, false),
        prop(
            PropKind::Model(Model::Bow),
            Vec3::new(-2.0, 1.0, 2.0),
            false,
        ),
    ];
    for k in 0..3 {
        props.push(prop(
            PropKind::Model(Model::RopeArrow),
            Vec3::new(-2.0 + 0.05 * k as f32, 1.0, 2.5),
            true,
        ));
    }
    let level = Level {
        pieces: vec![slab(
            Vec3::new(0.0, -0.05, 0.0),
            Vec3::new(10.0, 0.05, 10.0),
        )],
        props,
        ..Level::default()
    };
    let mut sim = Sim::with_level(Tuning::default(), &level);
    sim.set_rope_target(0, true);
    sim.set_rope_target(1, true);
    (sim, [0, 1])
}

fn standing(at: Vec3) -> Input {
    Input {
        head: Pose::new(at + Vec3::Y * 1.6, facing(0.0)),
        ..Input::default()
    }
}

fn run(sim: &mut Sim, at: Vec3, secs: f32) {
    for _ in 0..(secs / DT) as usize {
        sim.advance(DT, &standing(at));
    }
}

/// Puts a rope arrow into prop `p` from where the player stands at `at`.
fn rope(sim: &mut Sim, at: Vec3, p: usize) {
    let from = at + Vec3::new(0.0, 1.5, -0.5);
    let to = sim.prop_pose(p).position;
    assert!(sim.shoot(HitKind::RopeArrow, from, to - from));
    run(sim, at, 0.8);
    assert!(sim.roped(p), "the rope arrow is in prop {p}");
}

fn hauling_line(sim: &Sim) -> vp_sim::RopeView {
    let mut lines: Vec<_> = sim
        .rope_views()
        .into_iter()
        .filter(|r| r.tail.is_some())
        .collect();
    assert_eq!(lines.len(), 1, "one line to haul on");
    lines.remove(0)
}

#[test]
fn the_line_ends_at_a_reel_on_the_belt() {
    let (mut sim, [a, _]) = yard();
    let here = Vec3::ZERO;
    run(&mut sim, here, 0.2);
    rope(&mut sim, here, a);
    let line = hauling_line(&sim);
    let reel = line.reel.expect("a reel");
    // At the hip, under the head, round toward the load.
    assert!((reel.y - 0.99).abs() < 0.08, "hip height: {reel:?}");
    let flat = Vec3::new(reel.x, 0.0, reel.z);
    assert!(flat.length() < 0.25, "on the body: {reel:?}");
    assert!(reel.z < -0.05, "on the side the line runs out to: {reel:?}");
    // The line is drawn from the crate to the reel, and is taken a
    // forearm out from it, in front of the hip: not up by the face.
    let last = *line.points.last().unwrap();
    assert!((last - reel).length() < 1e-3);
    let mark = line.tail.unwrap();
    assert!(
        (mark - reel).length() > 0.3 && (mark - reel).length() < 0.6,
        "{mark:?}"
    );
    assert!(mark.y < 1.2, "below the chest: {mark:?}");
}

#[test]
fn the_reel_comes_along_and_moving_neither_drags_the_load_nor_hauls() {
    let (mut sim, [a, _]) = yard();
    let here = Vec3::ZERO;
    run(&mut sim, here, 0.2);
    rope(&mut sim, here, a);
    let was = sim.prop_pose(a).position;
    let len = sim.rope_len(a).unwrap();
    // Away, four metres at a stride (a teleport), then back past where
    // the arrow was loosed, right up to the crate.
    for to in [Vec3::new(0.0, 0.0, 4.0), Vec3::new(1.5, 0.0, -4.0)] {
        run(&mut sim, to, 1.0);
        let reel = hauling_line(&sim).reel.unwrap();
        assert!(
            Vec3::new(reel.x - to.x, 0.0, reel.z - to.z).length() < 0.25,
            "the reel is on the player at {to:?}: {reel:?}"
        );
        let now = sim.prop_pose(a).position;
        assert!((now - was).length() < 0.02, "the crate stayed: {now:?}");
        let l = sim.rope_len(a).unwrap();
        assert!(
            (l - len).abs() < 1e-3,
            "walking hauls nothing: {len} -> {l}"
        );
        assert!(hauling_line(&sim).taut, "and leaves no slack");
    }
}

#[test]
fn a_load_over_an_edge_hangs_from_the_belt_not_from_the_air() {
    // The floor ends at z = -10. Stand two metres from the edge with the
    // crate between, rope it, and shove it over.
    let (mut sim, [a, _]) = yard_with(Vec3::new(0.0, CRATE_HALF + 0.002, -9.3));
    let here = Vec3::new(0.0, 0.0, -8.0);
    run(&mut sim, here, 0.3);
    rope(&mut sim, here, a);
    // The reel holds against the load: shoved, it goes nowhere.
    sim.set_prop_velocity(a, Vec3::new(0.0, 0.5, -5.0));
    run(&mut sim, here, 1.0);
    assert!(sim.prop_pose(a).position.z > -10.0, "held by its line");
    // With line let out, it goes over.
    sim.pay_out(a, 2.5);
    sim.set_prop_velocity(a, Vec3::new(0.0, 0.5, -5.0));
    run(&mut sim, here, 4.0);
    let hung = sim.prop_pose(a).position;
    assert!(hung.y < -0.2, "it went over the edge: {hung:?}");
    let reel = hauling_line(&sim).reel.unwrap();
    // It swings on its line (it is not falling away): no further from
    // the reel than the line it bit with and the 2.5 m let out.
    assert!(
        (hung - reel).length() < 1.6 + 2.5 + 0.3,
        "it hangs on its line: {hung:?} from {reel:?}"
    );
    assert!(
        Vec3::new(reel.x - here.x, 0.0, reel.z - here.z).length() < 0.25,
        "from the reel on the player: {reel:?}"
    );
    let reach = (hung - reel).length();
    // Step back from the edge: the reel lets line out, so the crate is
    // not hoisted, and it hangs from where the player now is.
    let back = here + Vec3::Z * 2.0;
    run(&mut sim, back, 3.0);
    let now = sim.prop_pose(a).position;
    let reel = hauling_line(&sim).reel.unwrap();
    assert!((reel.z - back.z).abs() < 0.25, "the reel moved: {reel:?}");
    assert!(
        (now - reel).length() > reach + 0.8,
        "line was let out for the step back: {reach} -> {}",
        (now - reel).length()
    );
    assert!(now.y < -0.2, "still over the edge: {now:?}");
}

#[test]
fn the_reel_carries_one_line_and_a_miss_costs_nothing() {
    let (mut sim, [a, b]) = yard();
    let here = Vec3::ZERO;
    run(&mut sim, here, 0.2);
    rope(&mut sim, here, a);
    // A rope arrow into the sky: the line on the first crate stays.
    assert!(sim.shoot(
        HitKind::RopeArrow,
        Vec3::new(0.0, 1.5, -0.5),
        Vec3::new(0.0, 1.0, -0.2)
    ));
    run(&mut sim, here, 1.5);
    assert!(sim.roped(a), "a miss leaves the line where it was");
    // One that bites takes the reel.
    rope(&mut sim, here, b);
    assert!(!sim.roped(a), "the first line is cast off");
    assert_eq!(sim.rope_count(), 1);
}
