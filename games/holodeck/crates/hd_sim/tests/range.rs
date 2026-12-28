//! Deck 7's program, the range, with hands alone: through the arch into a
//! place far bigger than the room, the bench and its three balloons, down
//! the trail to the meadow's drifting balloons, the case roped off its
//! rock and hauled in, the paper birds it lets out, the bell on the
//! ridge, and the room as it is when the program ends.

mod common;

use common::*;
use hd_sim::level;
use hd_sim::vp_sim::{LEFT, Vec2, Vec3, facing};
use hd_sim::{Beat, Game, GameEvent};

/// Takes the bow off the bench in the left hand.
fn take_bow(h: &mut Hands, g: &mut Game) {
    h.go(g, level::START, 0.8);
    h.stand(g, level::START, 0.0);
    let bow = g.props.bow;
    h.take(g, LEFT, bow);
}

/// Goes to a stop and faces the way it faces.
fn to_stop(h: &mut Hands, g: &mut Game, spot: Vec3, yaw: f32) {
    h.go(g, spot, 1.5);
    h.stand(g, spot, yaw);
    h.run(g, 0.3);
}

/// A balloon of `marks` still in the sky, if any.
fn live(g: &Game, marks: &[usize]) -> Option<usize> {
    marks.iter().copied().find(|&b| !g.sim.is_stashed(b))
}

/// Ropes the case and hauls it in to the feet.
fn rope_the_case(h: &mut Hands, g: &mut Game) {
    let case = g.props.case;
    shoot(h, g, true, case, 4, |g| g.sim.roped(g.props.case));
    for _ in 0..80 {
        if g.beat() != Beat::Ledge {
            break;
        }
        let at = g.sim.prop_pose(case).position;
        let to_me = Vec3::new(h.feet.x - at.x, 0.0, h.feet.z - at.z).normalize_or_zero();
        let hand = if g.sim.holding(LEFT).is_some() { 1 } else { 0 };
        if !h.haul(g, hand, to_me * 0.5 - Vec3::Y * 0.15) {
            h.run(g, 0.3);
        }
        h.run(g, 0.15);
    }
}

