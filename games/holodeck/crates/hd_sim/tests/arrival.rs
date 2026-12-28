//! Level 1, arrival, with hands alone: down in the shuttle, out of the
//! hatch, through the glass doors, an X on the sheet, the watch on the
//! wrist, its arrow followed to Deck 7, the bow, three balloons, and the
//! day done. Every move across the floor is a teleport arc the playground
//! would throw and the game would take.

mod common;

use common::*;
use hd_sim::level::{self, SHEET};
use hd_sim::vp_sim::{LEFT, RIGHT, Tuning, Vec2, Vec3};
use hd_sim::{Beat, Game, GameEvent};

#[test]
fn the_first_day_is_played_from_the_cabin_to_the_end_with_hands_alone() {
    let mut g = Game::new(Tuning::default());
    assert_eq!(g.beat(), Beat::Descent);
    let mut h = Hands::at(level::CABIN_START, level::CABIN_YAW);
    land(&mut h, &mut g);
    assert_eq!(g.beat(), Beat::Disembark);
    assert!(h.saw(|e| matches!(e, GameEvent::Touchdown)));
    assert!(h.saw(|e| matches!(e, GameEvent::HatchOpened)));
    assert!(level::in_cabin(h.head().position));
    // Out of the hatch, down the path, through the glass doors.
    to_the_desk(&mut h, &mut g);
    assert_eq!(g.beat(), Beat::SignIn);
    assert!(h.said("pilot.go") && h.said("desk.hail") && h.said("desk.ask"));
    // The pen, and an X.
    let pen = g.props.pen;
    h.take(&mut g, RIGHT, pen);
    draw_x(&mut h, &mut g);
    assert!(g.signed(), "two lines that cross are an X");
    assert!(h.saw(|e| matches!(e, GameEvent::Signed { tidy: true })));
    assert_eq!(g.beat(), Beat::Watch);
    assert!(g.sim.strokes().len() >= 2 && g.sim.board() == Some(SHEET));
    // The watch.
    assert!(!g.sim.is_stashed(g.props.watch), "it is on the desk");
    assert_eq!(g.watch(), None);
    hear_out(&mut h, &mut g);
    put_on_watch(&mut h, &mut g, RIGHT);
    assert_eq!(g.watch(), Some(LEFT));
    assert!(h.saw(|e| matches!(e, GameEvent::WatchOn { hand: LEFT })));
    assert!(g.sim.is_stashed(g.props.watch));
    assert_eq!(g.beat(), Beat::FindDeck);
    h.grip[RIGHT] = 0.0;
    // Its arrow, followed to the arch, and through it.
    enter_deck(&mut h, &mut g);
    assert_eq!(g.beat(), Beat::Arrive, "the arrow led into Deck 7");
    assert!(g.program() && level::in_program(h.head().position));
    assert!(h.saw(|e| matches!(e, GameEvent::Door { open: true })));
    assert!(h.saw(|e| matches!(e, GameEvent::ProgramStarted)));
    hear_out(&mut h, &mut g);
    for id in [
        "pilot.1",
        "pilot.2",
        "pilot.down",
        "desk.signed",
        "desk.watch.1",
        "desk.on",
        "arrive.1",
        "arrive.3",
    ] {
        assert!(h.said(id), "{id} was never said");
    }
}

