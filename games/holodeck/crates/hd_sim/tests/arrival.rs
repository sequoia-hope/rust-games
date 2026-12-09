//! Level 1, arrival, with hands alone: down in the shuttle, out of the
//! hatch, through the glass doors, an X on the sheet, the watch on the
//! wrist, its arrow followed to Deck 7, the bow, three balloons, and the
//! day done. Every move across the floor is a teleport arc the playground
//! would throw and the game would take.

mod common;

use common::*;
use hd_sim::level::{self, SHEET};
use hd_sim::vp_sim::{LEFT, RIGHT, Tuning, Vec2, Vec3};
use hd_sim::{Beat, Chapter, Game, GameEvent, lines};

/// The ids of the lines said, in order.
fn lines_said(h: &Hands) -> Vec<&'static str> {
    h.game_events
        .iter()
        .filter_map(|e| match e {
            GameEvent::Said(l) => Some(l.id),
            _ => None,
        })
        .collect()
}

/// Waits until nobody is speaking and nothing is waiting to be said.
fn hear_out(h: &mut Hands, g: &mut Game) {
    let from = g.time();
    h.run(g, 0.1);
    while g.saying().is_some() {
        h.run(g, 0.25);
        assert!(g.time() - from < 60.0, "somebody never stopped talking");
    }
}

/// Down in the shuttle to the open hatch, and the pilot's last word.
fn land(h: &mut Hands, g: &mut Game) {
    while g.beat() == Beat::Descent {
        h.run(g, 0.5);
        assert!(g.time() < 40.0, "the shuttle never landed");
    }
    hear_out(h, g);
}

/// From the cabin to the desk, and what the clerk has to say.
fn to_the_desk(h: &mut Hands, g: &mut Game) {
    h.go(g, level::SIGN_SPOT, 0.6);
    // The last step is the player's own, in their room.
    h.stand(g, level::SIGN_SPOT, level::SIGN_YAW);
    hear_out(h, g);
}

/// An X on the sheet with the pen in the right hand.
fn draw_x(h: &mut Hands, g: &mut Game) {
    h.stroke(g, Vec2::new(-0.08, -0.06), Vec2::new(0.08, 0.06), 0.5);
    h.stroke(g, Vec2::new(-0.08, 0.06), Vec2::new(0.08, -0.06), 0.5);
    h.run(g, 0.2);
}

/// Takes the watch off the desk with hand `with` and presses it to the
/// other hand's wrist.
fn put_on_watch(h: &mut Hands, g: &mut Game, with: usize) {
    let watch = g.props.watch;
    let other = 1 - with;
    h.grip[with] = 0.0;
    h.run(g, 0.2);
    h.take(g, with, watch);
    let side = if other == LEFT { -0.2 } else { 0.2 };
    let arm = h.hand(side, 1.15, 0.3);
    h.glide(g, other, arm, 0.3);
    h.run(g, 0.3);
    assert_eq!(g.watch(), None, "held, it is not yet worn");
    let wrist = arm.apply(level::WRIST);
    let onto = h.grabbing(wrist + Vec3::Y * 0.03);
    h.glide(g, with, onto, 0.5);
    h.run(g, 0.2);
}

/// A game skipped to `beat`, and hands standing where it happens.
fn at(beat: Beat) -> (Game, Hands) {
    let mut g = Game::new(Tuning::default());
    g.skip_to(beat);
    let (feet, yaw) = beat.spot();
    let mut h = Hands::at(feet, yaw);
    h.run(&mut g, 0.3);
    (g, h)
}

/// How many times line `id` was said.
fn times(h: &Hands, id: &str) -> usize {
    lines_said(h).into_iter().filter(|said| *said == id).count()
}

/// Everything said so far is Level 1's to say.
fn only_level_one(h: &Hands) {
    for id in lines_said(h) {
        assert!(lines::LEVEL_ONE.contains(&id), "{id} was said in Level 1");
    }
    assert!(!h.saw(|e| matches!(e, GameEvent::PowerLost)));
}

