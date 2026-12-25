//! Level 1's ground: the pad, the shuttle, the path and the atrium. Where
//! a teleport may land (from the cabin to the desk to Deck 7, all of it),
//! where it may not (through glass, into the river, out of a shut
//! shuttle), and that the place is the size it is meant to be.

mod common;

use hd_sim::level::{self, ATRIUM, CABIN, DESK, DOORS_X, Part, RIVER_X, SHEET, SIGN_SPOT};
use hd_sim::route::Net;
use hd_sim::vp_sim::room::Surface;
use hd_sim::vp_sim::{Tuning, Vec2, Vec3};
use hd_sim::{Beat, Game};
use std::f32::consts::PI;

/// Where an arc thrown from chest height at `from` along `dir` comes down,
/// if somewhere to stand.
fn lands(g: &Game, from: Vec3, dir: Vec3) -> Option<Vec3> {
    g.sim
        .teleport_arc(from + Vec3::Y * 1.2, dir)
        .landing
        .filter(|l| l.ok())
        .map(|l| l.at)
}

/// Arcs from `from` toward `to`, one after another, each the one of a
/// few tilts that comes down nearest it: the feet, landing by landing.
fn walk(g: &Game, from: Vec3, to: Vec3) -> Vec<Vec3> {
    let mut at = from;
    let mut steps = vec![from];
    for _ in 0..12 {
        let flat = Vec3::new(to.x - at.x, 0.0, to.z - at.z);
        if flat.length() < 0.7 {
            break;
        }
        at = [-0.8, -0.4, -0.15, 0.0, 0.2, 0.45]
            .into_iter()
            .filter_map(|up| lands(g, at, flat.normalize() + Vec3::Y * up))
            .min_by(|a, b| (*a - to).length().total_cmp(&(*b - to).length()))
            .unwrap_or_else(|| panic!("no landing on the way from {at} to {to}"));
        steps.push(at);
    }
    assert!(
        Vec3::new(to.x - at.x, 0.0, to.z - at.z).length() < 0.7,
        "never got from {from} to {to}: {steps:?}"
    );
    steps
}

/// Every direction a hand can throw an arc in, a few tilts each.
fn every_way() -> impl Iterator<Item = Vec3> {
    (0..72).flat_map(|yaw| {
        let a = (yaw as f32 * 5.0).to_radians();
        [-0.4, 0.0, 0.3, 0.6, 1.0, 1.6]
            .into_iter()
            .map(move |up| Vec3::new(a.sin(), up, -a.cos()))
    })
}

#[test]
fn the_way_from_the_cabin_to_the_desk_is_all_landings() {
    let g = Game::new(Tuning::default());
    // Out of the hatch onto the ramp or the pad, down the path, through
    // the glass doors, up to the desk.
    let steps = walk(&g, level::CABIN_START, SIGN_SPOT);
    assert!(level::in_cabin(steps[0] + Vec3::Y));
    assert!(!level::in_cabin(steps[1] + Vec3::Y), "one arc is out");
    assert!(steps.len() <= 7, "a short walk: {steps:?}");
    let last = *steps.last().expect("steps");
    assert!(level::in_atrium(last + Vec3::Y));
    // Every one of them is on the paving, not the grass or the river.
    for s in &steps[1..] {
        assert!(s.y > -0.01 && s.x > DOORS_X.0 - 0.01 && s.x < DOORS_X.1 + 0.01);
    }
    // The ramp is gentle, and somewhere to land in its own right.
    assert!((CABIN.y / level::RAMP_RUN).atan().to_degrees() < 15.0);
    let on_ramp = Vec3::new(CABIN.x, 1.0, CABIN.z + level::CABIN_HALF.y + 0.6);
    let l = g
        .sim
        .teleport_arc(on_ramp, Vec3::NEG_Y)
        .landing
        .expect("the ramp");
    assert!(l.ok() && l.at.y > 0.05 && l.at.y < CABIN.y, "{l:?}");
}