#[test]
fn the_range_is_played_with_hands_alone() {
    let (mut g, mut h) = at(Beat::FindDeck);
    // Through the arch.
    enter_deck(&mut h, &mut g);
    assert_eq!(g.beat(), Beat::Arrive);
    // The gate shuts behind them, and she says that is all it is.
    hear_out(&mut h, &mut g);
    assert_eq!(g.gate(), 0.0);
    assert!(h.saw(|e| matches!(e, GameEvent::Gate { open: false })));
    assert!(h.said("door.shut"));
    take_bow(&mut h, &mut g);
    assert_eq!(g.beat(), Beat::Balloons);
    for k in 0..3 {
        let b = g.props.balloons[k];
        shoot(&mut h, &mut g, false, b, 3, |g| g.popped(k));
    }
    assert_eq!(g.beat(), Beat::Drift);
    assert!(h.said("pop.3"));
    // Down the trail, by the watch.
    let way = g.waypoint().expect("the watch points");
    assert_eq!(way.name, "THE MEADOW");
    to_stop(&mut h, &mut g, level::DRIFT_SPOT, level::DRIFT_YAW);
    hear_out(&mut h, &mut g);
    assert!(h.said("drift.1"));
    let drifters = g.props.drifters;
    while g.beat() == Beat::Drift {
        let Some(b) = live(&g, &drifters) else {
            h.run(&mut g, 1.0);
            continue;
        };
        let before = g.targets();
        shoot(&mut h, &mut g, false, b, 6, |g| g.targets() > before);
    }
    assert_eq!(g.beat(), Beat::Ledge);
    assert!(h.said("drift.done"));
    // The rock, and the case on it.
    assert_eq!(g.waypoint().expect("on").name, "THE ROCK");
    to_stop(&mut h, &mut g, level::LEDGE_SPOT, level::LEDGE_YAW);
    hear_out(&mut h, &mut g);
    assert!(h.said("ledge.1") && h.said("rope.3"));
    rope_the_case(&mut h, &mut g);
    assert_eq!(g.beat(), Beat::Birds, "the case came in");
    assert!(h.said("rope.done"));
    assert!(h.saw(|e| matches!(e, GameEvent::BirdsOut { .. })));
    // The birds, round and round.
    h.run(&mut g, hd_sim::BIRDS_OUT_SECS + 0.5);
    let birds = g.props.birds;
    while g.beat() == Beat::Birds {
        let b = live(&g, &birds).expect("a bird in the sky");
        let before = g.targets();
        shoot(&mut h, &mut g, false, b, 6, |g| g.targets() > before);
    }
    assert!(h.said("bird.3"));
    assert_eq!(g.beat(), Beat::Bell);
    // The ridge, and the bell.
    assert_eq!(g.waypoint().expect("on").name, "THE RIDGE");
    to_stop(&mut h, &mut g, level::BELL_SPOT, level::BELL_YAW);
    let bell = g.props.bell;
    let tries = shoot(&mut h, &mut g, false, bell, 8, |g| {
        g.program_fade() > 0.0 || g.saying().is_some_and(|s| s.line.id == "bell.rung")
    });
    assert!(tries <= 8);
    assert!(h.saw(|e| matches!(e, GameEvent::BellRung { .. })));
    // The program ends round them: the range goes, and they are in the
    // room's middle.
    let before = h.feet;
    while g.beat() == Beat::Bell {
        h.run(&mut g, 0.25);
        assert!(g.beat_time() < 30.0, "the program never ended");
    }
    assert_eq!(g.beat(), Beat::Reveal);
    assert!(h.saw(|e| matches!(e, GameEvent::ProgramEnded)));
    assert!(!g.program() && g.program_ended());
    let flat = Vec2::new(h.head().position.x, h.head().position.z);
    let middle = Vec2::new(level::ROOM_MIDDLE.x, level::ROOM_MIDDLE.z);
    assert!((flat - middle).length() < 1e-3, "in the middle: {flat}");
    assert!(level::in_deck(h.head().position));
    assert!(before.z > 900.0 && h.feet.z < 20.0);
    assert!(!g.has_bow() && g.sim.is_stashed(g.props.bow));
    hear_out(&mut h, &mut g);
    assert!(h.said("reveal.1") && h.said("reveal.3"));
    assert_eq!(g.beat(), Beat::Lunch);
    assert_eq!(g.door(), 1.0);
    let way = g.waypoint().expect("the watch points to lunch");
    assert_eq!(way.name, "CAFETERIA");
    // The room is a room now: out by an arc through its arch, and back
    // in by one.
    let outside = Vec3::new(level::THRESHOLD_X + 1.2, 0.0, 1.0);
    h.go(&mut g, outside, 0.8);
    assert!(!level::in_deck(h.head().position));
    assert!(g.may_land(level::ROOM_MIDDLE));
    let back = h
        .teleport(&mut g, level::ROOM_MIDDLE)
        .expect("an arc back in");
    assert!(level::in_deck(back + Vec3::Y));
    h.run(&mut g, 0.5);
    assert!(!g.program(), "the program does not start again");
}

