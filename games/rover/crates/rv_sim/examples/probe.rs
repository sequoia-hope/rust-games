//! The vehicle model's numbers, printed: how it sits, accelerates, turns,
//! stops and climbs, and how fast it steps headless. Run after changing
//! assets/rover.toml:
//!
//! ```sh
//! cargo run --release -p rv_sim --example probe [-- path/to/rover.toml]
//! ```

use rv_sim::{Action, Config, Sim, SteerMode};
use std::time::Instant;

fn main() {
    let cfg = match std::env::args().nth(1) {
        Some(path) => {
            let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
            Config::from_toml(&text).unwrap_or_else(|e| panic!("{path}: {e}"))
        }
        None => Config::default(),
    };
    let hz = cfg.sim.physics_hz as f32;
    let n = |t: f32| (t * hz) as usize;

    let mut s = Sim::new(cfg.clone());
    let o = s.step_n(Action::default(), n(2.0));
    println!("== at rest");
    println!(
        "  chassis centre {:.3} m up, tilt {:.4} rad",
        o.position[1],
        o.tilt()
    );
    println!(
        "  suspension {:?} m of {}",
        o.suspension.map(|x| (x * 1000.0).round() / 1000.0),
        cfg.suspension.travel
    );
    println!(
        "  loads {:?} N (weight {:.0} N)",
        o.wheel_load.map(|x| x.round()),
        cfg.total_mass() * 9.81
    );

    println!("== full throttle, straight (skid)");
    let mut s = Sim::new(cfg.clone());
    for k in 1..=8 {
        let o = s.step_n(Action::drive(1.0, 0.0), n(0.25));
        println!(
            "  t {:.2} s: {:.2} m/s, pitch-ish tilt {:.3}",
            0.25 * k as f32,
            o.forward_speed(),
            o.tilt()
        );
    }
    let start = s.observe().position[2];
    let o = s.step_n(Action::default(), n(2.0));
    println!(
        "  let go: stopped in {:.2} m, now {:.3} m/s",
        start - o.position[2],
        o.forward_speed()
    );

    println!("== turning, half throttle, full steer, after 3 s");
    for mode in SteerMode::ALL {
        let mut s = Sim::new(cfg.clone());
        s.set_mode(mode);
        let o = s.step_n(Action::drive(0.5, 1.0), n(3.0));
        let yaw_rate = -o.angular_velocity[1];
        let v = o.forward_speed();
        println!(
            "  {:<10} {:.2} rad/s at {:.2} m/s: radius {:.2} m, tilt {:.3}",
            mode.name(),
            yaw_rate,
            v,
            if yaw_rate.abs() > 1e-3 {
                v / yaw_rate
            } else {
                f32::INFINITY
            },
            o.tilt()
        );
    }

    println!("== ledges, square on at 0.6 throttle (skid)");
    for (i, h) in [0.08, 0.16, 0.24, 0.32].into_iter().enumerate() {
        let mut s = Sim::new(cfg.clone());
        s.place(-1.6 + 1.6 * i as f32, -5.5, 0.0);
        // Over the top if it got past the ledge's far end (z = -10.5).
        let o = s.step_n(Action::drive(0.6, 0.0), n(6.0));
        let up = o.position[2] < -10.6;
        println!(
            "  {:.0} cm: {} (z {:.2}, y {:.2})",
            h * 100.0,
            if up { "climbed" } else { "stopped" },
            o.position[2],
            o.position[1]
        );
    }

    println!("== headless speed");
    let mut s = Sim::new(cfg.clone());
    let steps = 24_000;
    let t0 = Instant::now();
    for i in 0..steps {
        let t = i as f32 / hz;
        s.step(Action::drive((t * 0.5).sin(), (t * 0.9).cos()));
    }
    let dt = t0.elapsed().as_secs_f32();
    println!(
        "  {} steps in {:.2} s: {:.0} steps/s, {:.0}x real time on one core",
        steps,
        dt,
        steps as f32 / dt,
        steps as f32 / hz / dt
    );
}