#[test]
fn the_way_from_the_desk_to_deck_7_is_all_landings() {
    let g = Game::new(Tuning::default());
    // Round the desk, out of the atrium's open side, along the concourse,
    // in through the arch: by way of what the watch would point at.
    let net = Net::to_deck7();
    let mut at = SIGN_SPOT;
    let mut landings = 0;
    for _ in 0..12 {
        let way = net.toward(at);
        if way.last && way.left < 0.7 {
            break;
        }
        let steps = walk(&g, at, way.at);
        landings += steps.len() - 1;
        at = *steps.last().expect("steps");
    }
    assert!(level::in_deck(at + Vec3::Y), "ended in Deck 7: {at}");
    assert!(landings <= 12, "{landings} arcs from the desk to the deck");
}

#[test]
fn no_arc_leaves_the_atrium_through_its_glass() {
    let g = Game::new(Tuning::default());
    let (a0, a1) = ATRIUM;
    let (c0, c1) = level::CONCOURSE;
    let mut out = [0; 3];
    for from in [
        Vec3::new(a0.x + 0.8, 0.0, a0.y + 0.8),
        Vec3::new(a1.x - 0.8, 0.0, a0.y + 0.8),
        Vec3::new(a1.x - 0.8, 0.0, a1.y - 0.8),
        Vec3::new(a0.x + 0.8, 0.0, a1.y - 0.8),
        Vec3::new(a1.x - 0.6, 0.0, -13.0),
        Vec3::new(4.0, 0.0, a0.y + 2.0),
        Vec3::new(7.0, 0.0, a1.y - 2.0),
        SIGN_SPOT,
    ] {
        assert!(level::in_atrium(from + Vec3::Y));
        for dir in every_way() {
            let Some(at) = lands(&g, from, dir) else {
                continue;
            };
            if level::in_atrium(at + Vec3::Y) {
                continue;
            }
            // The straight line to it leaves by the doors (north), the
            // cafeteria's doorway (east) or the open side (south), never
            // by a pane or a deck.
            let cross = |z: f32| from.x + (z - from.z) / (at.z - from.z) * (at.x - from.x);
            if at.x > a1.x {
                let z = from.z + (a1.x - from.x) / (at.x - from.x) * (at.z - from.z);
                let (d0, d1) = level::CAFE_DOOR_Z;
                assert!(
                    z > d0 && z < d1 && (level::in_cafe(at + Vec3::Y) || at.x < level::CAFE.0.x),
                    "from {from} an arc landed out east at {at}, not through the cafeteria's doorway"
                );
                out[2] += 1;
            } else if at.z < a0.y {
                let x = cross(a0.y);
                assert!(
                    x > DOORS_X.0 && x < DOORS_X.1 && at.x > a0.x && at.x < a1.x,
                    "from {from} an arc landed out north at {at}, not through the doors"
                );
                out[0] += 1;
            } else {
                let x = cross(a1.y);
                assert!(
                    at.z > a1.y && x > c0.x && x < c1.x,
                    "from {from} an arc landed out at {at}, not through the open side"
                );
                out[1] += 1;
            }
        }
    }
    assert!(
        out.iter().all(|&n| n > 0),
        "and every way out is a way out: {out:?}"
    );
}

#[test]
fn nothing_lands_in_the_river_north_of_the_old_ground_either() {
    let g = Game::new(Tuning::default());
    for z in [-14.0, -30.0, -60.0, -120.0] {
        let bank = Vec3::new(RIVER_X.0 - 0.4, level::GROUND_Y, z);
        assert!(
            lands(&g, bank, Vec3::new(-0.2, -1.0, 0.0)).is_some(),
            "the bank at z = {z} is ground"
        );
        for up in [0.0, 0.3, 0.6, 1.0, 1.4] {
            if let Some(at) = lands(&g, bank, Vec3::new(1.0, up, 0.0)) {
                assert!(at.x < RIVER_X.0, "landed in or past the river at {at}");
            }
        }
    }
}

