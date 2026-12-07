//! The interactions, played by scripted hands at 72 frames a second.

use vp_sim::room::{self, PropKind, STATIONS};
use vp_sim::script::{self, FRAME, at, hand, head_at, input, run};
use vp_sim::{Event, LEFT, Pose, Quat, RIGHT, Sim, Tuning, Vec3};

fn sim() -> Sim {
    Sim::new(Tuning::default())
}

/// The first prop of `kind`'s sort at station `s`.
fn find(sim: &Sim, s: usize, want: fn(PropKind) -> bool) -> usize {
    sim.props_of(s)
        .into_iter()
        .find(|&i| want(sim.prop_kind(i)))
        .expect("such a prop")
}

/// Holds the right hand at `p` (gripping `grip`) for `frames` frames, the
/// left resting, and collects every frame's events.
fn hold(sim: &mut Sim, s: usize, p: Pose, grip: f32, frames: usize) -> Vec<Event> {
    let head = head_at(s);
    let rest = hand(s, at(s, -0.3, 0.9, 0.1), 0.0, 0.0);
    play(sim, frames, |_| {
        input(head, Some((rest, 0.0)), Some((p, grip)))
    })
}

/// Like `hold`, collecting every frame's events.
fn play(sim: &mut Sim, frames: usize, mut f: impl FnMut(usize) -> vp_sim::Input) -> Vec<Event> {
    let mut events = Vec::new();
    for k in 0..frames {
        let i = f(k);
        sim.advance(FRAME, &i);
        events.extend(sim.events.iter().copied());
    }
    events
}

/// The hand pose that puts the right hand's grab point at `p`, palm down,
/// fingers along station `s`'s facing.
fn palm_at(s: usize, p: Vec3) -> Pose {
    let h = hand(s, p, 0.0, 0.0);
    Pose::new(p - h.rotation * vp_sim::GRAB_POINT, h.rotation)
}

#[test]
fn hands_stop_at_the_bench_and_the_wall() {
    let mut s = sim();
    // Reach 10 cm into the bench top, palm down.
    let into = palm_at(0, Vec3::new(0.3, room::BENCH_TOP - 0.1, -0.75));
    let events = play(&mut s, 72, |_| input(head_at(0), None, Some((into, 0.0))));
    let h = s.hand_pose(RIGHT);
    assert!(
        h.position.y > room::BENCH_TOP + 0.02,
        "on the bench, not in it: {h:?}"
    );
    let view = s.hand_views()[RIGHT];
    assert!(
        view.lag > 0.05,
        "the ghost shows where the controller is: {}",
        view.lag
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Bump { hand: RIGHT, .. })),
        "felt it"
    );
    // Push through the wall above the bench.
    let through = hand(0, Vec3::new(0.3, 1.5, room::WALL_FACE - 0.08), 0.0, 0.0);
    play(&mut s, 72, |_| {
        input(head_at(0), None, Some((through, 0.0)))
    });
    let h = s.hand_pose(RIGHT);
    assert!(
        h.position.z > room::WALL_FACE + 0.03,
        "stopped at the wall's face: {h:?}"
    );
}

#[test]
fn a_hand_held_back_too_far_jumps_to_its_controller() {
    let mut s = sim();
    // Behind the wall, past it entirely: the hand can't follow.
    let behind = hand(0, Vec3::new(0.3, 1.5, room::WALL_FACE - 0.6), 0.0, 0.0);
    play(&mut s, 36, |_| input(head_at(0), None, Some((behind, 0.0))));
    let h = s.hand_pose(RIGHT);
    assert!((h.position - behind.position).length() < 0.05, "{h:?}");
}