#[test]
fn the_program_ends_in_the_rooms_middle_from_anywhere_in_it() {
    for (spot, yaw) in [
        (Vec3::new(20.0, 0.0, level::PROGRAM.z - 90.0), 1.0),
        (level::ARRIVAL, -1.5),
        (level::LEDGE_SPOT, 3.0),
    ] {
        let (mut g, mut h) = at(Beat::Bell);
        let bell = g.props.bell;
        shoot(&mut h, &mut g, false, bell, 8, |g| {
            g.saying().is_some_and(|s| s.line.id == "bell.rung")
        });
        // Off somewhere else while she says so.
        h.stand(&mut g, spot, yaw);
        let lift = h.pose[LEFT].position.y - h.feet.y;
        while g.beat() == Beat::Bell {
            h.run(&mut g, 0.1);
            assert!(g.beat_time() < 30.0);
        }
        let flat = Vec2::new(h.head().position.x, h.head().position.z);
        let middle = Vec2::new(level::ROOM_MIDDLE.x, level::ROOM_MIDDLE.z);
        assert!((flat - middle).length() < 1e-3, "from {spot}: at {flat}");
        // Facing the way they faced, hands as high as they were.
        assert!((h.yaw - yaw).abs() < 1e-5);
        assert!((h.pose[LEFT].position.y - h.feet.y - lift).abs() < 1e-4);
        assert_eq!(h.head().position.y, 1.6, "on the room's floor");
        let _ = facing(yaw);
    }
}

#[test]
fn the_gate_is_shut_behind_whoever_came_in_and_the_bow_stays_in() {
    let (mut g, mut h) = at(Beat::Arrive);
    assert!(g.program());
    assert_eq!(g.gate(), 0.0, "shut");
    take_bow(&mut h, &mut g);
    // Thrown out over the rim, it is back on its bench, without a word.
    h.grip[LEFT] = 0.0;
    let bow = g.props.bow;
    h.run(&mut g, 0.6);
    let rim = Vec3::new(0.0, 1.0, level::RANGE.1.y + 20.0);
    g.sim
        .place_prop(bow, hd_sim::vp_sim::Pose::at(rim), Vec3::ZERO);
    h.run(&mut g, 0.3);
    assert!(h.saw(|e| matches!(e, GameEvent::PutBack { prop, .. } if *prop == bow)));
    let back = g.sim.prop_pose(bow).position;
    assert!((back - level::BENCH).length() < 1.0, "on the bench: {back}");
    // Nobody teleports through the shut gate back to the concourse.
    assert!(!g.may_land(Vec3::new(level::THRESHOLD_X + 1.0, 0.0, 1.0)));
}

#[test]
fn the_same_range_twice_is_the_same_range() {
    let run = || {
        let (mut g, mut h) = at(Beat::Drift);
        to_stop(&mut h, &mut g, level::DRIFT_SPOT, level::DRIFT_YAW);
        h.run(&mut g, 7.0);
        (g.sim.state_hash(), h.game_events.len(), g.time())
    };
    assert_eq!(run(), run());
}

/// The bench's lesson is to draw to the chin every time: full draws pass
/// without a word, a short one is remarked on (and not again at once).
#[test]
fn a_short_draw_is_remarked_on_and_a_full_one_is_not() {
    let (mut g, mut h) = at(Beat::FindDeck);
    enter_deck(&mut h, &mut g);
    hear_out(&mut h, &mut g);
    take_bow(&mut h, &mut g);
    hear_out(&mut h, &mut g);
    assert!(h.said("bow.anchor"));
    let bow = g.props.bow;
    // Well off to the side of every balloon: only the draw is minded.
    let away = h.point(-6.0, 1.0, 8.0);
    for _ in 0..3 {
        let arrow = h.quiver(&mut g, false);
        h.loose_at(&mut g, bow, arrow, away);
        hear_out(&mut h, &mut g);
    }
    assert!(!h.said("draw.short") && !h.said("draw.vary"));
    let arrow = h.quiver(&mut g, false);
    h.loose_drawn(&mut g, bow, arrow, away, 0.3);
    hear_out(&mut h, &mut g);
    assert!(h.said("draw.short"));
    // Again at once: not said twice running.
    let arrow = h.quiver(&mut g, false);
    h.loose_drawn(&mut g, bow, arrow, away, 0.3);
    hear_out(&mut h, &mut g);
    assert!(!h.said("draw.short2"));
}
