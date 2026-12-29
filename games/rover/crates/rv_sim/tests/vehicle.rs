//! The vehicle model, driven headless: does Rover sit, drive, steer, stop
//! and climb the way the numbers in assets/rover.toml say it should.

use rv_sim::{Action, Config, Observation, Sim, SteerMode};

fn sim(mode: SteerMode) -> Sim {
    let mut s = Sim::new(Config::default());
    s.set_mode(mode);
    s
}

fn secs(sim: &Sim, t: f32) -> usize {
    (t * sim.config().sim.physics_hz as f32).round() as usize
}

fn run(sim: &mut Sim, action: Action, t: f32) -> Observation {
    let n = secs(sim, t);
    sim.step_n(action, n)
}

#[test]
fn it_settles_on_its_wheels() {
    let mut s = sim(SteerMode::Skid);
    let start = s.observe().position;
    let o = run(&mut s, Action::default(), 2.0);
    let cfg = s.config().clone();
    assert!(o.wheel_contact.iter().all(|&c| c), "{o:?}");
    assert!(!o.belly_contact);
    // Each corner carries a quarter of the weight (it is symmetrical
    // front to back within a few per cent).
    // Over a moment: the contacts' forces flicker from step to step.
    let weight = cfg.total_mass() * 9.81;
    let n = 120;
    let total: f32 = (0..n)
        .map(|_| {
            s.step_n(Action::default(), 1)
                .wheel_load
                .iter()
                .sum::<f32>()
        })
        .sum::<f32>()
        / n as f32;
    assert!(
        (total - weight).abs() < 0.05 * weight,
        "{total} N vs {weight} N"
    );
    // The suspension sits near where the config says.
    let expect = cfg.static_suspension() + cfg.suspension.travel;
    for (w, &c) in o.suspension.iter().enumerate() {
        assert!(
            (c - expect).abs() < 0.012,
            "corner {w}: {c} m vs {expect} m"
        );
    }
    // Still, and where it was put. Still over that moment, not at one
    // step: the contacts' flicker gives the chassis 2 cm/s of buzz.
    let after = s.observe().position;
    let v = (0..3)
        .map(|k| (after[k] - o.position[k]).powi(2))
        .sum::<f32>()
        .sqrt()
        / (n as f32 * cfg.dt());
    assert!(v < 0.01, "{v} m/s");
    assert!((o.position[0] - start[0]).abs() < 0.01);
    assert!((o.position[2] - start[2]).abs() < 0.01);
    assert!(o.tilt() < 0.01);
}

#[test]
fn full_throttle_reaches_top_speed_in_a_straight_line() {
    for mode in SteerMode::ALL {
        let mut s = sim(mode);
        let start = s.observe();
        let o = run(&mut s, Action::drive(1.0, 0.0), 3.0);
        let top = s.config().drive.max_speed;
        assert!(
            o.forward_speed() > 0.9 * top,
            "{mode:?}: {} m/s",
            o.forward_speed()
        );
        assert!(o.forward_speed() < 1.05 * top);
        // Forward is -Z; it stayed on its line.
        assert!(
            o.position[2] < start.position[2] - 4.0,
            "{mode:?}: {:?}",
            o.position
        );
        assert!(
            (o.position[0] - start.position[0]).abs() < 0.1,
            "{mode:?}: drifted {:?}",
            o.position
        );
        assert!(o.yaw().abs() < 0.03, "{mode:?}: yaw {}", o.yaw());
        // Rolling, not spinning: the tires turn at about the ground speed.
        for &w in &o.wheel_speed {
            assert!(
                (w - o.forward_speed()).abs() < 0.1 * top,
                "{mode:?}: {:?}",
                o.wheel_speed
            );
        }
    }
}

