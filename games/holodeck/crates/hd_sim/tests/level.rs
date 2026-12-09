//! The level: where a teleport may land, and where only a rope reaches.

use hd_sim::level::{self, GROUND_Y, HAUL_SPOT, RIVER_X, START};
use hd_sim::vp_sim::{Tuning, Vec3};
use hd_sim::{Beat, Chapter, Game};

/// Where an arc thrown from chest height at `from` along `dir` comes down,
/// if somewhere to stand.
fn lands(g: &Game, from: Vec3, dir: Vec3) -> Option<Vec3> {
    g.sim
        .teleport_arc(from + Vec3::Y * 1.2, dir)
        .landing
        .filter(|l| l.ok())
        .map(|l| l.at)
}

#[test]
fn the_way_from_the_deck_to_the_bank_is_all_landings() {
    let g = Game::chapter(Tuning::default(), Chapter::Deck7);
    // Across the deck, out through the arch, along the concourse, over
    // its edge onto the grass, to the bank.
    let ahead = Vec3::new(0.0, 0.3, -1.0);
    let at = lands(&g, START, ahead).expect("the deck's floor");
    assert!(level::in_deck(at + Vec3::Y));
    let east = Vec3::new(1.0, 0.3, 0.0);
    let inside_arch = Vec3::new(1.5, 0.0, 1.0);
    let out = lands(&g, inside_arch, east).expect("through the arch");
    assert!(out.x > level::THRESHOLD_X, "landed outside: {out}");
    let mut p = out;
    for _ in 0..6 {
        let to = Vec3::new(HAUL_SPOT.x - p.x, 0.0, HAUL_SPOT.z - p.z);
        if to.length() < 1.0 {
            break;
        }
        let dir = to.normalize() + Vec3::Y * 0.45;
        p = lands(&g, p, dir).unwrap_or_else(|| panic!("no landing on the way from {p}"));
    }
    assert!(
        (p - HAUL_SPOT).length() < 3.0,
        "reached the bank by the mouth: {p}"
    );
}

#[test]
fn nothing_but_a_rope_crosses_the_water() {
    let g = Game::chapter(Tuning::default(), Chapter::Deck7);
    let bank = Vec3::new(RIVER_X.0 - 0.4, GROUND_Y, 0.0);
    // Flat, high and in between: into the river, and at the far bank.
    for up in [0.0, 0.3, 0.6, 1.0, 1.4] {
        let dir = Vec3::new(1.0, up, 0.0);
        if let Some(at) = lands(&g, bank, dir) {
            assert!(
                at.x < RIVER_X.0,
                "an arc tipped {up} landed in or past the river at {at}"
            );
        }
    }
    // Nor into the cut or the hollow.
    let (c0, c1) = level::CUT_B;
    let cut = Vec3::new(0.5 * (c0.x + c1.x), 0.0, 0.5 * (c0.y + c1.y));
    let (h0, h1) = level::HOLLOW;
    let hollow = Vec3::new(0.5 * (h0.x + h1.x), 0.0, 0.5 * (h0.y + h1.y));
    for target in [cut, hollow] {
        let from = Vec3::new(target.x - 3.0, GROUND_Y, target.z - 1.0);
        for up in [0.2, 0.6, 1.0] {
            let dir = (target - from).normalize() + Vec3::Y * up;
            if let Some(at) = lands(&g, from, dir) {
                assert!(at.y > -0.2, "landed down in the water's way at {at}");
            }
        }
    }
}

#[test]
fn the_deck_starts_with_a_bow_and_nothing_else_to_see() {
    let g = Game::chapter(Tuning::default(), Chapter::Deck7);
    let p = &g.props;
    assert!(!g.sim.is_stashed(p.bow));
    assert!(!g.sim.is_stashed(p.log), "the log is the world's");
    for &i in p
        .balloons
        .iter()
        .chain([&p.case, &p.canister])
        .chain(&p.arrows)
        .chain(&p.rope_arrows)
    {
        assert!(g.sim.is_stashed(i), "prop {i} waits to be made");
    }
    assert_eq!(g.beat(), Beat::Arrive);
    assert!(g.power());
    assert!(level::in_deck(START + Vec3::Y));
    assert!(!level::in_deck(HAUL_SPOT + Vec3::Y));
    // The log rests on the bed, across the water, out of the mouth's reach.
    let log = g.sim.prop_pose(p.log).position;
    assert!(log.x > RIVER_X.0 + 5.0);
    assert!(level::mouth_distance(log) > 3.0 * level::MOUTH_REACH);
}