#[test]
fn the_only_way_out_of_the_shuttle_is_its_hatch_and_not_while_it_is_shut() {
    let mut g = Game::new(Tuning::default());
    assert_eq!(g.beat(), Beat::Descent);
    let hatch_z = CABIN.z + level::CABIN_HALF.y + level::SHUTTLE_WALL;
    let mut out = Vec::new();
    for from in [
        level::CABIN_START,
        Vec3::new(CABIN.x - 0.8, CABIN.y, CABIN.z - 1.5),
        Vec3::new(CABIN.x + 0.8, CABIN.y, CABIN.z + 1.4),
        Vec3::new(CABIN.x, CABIN.y, CABIN.z + 1.5),
    ] {
        assert!(level::in_cabin(from + Vec3::Y));
        for dir in every_way() {
            let Some(at) = lands(&g, from, dir) else {
                continue;
            };
            // Coming down, the game takes no landing at all.
            assert!(!g.may_land(at));
            if level::in_cabin(at + Vec3::Y * 0.5) {
                continue;
            }
            let x = from.x + (hatch_z - from.z) / (at.z - from.z) * (at.x - from.x);
            assert!(
                at.z > hatch_z && (x - CABIN.x).abs() < level::HATCH_HALF_WIDTH + 1e-3,
                "from {from} an arc landed outside at {at}, not through the hatch"
            );
            out.push(at);
        }
    }
    assert!(!out.is_empty(), "and the hatch is a way out");
    assert!(!g.may_teleport());
    // Landed, with the hatch open, the same landings are taken.
    g.skip_to(Beat::Disembark);
    assert!(g.may_teleport() && g.hatch() == 1.0);
    let head = hd_sim::vp_sim::Pose::at(level::CABIN_START + Vec3::Y * 1.6);
    g.advance(
        1.0 / 72.0,
        &hd_sim::vp_sim::Input {
            head,
            ..Default::default()
        },
    );
    assert!(out.iter().all(|&at| g.may_land(at)));
}

// The level is constants: this is the test that they are the ones meant.
#[allow(clippy::assertions_on_constants)]
#[test]
fn the_pavilion_is_the_size_it_was_asked_to_be() {
    let (a0, a1) = ATRIUM;
    assert_eq!(a1 - a0, Vec2::new(16.0, 16.0));
    assert!((7.0..=8.0).contains(&level::ATRIUM_HEIGHT));
    assert_eq!(DOORS_X.1 - DOORS_X.0, 3.0);
    // Its open side is the concourse's whole north end.
    assert_eq!(a1.y, level::CONCOURSE.0.y);
    // The desk is straight ahead of the doors, the clerk behind it facing
    // them, the signer's place before it.
    let doors = 0.5 * (DOORS_X.0 + DOORS_X.1);
    assert_eq!((DESK.x, level::CLERK.x, SIGN_SPOT.x), (doors, doors, doors));
    assert!(SIGN_SPOT.z < DESK.z && DESK.z < level::CLERK.z);
    assert_eq!(level::CLERK_YAW, 0.0, "north, toward the doors");
    // The sheet: 30 by 22 cm, tipped toward the signer, a unit normal.
    assert_eq!(SHEET.half, [0.15, 0.11]);
    assert!((SHEET.normal.length() - 1.0).abs() < 1e-5);
    assert!((SHEET.normal.y.acos() - level::SHEET_TILT).abs() < 1e-4);
    assert!(
        SHEET.normal.z < 0.0,
        "it faces the signer, who is north of it"
    );
    assert!((SHEET.up().z - level::SHEET_TILT.cos()).abs() < 1e-4);
    // The shuttle: a six-sided cabin 4 m between its flat ends and wider
    // between its corners, a step above its pad, the pad centred on it
    // and the path running from the pad to the doors.
    assert_eq!(level::CABIN_HALF.y, 2.0);
    assert!((level::CABIN_HALF.x - 2.0 / (PI / 6.0).cos()).abs() < 1e-4);
    assert!(
        level::in_cabin_plan(CABIN.x + 2.2, CABIN.z, 0.0),
        "a corner"
    );
    assert!(!level::in_cabin_plan(CABIN.x + 2.2, CABIN.z + 1.0, 0.0));
    let (p0, p1) = level::LANDING;
    assert_eq!(0.5 * (p0 + p1), Vec2::new(CABIN.x, CABIN.z));
    assert_eq!((level::PATH.0.y, level::PATH.1.y), (p1.y, a0.y));
    // It comes down from 40 m up and 60 m back, to nothing.
    assert_eq!(level::descent(0.0), Vec3::new(0.0, 40.0, -60.0));
    assert_eq!(level::descent(level::DESCENT_SECS), Vec3::ZERO);
    assert_eq!(level::descent(1e3), Vec3::ZERO);
}