#[test]
fn buttons_click_on_and_off() {
    let mut s = sim();
    let b = room::buttons()[1];
    let up = palm_at(0, b.at + Vec3::Y * 0.12);
    let down = palm_at(0, b.at + Vec3::Y * 0.0);
    let mut events = Vec::new();
    for _ in 0..2 {
        events.extend(play(&mut s, 40, |k| {
            let t = (k as f32 / 30.0).min(1.0);
            input(head_at(0), None, Some((up.lerp(down, t), 0.0)))
        }));
        events.extend(play(&mut s, 40, |k| {
            let t = (k as f32 / 30.0).min(1.0);
            input(head_at(0), None, Some((down.lerp(up, t), 0.0)))
        }));
    }
    let clicks: Vec<bool> = events
        .iter()
        .filter_map(|e| match e {
            Event::Button { button: 1, on } => Some(*on),
            _ => None,
        })
        .collect();
    assert_eq!(clicks, vec![true, false], "two presses: on, then off");
    assert!(!s.button_on(1));
    assert!(s.button_depth(1) < 0.003, "the cap springs back up");
}

/// Grabs prop `p` from above with the right hand at station `st`; returns
/// the grab events.
fn grab_from_above(s: &mut Sim, st: usize, p: usize, top: f32) -> Vec<Event> {
    let c = s.prop_pose(p).position;
    let above = palm_at(st, c + Vec3::Y * (top + 0.03));
    let mut events = hold(s, st, above, 0.0, 20);
    events.extend(hold(s, st, above, 1.0, 10));
    events
}

#[test]
fn a_bottle_is_grabbed_carried_and_let_go() {
    let mut s = sim();
    let b = find(&s, 1, |k| k == PropKind::Bottle);
    let events = grab_from_above(&mut s, 1, b, room::BOTTLE_TOP);
    assert!(
        events.contains(&Event::Grab {
            hand: RIGHT,
            prop: b
        }),
        "{events:?}"
    );
    assert_eq!(s.holding(RIGHT), Some(b));
    let start = s.hand_pose(RIGHT).inverse().then(s.prop_pose(b));
    // Up 30 cm and across 20 cm, over half a second.
    let from = s.hand_pose(RIGHT);
    let to = Pose::new(from.position + Vec3::new(0.0, 0.3, 0.2), from.rotation);
    script::sweep(&mut s, 1, from, to, 1.0, 36);
    hold(&mut s, 1, to, 1.0, 10);
    let held = s.hand_pose(RIGHT).inverse().then(s.prop_pose(b));
    assert!(
        (held.position - start.position).length() < 0.02,
        "it stays where it was in the hand"
    );
    assert!(s.prop_pose(b).position.y > room::BENCH_TOP + 0.3);
    // Let go, still: it drops.
    let events = hold(&mut s, 1, to, 0.0, 72);
    assert_eq!(s.holding(RIGHT), None);
    let _ = events;
    assert!(s.prop_pose(b).position.y < room::BENCH_TOP + 0.2, "it fell");
}

#[test]
fn a_throw_carries_the_hands_speed() {
    let mut s = sim();
    let block = find(&s, 1, |k| matches!(k, PropKind::Block(h) if h.x > 0.04));
    grab_from_above(&mut s, 1, block, 0.05);
    assert_eq!(s.holding(RIGHT), Some(block));
    // Back, then a 5 m/s swing forward along the station's facing (+X), let
    // go at the end of it.
    let from = s.hand_pose(RIGHT);
    let back = Pose::new(from.position + Vec3::new(-0.2, 0.1, 0.0), from.rotation);
    script::sweep(&mut s, 1, from, back, 1.0, 20);
    let speed = 5.0;
    let frames = 8;
    let step = Vec3::X * speed * FRAME;
    let mut released = None;
    let events = play(&mut s, frames + 3, |k| {
        let p = Pose::new(back.position + step * (k + 1) as f32, back.rotation);
        let grip = if k < frames { 1.0 } else { 0.0 };
        input(head_at(1), None, Some((p, grip)))
    });
    for e in &events {
        if let Event::Release { prop, speed, .. } = e {
            assert_eq!(*prop, block);
            released = Some(*speed);
        }
    }
    let at_release = released.expect("let go");
    assert!(
        (at_release - speed).abs() < 0.8,
        "thrown at {at_release} m/s"
    );
    let v = s.prop_velocity(block);
    assert!(v.x > 3.5, "flying ahead: {v:?}");
}