#[test]
fn the_shuttle_comes_down_with_the_player_shut_in_it() {
    let mut g = Game::new(Tuning::default());
    let mut h = Hands::at(level::CABIN_START, level::CABIN_YAW);
    // From 40 m up and 60 m back, down a straight line, slowing all the
    // way, to nothing; the simulation's own cabin never moves.
    assert_eq!(g.descent(), Some(level::DESCENT_FROM));
    let mut last = level::DESCENT_FROM;
    let mut speed = f32::INFINITY;
    let mut lag = 0.0f32;
    while g.descent().is_some_and(|d| d != Vec3::ZERO) {
        h.run(&mut g, FRAME);
        let d = g.descent().expect("still coming down");
        let step = (last - d).length();
        assert!(d.y <= last.y && d.z >= last.z && d.x == 0.0, "down and in");
        assert!((d.z * 40.0 + d.y * 60.0).abs() < 1e-2, "on its line");
        assert!(step <= speed + 1e-4, "never faster than it was");
        (last, speed) = (d, step);
        assert!(!g.may_teleport() && h.teleport(&mut g, level::SIGN_SPOT).is_none());
        // The hands are in the cabin with the player, where they hold them.
        if g.time() > 0.2 {
            for v in g.sim.hand_views() {
                lag = lag.max(v.lag);
            }
        }
        assert!(g.people().len() == 18 && g.hatch() == 0.0);
    }
    assert!(lag < 0.01, "the hands lagged {lag} m on the way down");
    assert!((g.time() - level::DESCENT_SECS).abs() < 0.05);
    assert!(
        speed * 72.0 < 0.05,
        "it sets down gently: {} m/s",
        speed * 72.0
    );
    assert!(h.saw(|e| matches!(e, GameEvent::Touchdown)));
    assert!(h.said("pilot.1") && h.said("pilot.2") && h.said("pilot.down"));
    assert!(!h.said("hint.descent"), "nobody is nagged in their seat");
    // A client that moved its rig by the offset hands its input back.
    let mut early = Game::new(Tuning::default());
    early.advance(FRAME, &h.input());
    let offset = early.descent().expect("coming down");
    let mut shown = h.input();
    shown.head.position += offset;
    for hand in &mut shown.hands {
        hand.pose.as_mut().expect("tracked").position += offset;
    }
    let back = early.landed_input(&shown);
    assert!((back.head.position - h.head().position).length() < 1e-4);
    let was = h.input().hands[RIGHT].pose.expect("tracked").position;
    assert!((back.hands[RIGHT].pose.expect("tracked").position - was).length() < 1e-4);
    // The hatch is shut, and a hand pushed at it stays in.
    assert_eq!(g.beat(), Beat::Descent, "down, and the hatch not yet open");
    let hatch_z = level::CABIN.z + level::CABIN_HALF.y;
    h.stand(
        &mut g,
        Vec3::new(level::CABIN.x, level::CABIN.y, hatch_z - 0.5),
        level::CABIN_YAW,
    );
    let through = h.hand(0.0, 1.2, 0.75);
    h.glide(&mut g, RIGHT, through, 0.15);
    let hand = g.sim.hand_views()[RIGHT].pose.expect("tracked").position;
    assert!(hand.z < hatch_z + 0.05, "a hand went through the hatch");
    let back = h.hand(0.25, 1.0, 0.2);
    h.glide(&mut g, RIGHT, back, 0.2);
    // It opens, and the pilot says to go.
    while g.beat() == Beat::Descent {
        h.run(&mut g, 0.1);
        assert!(g.time() < 30.0);
    }
    assert!(h.saw(|e| matches!(e, GameEvent::HatchOpened)));
    assert!(g.time() - level::DESCENT_SECS >= hd_sim::HATCH_AFTER - 0.1);
    h.run(&mut g, hd_sim::HATCH_SECS + 0.1);
    assert!(g.hatch() == 1.0 && g.may_teleport());
    let slab = g.sim.prop_pose(g.props.hatch).position;
    assert!(
        slab.y > level::CABIN.y + level::HATCH_HEIGHT - 0.3,
        "the slab is up out of the way: {slab}"
    );
    hear_out(&mut h, &mut g);
    assert!(h.said("pilot.go"));
    // Left sitting there, the player is told again, by something to see.
    assert_eq!(g.marker_hint().map(|m| m.z), Some(level::ATRIUM.0.y));
    h.run(&mut g, hd_sim::HINT_AFTER + 8.0);
    assert!(h.said("hint.disembark"));
}