#[test]
fn the_first_day_is_played_from_the_cabin_to_the_end_with_hands_alone() {
    let mut g = Game::new(Tuning::default());
    assert_eq!(g.chapter_played(), Chapter::Arrival);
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
    // Its arrow, followed.
    assert_eq!(g.door(), 0.0, "Deck 7 is shut until someone due comes");
    for _ in 0..20 {
        if g.beat() != Beat::FindDeck {
            break;
        }
        let way = g.waypoint().expect("the watch points somewhere");
        assert_eq!(way.name, "DECK 7");
        h.teleport(&mut g, way.at)
            .unwrap_or_else(|| panic!("no landing toward {} from {}", way.at, h.feet));
        h.run(&mut g, 1.2);
    }
    assert_eq!(g.beat(), Beat::Arrive, "the arrow led into Deck 7");
    assert!(level::in_deck(h.head().position));
    assert!(h.saw(|e| matches!(e, GameEvent::Door { open: true })));
    hear_out(&mut h, &mut g);
    assert!(h.said("arrive.1"));
    // The bow, from its bench; the door shuts on the program.
    h.go(&mut g, level::START, 0.8);
    h.stand(&mut g, level::START, 0.0);
    let bow = g.props.bow;
    h.take(&mut g, LEFT, bow);
    assert_eq!(g.beat(), Beat::Balloons);
    hear_out(&mut h, &mut g);
    assert_eq!(g.door(), 0.0);
    assert!(h.saw(|e| matches!(e, GameEvent::Door { open: false })));
    for k in 0..3 {
        let arrow = h.quiver(&mut g, false);
        let target = g.sim.prop_pose(g.props.balloons[k]).position;
        h.loose_at(&mut g, bow, arrow, target);
        h.run(&mut g, 0.8);
        assert!(g.popped(k), "balloon {k} popped");
    }
    assert_eq!(g.beat(), Beat::DayDone);
    assert!(g.day_report().is_none(), "she has not finished");
    while g.day_report().is_none() {
        h.run(&mut g, 0.5);
        assert!(g.time() < 400.0, "the day never ended");
    }
    let report = g.day_report().expect("done");
    assert_eq!((report.arrows, report.balloons), (3, 3));
    assert!(report.tidy_x);
    assert!(report.secs > 20.0 && report.secs < g.time());
    assert!(h.saw(|e| matches!(e, GameEvent::ProgramEnded)));
    assert!(
        !g.has_bow() && g.sim.is_stashed(bow),
        "the bow went with it"
    );
    assert_eq!(g.door(), 1.0, "and the door is open");
    assert_eq!(g.beat(), Beat::DayDone);
    // Nothing was said all day that Level 1 does not own.
    only_level_one(&h);
    let said = lines_said(&h);
    for id in [
        "pilot.1",
        "pilot.2",
        "pilot.down",
        "desk.signed",
        "desk.watch.1",
        "desk.watch.2",
        "desk.on",
        "arrive.3",
        "bow.1",
        "door.shut",
        "bow.2",
        "pop.3",
        "done.1",
        "done.2",
    ] {
        assert!(said.contains(&id), "{id} was never said");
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
    only_level_one(&h);
}

#[test]
fn a_line_is_not_an_x_but_the_second_try_is_let_pass() {
    let (mut g, mut h) = at(Beat::SignIn);
    let pen = g.props.pen;
    hear_out(&mut h, &mut g);
    assert!(h.said("desk.ask") && !g.clerk().expect("a clerk").hailing);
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
    only_level_one(&h);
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
    only_level_one(&h);
}

#[test]
fn the_watch_goes_on_either_wrist() {
    for with in [RIGHT, LEFT] {
        let (mut g, mut h) = at(Beat::Watch);
        let watch = g.props.watch;
        assert!(g.clerk().expect("a clerk").offering);
        assert_eq!(g.marker_hint(), Some(g.sim.prop_pose(watch).position));
        assert!(g.waypoint().is_none(), "no arrow without the watch");
        put_on_watch(&mut h, &mut g, with);
        assert_eq!(g.watch(), Some(1 - with));
        assert!(h.saw(|e| matches!(e, GameEvent::WatchOn { hand } if *hand == 1 - with)));
        assert!(g.sim.is_stashed(watch) && g.sim.holding(with).is_none());
        assert_eq!(g.beat(), Beat::FindDeck);
        h.run(&mut g, 0.2);
        assert!(g.marker_hint().is_none() && !g.clerk().expect("a clerk").offering);
        let way = g.waypoint().expect("the watch points");
        assert!(!way.last && way.left > 10.0 && way.name == "DECK 7");
        hear_out(&mut h, &mut g);
        assert!(h.said("desk.on"));
        only_level_one(&h);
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
    only_level_one(&h);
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
    assert!(!g.may_land(level::START), "no arc through a shut door");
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
    assert!(!g.may_land(level::START), "not until it is open");
    h.run(&mut g, hd_sim::DOOR_SECS);
    assert!(g.door() == 1.0 && g.may_land(level::START));
    let slab = g.sim.prop_pose(g.props.door).position;
    assert!(slab.z < level::ARCH_Z.0 - 0.5, "slid into the wall: {slab}");
    // It stays open for someone who steps back to look at it.
    h.stand(&mut g, OUTSIDE + Vec3::Z * 6.0, 0.0);
    h.run(&mut g, 2.0);
    assert_eq!(g.door(), 1.0);
    assert_eq!(g.beat(), Beat::FindDeck);
    only_level_one(&h);
}

#[test]
fn the_door_is_shut_while_the_program_runs() {
    let (mut g, mut h) = at(Beat::Arrive);
    assert!(g.door() == 1.0 && g.may_land(OUTSIDE));
    let way = g.waypoint().expect("the watch points at the bench");
    assert!(way.last && way.name == "THE BOW");
    let bow = g.props.bow;
    h.take(&mut g, LEFT, bow);
    assert_eq!(g.beat(), Beat::Balloons);
    assert!(g.waypoint().is_none());
    h.run(&mut g, hd_sim::DOOR_SECS + 0.2);
    assert_eq!(g.door(), 0.0);
    assert!(h.saw(|e| matches!(e, GameEvent::Door { open: false })));
    assert!(!g.may_land(OUTSIDE) && g.may_land(Vec3::new(-1.0, 0.0, 0.0)));
    // An arrow loosed at it stays in the deck.
    let arrow = h.quiver(&mut g, false);
    h.loose_at(&mut g, bow, arrow, Vec3::new(level::THRESHOLD_X, 1.2, 1.0));
    h.run(&mut g, 1.5);
    let shaft = g.sim.prop_pose(arrow).position;
    assert!(!g.sim.is_stashed(arrow) && level::deck_keeps(shaft));
    assert!(
        shaft.x < level::THRESHOLD_X + 0.1,
        "the arrow is at {shaft}"
    );
    // A hand put to it from inside stays inside.
    h.stand(
        &mut g,
        Vec3::new(level::THRESHOLD_X - 1.2, 0.0, 1.0),
        std::f32::consts::FRAC_PI_2,
    );
    let through = h.hand(0.0, 1.2, 1.2 + 0.3);
    h.glide(&mut g, RIGHT, through, 0.3);
    h.run(&mut g, 0.2);
    let hand = g.sim.hand_views()[RIGHT].pose.expect("tracked").position;
    assert!(hand.x < level::THRESHOLD_X, "a hand went through the door");
    let rest = h.hand(0.25, 1.0, 0.2);
    h.glide(&mut g, RIGHT, rest, 0.2);
    // Someone who walks through it all the same (it is only there in
    // the headset) is let back in, and the bow is on its bench again:
    // no shimmer, not a word about a rule.
    h.stand(&mut g, OUTSIDE, -std::f32::consts::FRAC_PI_2);
    h.run(&mut g, hd_sim::DOOR_SECS + 0.2);
    assert_eq!(g.door(), 1.0);
    assert!(g.sim.holding(LEFT).is_none() && !g.has_bow());
    assert!(h.saw(|e| matches!(e, GameEvent::PutBack { prop, .. } if *prop == bow)));
    assert!((g.sim.prop_pose(bow).position - level::BENCH).length() < 0.8);
    assert!(!h.saw(|e| matches!(e, GameEvent::Dissolved { .. })));
    assert!(g.shimmers().is_empty() && !g.rule_runs());
    assert_eq!(g.beat(), Beat::Balloons);
    h.grip[LEFT] = 0.0;
    h.run(&mut g, 8.0);
    assert!(g.may_land(level::START));
    // Back in, it shuts behind them, and the lesson goes on.
    h.stand(&mut g, level::START, 0.0);
    h.run(&mut g, hd_sim::DOOR_SECS + 0.2);
    assert_eq!(g.door(), 0.0);
    h.take(&mut g, LEFT, bow);
    for k in 0..3 {
        let arrow = h.quiver(&mut g, false);
        let target = g.sim.prop_pose(g.props.balloons[k]).position;
        h.loose_at(&mut g, bow, arrow, target);
        h.run(&mut g, 0.8);
        assert!(g.popped(k));
    }
    // Shut until she has said the day is done; then it opens for good.
    assert_eq!(g.beat(), Beat::DayDone);
    assert_eq!(g.door(), 0.0);
    while !h.saw(|e| matches!(e, GameEvent::ProgramEnded)) {
        assert_eq!(g.door(), 0.0);
        h.run(&mut g, 0.25);
        assert!(g.beat_time() < 60.0);
    }
    assert!(h.said("done.1") && h.said("done.2"));
    assert!(h.saw(|e| matches!(e, GameEvent::Dissolved { prop, .. } if *prop == bow)));
    h.run(&mut g, hd_sim::DOOR_SECS + 0.1);
    assert!(g.door() == 1.0 && g.may_land(OUTSIDE));
    h.stand(&mut g, OUTSIDE, 0.0);
    h.run(&mut g, 5.0);
    assert_eq!(g.door(), 1.0);
    only_level_one(&h);
}

#[test]
fn nobody_is_told_off_for_wandering() {
    // Out of the deck before taking the bow: the watch points back in,
    // and nobody says anything about it, however long they are gone.
    let (mut g, mut h) = at(Beat::Arrive);
    hear_out(&mut h, &mut g);
    h.stand(&mut g, OUTSIDE + Vec3::Z * 3.0, 0.0);
    h.run(&mut g, 20.0);
    assert_eq!(g.beat(), Beat::Arrive);
    assert_eq!(g.door(), 1.0);
    let way = g.waypoint().expect("the watch points back");
    assert_eq!(way.name, "DECK 7");
    assert!(!g.rule_runs());
    // Off to the river and back for the whole of a long quiet: only the
    // deck's own reminder is heard.
    h.stand(&mut g, Vec3::new(14.0, level::GROUND_Y, -2.0), 0.0);
    h.run(&mut g, hd_sim::HINT_AFTER + 10.0);
    only_level_one(&h);
    for id in ["arrive.out", "rule.early", "rule.1"] {
        assert!(!h.said(id), "{id} was said");
    }
    assert!(!h.saw(|e| matches!(e, GameEvent::Dissolved { .. } | GameEvent::Made { .. })));
}

#[test]
fn the_day_goes_on_into_the_first_chapter_when_asked() {
    let (mut g, _) = at(Beat::Balloons);
    assert!(!g.next_module(), "not before the day is done");
    let (mut g, mut h2) = at(Beat::DayDone);
    h2.run(&mut g, 0.5);
    let report = g.day_report().expect("the day is done");
    assert_eq!(report.balloons, 3);
    assert!(g.next_module());
    assert_eq!(g.beat(), Beat::Haul);
    assert!(g.rule_runs() && g.day_report().is_none());
    assert!(!g.next_module(), "only the once");
    h2.run(&mut g, 2.5);
    let (bow, case) = (g.props.bow, g.props.case);
    assert!(!g.sim.is_stashed(bow) && !g.sim.is_stashed(case));
    assert!(h2.said("module.bow"));
    assert_eq!(g.door(), 1.0, "and the door stays open from here on");
    assert!(g.waypoint().is_none() && g.marker_hint().is_none());
    assert_eq!(g.watch(), Some(LEFT), "the watch stays on");
    // The Rule is the first chapter's from here: the bow carried out
    // through the arch is unmade.
    h2.take(&mut g, LEFT, bow);
    assert!(g.may_land(OUTSIDE));
    h2.stand(&mut g, OUTSIDE, std::f32::consts::FRAC_PI_2);
    h2.run(&mut g, 1.0);
    assert!(h2.saw(|e| matches!(e, GameEvent::Dissolved { prop, .. } if *prop == bow)));
    assert!(!h2.saw(|e| matches!(e, GameEvent::PutBack { .. })));
    // The first chapter on its own has no second module to go on to.
    let mut old = Game::chapter(Tuning::default(), Chapter::Deck7);
    assert!(!old.next_module());
    assert_eq!(old.beat(), Beat::Arrive);
    assert!(old.rule_runs() && old.people().is_empty() && old.clerk().is_none());
    assert!(old.descent().is_none() && old.door() == 1.0 && old.watch().is_none());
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
        (Beat::DayDone, "daydone"),
    ];
    for (k, (beat, name)) in day.into_iter().enumerate() {
        assert_eq!(Beat::named(name), Some(beat));
        assert!(beat < Beat::Haul && !beat.objective().is_empty());
        if k > 0 {
            assert!(day[k - 1].0 < beat, "the beats are in the day's order");
        }
        let (mut g, mut h) = at(beat);
        // Standing where it happens, it is still that beat, and asking
        // for it again says one of Level 1's lines.
        h.run(&mut g, 1.0);
        assert_eq!(g.beat(), beat, "{name}");
        assert!(
            g.sim
                .teleport_arc(h.head().position, Vec3::NEG_Y)
                .landing
                .is_some_and(|l| l.ok())
        );
        g.repeat();
        h.run(&mut g, 0.2);
        let said = g.saying().expect("something is said again");
        assert!(lines::LEVEL_ONE.contains(&said.line.id), "{}", said.line.id);
        assert_eq!(g.watch().is_some(), beat > Beat::Watch);
        assert_eq!(g.signed(), beat > Beat::SignIn);
        assert_eq!(g.hatch(), if beat == Beat::Descent { 0.0 } else { 1.0 });
        assert!(!g.rule_runs());
        only_level_one(&h);
    }
    assert_eq!(Chapter::named("arrival"), Some(Chapter::Arrival));
    assert_eq!(Chapter::named("deck7"), Some(Chapter::Deck7));
    assert_eq!(Chapter::Arrival.first(), Beat::Descent);
    assert_eq!(Chapter::Deck7.first(), Beat::Arrive);
}

#[test]
fn the_clerk_looks_at_whoever_comes_in() {
    let (mut g, mut h) = at(Beat::Disembark);
    let clerk = g.clerk().expect("a clerk");
    assert_eq!((clerk.at, clerk.yaw), (level::CLERK, level::CLERK_YAW));
    assert!(!clerk.speaking && !clerk.hailing && !clerk.offering);
    // In through the doors, off to one side: hailed, and looked at.
    h.stand(&mut g, Vec3::new(9.0, 0.0, -18.0), std::f32::consts::PI);
    h.run(&mut g, 0.5);
    assert_eq!(g.beat(), Beat::SignIn);
    let clerk = g.clerk().expect("a clerk");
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