/// Points the right hand at prop `p` from the chest at station 3, locks it,
/// flicks, and keeps the hand closed (`keep`) or opens it; returns the
/// events.
fn pull(s: &mut Sim, p: usize, keep: bool) -> Vec<Event> {
    let st = 2;
    let head = head_at(st);
    let chest = at(st, 0.2, 1.25, 0.35);
    let to = s.prop_pose(p).position;
    let aim = Quat::from_rotation_arc(Vec3::NEG_Z, (to - chest).normalize());
    let pointing = Pose::new(chest, aim);
    let mut events = play(s, 20, |_| input(head, None, Some((pointing, 0.0))));
    assert_eq!(s.aim(RIGHT), Some(p), "pointed at");
    events.extend(play(s, 6, |_| input(head, None, Some((pointing, 1.0)))));
    assert_eq!(s.lock(RIGHT), Some(p), "locked");
    // The flick: the wrist pitched up 45° in four frames.
    let flicked = Pose::new(chest, aim * Quat::from_rotation_x(45f32.to_radians()));
    events.extend(play(s, 4, |k| {
        let t = (k + 1) as f32 / 4.0;
        input(head, None, Some((pointing.lerp(flicked, t), 1.0)))
    }));
    let grip = if keep { 1.0 } else { 0.0 };
    events.extend(play(s, 130, |_| input(head, None, Some((flicked, grip)))));
    events
}

#[test]
fn the_gloves_pull_a_prop_from_the_shelf_into_the_hand() {
    let mut s = sim();
    // The can on the 4 m shelf.
    let can = s
        .props_of(2)
        .into_iter()
        .find(|&i| {
            s.prop_kind(i) == PropKind::Can
                && s.prop_pose(i).position.x < -4.0
                && s.prop_pose(i).position.x > -5.0
        })
        .expect("the 4 m shelf's can");
    let events = pull(&mut s, can, true);
    let pulled = events.iter().find_map(|e| match e {
        Event::Pull { prop, distance, .. } if *prop == can => Some(*distance),
        _ => None,
    });
    let d = pulled.expect("launched");
    // The shelf is 4 m from the spot; the palm is a little ahead of it.
    assert!((3.4..4.2).contains(&d), "from {d} m");
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Catch { prop, .. } if *prop == can)),
        "{events:?}"
    );
    assert_eq!(s.holding(RIGHT), Some(can));
    let m = d as usize;
    assert_eq!(s.stats.pulls[m], 1);
    assert_eq!(s.stats.catches[m], 1);
    assert!(
        s.stats.line().contains(&format!("{m} m 1/1")),
        "{}",
        s.stats.line()
    );
}

#[test]
fn an_open_hand_misses_the_pulled_prop() {
    let mut s = sim();
    let ball = s
        .props_of(2)
        .into_iter()
        .find(|&i| s.prop_kind(i) == PropKind::Ball && s.prop_pose(i).position.x > -3.0)
        .expect("the 2 m shelf's ball");
    let events = pull(&mut s, ball, false);
    // Opened at once after the flick: the lock is gone, nothing launched,
    // or launched and dropped; either way not caught.
    assert!(!events.iter().any(|e| matches!(e, Event::Catch { .. })));
    assert_eq!(s.holding(RIGHT), None);
}

#[test]
fn a_tight_grip_crushes_a_can() {
    let mut s = sim();
    let can = find(&s, 1, |k| k == PropKind::Can);
    grab_from_above(&mut s, 1, can, room::CAN_HALF_HEIGHT);
    assert_eq!(s.holding(RIGHT), Some(can));
    let here = s.hand_pose(RIGHT);
    let soft = hold(&mut s, 1, here, 0.8, 40);
    assert!(!s.is_crushed(can) && !soft.contains(&Event::Crush { prop: can }));
    let hard = hold(&mut s, 1, here, 1.0, 30);
    let _ = hard;
    assert!(s.is_crushed(can));
}

