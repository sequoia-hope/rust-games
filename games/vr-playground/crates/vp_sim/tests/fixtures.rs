//! Station 7: a door, drawers, a lever and a valve wheel, worked by
//! scripted hands.

use vp_sim::model::{self, Model};
use vp_sim::room::{self, DOORS, PropKind};
use vp_sim::script::{FRAME, at, hand, head_at, input};
use vp_sim::{Event, Pose, Quat, RIGHT, Sim, Tuning, Vec3};

fn sim() -> Sim {
    Sim::new(Tuning::default())
}

fn fixtures(s: &Sim, m: Model) -> Vec<usize> {
    s.props_of(DOORS)
        .into_iter()
        .filter(|&i| s.prop_kind(i) == PropKind::Model(m))
        .collect()
}

fn x(s: &Sim, p: usize) -> f32 {
    s.prop_views()[p].x.expect("a fixture")
}

/// Plays the right controller at `pose(t)` (t in seconds) gripping
/// `grip`, the left resting; returns every frame's events.
fn play(s: &mut Sim, secs: f32, grip: f32, pose: impl Fn(f32) -> Pose) -> Vec<Event> {
    let head = head_at(DOORS);
    let rest = hand(DOORS, at(DOORS, -0.3, 0.9, 0.1), 0.0, 0.0);
    let mut events = Vec::new();
    let frames = (secs / FRAME).round() as usize;
    for k in 0..frames {
        let t = k as f32 * FRAME;
        s.advance(
            FRAME,
            &input(head, Some((rest, 0.0)), Some((pose(t), grip))),
        );
        events.extend(s.events.iter().copied());
    }
    events
}

/// The right hand palm down, fingers to the left (along the wall), its
/// grab point `above` over `point`.
fn over(point: Vec3, above: f32) -> Pose {
    let h = hand(DOORS, Vec3::ZERO, -std::f32::consts::FRAC_PI_2, 0.0);
    let p = point + Vec3::Y * above;
    Pose::new(p - h.rotation * vp_sim::GRAB_POINT, h.rotation)
}

/// Reaches for the handle point `local` of prop `p` (in its frame) from
/// above, and closes the hand on it; returns the controller's pose holding
/// it.
fn take(s: &mut Sim, p: usize, local: Vec3) -> Pose {
    take_from(s, p, local, Vec3::ZERO)
}

/// Like `take`, the grab point also `front` off the handle (in the prop's
/// frame): a handle on a face is taken from in front of it, clear of it.
fn take_from(s: &mut Sim, p: usize, local: Vec3, front: Vec3) -> Pose {
    let prop = s.prop_pose(p);
    let mut pose = over(prop.apply(local + front), 0.035);
    if front != Vec3::ZERO {
        // Turned with the face (fingers along it).
        let r = prop.rotation * pose.rotation;
        let grab = pose.apply(vp_sim::GRAB_POINT);
        pose = Pose::new(grab - r * vp_sim::GRAB_POINT, r);
    }
    play(s, 0.3, 0.0, |_| pose);
    let events = play(s, 0.15, 1.0, |_| pose);
    assert!(
        events.contains(&Event::Grab {
            hand: RIGHT,
            prop: p
        }),
        "took the {} by its handle: palm {} for {}, {events:?}",
        s.prop_kind(p).name(),
        s.palm(RIGHT),
        s.prop_pose(p).apply(local + front),
    );
    pose
}

/// Turns `pose` by `turn` about the axis through `anchor`.
fn about(pose: Pose, anchor: Vec3, turn: Quat) -> Pose {
    Pose::new(
        anchor + turn * (pose.position - anchor),
        turn * pose.rotation,
    )
}

fn snaps(events: &[Event], p: usize) -> Vec<f32> {
    events
        .iter()
        .filter_map(|e| match *e {
            Event::Snap { prop, x } if prop == p => Some(x),
            _ => None,
        })
        .collect()
}

const DOOR_HANDLE: Vec3 = Vec3::new(0.3, -0.03, 0.06);

#[test]
fn the_door_stays_latched_when_pushed() {
    let mut s = sim();
    let door = fixtures(&s, Model::Door)[0];
    let face = s.prop_pose(door).apply(Vec3::new(0.0, 0.0, 0.1));
    // An open hand shoves into the door's face.
    play(&mut s, 1.0, 0.0, |t| over(face - Vec3::Z * 0.2 * t, 0.0));
    assert!(x(&s, door).abs() < 1e-3, "latched: {}", x(&s, door));
}

#[test]
fn the_door_opens_by_its_handle_and_latches_when_swung_shut() {
    let mut s = sim();
    let door = fixtures(&s, Model::Door)[0];
    let anchor = s
        .prop_pose(door)
        .apply(Vec3::new(-model::DOOR_HALF.x, 0.0, model::DOOR_HALF.z));
    let held = take_from(&mut s, door, DOOR_HANDLE, Vec3::Z * 0.035);
    // Pull it round to 60° over a second and a half.
    let open = 60f32.to_radians();
    play(&mut s, 1.5, 1.0, |t| {
        about(held, anchor, Quat::from_rotation_y(-open * (t / 1.5)))
    });
    let a = x(&s, door);
    assert!((a - open).abs() < 0.1, "followed the hand: {a}");
    // Let go and take the hand away: it swings on a little and stops.
    let end = about(held, anchor, Quat::from_rotation_y(-open));
    play(&mut s, 1.5, 0.0, |t| {
        Pose::new(
            end.position + Vec3::new(0.3, 0.3, 0.3) * (t / 0.3).min(1.0),
            end.rotation,
        )
    });
    let b = x(&s, door);
    assert!(b >= a - 0.01 && b < model::DOOR_OPEN, "{a} then {b}");
    assert_eq!(s.holding(RIGHT), None);
    // Take it again and swing it shut fast; it latches.
    let held = take_from(&mut s, door, DOOR_HANDLE, Vec3::Z * 0.035);
    let events = play(&mut s, 0.5, 1.0, |t| {
        about(held, anchor, Quat::from_rotation_y(b * (t / 0.3).min(1.0)))
    });
    let mut events2 = play(&mut s, 0.5, 0.0, |_| held);
    events2.extend(events);
    assert!(snaps(&events2, door).contains(&0.0), "latched");
    assert!(x(&s, door).abs() < 1e-3);
}

