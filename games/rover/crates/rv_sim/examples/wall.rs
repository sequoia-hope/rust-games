//! Drive square into the test pad's wall at full throttle and print what
//! happens: pitch, the front axle's height, which wheels touch, wheel slip.
//!
//! ```sh
//! cargo run --release -p rv_sim --example wall [-- path/to/rover.toml]
//! ```

use rv_sim::{Action, Config, Sim, pad};

fn main() {
    let cfg = match std::env::args().nth(1) {
        Some(path) => Config::from_toml(&std::fs::read_to_string(&path).unwrap()).unwrap(),
        None => Config::default(),
    };
    let hz = cfg.sim.physics_hz as usize;
    let throttle: f32 = std::env::var("THROTTLE").map_or(1.0, |v| v.parse().unwrap());
    // GAP: metres from the front tyres to the wall at the start.
    let gap: f32 = std::env::var("GAP").map_or(1.5, |v| v.parse().unwrap());
    let front = 0.5 * cfg.wheels.wheelbase + cfg.wheels.radius;
    let mut s = Sim::new(cfg);
    s.place(pad::WALL[0], pad::WALL[1] + front + gap, 0.0);
    for k in 0..40 {
        let o = s.step_n(Action::drive(throttle, 0.0), hz / 4);
        let q = o.rotation;
        // Pitch up: the nose's rise, from the forward axis (-Z) rotated.
        let fy = 2.0 * (q[1] * q[2] - q[3] * q[0]);
        let fwd_y = -fy;
        let pitch = fwd_y.asin().to_degrees();
        let p = s.pose();
        println!(
            "t {:5.2}  pitch {:6.1}  y {:.2} z {:.2}  front wheels y {:.2}/{:.2}  touch {:?}  rate {:?}  load {:?}{}",
            0.25 * (k + 1) as f32,
            pitch,
            o.position[1],
            o.position[2],
            p.wheels[0].position[1],
            p.wheels[1].position[1],
            o.wheel_contact.map(|c| c as u8),
            o.wheel_speed.map(|x| (x * 100.0).round() / 100.0),
            o.wheel_load.map(|x| x.round()),
            if o.rolled_over() { "  ROLLED" } else { "" }
        );
    }
}