#[test]
fn it_reverses() {
    let mut s = sim(SteerMode::Skid);
    let o = run(&mut s, Action::drive(-0.5, 0.0), 2.0);
    assert!(
        o.forward_speed() < -0.4 * s.config().drive.max_speed,
        "{}",
        o.forward_speed()
    );
}

#[test]
fn every_mode_turns_right_on_a_right_steer() {
    let mut yaw_rates = Vec::new();
    for mode in SteerMode::ALL {
        let mut s = sim(mode);
        // Short enough that the heading does not wrap past half a turn.
        let o = run(&mut s, Action::drive(0.5, 1.0), 1.0);
        // Turning right: yaw grows, and the angular velocity about +Y is negative.
        assert!(o.yaw() > 0.3, "{mode:?}: yaw {}", o.yaw());
        assert!(
            o.angular_velocity[1] < -0.1,
            "{mode:?}: {:?}",
            o.angular_velocity
        );
        assert!(!o.rolled_over());
        if mode.steers() {
            assert!(o.steer_angle[0] > 0.3, "{mode:?}: {:?}", o.steer_angle);
        } else {
            assert!(
                o.steer_angle.iter().all(|a| a.abs() < 0.01),
                "{:?}",
                o.steer_angle
            );
        }
        yaw_rates.push(-o.angular_velocity[1]);
    }
    // Four-wheel steer turns tighter than front steer at the same lock.
    assert!(yaw_rates[2] > yaw_rates[1], "{yaw_rates:?}");
}

#[test]
fn skid_steer_spins_on_the_spot() {
    let mut s = sim(SteerMode::Skid);
    let start = s.observe().position;
    let o = run(&mut s, Action::drive(0.0, -1.0), 1.0);
    assert!(o.yaw() < -0.5, "{}", o.yaw());
    assert!(o.angular_velocity[1] > 1.0, "{:?}", o.angular_velocity);
    let moved = ((o.position[0] - start[0]).powi(2) + (o.position[2] - start[2]).powi(2)).sqrt();
    assert!(moved < 0.25, "{moved} m");
}

#[test]
fn skid_turns_at_the_same_rate_whichever_way_it_faces() {
    // Rapier's multibody contacts once made grip depend on the heading
    // (docs/DECISIONS.md, R2): the turn rate across a whole circle.
    let mut s = sim(SteerMode::Skid);
    run(&mut s, Action::drive(0.5, 1.0), 1.0);
    let mut rates = Vec::new();
    for _ in 0..16 {
        let o = run(&mut s, Action::drive(0.5, 1.0), 0.25);
        rates.push(-o.angular_velocity[1]);
    }
    let lo = rates.iter().cloned().fold(f32::MAX, f32::min);
    let hi = rates.iter().cloned().fold(f32::MIN, f32::max);
    assert!(lo > 0.8 * hi, "{rates:?}");
}

#[test]
fn letting_go_stops_it() {
    let mut s = sim(SteerMode::Skid);
    run(&mut s, Action::drive(1.0, 0.0), 2.5);
    let before = s.observe();
    let o = run(&mut s, Action::default(), 1.5);
    assert!(o.forward_speed().abs() < 0.02, "{}", o.forward_speed());
    let travelled = before.position[2] - o.position[2];
    // From full speed, under the controller's ramp: about half a ramp time
    // at full speed, plus some.
    assert!(travelled < 1.0, "{travelled} m");
}

#[test]
fn it_climbs_a_square_ledge_of_half_its_wheel() {
    // The 8 cm ledge is straight ahead of x = -1.6.
    let mut s = sim(SteerMode::Skid);
    s.place(-1.6, -5.5, 0.0);
    let o = run(&mut s, Action::drive(0.6, 0.0), 5.0);
    assert!(o.position[2] < -9.0, "stuck at {:?}", o.position);
    assert!(o.position[1] > 0.08 + 0.2, "not on top: {:?}", o.position);
}