#[test]
fn the_bucket_let_go_upside_down_over_the_head_is_worn() {
    let mut s = sim();
    let bucket = find(&s, 1, |k| k == PropKind::Bucket);
    // Grab it by the rim, from above.
    let c = s.prop_pose(bucket).position;
    let rim = c + Vec3::new(-room::BUCKET_RADIUS, room::BUCKET_HALF_HEIGHT + 0.02, 0.0);
    let p = palm_at(1, rim);
    hold(&mut s, 1, p, 0.0, 20);
    hold(&mut s, 1, p, 1.0, 10);
    assert_eq!(s.holding(RIGHT), Some(bucket));
    // Bring it over the head, upside down, and let go.
    let head = head_at(1);
    let rel = s.hand_pose(RIGHT).inverse().then(s.prop_pose(bucket));
    let on = Pose::new(
        head.position + Vec3::Y * 0.08,
        head.rotation * Quat::from_rotation_x(std::f32::consts::PI),
    );
    let to = on.then(rel.inverse());
    let from = s.hand_pose(RIGHT);
    script::sweep(&mut s, 1, from, to, 1.0, 72);
    let events = hold(&mut s, 1, to, 0.0, 10);
    let _ = events;
    assert!(s.is_worn(bucket), "worn");
    let view = s.prop_views()[bucket];
    assert!(view.worn);
    assert!((view.pose.position - head.position).length() < 0.15);
    // It goes where the head goes.
    let turned = Pose::new(head.position + Vec3::X * 0.3, head.rotation);
    run(&mut s, 10, |_| input(turned, None, None));
    let view = s.prop_views()[bucket];
    assert!((view.pose.position - turned.position).length() < 0.15);
}

#[test]
fn the_orb_floats_back_after_it_is_moved() {
    let mut s = sim();
    let orb = find(&s, 4, |k| k == PropKind::Orb);
    let home = s.prop_pose(orb).position;
    assert!((home - room::ORB_HOME).length() < 1e-3);
    // A second of nothing: it doesn't fall.
    run(&mut s, 72, |_| input(head_at(4), None, None));
    assert!(
        (s.prop_pose(orb).position - home).length() < 0.02,
        "it floats"
    );
    // Grab it from the side, carry it 40 cm off, let go.
    let side = palm_at(4, home + Vec3::new(0.0, room::ORB_RADIUS + 0.03, 0.0));
    hold(&mut s, 4, side, 0.0, 15);
    hold(&mut s, 4, side, 1.0, 5);
    assert_eq!(s.holding(RIGHT), Some(orb));
    let off = Pose::new(side.position + Vec3::new(0.3, -0.25, 0.0), side.rotation);
    script::sweep(&mut s, 4, side, off, 1.0, 36);
    hold(&mut s, 4, off, 1.0, 20);
    hold(&mut s, 4, off, 0.0, 2);
    let away = (s.prop_pose(orb).position - home).length();
    assert!(away > 0.2, "{away}");
    // Hand out of the way; four seconds later it is back.
    let clear = palm_at(4, at(4, 0.6, 0.8, 0.0));
    hold(&mut s, 4, clear, 0.0, 288);
    let back = (s.prop_pose(orb).position - home).length();
    assert!(back < 0.06, "drifted back: {back}");
}

#[test]
fn the_same_hands_give_the_same_bits() {
    let go = || {
        let mut s = sim();
        let b = find(&s, 1, |k| k == PropKind::Bottle);
        grab_from_above(&mut s, 1, b, room::BOTTLE_TOP);
        let from = s.hand_pose(RIGHT);
        let to = Pose::new(from.position + Vec3::new(0.4, 0.2, 0.1), from.rotation);
        script::sweep(&mut s, 1, from, to, 1.0, 10);
        hold(&mut s, 1, to, 0.0, 60);
        s.state_hash()
    };
    assert_eq!(go(), go());
}

