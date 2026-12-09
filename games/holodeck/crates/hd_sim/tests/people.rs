//! The pavilion's crowd: where its ways go, that nobody walks through
//! the player or stands where the player has to go, that a queue keeps
//! its gaps and clears, and that the same hour twice is the same hour.

use hd_sim::level::{self, ATRIUM};
use hd_sim::people::{
    self, ARCH, DOORS, GAP, HATCH, KEEP, OPENING, People, PersonKind, Rect, SIGN,
};
use hd_sim::vp_sim::{Tuning, Vec2, Vec3};
use hd_sim::{Chapter, Game};

const FRAME: f32 = 1.0 / 72.0;

fn inside(r: Rect, p: Vec2) -> bool {
    p.x > r.0.x && p.x < r.1.x && p.y > r.0.y && p.y < r.1.y
}

fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}

/// Whether `p` is inside a deck: Deck 7, or the two whose doors are shut.
fn in_a_deck(p: Vec2) -> bool {
    let others = p.x < ATRIUM.0.x && p.y > ATRIUM.0.y && p.y < ATRIUM.1.y;
    level::in_deck(Vec3::new(p.x, 1.0, p.y)) || others
}

/// The checks that hold of the crowd at every moment, whatever the
/// player does.
fn always(crowd: &People, when: &str) {
    let all = crowd.people();
    assert_eq!(all.len(), crowd.walkers() + People::pairs().len());
    for (k, person) in all.iter().enumerate() {
        let p = flat(person.at);
        for (name, rect) in [
            ("the hatch", HATCH),
            ("the sign-in spot", SIGN),
            ("the arch", ARCH),
        ] {
            assert!(!inside(rect, p), "{when}: {k} is at {p}, in {name}");
        }
        assert!(!in_a_deck(p), "{when}: {k} is in a deck at {p}");
        assert!(person.look < 12 && person.yaw.is_finite());
        assert_eq!(
            person.at.y,
            level::floor_y(p.x, p.y),
            "{when}: feet on the floor"
        );
        match person.kind {
            PersonKind::Walking => assert!(person.stride > 0.0 && person.stride < 1.0),
            PersonKind::Waiting | PersonKind::Talking => assert_eq!(person.stride, 0.0),
        }
        assert_eq!(person.kind == PersonKind::Talking, k >= crowd.walkers());
    }
    // Two on the same way are never on top of each other.
    for a in 0..crowd.walkers() {
        for b in 0..a {
            if crowd.way_of(a) == crowd.way_of(b) {
                let apart = (all[a].at - all[b].at).length();
                assert!(apart > 0.8 * GAP, "{when}: {a} and {b} are {apart} m apart");
            }
        }
    }
}

#[test]
fn the_ways_keep_to_open_floor_and_out_of_the_players_way() {
    let crowd = People::new();
    let walls = level::walls();
    assert_eq!(crowd.walkers(), 12);
    assert_eq!(People::pairs().len(), 6, "three pairs");
    let ways = crowd.ways();
    assert_eq!(ways.len(), 3);
    for way in &ways {
        for (k, &a) in way.iter().enumerate() {
            let b = way[(k + 1) % way.len()];
            // A body's width clear of every wall, desk and hull.
            assert!(
                level::line_of_walk(&walls, a, b, 0.3),
                "a way goes through something between {a} and {b}"
            );
            for u in 0..=10 {
                let p = a.lerp(b, u as f32 / 10.0);
                assert!(!inside(HATCH, p) && !inside(SIGN, p) && !inside(ARCH, p));
                assert!(!in_a_deck(p), "a way goes into a deck at {p}");
                // Nobody walks over the desk's own floor, or the clerk.
                assert!((p - flat(level::CLERK)).length() > 1.0);
            }
        }
    }
    // The places kept clear are where they say they are.
    assert!(inside(
        HATCH,
        Vec2::new(level::CABIN.x, level::CABIN.z + 3.0)
    ));
    assert!(inside(SIGN, flat(level::SIGN_SPOT)));
    assert!(inside(ARCH, Vec2::new(level::THRESHOLD_X + 0.8, 1.0)));
    assert!(inside(DOORS, Vec2::new(4.0, ATRIUM.0.y)));
    assert!(inside(OPENING, Vec2::new(7.0, ATRIUM.1.y)));
    // The pairs stand off the ways and out of the doorways.
    for p in People::pairs() {
        assert!(!inside(DOORS, p) && !inside(OPENING, p) && !in_a_deck(p));
        assert!(!inside(HATCH, p) && !inside(SIGN, p) && !inside(ARCH, p));
        let clear = walls.iter().all(|&(lo, hi)| {
            p.x < lo.x - 0.3 || p.x > hi.x + 0.3 || p.y < lo.y - 0.3 || p.y > hi.y + 0.3
        });
        assert!(clear, "a pair stands in a wall at {p}");
        for way in &ways {
            for (k, &a) in way.iter().enumerate() {
                let b = way[(k + 1) % way.len()];
                let along = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
                let off = (a.lerp(b, along) - p).length();
                assert!(off > 0.8, "a pair stands {off} m off a way at {p}");
            }
        }
    }
    // And the ways keep clear of one another: nobody walks through
    // somebody going another way.
    for a in 0..ways.len() {
        for b in 0..a {
            for (k, &p) in ways[a].iter().enumerate() {
                let q = ways[a][(k + 1) % ways[a].len()];
                for u in 0..=4 {
                    let on = p.lerp(q, u as f32 / 4.0);
                    for &other in &ways[b] {
                        assert!((on - other).length() > 0.9, "ways {a} and {b} meet at {on}");
                    }
                }
            }
        }
    }
    always(&crowd, "at the start");
}