#[test]
fn a_line_is_not_an_x_but_the_second_try_is_let_pass() {
    let (mut g, mut h) = at(Beat::SignIn);
    let pen = g.props.pen;
    hear_out(&mut h, &mut g);
    assert!(h.said("desk.ask") && !g.clerk().hailing);
    assert_eq!(g.marker_hint(), Some(g.sim.prop_pose(pen).position));
    h.take(&mut g, RIGHT, pen);
    assert_eq!(
        g.marker_hint(),
        Some(SHEET.center),
        "pen in hand: the sheet"
    );
    // One line: nothing is said of it while the pen may still be busy.
    h.stroke(&mut g, Vec2::new(-0.1, -0.08), Vec2::new(0.1, -0.03), 0.5);
    h.run(&mut g, 1.0);
    assert!(!g.signed() && !h.said("desk.mark"));
    h.run(&mut g, hd_sim::SIGN_PAUSE);
    assert!(!g.signed() && h.said("desk.mark"), "one remark");
    hear_out(&mut h, &mut g);
    // A second beside it, crossing nothing: that will do.
    h.stroke(&mut g, Vec2::new(-0.1, 0.03), Vec2::new(0.1, 0.08), 0.5);
    assert!(!g.signed(), "not until the pen has rested");
    h.run(&mut g, hd_sim::SIGN_PAUSE + 0.3);
    assert!(g.signed() && g.beat() == Beat::Watch);
    assert!(h.saw(|e| matches!(e, GameEvent::Signed { tidy: false })));
    assert!(h.said("desk.close") && !h.said("desk.signed"));
    assert_eq!(times(&h, "desk.mark"), 1);
    hear_out(&mut h, &mut g);
    assert!(h.said("desk.watch.2"));
}

#[test]
fn specks_are_not_a_signature_and_an_x_over_them_is() {
    let (mut g, mut h) = at(Beat::SignIn);
    let pen = g.props.pen;
    h.take(&mut g, RIGHT, pen);
    // Three short dashes, a rest after each: remarked on once, never
    // let pass (there is not 20 cm of ink in them).
    for k in 0..3 {
        let x = -0.1 + 0.05 * k as f32;
        h.stroke(&mut g, Vec2::new(x, 0.07), Vec2::new(x + 0.03, 0.07), 0.2);
        h.run(&mut g, hd_sim::SIGN_PAUSE + 0.5);
        assert!(!g.signed(), "dash {k} was taken for a signature");
    }
    assert_eq!(times(&h, "desk.mark"), 1);
    assert!(hd_sim::sign::ink(g.sim.strokes()) < hd_sim::SIGN_LENIENT);
    // An X below them is an X, taken as the pen lifts.
    draw_x(&mut h, &mut g);
    assert!(g.signed());
    assert!(h.saw(|e| matches!(e, GameEvent::Signed { tidy: true })));
    assert!(h.said("desk.signed") && !h.said("desk.close"));
}

#[test]
fn the_watch_goes_on_either_wrist() {
    for with in [RIGHT, LEFT] {
        let (mut g, mut h) = at(Beat::Watch);
        let watch = g.props.watch;
        assert!(g.clerk().offering);
        assert_eq!(g.marker_hint(), Some(g.sim.prop_pose(watch).position));
        assert!(g.waypoint().is_none(), "no arrow without the watch");
        put_on_watch(&mut h, &mut g, with);
        assert_eq!(g.watch(), Some(1 - with));
        assert!(h.saw(|e| matches!(e, GameEvent::WatchOn { hand } if *hand == 1 - with)));
        assert!(g.sim.is_stashed(watch) && g.sim.holding(with).is_none());
        assert_eq!(g.beat(), Beat::FindDeck);
        h.run(&mut g, 0.2);
        assert!(g.marker_hint().is_none() && !g.clerk().offering);
        let way = g.waypoint().expect("the watch points");
        assert!(!way.last && way.left > 10.0 && way.name == "DECK 7");
        hear_out(&mut h, &mut g);
        assert!(h.said("desk.on"));
    }
}