#[test]
fn every_beat_has_somewhere_to_stand_and_something_to_say() {
    let beats = [
        Beat::Arrive,
        Beat::Balloons,
        Beat::Haul,
        Beat::Rule,
        Beat::Return,
        Beat::Incident,
        Beat::River,
        Beat::Hauling,
        Beat::Saved,
        Beat::Lost,
    ];
    for b in beats {
        let mut g = Game::chapter(Tuning::default(), Chapter::Deck7);
        g.skip_to(b);
        assert_eq!(g.beat(), b);
        assert!(!b.objective().is_empty());
        // The hint's line is in the script (a missing id panics).
        g.repeat();
        let (spot, _) = b.spot();
        assert!(
            g.sim
                .teleport_arc(spot + Vec3::Y * 0.6, Vec3::NEG_Y)
                .landing
                .is_some_and(|l| l.ok()),
            "{b:?}'s spot is somewhere to stand"
        );
    }
}

#[test]
fn the_only_way_out_of_the_deck_is_the_arch() {
    let g = Game::chapter(Tuning::default(), Chapter::Deck7);
    let (z0, z1) = level::ARCH_Z;
    let mut out = 0;
    for from in [
        START,
        Vec3::new(-2.5, 0.0, -3.0),
        Vec3::new(2.8, 0.0, -3.2),
        Vec3::new(-2.8, 0.0, 3.2),
        Vec3::new(2.6, 0.0, 1.0),
    ] {
        for yaw in 0..72 {
            let a = (yaw as f32 * 5.0).to_radians();
            for up in [-0.4, 0.0, 0.3, 0.6, 1.0, 1.6] {
                let dir = Vec3::new(a.sin(), up, -a.cos());
                let Some(at) = lands(&g, from, dir) else {
                    continue;
                };
                if level::in_deck(at) {
                    continue;
                }
                out += 1;
                // The straight line to it crosses the east wall inside
                // the arch.
                let t = (level::THRESHOLD_X - from.x) / (at.x - from.x);
                let z = from.z + t * (at.z - from.z);
                assert!(
                    at.x > level::THRESHOLD_X && z > z0 && z < z1,
                    "from {from} an arc landed outside at {at}, not through the arch"
                );
            }
        }
    }
    assert!(out > 0, "and the arch is a way out");
}

#[test]
fn a_hand_pushed_through_the_wall_throws_no_arc() {
    let g = Game::chapter(Tuning::default(), Chapter::Deck7);
    // Standing at the east wall, north of the arch, the hand through it.
    let x = level::DECK_HALF.x;
    let eye = Vec3::new(x - 0.25, 1.6, -2.0);
    let hand = Vec3::new(x + 0.45, 1.2, -2.0);
    let dir = Vec3::new(1.0, 0.3, 0.0);
    assert!(
        g.sim
            .teleport_arc(hand, dir)
            .landing
            .is_some_and(|l| l.ok()),
        "the ground outside is somewhere to stand"
    );
    assert!(g.sim.teleport_arc_seen(eye, hand, dir).landing.is_none());
    // From inside, as ever.
    let hand = Vec3::new(x - 0.6, 1.2, -2.0);
    let west = Vec3::new(-1.0, 0.3, 0.0);
    assert!(
        g.sim
            .teleport_arc_seen(eye, hand, west)
            .landing
            .is_some_and(|l| l.ok())
    );
}

#[test]
fn a_thing_pushed_a_hand_through_a_wall_is_still_the_decks() {
    let (x, z) = (level::DECK_HALF.x, level::DECK_HALF.y);
    // Through the north and west walls, and the east one beside the arch.
    assert!(level::deck_keeps(Vec3::new(0.0, 1.2, -z - 0.5)));
    assert!(level::deck_keeps(Vec3::new(-x - 0.5, 1.2, 0.0)));
    assert!(level::deck_keeps(Vec3::new(x + 0.5, 1.2, -2.0)));
    assert!(!level::deck_keeps(Vec3::new(x + 1.2, 1.2, -2.0)));
    // Through the arch, the threshold is the threshold.
    let arch = 0.5 * (level::ARCH_Z.0 + level::ARCH_Z.1);
    assert!(level::deck_keeps(Vec3::new(
        level::THRESHOLD_X - 0.05,
        1.2,
        arch
    )));
    assert!(!level::deck_keeps(Vec3::new(
        level::THRESHOLD_X + 0.05,
        1.2,
        arch
    )));
}
