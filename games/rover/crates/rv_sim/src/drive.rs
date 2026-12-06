//! From the driver's two inputs to four wheel commands: what Rover's motor
//! controller would do. Pure functions, no physics.

use crate::config::{Config, SteerMode};

/// Wheel order everywhere in this crate.
pub const FRONT_LEFT: usize = 0;
pub const FRONT_RIGHT: usize = 1;
pub const REAR_LEFT: usize = 2;
pub const REAR_RIGHT: usize = 3;
pub const WHEEL_NAMES: [&str; 4] = ["front_left", "front_right", "rear_left", "rear_right"];

/// Whether a wheel is on the left side.
pub fn is_left(wheel: usize) -> bool {
    wheel.is_multiple_of(2)
}

/// Whether a wheel is on the front axle.
pub fn is_front(wheel: usize) -> bool {
    wheel < 2
}

/// What the rover is told to do for the next step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    /// The driver's inputs, each in -1..=1: forward speed and turn (positive
    /// turns right), mixed by the config's steering mode.
    Drive { throttle: f32, steer: f32 },
    /// Each wheel's own command (a policy may want this): surface speed as
    /// a share of `drive.max_speed` in -1..=1, and steering angle as a share
    /// of `steering.max_angle` (ignored in skid mode).
    Wheels { speed: [f32; 4], steer: [f32; 4] },
}

impl Default for Action {
    fn default() -> Self {
        Action::Drive {
            throttle: 0.0,
            steer: 0.0,
        }
    }
}

impl Action {
    pub fn drive(throttle: f32, steer: f32) -> Self {
        Action::Drive { throttle, steer }
    }
}

/// Four wheels' targets: surface speed, m/s (positive forward), and
/// steering angle, rad (positive turns the wheel's front to the right).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WheelTargets {
    pub speed: [f32; 4],
    pub angle: [f32; 4],
}