#[test]
fn a_drawer_pulls_out_and_soft_closes() {
    let mut s = sim();
    let top = fixtures(&s, Model::Drawer)
        .into_iter()
        .max_by(|&a, &b| {
            s.prop_pose(a)
                .position
                .y
                .total_cmp(&s.prop_pose(b).position.y)
        })
        .unwrap();
    let handle = Vec3::new(0.0, 0.03, model::DRAWER_HALF.z + 0.05);
    let held = take_from(&mut s, top, handle, Vec3::Z * 0.035);
    let out = |d: f32| Pose::new(held.position + Vec3::Z * d, held.rotation);
    play(&mut s, 1.0, 1.0, |t| out(0.3 * t));
    play(&mut s, 0.2, 1.0, |_| out(0.3));
    let a = x(&s, top);
    assert!((a - 0.3).abs() < 0.03, "followed: {a}");
    play(&mut s, 1.0, 0.0, |_| out(0.3));
    let b = x(&s, top);
    assert!((b - a).abs() < 0.05, "stays out: {b}");
    // Nearly shut and let go: it pulls itself closed.
    let held = take_from(&mut s, top, handle, Vec3::Z * 0.035);
    play(&mut s, 0.8, 1.0, |t| {
        Pose::new(
            held.position - Vec3::Z * (b - 0.025) * (t / 0.6).min(1.0),
            held.rotation,
        )
    });
    let shut = Pose::new(held.position - Vec3::Z * (b - 0.025), held.rotation);
    let events = play(&mut s, 1.0, 0.0, |_| shut);
    assert!(x(&s, top).abs() < 0.005, "soft-closed: {}", x(&s, top));
    assert!(snaps(&events, top).contains(&0.0));
}

#[test]
fn the_lever_throws_over_and_settles_on() {
    let mut s = sim();
    let lever = fixtures(&s, Model::Lever)[0];
    assert!(
        (x(&s, lever) + model::LEVER_THROW).abs() < 1e-3,
        "starts off"
    );
    let knob = Vec3::Y * model::LEVER_LENGTH;
    let held = take(&mut s, lever, knob);
    // Up past the middle, to a little past upright-out, and let go.
    let swing = model::LEVER_THROW + 0.25;
    play(&mut s, 0.8, 1.0, |t| {
        about(
            held,
            room::LEVER_AT,
            Quat::from_rotation_x(-swing * (t / 0.6).min(1.0)),
        )
    });
    let mid = x(&s, lever);
    assert!((mid - 0.25).abs() < 0.08, "followed: {mid}");
    let end = about(held, room::LEVER_AT, Quat::from_rotation_x(-swing));
    let events = play(&mut s, 1.0, 0.0, |_| end);
    let on = x(&s, lever);
    assert!((on - model::LEVER_THROW).abs() < 0.02, "on: {on}");
    assert!(snaps(&events, lever).contains(&model::LEVER_THROW));
}

#[test]
fn the_valve_wheel_turns_a_turn_and_a_half_with_clicks() {
    let mut s = sim();
    let valve = fixtures(&s, Model::Valve)[0];
    let top = Vec3::Y * model::VALVE_RADIUS;
    let held = take(&mut s, valve, top);
    let turns = 1.5 * std::f32::consts::TAU;
    let events = play(&mut s, 3.2, 1.0, |t| {
        about(
            held,
            room::VALVE_AT,
            Quat::from_rotation_z(turns * (t / 3.0).min(1.0)),
        )
    });
    let a = x(&s, valve);
    assert!((a - turns).abs() < 0.15, "turned: {a}");
    let clicks = events
        .iter()
        .filter(|e| matches!(e, Event::Click { prop, .. } if *prop == valve))
        .count();
    assert!((17..=19).contains(&clicks), "{clicks} clicks");
    // Let go, it stays put; a reset shuts it.
    play(&mut s, 0.5, 0.0, |_| held);
    assert!((x(&s, valve) - a).abs() < 0.1);
    s.reset_station(DOORS);
    assert_eq!(x(&s, valve), 0.0);
}

#[test]
fn pulling_the_controller_well_away_lets_go() {
    let mut s = sim();
    let door = fixtures(&s, Model::Door)[0];
    let held = take_from(&mut s, door, DOOR_HANDLE, Vec3::Z * 0.035);
    // Straight back through the latched door's swing: too far.
    play(&mut s, 0.5, 1.0, |t| {
        Pose::new(held.position + Vec3::new(0.0, 0.0, 1.2 * t), held.rotation)
    });
    // The door swings open as far as it can follow, then the hand gives up.
    let far = Pose::new(held.position + Vec3::new(0.0, 0.0, 1.0), held.rotation);
    play(&mut s, 1.0, 1.0, |t| {
        Pose::new(far.position + Vec3::X * 0.8 * t, far.rotation)
    });
    assert_eq!(s.holding(RIGHT), None);
}
