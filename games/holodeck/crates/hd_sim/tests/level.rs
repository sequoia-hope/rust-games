//! The level: where a teleport may land, and where only an arrow or a
//! rope reaches.

use hd_sim::level::{self, Food, GROUND_Y, RIVER_X};
use hd_sim::vp_sim::{Tuning, Vec2, Vec3};
use hd_sim::{Beat, Game};

/// Where an arc thrown from chest height at `from` along `dir` comes down,
/// if somewhere to stand.
fn lands(g: &Game, from: Vec3, dir: Vec3) -> Option<Vec3> {
    g.sim
        .teleport_arc(from + Vec3::Y * 1.2, dir)
        .landing
        .filter(|l| l.ok())
        .map(|l| l.at)
}

/// Arcs from `from` toward `to`, each from where the last came down,
/// until within `near` of it; where they ended.
fn hop(g: &Game, from: Vec3, to: Vec3, near: f32) -> Vec3 {
    let mut p = from;
    for _ in 0..12 {
        let d = Vec3::new(to.x - p.x, 0.0, to.z - p.z);
        if d.length() < near {
            break;
        }
        p = [-0.6, -0.3, -0.15, 0.0, 0.15, 0.3, 0.45, 0.6]
            .into_iter()
            .filter_map(|up| lands(g, p, d.normalize() + Vec3::Y * up))
            .min_by(|a, b| (*a - to).length().total_cmp(&(*b - to).length()))
            .unwrap_or_else(|| panic!("no landing on the way from {p} to {to}"));
    }
    p
}

#[test]
fn the_range_is_one_walk_from_the_gate_to_the_ridge() {
    let g = Game::new(Tuning::default());
    let mut p = level::ARRIVAL;
    for stop in [
        level::START,
        level::DRIFT_SPOT,
        level::LEDGE_SPOT,
        level::BELL_SPOT,
    ] {
        p = hop(&g, p, stop, 2.0);
        assert!(
            Vec2::new(p.x - stop.x, p.z - stop.z).length() < 2.0,
            "reached {stop}: {p}"
        );
        assert!(level::in_program(p));
    }
}

#[test]
fn the_case_and_the_bell_are_out_of_reach_but_for_an_arrow() {
    let g = Game::new(Tuning::default());
    // Up onto the ledge's top, or the bell's rock: never.
    let top = level::LEDGE + Vec3::Y * level::LEDGE_HALF.y;
    for (from, target) in [
        (level::LEDGE_SPOT, top),
        (
            level::BELL_SPOT,
            level::BELL_ROCK + Vec3::Y * level::BELL_ROCK_HALF.y,
        ),
    ] {
        for up in [0.2, 0.5, 0.8, 1.2, 1.6] {
            let dir = (target - from).normalize() + Vec3::Y * up;
            if let Some(at) = lands(&g, from, dir) {
                assert!(at.y < 0.2, "landed up on the rock at {at}");
            }
        }
    }
    // The case stands where the stop looks at it, near the ledge's edge.
    let to = level::CASE_SPOT - level::LEDGE_SPOT;
    assert!(to.length() < 12.0 && level::CASE_SPOT.y > 4.0);
    // The bell is far: farther than a teleport's arc goes, and up.
    let to_bell = level::BELL - level::BELL_SPOT;
    assert!(to_bell.length() > 20.0 && to_bell.length() < 35.0);
}