#[test]
fn a_pen_or_a_watch_dropped_is_back_on_the_desk() {
    let (mut g, mut h) = at(Beat::SignIn);
    let pen = g.props.pen;
    hear_out(&mut h, &mut g);
    for drop in 0..2 {
        h.take(&mut g, RIGHT, pen);
        // Held out over the floor and let go.
        let out = h.hand(0.5, 1.0, -0.1);
        h.glide(&mut g, RIGHT, out, 0.3);
        h.grip[RIGHT] = 0.0;
        h.run(&mut g, 1.5);
        assert!(g.sim.prop_pose(pen).position.y < 0.3, "it is on the floor");
        h.run(&mut g, hd_sim::PUT_BACK_AFTER);
        let put = g.sim.prop_pose(pen).position;
        assert!(
            (put - level::PEN_SPOT).length() < 0.05,
            "drop {drop}: at {put}"
        );
    }
    let back = |h: &Hands, p: usize| {
        h.game_events
            .iter()
            .filter(|e| matches!(e, GameEvent::PutBack { prop, .. } if *prop == p))
            .count()
    };
    assert_eq!(back(&h, pen), 2);
    assert_eq!(times(&h, "desk.dropped"), 1, "said the once");
    // The watch the same; and it goes on after.
    let (mut g, mut h) = at(Beat::Watch);
    let watch = g.props.watch;
    h.take(&mut g, RIGHT, watch);
    let out = h.hand(0.5, 1.0, -0.1);
    h.glide(&mut g, RIGHT, out, 0.3);
    h.grip[RIGHT] = 0.0;
    h.run(&mut g, 1.5 + hd_sim::PUT_BACK_AFTER);
    assert_eq!(back(&h, watch), 1);
    assert!((g.sim.prop_pose(watch).position - level::WATCH_SPOT).length() < 0.05);
    let rest = h.hand(0.25, 1.0, 0.2);
    h.glide(&mut g, RIGHT, rest, 0.3);
    put_on_watch(&mut h, &mut g, RIGHT);
    assert_eq!(g.watch(), Some(LEFT));
}

/// Just outside Deck 7's arch, on the concourse.
const OUTSIDE: Vec3 = Vec3::new(level::THRESHOLD_X + 1.2, 0.0, 1.0);

#[test]
fn deck_7_is_shut_until_the_player_is_due_there() {
    let (mut g, mut h) = at(Beat::Disembark);
    // Someone who has not signed in can walk right up to it.
    h.stand(&mut g, OUTSIDE, -std::f32::consts::FRAC_PI_2);
    h.run(&mut g, 2.0);
    assert_eq!(g.door(), 0.0);
    assert!(
        !g.may_land(level::ROOM_MIDDLE),
        "no arc through a shut door"
    );
    assert!(g.may_land(OUTSIDE + Vec3::Z * 3.0));
    assert!(!h.saw(|e| matches!(e, GameEvent::Door { .. })));
    // A hand put to it stays outside.
    let through = h.hand(0.0, 1.2, 1.2 + 0.3);
    h.glide(&mut g, RIGHT, through, 0.3);
    h.run(&mut g, 0.2);
    let hand = g.sim.hand_views()[RIGHT].pose.expect("tracked").position;
    assert!(hand.x > level::THRESHOLD_X, "a hand went through the door");
    // With the watch on, it opens as they come.
    let (mut g, mut h) = at(Beat::FindDeck);
    assert_eq!(g.door(), 0.0);
    h.stand(&mut g, OUTSIDE + Vec3::Z * 6.0, 0.0);
    h.run(&mut g, 1.0);
    assert_eq!(g.door(), 0.0, "not from the far end of the concourse");
    h.stand(&mut g, OUTSIDE, -std::f32::consts::FRAC_PI_2);
    h.run(&mut g, 0.5);
    assert!(h.saw(|e| matches!(e, GameEvent::Door { open: true })));
    assert!(g.door() > 0.0 && g.door() < 1.0, "on its way");
    h.run(&mut g, hd_sim::DOOR_SECS);
    assert_eq!(g.door(), 1.0);
    // An open arch takes an arc as it takes a step (H52).
    assert!(g.may_land(level::ROOM_MIDDLE));
    let slab = g.sim.prop_pose(g.props.door).position;
    assert!(slab.z < level::ARCH_Z.0 - 0.5, "slid into the wall: {slab}");
    // It stays open for someone who steps back to look at it.
    h.stand(&mut g, OUTSIDE + Vec3::Z * 6.0, 0.0);
    h.run(&mut g, 2.0);
    assert_eq!(g.door(), 1.0);
    assert_eq!(g.beat(), Beat::FindDeck);
}