#[test]
fn glass_doors_and_the_shuttle_are_told_apart_and_all_of_it_collides() {
    let parts = level::parts();
    let pieces = level::pieces();
    assert_eq!(parts.len(), pieces.len());
    let count = |want: fn(&Part) -> bool| parts.iter().filter(|(_, p)| want(p)).count();
    // Panes: three in the north wall, three in the east (round the
    // cafeteria's doorway), over the concourse's opening, the
    // cafeteria's window; the gallery's west and north glass and the two
    // runs of its balcony's rail; the overlook's three rails. Seven in
    // the shuttle: five whole sides and the two beside the hatch.
    assert_eq!(count(|p| *p == Part::Glass), 15);
    assert_eq!(count(|p| *p == Part::ShuttleGlass), 7);
    assert!(count(|p| *p == Part::Shuttle) >= 12);
    assert_eq!(count(|p| matches!(p, Part::DeckDoor(_))), 2);
    let glass = level::glass();
    assert_eq!(glass.len(), 22);
    for pane in &glass {
        assert!(pieces.contains(pane), "a pane the simulation does not hold");
        assert_eq!(pane.surface, Surface::Wall, "glass takes no landing");
    }
    // The other decks' doors are on the atrium's west wall, numbered.
    for (piece, part) in &parts {
        if let Part::DeckDoor(n) = part {
            let (_, z) = level::OTHER_DECKS
                .into_iter()
                .find(|(number, _)| number == n)
                .expect("a deck of that number");
            assert!((piece.center.z - z).abs() < 1e-4);
            assert!((piece.center.x - ATRIUM.0.x).abs() < 0.1);
        }
    }
    // The simulation is built from all of it, and the sheet takes ink.
    let g = Game::new(Tuning::default());
    assert_eq!(g.sim.board(), Some(SHEET));
}

#[test]
fn the_land_goes_on_past_anything_seen_from_the_pad() {
    let g = Game::new(Tuning::default());
    let (l0, l1) = level::LAND;
    // Ground a long way north of the pad, and west as far as the rim;
    // river and far bank beside it all the way up.
    for at in [
        Vec3::new(4.0, 0.0, l0.y + 2.0),
        Vec3::new(level::RIM_X + 2.0, 0.0, -50.0),
        Vec3::new(level::RIM_X + 2.0, 0.0, 10.0),
        Vec3::new(-10.0, 0.0, -80.0),
    ] {
        let l = g.sim.teleport_arc(at + Vec3::Y, Vec3::NEG_Y).landing;
        assert!(l.is_some_and(|l| l.ok()), "ground at {at}");
    }
    // Over the rim the hill is there, and takes no landing.
    for at in [
        Vec3::new(
            level::RIM_X - 10.0,
            level::hill_y(level::RIM_X - 10.0) + 2.0,
            -60.0,
        ),
        Vec3::new(
            level::RIM_X - 60.0,
            level::hill_y(level::RIM_X - 60.0) + 2.0,
            0.0,
        ),
        Vec3::new(l0.x + 2.0, level::VALLEY_Y + 2.0, 10.0),
        Vec3::new(0.5 * (RIVER_X.0 + RIVER_X.1), 0.0, l0.y + 2.0),
        Vec3::new(l1.x - 2.0, 1.0, l0.y + 2.0),
        Vec3::new(l1.x - 2.0, 1.0, 10.0),
    ] {
        let l = g.sim.teleport_arc(at + Vec3::Y, Vec3::NEG_Y).landing;
        assert!(l.is_some_and(|l| !l.ok()), "no landing at {at}");
    }
    // From the shuttle's first sight of it, the nearest edge is 50 m off.
    let first = Vec3::new(CABIN.x, CABIN.y, CABIN.z) + level::DESCENT_FROM;
    assert!(first.z - l0.y > 50.0 && first.x - l0.x > 50.0 && l1.x - first.x > 50.0);
}