#[test]
fn a_reset_puts_a_station_back() {
    let mut s = sim();
    let b = find(&s, 1, |k| k == PropKind::Bottle);
    let start = s.prop_pose(b).position;
    grab_from_above(&mut s, 1, b, room::BOTTLE_TOP);
    let from = s.hand_pose(RIGHT);
    let to = Pose::new(from.position + Vec3::Y * 0.3, from.rotation);
    script::sweep(&mut s, 1, from, to, 1.0, 20);
    s.reset_station(1);
    assert_eq!(s.holding(RIGHT), None);
    assert!((s.prop_pose(b).position - start).length() < 1e-4);
    let _ = (LEFT, STATIONS);
}

#[test]
fn shifting_the_player_carries_the_hands_and_what_they_hold() {
    let mut s = sim();
    let b = find(&s, 1, |k| k == PropKind::Bottle);
    grab_from_above(&mut s, 1, b, room::BOTTLE_TOP);
    let before = s.hand_pose(RIGHT).inverse().then(s.prop_pose(b));
    let delta = Pose::new(Vec3::new(0.5, 0.0, -0.3), Quat::from_rotation_y(0.5));
    s.shift(delta);
    let after = s.hand_pose(RIGHT).inverse().then(s.prop_pose(b));
    assert!((after.position - before.position).length() < 1e-4);
    assert_eq!(s.holding(RIGHT), Some(b));
}

/// A fist pointing level ahead holds a Touch controller whose handle (the
/// grip pose's -Z) leans up and forward, for either hand.
#[test]
fn a_hand_pointing_ahead_holds_its_handle_leaning_up() {
    for h in [LEFT, RIGHT] {
        // A handshake: pointing ahead, level, the palm facing in.
        let side = if h == RIGHT { 1.0 } else { -1.0 };
        let turn = Quat::from_rotation_z(-side * std::f32::consts::FRAC_PI_2);
        let hand = Pose::new(Vec3::new(0.0, 1.2, -0.3), turn);
        let palm = turn * Vec3::NEG_Y;
        assert!(
            palm.y.abs() < 1e-4 && palm.x * side < 0.0,
            "palm in: {palm}"
        );
        let grip = vp_sim::HandInput::from_hand(h, hand, 0.0).pose.unwrap();
        let handle = grip.rotation * Vec3::NEG_Z;
        let up = handle.y.asin().to_degrees();
        assert!((up - vp_sim::HAND_PITCH_DEG).abs() < 0.5, "hand {h}: {up}°");
        assert!(
            handle.x.abs() < 1e-4,
            "hand {h}: straight up, not aside: {handle}"
        );
        assert!(handle.z < 0.0, "and still ahead");
        // The controller isn't rolled: its X (through the palm) stays level.
        assert!((grip.rotation * Vec3::X).y.abs() < 1e-4);
    }
}

#[test]
fn a_palm_down_hand_holds_its_handle_leaning_to_the_thumb() {
    for h in [LEFT, RIGHT] {
        let hand = Pose::new(Vec3::new(0.0, 1.2, -0.3), Quat::IDENTITY);
        let grip = vp_sim::HandInput::from_hand(h, hand, 0.0).pose.unwrap();
        let handle = grip.rotation * Vec3::NEG_Z;
        let thumb = if h == RIGHT { -1.0 } else { 1.0 };
        assert!(handle.y.abs() < 1e-4, "hand {h}: level {handle}");
        assert!(
            handle.x * thumb > 0.5,
            "hand {h}: toward the thumb {handle}"
        );
    }
}

// ---- Station 6: the whiteboard.

const WB: usize = room::WHITEBOARD;

/// Picks up prop `p` from the tray with the right hand, fingers along the
/// tray (so they stay clear of the board).
fn pick_from_tray(s: &mut Sim, p: usize) -> Vec<Event> {
    let c = s.prop_pose(p).position;
    let r = hand(WB, Vec3::ZERO, -std::f32::consts::FRAC_PI_2, 0.0).rotation;
    let top = s.prop_kind(p).rest_height();
    let above = c + Vec3::Y * (top + 0.03);
    let pose = Pose::new(above - r * vp_sim::GRAB_POINT, r);
    let lift = Pose::new(pose.position + Vec3::new(-0.15, 0.15, 0.0), r);
    let mut events = hold(s, WB, pose, 0.0, 25);
    events.extend(hold(s, WB, pose, 1.0, 10));
    events.extend(hold(s, WB, lift, 1.0, 30));
    events
}