#[test]
fn reported_velocity_matches_its_motion() {
    let mut s = sim(SteerMode::Front);
    run(&mut s, Action::drive(0.8, 0.4), 1.5);
    let a = s.observe();
    let b = s.step_n(Action::drive(0.8, 0.4), 1);
    let dt = s.config().dt();
    for i in 0..3 {
        let fd = (b.position[i] - a.position[i]) / dt;
        let reported = 0.5 * (a.linear_velocity[i] + b.linear_velocity[i]);
        assert!((fd - reported).abs() < 0.03, "axis {i}: {fd} vs {reported}");
    }
}

#[test]
fn it_never_rolls_over_on_flat_ground_under_any_input() {
    // A few seconds of the worst a driver could do: full lock, flip-flopping.
    for mode in SteerMode::ALL {
        let mut s = sim(mode);
        for k in 0..8 {
            let sign = if k % 2 == 0 { 1.0 } else { -1.0 };
            let o = run(&mut s, Action::drive(1.0, sign), 0.6);
            assert!(!o.rolled_over(), "{mode:?} at {}", o.time);
            assert!(o.position.iter().all(|x| x.is_finite()));
        }
    }
}

/// The real Rover drives into a vertical wall and climbs it: the front
/// tyres grip the face, the rears push them into it (and the weight moving
/// onto the rears as it tips gives them the grip to), until it stands on
/// its tail and goes over backward. The sim must do the same, on its
/// wheels, not by snagging the chassis on the wall.
#[test]
fn it_climbs_a_vertical_wall_until_it_flips() {
    let mut s = sim(SteerMode::Skid);
    let cfg = s.config().clone();
    let front = 0.5 * cfg.wheels.wheelbase + cfg.wheels.radius;
    // From a standstill, the front tyres 2 cm off the face, at a crawl.
    s.place(
        rv_sim::pad::WALL[0],
        rv_sim::pad::WALL[1] + front + 0.02,
        0.0,
    );
    let mut highest: f32 = 0.0;
    let mut flipped_at = None;
    for k in 0..(8.0 * cfg.sim.physics_hz as f32 / 12.0) as usize {
        let o = s.step_n(Action::drive(0.3, 0.0), 12);
        if o.rolled_over() {
            flipped_at.get_or_insert(o.time);
            continue;
        }
        let p = s.pose();
        let front_y = p.wheels[0].position[1].min(p.wheels[1].position[1]);
        if o.wheel_contact[0] && o.wheel_contact[1] {
            highest = highest.max(front_y);
        }
        // Climbing on its tyres: nothing else touches the wall on the way up.
        assert!(!o.belly_contact, "the chassis touched at step {k}: {o:?}");
    }
    // Up the face until it stands on its rear wheels (front axle a wheelbase
    // above the rear's), then over.
    assert!(highest > 0.85, "front tyres climbed to {highest:.2} m");
    let t = flipped_at.expect("it never went over");
    let o = s.observe();
    assert!(
        o.tilt() > 2.5,
        "it ended at tilt {:.2}, not on its roof",
        o.tilt()
    );
    assert!(t < 6.0, "went over only at {t:.1} s");
}

#[test]
fn parked_on_a_slope_it_stays() {
    // On the forest's trail, 20% down: a speed loop alone lets it creep.
    use rv_sim::Level;
    let mut sim = Sim::in_level(Config::default(), Level::Workshop);
    sim.place(41.0, -39.0, 0.31);
    let a = sim.step_n(Action::default(), 2 * 240);
    assert!(a.tilt() > 0.12, "not much of a slope: {a:?}");
    let b = sim.step_n(Action::default(), 10 * 240);
    let moved = (b.position[0] - a.position[0]).hypot(b.position[2] - a.position[2]);
    assert!(moved < 0.01, "crept {moved} m in 10 s");
    // And drives off when asked.
    let c = sim.step_n(Action::drive(0.5, 0.0), 240);
    assert!(c.forward_speed() > 0.6, "{c:?}");
}