#[test]
fn the_watchs_arrow_never_points_through_a_wall_and_always_leads_to_the_deck() {
    let net = Net::to_deck7();
    let walls = level::walls();
    // From a grid of places to stand all over the pavilion and its
    // lawns: wherever there is clear floor, the arrow points at something
    // that can be walked straight to, and following it gets there.
    let mut stood = 0;
    let mut x = -12.0;
    while x < 17.9 {
        let mut z = -39.5;
        while z < 15.9 {
            let p = Vec2::new(x, z);
            z += 0.7;
            let clear = walls.iter().all(|&(lo, hi)| {
                p.x < lo.x - 0.3 || p.x > hi.x + 0.3 || p.y < lo.y - 0.3 || p.y > hi.y + 0.3
            });
            // Not down in the cut or the hollow, where nobody stands.
            let (ca, cb, ho) = (level::CUT_A, level::CUT_B, level::HOLLOW);
            let wet = [ca, cb, ho].into_iter().any(|(lo, hi)| {
                p.x > lo.x - 0.3 && p.x < hi.x + 0.3 && p.y > lo.y - 0.3 && p.y < hi.y + 0.3
            });
            // Nor behind the cafeteria's counter, which is shut off.
            let cook = p.x > level::CAFE.0.x && p.x < level::CAFE.1.x && p.y < level::COUNTER.z;
            if !clear || wet || cook {
                continue;
            }
            stood += 1;
            let mut at = p;
            let mut left = f32::INFINITY;
            for _ in 0..40 {
                let way = net.toward(Vec3::new(at.x, 0.0, at.y));
                let to = Vec2::new(way.at.x, way.at.z);
                assert!(
                    level::line_of_walk(&walls, at, to, 0.15),
                    "from {p}, at {at}, the arrow points through a wall to {to}"
                );
                assert!(way.left <= left + 1e-3, "the way got longer from {p}");
                left = way.left;
                if way.last && (to - at).length() < 0.3 {
                    break;
                }
                // A teleport's worth along it.
                at += (to - at).clamp_length_max(4.0);
            }
            assert!(
                level::in_deck(Vec3::new(at.x, 1.0, at.y)),
                "following the arrow from {p} ended at {at}"
            );
        }
        x += 0.7;
    }
    assert!(stood > 1000, "{stood} places stood in");
}

#[test]
fn a_level_takes_ink_on_its_own_board_and_none_without_one() {
    use hd_sim::vp_sim::room::PropKind;
    use hd_sim::vp_sim::{HandInput, Input, Pose, RIGHT, Sim, facing};
    // The pen held with its tip pressed to the middle of the sheet, by a
    // hand standing at the sign-in spot.
    let pressed = {
        let grip = PropKind::Marker.grip().expect("a marker has a grip");
        let r = facing(level::SIGN_YAW);
        Pose::new(
            SHEET.at(Vec2::ZERO, -0.004) - r * grip.apply(hd_sim::vp_sim::room::MARKER_TIP),
            r,
        )
    };
    let write = |board: Option<hd_sim::vp_sim::room::Board>| {
        let (mut lvl, props) = level::level();
        lvl.board = board;
        let mut sim = Sim::with_level(Tuning::default(), &lvl);
        let pen = props.pen;
        let over = sim.prop_pose(pen).position + Vec3::Y * 0.03;
        let r = facing(level::SIGN_YAW);
        let grab = Pose::new(over - r * hd_sim::vp_sim::GRAB_POINT, r);
        let head = Pose::at(SIGN_SPOT + Vec3::Y * 1.6);
        let frame = |sim: &mut Sim, pose: Pose, grip: f32| {
            let mut input = Input {
                head,
                ..Input::default()
            };
            input.hands[RIGHT] = HandInput::from_hand(RIGHT, pose, grip);
            sim.advance(1.0 / 72.0, &input);
        };
        for _ in 0..20 {
            frame(&mut sim, grab, 0.0);
        }
        for _ in 0..15 {
            frame(&mut sim, grab, 1.0);
        }
        assert_eq!(sim.holding(RIGHT), Some(pen));
        for k in 0..60 {
            let along = Pose::new(
                pressed.position + SHEET.right * (0.001 * k as f32),
                pressed.rotation,
            );
            frame(&mut sim, along, 1.0);
        }
        (sim.board(), sim.strokes().len(), sim.ink_rev())
    };
    let (board, strokes, rev) = write(Some(SHEET));
    assert!(board == Some(SHEET) && strokes == 1 && rev > 0);
    let (board, strokes, rev) = write(None);
    assert!(board.is_none() && strokes == 0 && rev == 0);
}