#[test]
fn left_alone_they_all_keep_walking_and_nobody_stands_in_a_doorway() {
    let mut crowd = People::new();
    let mut walked = vec![0.0f32; crowd.walkers()];
    let mut stood = vec![0.0f32; crowd.walkers()];
    let mut was: Vec<Vec3> = crowd.people().iter().map(|p| p.at).collect();
    // Ten minutes.
    for frame in 0..(600.0 / FRAME) as usize {
        crowd.step(FRAME, None);
        if frame % 9 == 0 {
            always(&crowd, &format!("{:.1} s", frame as f32 * FRAME));
        }
        for (k, person) in crowd.people().iter().enumerate().take(walked.len()) {
            walked[k] += (person.at - was[k]).length();
            was[k] = person.at;
            let p = flat(person.at);
            if person.kind == PersonKind::Waiting && (inside(DOORS, p) || inside(OPENING, p)) {
                stood[k] += FRAME;
            } else {
                stood[k] = 0.0;
            }
            assert!(stood[k] < 0.5, "{k} stood in a doorway at {p}");
        }
    }
    // At a walk for most of it: nobody stuck behind anybody for long.
    for (k, m) in walked.iter().enumerate() {
        assert!(*m > 450.0, "walker {k} went only {m} m in ten minutes");
    }
    // And they did go through doorways to do it: the first way through
    // the glass doors, the second through the atrium's open side.
    let ways = crowd.ways();
    let through = |way: &[Vec2], door: Rect| {
        (0..way.len()).any(|k| {
            let (a, b) = (way[k], way[(k + 1) % way.len()]);
            (0..=20).any(|u| inside(door, a.lerp(b, u as f32 / 20.0)))
        })
    };
    assert!(through(&ways[0], DOORS) && through(&ways[1], OPENING));
    assert!(!through(&ways[2], DOORS) && !through(&ways[2], OPENING));
}

/// A stay: the player's head at `at` for `secs`, the crowd going on.
/// Checks that nobody, by their own going, comes nearer the player than
/// [`KEEP`] (or than they already were when the player appeared there).
fn stay(crowd: &mut People, at: Vec2, secs: f32, when: &str) {
    let near = |crowd: &People| -> Vec<f32> {
        crowd.people()[..crowd.walkers()]
            .iter()
            .map(|p| (flat(p.at) - at).length())
            .collect()
    };
    let floor: Vec<f32> = near(crowd)
        .into_iter()
        .map(|d| d.min(KEEP) - 0.03)
        .collect();
    for frame in 0..(secs / FRAME) as usize {
        crowd.step(FRAME, Some(at));
        for (k, d) in near(crowd).into_iter().enumerate() {
            assert!(
                d >= floor[k],
                "{when}: walker {k} came to {d} m of the player at {at} (from {})",
                floor[k] + 0.03
            );
        }
        if frame % 9 == 0 {
            always(crowd, when);
        }
    }
}

#[test]
fn nobody_walks_through_the_player_wherever_the_player_stands() {
    let mut crowd = People::new();
    let ways = crowd.ways();
    // Every few metres along every way, on it and a step to either side
    // of it; and the places the player is sent.
    let mut spots = Vec::new();
    for way in &ways {
        for (k, &a) in way.iter().enumerate().step_by(3) {
            let b = way[(k + 1) % way.len()];
            let side = (b - a).perp().normalize_or_zero();
            spots.extend([a, a + 0.5 * side, a - 0.7 * side]);
        }
    }
    spots.extend([
        flat(level::SIGN_SPOT),
        Vec2::new(4.0, ATRIUM.0.y),
        Vec2::new(4.0, ATRIUM.0.y - 1.0),
        Vec2::new(7.0, ATRIUM.1.y),
        Vec2::new(level::THRESHOLD_X + 1.0, 1.0),
        Vec2::new(level::CABIN.x, level::CABIN.z + 3.5),
    ]);
    assert!(spots.len() > 60);
    for (k, &at) in spots.iter().enumerate() {
        // A while there, the crowd left to itself a while between.
        stay(&mut crowd, at, 14.0, &format!("stay {k}"));
        for _ in 0..(5.0 / FRAME) as usize {
            crowd.step(FRAME, None);
        }
    }
}