#[test]
fn every_beat_of_the_day_can_be_started_at() {
    let day = [
        (Beat::Descent, "descent"),
        (Beat::Disembark, "disembark"),
        (Beat::SignIn, "signin"),
        (Beat::Watch, "watch"),
        (Beat::FindDeck, "finddeck"),
        (Beat::Arrive, "arrive"),
        (Beat::Balloons, "balloons"),
        (Beat::Drift, "drift"),
        (Beat::Ledge, "ledge"),
        (Beat::Birds, "birds"),
        (Beat::Bell, "bell"),
        (Beat::Reveal, "reveal"),
        (Beat::Lunch, "lunch"),
        (Beat::Serve, "serve"),
        (Beat::Eat, "eat"),
        (Beat::DayDone, "daydone"),
    ];
    for (k, (beat, name)) in day.into_iter().enumerate() {
        assert_eq!(Beat::named(name), Some(beat));
        assert!(!beat.objective().is_empty());
        if k > 0 {
            assert!(day[k - 1].0 < beat, "the beats are in the day's order");
        }
        let (mut g, mut h) = at(beat);
        // Standing where it happens, it is still that beat, and asking
        // for it again says its hint.
        h.run(&mut g, 1.0);
        assert_eq!(g.beat(), beat, "{name}");
        assert!(
            g.sim
                .teleport_arc(h.head().position, Vec3::NEG_Y)
                .landing
                .is_some_and(|l| l.ok()),
            "{name}: stood on nothing"
        );
        assert_eq!(g.program(), beat.in_program(), "{name}");
        assert_eq!(level::in_program(h.head().position), beat.in_program());
        if let Some(hint) = beat.hint() {
            g.repeat();
            h.run(&mut g, 0.2);
            let said = g.saying().expect("something is said again");
            assert_eq!(said.line.id, hint);
        }
        assert_eq!(g.watch().is_some(), beat > Beat::Watch);
        assert_eq!(g.signed(), beat > Beat::SignIn);
        assert_eq!(g.hatch(), if beat == Beat::Descent { 0.0 } else { 1.0 });
    }
}

#[test]
fn the_clerk_looks_at_whoever_comes_in() {
    let (mut g, mut h) = at(Beat::Disembark);
    let clerk = g.clerk();
    assert_eq!((clerk.at, clerk.yaw), (level::CLERK, level::CLERK_YAW));
    assert!(!clerk.speaking && !clerk.hailing && !clerk.offering);
    // In through the doors, off to one side: hailed, and looked at.
    h.stand(&mut g, Vec3::new(9.0, 0.0, -18.0), std::f32::consts::PI);
    h.run(&mut g, 0.5);
    assert_eq!(g.beat(), Beat::SignIn);
    let clerk = g.clerk();
    assert!(clerk.speaking && clerk.hailing);
    let to = h.head().position - level::CLERK;
    assert!((clerk.yaw - to.x.atan2(-to.z)).abs() < 1e-4 && clerk.yaw > 0.3);
    // Nobody may land on the clerk, or behind the desk on top of them.
    assert!(!g.may_land(level::CLERK));
    assert!(g.may_land(level::SIGN_SPOT));
}

/// One short day's worth of doing things, for running twice.
fn a_morning() -> (Game, Hands) {
    let mut g = Game::new(Tuning::default());
    let mut h = Hands::at(level::CABIN_START, level::CABIN_YAW);
    land(&mut h, &mut g);
    to_the_desk(&mut h, &mut g);
    let pen = g.props.pen;
    h.take(&mut g, RIGHT, pen);
    draw_x(&mut h, &mut g);
    put_on_watch(&mut h, &mut g, RIGHT);
    h.grip[RIGHT] = 0.0;
    for _ in 0..3 {
        let way = g.waypoint().expect("the watch points");
        h.teleport(&mut g, way.at);
        h.run(&mut g, 1.5);
    }
    (g, h)
}