/// The pavilion's upper floor is got to by its stair, an arc at a time,
/// and stood on; and nobody arcs up onto it from the hall floor.
#[test]
fn the_gallery_is_reached_by_the_stair() {
    let (mut g, mut h) = common::at(Beat::FindDeck);
    let stair_z = ATRIUM.1.y - 0.5 * level::STAIR_WIDE;
    h.go(
        &mut g,
        Vec3::new(level::STAIR_FOOT_X + 1.2, 0.0, stair_z),
        0.8,
    );
    assert!(h.feet.y.abs() < 0.05, "at the stair's foot");
    // Straight from the hall floor, nothing lands up there.
    let eye = h.head().position;
    for k in 0..=36 {
        let a = (k as f32 * 2.5).to_radians();
        for turn in [-0.6f32, -0.3, 0.0, 0.3] {
            let dir = Vec3::new(-a.cos() * turn.cos(), a.sin(), a.cos() * turn.sin());
            let from = h.feet + Vec3::new(-0.3, 1.9, 0.0);
            if let Some(l) = g.sim.teleport_arc_seen(eye, from, dir).landing
                && l.ok()
                && g.may_land(l.at)
            {
                assert!(
                    l.at.y < level::GALLERY_Y - 0.3,
                    "an arc from the hall floor lands on the gallery at {}",
                    l.at
                );
            }
        }
    }
    // Up the stair: its middle, its head, and along the gallery.
    let head_x = ATRIUM.0.x;
    let at = |x: f32| {
        let up = (level::STAIR_FOOT_X - x) / (level::STAIR_FOOT_X - head_x);
        Vec3::new(x, level::GALLERY_Y * up.clamp(0.0, 1.0), stair_z)
    };
    h.go(&mut g, at(0.5 * (level::STAIR_FOOT_X + head_x)), 1.2);
    assert!(h.feet.y > 0.8, "on the stair: {}", h.feet);
    h.go(&mut g, at(head_x - 0.9), 1.0);
    h.go(&mut g, level::GALLERY_SPOT, 1.0);
    assert!(
        (h.feet.y - level::GALLERY_Y).abs() < 0.05,
        "on the gallery: {}",
        h.feet
    );
    assert!(level::on_gallery(h.head().position));
    assert!(level::in_atrium(h.head().position), "still in the pavilion");
    assert!((level::floor_y(h.feet.x, h.feet.z) - level::GALLERY_Y).abs() < 1e-3);
    // And down again, the way they came.
    h.go(&mut g, at(head_x - 0.9), 1.0);
    h.go(&mut g, at(0.5 * (level::STAIR_FOOT_X + head_x)), 1.2);
    h.go(
        &mut g,
        Vec3::new(level::STAIR_FOOT_X + 1.2, 0.0, stair_z),
        1.0,
    );
    assert!(h.feet.y.abs() < 0.05);
}

/// The terrace over the hill is walked out onto from the pad, and its
/// rail is where the ground ends: no arc lands on the hillside.
#[test]
fn the_overlook_is_reached_and_the_hill_is_not() {
    let (mut g, mut h) = common::at(Beat::FindDeck);
    let (lo, hi) = level::LANDING;
    h.stand(
        &mut g,
        Vec3::new(lo.x + 1.0, 0.0, 0.5 * (lo.y + hi.y)),
        -PI / 2.0,
    );
    h.run(&mut g, 0.2);
    h.go(&mut g, level::OVERLOOK_SPOT, 1.2);
    assert!(h.feet.y.abs() < 0.05);
    assert!(h.feet.x < level::RIM_X, "out over the hill: {}", h.feet);
    let eye = h.head().position;
    for k in 0..=30 {
        let a = (-30.0 + k as f32 * 3.0f32).to_radians();
        for turn in [-0.8f32, -0.4, 0.0, 0.4, 0.8] {
            let dir = Vec3::new(-a.cos() * turn.cos(), a.sin(), a.cos() * turn.sin());
            let from = h.feet + Vec3::new(-0.3, 1.3, 0.0);
            if let Some(l) = g.sim.teleport_arc_seen(eye, from, dir).landing
                && l.ok()
                && g.may_land(l.at)
            {
                assert!(l.at.y > -0.2, "an arc lands down the hill at {}", l.at);
            }
        }
    }
}