/// Draws a line with the held marker across the board at height `v`, from
/// `u0` to `u1` (board metres) in `secs`, pressing `press` past the face,
/// then lifts off. Returns the events.
fn draw_line(s: &mut Sim, v: f32, u0: f32, u1: f32, secs: f32, press: f32) -> Vec<Event> {
    let b = room::BOARD;
    let tip = |u: f32, lift: f32| script::marker_hand(b.at(vp_sim::Vec2::new(u, v), lift));
    let mut events = Vec::new();
    // Come up to the board (as a hand moves, not in a jump), touch, draw,
    // lift away.
    let from = s.hand_pose(RIGHT);
    let to = tip(u0, 0.06);
    events.extend(play(s, 40, |k| {
        let t = ((k + 1) as f32 / 30.0).min(1.0);
        let rest = hand(WB, at(WB, -0.3, 0.9, 0.1), 0.0, 0.0);
        input(
            head_at(WB),
            Some((rest, 0.0)),
            Some((from.lerp(to, t), 1.0)),
        )
    }));
    events.extend(hold(s, WB, tip(u0, -press), 1.0, 15));
    let n = (secs / FRAME).round().max(1.0) as usize;
    events.extend(play(s, n, |k| {
        let t = (k + 1) as f32 / n as f32;
        let p = tip(u0 + (u1 - u0) * t, -press);
        let rest = hand(WB, at(WB, -0.3, 0.9, 0.1), 0.0, 0.0);
        input(head_at(WB), Some((rest, 0.0)), Some((p, 1.0)))
    }));
    events.extend(hold(s, WB, tip(u1, 0.08), 1.0, 20));
    events
}

fn grab_marker(s: &mut Sim) -> usize {
    let m = find(s, WB, |k| k == PropKind::Marker);
    let events = pick_from_tray(s, m);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Grab { prop, .. } if *prop == m)),
        "grabbed the marker"
    );
    m
}

#[test]
fn a_marker_snaps_into_a_pencil_grip() {
    let mut s = sim();
    let m = grab_marker(&mut s);
    assert_eq!(s.holding(RIGHT), Some(m));
    // Wherever it was touched, it sits in the hand as its grip says: tip
    // ahead of the fingers and tipped down.
    let rel = s.hand_pose(RIGHT).inverse().then(s.prop_pose(m));
    let want = PropKind::Marker.grip().unwrap();
    assert!((rel.position - want.position).length() < 0.01, "{rel:?}");
    let tip_dir = rel.rotation * Vec3::NEG_Z;
    let down = (-tip_dir.y).asin().to_degrees();
    assert!((down - room::MARKER_TILT_DEG).abs() < 4.0, "{down}°");
    assert!(tip_dir.z < -0.8, "ahead: {tip_dir:?}");
}