#[test]
fn a_queue_behind_the_player_keeps_its_gaps_and_clears() {
    let mut crowd = People::new();
    // In the middle of the path, where five of them go up and down.
    let ways = crowd.ways();
    let on_the_path = ways[0]
        .iter()
        .copied()
        .find(|p| (p.x - 3.0).abs() < 0.01 && p.y > -27.0 && p.y < -24.0)
        .expect("the way in goes up the path");
    stay(&mut crowd, on_the_path, 120.0, "blocking the path");
    // Everyone on that way has come up behind the first of them and
    // stopped; none is nearer than the room each keeps.
    let all = crowd.people();
    let queue: Vec<usize> = (0..crowd.walkers())
        .filter(|&k| crowd.way_of(k) == 0)
        .collect();
    assert_eq!(queue.len(), 5);
    assert!(queue.iter().all(|&k| all[k].kind == PersonKind::Waiting));
    for &a in &queue {
        for &b in &queue {
            if a != b {
                assert!((all[a].at - all[b].at).length() > GAP - 0.05);
            }
        }
        let p = flat(all[a].at);
        assert!(
            !inside(DOORS, p) && !inside(OPENING, p),
            "queued in a doorway"
        );
    }
    // The other ways went on as they were.
    assert!(
        (0..crowd.walkers())
            .filter(|&k| crowd.way_of(k) != 0)
            .all(|k| all[k].kind == PersonKind::Walking)
    );
    // The player steps aside: they all walk on.
    let mut walked = vec![0.0f32; crowd.walkers()];
    let mut was: Vec<Vec3> = crowd.people().iter().map(|p| p.at).collect();
    for _ in 0..(30.0 / FRAME) as usize {
        crowd.step(FRAME, Some(on_the_path + Vec2::new(-6.0, 0.0)));
        for k in 0..walked.len() {
            walked[k] += (crowd.people()[k].at - was[k]).length();
            was[k] = crowd.people()[k].at;
        }
    }
    for &k in &queue {
        assert!(walked[k] > 20.0, "walker {k} went {} m in 30 s", walked[k]);
    }
}

#[test]
fn a_walker_met_in_a_doorway_backs_out_of_it() {
    // Run until someone is in the glass doors, then stand in front of
    // them: they back out and wait outside, and nobody else comes in.
    let mut crowd = People::new();
    let mut met = 0;
    for _ in 0..(300.0 / FRAME) as usize {
        crowd.step(FRAME, None);
        let Some(k) = (0..crowd.walkers()).find(|&k| {
            let p = flat(crowd.people()[k].at);
            p.x < 4.0 && p.y > -22.0 && p.y < -21.8
        }) else {
            continue;
        };
        // (The way in is the west half; the walker is going south.)
        let who = crowd.people()[k];
        let ahead = flat(who.at) + Vec2::new(0.0, 0.8);
        met += 1;
        let mut fresh = crowd.clone();
        for frame in 0..(20.0 / FRAME) as usize {
            fresh.step(FRAME, Some(ahead));
            let d = (flat(fresh.people()[k].at) - ahead).length();
            assert!(d > 0.75, "it came on to {d} m");
            if frame as f32 * FRAME > 4.0 {
                assert!(!inside(DOORS, flat(fresh.people()[k].at)), "it is out");
            }
            if frame as f32 * FRAME > 4.0 {
                for (j, person) in fresh.people()[..fresh.walkers()].iter().enumerate() {
                    assert!(
                        person.kind != PersonKind::Waiting || !inside(DOORS, flat(person.at)),
                        "walker {j} stands in the doors at {}",
                        person.at
                    );
                }
            }
        }
        if met == 4 {
            break;
        }
    }
    assert_eq!(met, 4, "four meetings in the doors in five minutes");
}

#[test]
fn the_same_hour_twice_is_the_same_crowd() {
    let run = || {
        let mut crowd = People::new();
        for frame in 0..(180.0 / FRAME) as usize {
            let t = frame as f32 * FRAME;
            // A player wandering round the atrium, now and then.
            let player = (t % 40.0 > 15.0)
                .then(|| Vec2::new(4.0 + 5.0 * (0.21 * t).cos(), -14.0 + 6.0 * (0.17 * t).sin()));
            crowd.step(FRAME, player);
        }
        crowd.people().to_vec()
    };
    let (a, b) = (run(), run());
    assert_eq!(a, b);
    assert_ne!(a, People::new().people().to_vec());
    // The game runs the one crowd for Level 1, none for the old chapter.
    let g = Game::new(Tuning::default());
    assert_eq!(g.people(), People::new().people());
    assert!(
        Game::chapter(Tuning::default(), Chapter::Deck7)
            .people()
            .is_empty()
    );
    let _ = people::STRIDE;
}