#[test]
fn nobody_leaves_the_range_but_by_its_ending() {
    let g = Game::new(Tuning::default());
    let (lo, hi) = level::RANGE;
    // Arcs thrown at the rim from near it land on this side.
    for (from, dir) in [
        (
            Vec3::new(lo.x + 2.0, 0.0, level::PROGRAM.z),
            Vec3::new(-1.0, 0.6, 0.0),
        ),
        (
            Vec3::new(hi.x - 2.0, 0.0, level::PROGRAM.z),
            Vec3::new(1.0, 0.6, 0.0),
        ),
        (Vec3::new(0.0, 0.0, lo.y + 2.0), Vec3::new(0.0, 0.6, -1.0)),
        (Vec3::new(0.0, 0.0, hi.y - 2.0), Vec3::new(0.0, 0.6, 1.0)),
    ] {
        if let Some(at) = lands(&g, from, dir) {
            assert!(
                at.x > lo.x && at.x < hi.x && at.z > lo.y && at.z < hi.y,
                "an arc from {from} went over the rim to {at}"
            );
        }
    }
}

#[test]
fn the_cafeteria_is_off_the_atrium_and_its_tables_are_by_the_window() {
    let g = Game::new(Tuning::default());
    // From the desk, through the doorway, to the counter and a seat.
    let door = 0.5 * (level::CAFE_DOOR_Z.0 + level::CAFE_DOOR_Z.1);
    let p = hop(&g, level::SIGN_SPOT, Vec3::new(10.8, 0.0, door), 0.8);
    let p = hop(&g, p, Vec3::new(13.2, 0.0, door), 0.8);
    let p = hop(&g, p, level::SERVE_SPOT, 1.2);
    assert!(level::in_cafe(p + Vec3::Y), "in the cafeteria: {p}");
    for k in 0..level::TABLES.len() {
        let seat = hop(&g, p, level::seat(k), 0.8);
        assert!(level::in_cafe(seat + Vec3::Y));
    }
    // Not onto the counter or a table.
    let over = Vec3::new(level::COUNTER.x, 0.0, level::COUNTER.z + 2.0);
    for up in [0.0, 0.2, 0.4] {
        if let Some(at) = lands(&g, over, Vec3::new(0.0, up, -1.0)) {
            assert!(at.y < 0.1, "landed on the counter at {at}");
        }
    }
    // The pans are in a row along the counter, the tray at its end.
    for f in Food::ALL {
        let pan = level::pan_spot(f);
        assert!((pan.z - level::COUNTER.z).abs() < level::COUNTER_HALF.z);
        assert!((pan.x - level::COUNTER.x).abs() < level::COUNTER_HALF.x);
    }
    const { assert!(level::TRAY_SPOT.x < level::PANS_X[0]) };
}

#[test]
fn nothing_but_an_arrow_crosses_the_water() {
    let g = Game::new(Tuning::default());
    let bank = Vec3::new(RIVER_X.0 - 0.4, GROUND_Y, 0.0);
    for up in [0.0, 0.3, 0.6, 1.0, 1.4] {
        let dir = Vec3::new(1.0, up, 0.0);
        if let Some(at) = lands(&g, bank, dir) {
            assert!(
                at.x < RIVER_X.0,
                "an arc tipped {up} landed in or past the river at {at}"
            );
        }
    }
}

#[test]
fn the_day_starts_with_the_range_put_away_and_lunch_out() {
    let g = Game::new(Tuning::default());
    let p = &g.props;
    assert!(!g.sim.is_stashed(p.bow), "the bow is on its bench");
    for &i in p
        .balloons
        .iter()
        .chain(&p.drifters)
        .chain(&p.birds)
        .chain([&p.case, &p.bell])
    {
        assert!(g.sim.is_stashed(i), "{i} is the program's to make");
    }
    assert!(!g.sim.is_stashed(p.tray));
    for f in Food::ALL {
        let waiting: Vec<usize> = p.clumps[f.index()]
            .iter()
            .copied()
            .filter(|&c| !g.sim.is_stashed(c))
            .collect();
        assert_eq!(waiting.len(), 1, "one handful of {} out", f.name());
        let at = g.sim.prop_pose(waiting[0]).position;
        assert!((at - level::pan_spot(f)).length() < 0.05);
        assert!(p.bits[f.index()].iter().all(|&b| g.sim.is_stashed(b)));
    }
    assert_eq!(g.beat(), Beat::Descent);
}