fn strokes_of(events: &[Event]) -> Vec<(usize, f32, f32)> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Stroke {
                points,
                length,
                top_speed,
                ..
            } => Some((*points, *length, *top_speed)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_marker_on_the_board_draws_a_line() {
    let mut s = sim();
    grab_marker(&mut s);
    assert!(s.strokes().is_empty());
    let events = draw_line(&mut s, 0.1, -0.3, 0.3, 1.0, 0.01);
    let ends = strokes_of(&events);
    assert_eq!(ends.len(), 1, "one stroke: {ends:?}");
    let (points, length, _) = ends[0];
    assert!((length - 0.6).abs() < 0.08, "about 60 cm long: {length}");
    assert!(points > 60, "dense: {points}");
    let st = &s.strokes()[0];
    for p in &st.points {
        assert!((p.y - 0.1).abs() < 0.03, "straight: {p:?}");
    }
    assert_eq!(
        st.color,
        s.prop_views()[find(&s, WB, |k| k == PropKind::Marker)].color
    );
}

#[test]
fn a_fast_stroke_stays_unbroken() {
    let mut s = sim();
    grab_marker(&mut s);
    // 60 cm in a fifth of a second: 3 m/s.
    let events = draw_line(&mut s, -0.1, 0.3, -0.3, 0.2, 0.01);
    let ends = strokes_of(&events);
    assert_eq!(ends.len(), 1, "one stroke, no gaps: {ends:?}");
    let (_, length, top) = ends[0];
    assert!(length > 0.45, "most of the way: {length}");
    assert!(top > 1.5, "fast: {top} m/s");
}

#[test]
fn the_eraser_rubs_out_ink_and_a_reset_clears_the_board() {
    let mut s = sim();
    grab_marker(&mut s);
    draw_line(&mut s, 0.0, -0.3, 0.3, 0.8, 0.01);
    assert_eq!(s.strokes().len(), 1);
    // Put the marker back down, take the eraser, rub across the middle.
    hold(
        &mut s,
        WB,
        script::marker_hand(room::BOARD.at(vp_sim::Vec2::ZERO, 0.2)),
        0.0,
        20,
    );
    let e = find(&s, WB, |k| k == PropKind::Eraser);
    let events = pick_from_tray(&mut s, e);
    assert_eq!(s.holding(RIGHT), Some(e), "{events:?}");
    let b = room::BOARD;
    // Turn the eraser so its felt (-Y) faces the board, as it is held now.
    let held = s.hand_pose(RIGHT).inverse().then(s.prop_pose(e));
    let want = Quat::from_rotation_arc(Vec3::NEG_Y, -b.normal);
    let hand_rot = want * held.rotation.inverse();
    let face = move |v: f32, lift: f32| {
        let at = b.at(vp_sim::Vec2::new(0.0, v), lift + room::ERASER_HALF.y);
        Pose::new(at - hand_rot * held.position, hand_rot)
    };
    let mut ev = hold(&mut s, WB, face(0.1, 0.05), 1.0, 40);
    ev.extend(hold(&mut s, WB, face(0.1, -0.01), 1.0, 10));
    let n = 30;
    ev.extend(play(&mut s, n, |k| {
        let v = 0.1 - 0.2 * (k + 1) as f32 / n as f32;
        let rest = hand(WB, at(WB, -0.3, 0.9, 0.1), 0.0, 0.0);
        input(head_at(WB), Some((rest, 0.0)), Some((face(v, -0.01), 1.0)))
    }));
    assert!(
        ev.iter().any(|e| matches!(e, Event::Erase { .. })),
        "erased"
    );
    assert_eq!(s.strokes().len(), 2, "the line is cut in two");
    for st in s.strokes() {
        for p in &st.points {
            assert!(p.x.abs() > 0.02, "nothing left under the eraser: {p:?}");
        }
    }
    s.reset_station(WB);
    assert!(s.strokes().is_empty(), "a reset wipes the board");
}

#[test]
fn the_writing_demo_writes_two_strokes() {
    let mut s = sim();
    let from = hand(WB, at(WB, 0.2, 1.1, 0.3), 0.0, 0.0);
    let frames = script::writing(&s, from);
    let rest = hand(WB, at(WB, -0.3, 0.9, 0.1), 0.0, 0.0);
    let events = play(&mut s, frames.len(), |k| {
        input(head_at(WB), Some((rest, 0.0)), Some(frames[k]))
    });
    let ends = strokes_of(&events);
    assert_eq!(ends.len(), 2, "{ends:?}");
    assert!(
        ends[0].1 > 0.9,
        "the wave is longer than the board is wide: {}",
        ends[0].1
    );
    assert!(
        ends[1].2 > ends[0].2 * 2.0,
        "the second is the fast one: {ends:?}"
    );
}