fn clamp1(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

/// The wheel targets an action asks for, under `mode`.
pub fn mix(cfg: &Config, mode: SteerMode, action: Action) -> WheelTargets {
    let vmax = cfg.drive.max_speed;
    let max_angle = cfg.steering.max_angle;
    match action {
        Action::Wheels { speed, steer } => WheelTargets {
            speed: speed.map(|s| clamp1(s) * vmax),
            angle: if mode.steers() {
                steer.map(|a| clamp1(a) * max_angle)
            } else {
                [0.0; 4]
            },
        },
        Action::Drive { throttle, steer } => {
            let (t, s) = (clamp1(throttle), clamp1(steer));
            match mode {
                SteerMode::Skid => skid(t, s, cfg.steering.skid_turn_share, vmax),
                SteerMode::Front | SteerMode::FourWheel => {
                    steered(cfg, mode == SteerMode::FourWheel, t * vmax, s * max_angle)
                }
            }
        }
    }
}

/// Skid steer: the turn adds to one side and takes from the other; if a side
/// would pass full speed both are scaled back together, so the turn's share
/// is kept.
fn skid(throttle: f32, steer: f32, share: f32, vmax: f32) -> WheelTargets {
    let turn = steer * share;
    let mut left = throttle + turn;
    let mut right = throttle - turn;
    let over = left.abs().max(right.abs());
    if over > 1.0 {
        left /= over;
        right /= over;
    }
    let (l, r) = (left * vmax, right * vmax);
    WheelTargets {
        speed: [l, r, l, r],
        angle: [0.0; 4],
    }
}

/// Steered wheels: each wheel points at the turn's centre and runs at a
/// speed in proportion to its distance from it (an electronic
/// differential), the fastest at `speed`.
fn steered(cfg: &Config, four: bool, speed: f32, angle: f32) -> WheelTargets {
    let l = cfg.wheels.wheelbase;
    let half_t = 0.5 * cfg.wheels.track;
    if angle.abs() < 1e-4 {
        return WheelTargets {
            speed: [speed; 4],
            angle: [0.0; 4],
        };
    }
    // The turn's centre is on the rear axle's line (front steer) or the
    // middle's (four-wheel), at signed distance `r` to the right of the
    // rover's centre line; `reach` is how far ahead of that line the front
    // axle is.
    let reach = if four { 0.5 * l } else { l };
    let r = reach / angle.tan();
    let mut speeds = [0.0f32; 4];
    let mut angles = [0.0f32; 4];
    for w in 0..4 {
        let x = if is_left(w) { -half_t } else { half_t };
        let z = if is_front(w) {
            reach
        } else if four {
            -reach
        } else {
            0.0
        };
        // The wheel's offset from the centre of the turn, across and along.
        let across = r - x;
        angles[w] = (z / across).atan();
        speeds[w] = (across * across + z * z).sqrt();
    }
    let fastest = speeds.iter().cloned().fold(0.0, f32::max);
    for s in &mut speeds {
        *s = speed * *s / fastest;
    }
    WheelTargets {
        speed: speeds,
        angle: angles,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> Config {
        Config::default()
    }

    #[test]
    fn straight_is_the_same_everywhere() {
        for mode in SteerMode::ALL {
            let t = mix(&cfg(), mode, Action::drive(0.5, 0.0));
            assert_eq!(t.speed, [0.5 * cfg().drive.max_speed; 4], "{mode:?}");
            assert_eq!(t.angle, [0.0; 4]);
        }
    }

    #[test]
    fn skid_turns_right_by_slowing_the_right_side() {
        let t = mix(&cfg(), SteerMode::Skid, Action::drive(0.5, 0.5));
        assert!(t.speed[FRONT_LEFT] > t.speed[FRONT_RIGHT]);
        assert_eq!(t.speed[FRONT_LEFT], t.speed[REAR_LEFT]);
        // Full throttle and full steer: nothing past full speed.
        let t = mix(&cfg(), SteerMode::Skid, Action::drive(1.0, 1.0));
        assert!(
            t.speed
                .iter()
                .all(|s| s.abs() <= cfg().drive.max_speed + 1e-6)
        );
        // On the spot.
        let t = mix(&cfg(), SteerMode::Skid, Action::drive(0.0, 1.0));
        assert_eq!(t.speed[FRONT_LEFT], -t.speed[FRONT_RIGHT]);
    }

    #[test]
    fn ackermann_turns_the_inner_wheel_more() {
        let t = mix(&cfg(), SteerMode::Front, Action::drive(1.0, 0.6));
        // Turning right: the right front is the inner wheel.
        assert!(t.angle[FRONT_RIGHT] > t.angle[FRONT_LEFT]);
        assert!(t.angle[FRONT_LEFT] > 0.0);
        assert_eq!(t.angle[REAR_LEFT], 0.0);
        // The outer front wheel runs fastest, the inner rear slowest.
        let fastest = t.speed.iter().cloned().fold(0.0, f32::max);
        assert_eq!(t.speed[FRONT_LEFT], fastest);
        assert!(t.speed[REAR_RIGHT] < t.speed[FRONT_RIGHT]);
    }

    #[test]
    fn four_wheel_steer_mirrors_front_and_rear() {
        let t = mix(&cfg(), SteerMode::FourWheel, Action::drive(1.0, -0.5));
        assert!((t.angle[FRONT_LEFT] + t.angle[REAR_LEFT]).abs() < 1e-6);
        assert!(t.angle[FRONT_LEFT] < 0.0);
        assert!((t.speed[FRONT_LEFT] - t.speed[REAR_LEFT]).abs() < 1e-6);
    }

    #[test]
    fn nonsense_inputs_stop_the_rover() {
        let t = mix(&cfg(), SteerMode::Front, Action::drive(f32::NAN, 7.0));
        assert_eq!(t.speed, [0.0; 4]);
        let t = mix(
            &cfg(),
            SteerMode::Skid,
            Action::Wheels {
                speed: [2.0, -2.0, 0.0, 0.0],
                steer: [1.0; 4],
            },
        );
        assert_eq!(t.speed[0], cfg().drive.max_speed);
        assert_eq!(t.angle, [0.0; 4], "skid mode has no steering");
    }
}
