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
        let hand = Pose::new(Vec3::new(0.0, 1.2, -0.3), Quat::IDENTITY);
        let grip = vp_sim::HandInput::from_hand(h, hand, 0.0).pose.unwrap();
        let handle = grip.rotation * Vec3::NEG_Z;
        let up = handle.y.asin().to_degrees();
        assert!((up - vp_sim::HAND_PITCH_DEG).abs() < 0.5, "hand {h}: {up}°");
        assert!(handle.z < 0.0, "and still ahead");
    }
}