#[test]
fn the_same_morning_twice_is_the_same_morning() {
    let (a, ha) = a_morning();
    let (b, hb) = a_morning();
    assert!(ha.game_events.len() > 12, "{:?}", ha.game_events);
    assert_eq!(ha.game_events, hb.game_events);
    assert_eq!(ha.events.len(), hb.events.len());
    assert_eq!(a.people(), b.people());
    assert_eq!(a.sim.state_hash(), b.sim.state_hash());
    assert_eq!(
        (a.time(), a.beat(), a.waypoint()),
        (b.time(), b.beat(), b.waypoint())
    );
    assert_eq!(a.sim.strokes().len(), b.sim.strokes().len());
    // And the crowd has been about its business meanwhile.
    let fresh = Game::new(Tuning::default());
    assert_ne!(a.people(), fresh.people());
}

/// Nobody speaks for the first seconds of the flight: there is the land
/// to look at. And the pilot has finished before the shuttle is down.
#[test]
fn the_pilot_lets_the_player_look_before_speaking() {
    let mut g = Game::new(Tuning::default());
    let mut h = Hands::at(level::CABIN_START, level::CABIN_YAW);
    let mut first = None;
    let mut last_end = 0.0;
    while !g.events.contains(&GameEvent::Touchdown) {
        h.frame(&mut g);
        if let Some(s) = g.saying() {
            first.get_or_insert(g.time());
            if ["pilot.1", "pilot.2"].contains(&s.line.id) {
                last_end = g.time();
            }
        }
        assert!(g.time() < 60.0);
    }
    let first = first.expect("the pilot spoke on the way down");
    assert!(
        first >= hd_sim::FIRST_WORD - 0.05,
        "the first word came at {first} s"
    );
    assert!(lines_said(&h).starts_with(&["pilot.1", "pilot.2"]));
    let down = g.time();
    assert!(
        last_end < down - 1.0,
        "the pilot talks until {last_end} s; the shuttle is down at {down} s"
    );
}

#[test]
fn an_arc_through_the_open_arch_lands_in_the_program() {
    let (mut g, mut h) = at(Beat::FindDeck);
    h.stand(&mut g, OUTSIDE, -std::f32::consts::FRAC_PI_2);
    h.run(&mut g, hd_sim::DOOR_SECS + 0.5);
    assert_eq!(g.door(), 1.0);
    assert!(!g.program());
    // What is past the arch is the range: no landing where its bench
    // stands, though the room's floor is bare there.
    let bench = level::BENCH - level::PROGRAM;
    let under_bench = Vec3::new(bench.x, 0.0, bench.z);
    assert!(level::in_deck(under_bench + Vec3::Y));
    assert!(!g.may_land(under_bench), "a landing in the bench");
    // The arc, thrown west from outside, comes down in the room.
    let aimed = Vec3::new(level::THRESHOLD_X - 2.0, 0.0, 1.0);
    let to = h.teleport(&mut g, aimed).expect("an arc through the arch");
    assert!(level::in_deck(to + Vec3::Y), "it came down outside: {to}");
    assert!((to - aimed).length() < 1.0, "nowhere near: {to}");
    // And the program starts round whoever landed, where they landed.
    h.run(&mut g, 0.1);
    assert!(h.saw(|e| matches!(e, GameEvent::ProgramStarted)));
    assert!(g.program());
    assert_eq!(g.beat(), Beat::Arrive);
    let feet = h.feet - level::PROGRAM;
    assert!((feet - to).length() < 1e-3, "moved off the landing: {feet}");
    assert!(level::in_program(g.sim.head().position));
    assert_eq!(g.door(), 0.0, "the door is shut behind them");
}
