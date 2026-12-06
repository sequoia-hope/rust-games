//! What the rover senses after a step: the headless simulation's output,
//! and a policy's input.

/// Rover's state, as its sensors (or a perfect estimator) would report it.
/// World frame: +Y up; the rover's own frame: +X right, +Y up, -Z forward.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Observation {
    /// Seconds since the start.
    pub time: f32,
    /// The chassis's centre, m.
    pub position: [f32; 3],
    /// The chassis's rotation, (x, y, z, w).
    pub rotation: [f32; 4],
    /// m/s and rad/s, world frame.
    pub linear_velocity: [f32; 3],
    pub angular_velocity: [f32; 3],
    /// The linear velocity in the rover's frame (forward is -Z).
    pub local_velocity: [f32; 3],
    /// Each wheel's spin, rad/s (positive rolls forward), and its surface
    /// speed, m/s. Wheel order: front left, front right, rear left, rear right.
    pub wheel_rate: [f32; 4],
    pub wheel_speed: [f32; 4],
    /// The motor controller's current speed target, m/s at the tire.
    pub wheel_target: [f32; 4],
    /// Steering angles, rad (positive turns right).
    pub steer_angle: [f32; 4],
    /// Suspension compression from full droop, m (0 to `suspension.travel`).
    pub suspension: [f32; 4],
    /// Whether each tire touches anything, and the contact force, N.
    pub wheel_contact: [bool; 4],
    pub wheel_load: [f32; 4],
    /// Whether the chassis itself touches anything (high-centred).
    pub belly_contact: bool,
}

impl Observation {
    /// Forward speed, m/s (negative when reversing).
    pub fn forward_speed(&self) -> f32 {
        -self.local_velocity[2]
    }

    /// Heading, rad: 0 facing -Z, positive turned right.
    pub fn yaw(&self) -> f32 {
        let [x, y, z, w] = self.rotation;
        // The rover's forward (-Z) in the world.
        let fx = -(2.0 * (x * z + w * y));
        let fz = -(1.0 - 2.0 * (x * x + y * y));
        fx.atan2(-fz)
    }

    /// The chassis's tilt from upright, rad.
    pub fn tilt(&self) -> f32 {
        let [x, _, z, _] = self.rotation;
        // The rover's up's Y component is 1 - 2(x² + z²).
        (1.0 - 2.0 * (x * x + z * z)).clamp(-1.0, 1.0).acos()
    }

    /// Whether it is on its side or roof.
    pub fn rolled_over(&self) -> bool {
        self.tilt() > 1.2
    }

    /// The observation as a flat vector, in [`Observation::NAMES`]' order.
    pub fn to_vec(&self) -> Vec<f32> {
        let mut v = Vec::with_capacity(Self::LEN);
        v.push(self.time);
        v.extend(self.position);
        v.extend(self.rotation);
        v.extend(self.linear_velocity);
        v.extend(self.angular_velocity);
        v.extend(self.local_velocity);
        v.extend(self.wheel_rate);
        v.extend(self.wheel_speed);
        v.extend(self.wheel_target);
        v.extend(self.steer_angle);
        v.extend(self.suspension);
        v.extend(self.wheel_contact.map(|b| b as u8 as f32));
        v.extend(self.wheel_load);
        v.push(self.belly_contact as u8 as f32);
        v
    }

    pub const LEN: usize = 1 + 3 + 4 + 3 + 3 + 3 + 4 * 7 + 1;

    /// The name of each entry of [`Observation::to_vec`].
    pub fn names() -> Vec<String> {
        let mut n: Vec<String> = vec!["time".into()];
        for (field, parts) in [
            ("position", &["x", "y", "z"][..]),
            ("rotation", &["x", "y", "z", "w"]),
            ("linear_velocity", &["x", "y", "z"]),
            ("angular_velocity", &["x", "y", "z"]),
            ("local_velocity", &["x", "y", "z"]),
        ] {
            n.extend(parts.iter().map(|p| format!("{field}.{p}")));
        }
        for field in [
            "wheel_rate",
            "wheel_speed",
            "wheel_target",
            "steer_angle",
            "suspension",
            "wheel_contact",
            "wheel_load",
        ] {
            n.extend(
                crate::drive::WHEEL_NAMES
                    .iter()
                    .map(|w| format!("{field}.{w}")),
            );
        }
        n.push("belly_contact".into());
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_vector_and_its_names_line_up() {
        let o = Observation::default();
        assert_eq!(o.to_vec().len(), Observation::LEN);
        assert_eq!(Observation::names().len(), Observation::LEN);
    }

    #[test]
    fn yaw_and_tilt_of_simple_rotations() {
        let mut o = Observation {
            rotation: [0.0, 0.0, 0.0, 1.0],
            ..Default::default()
        };
        assert!(o.yaw().abs() < 1e-6 && o.tilt().abs() < 1e-3);
        // A right turn is a negative rotation about +Y.
        let a: f32 = -0.4;
        o.rotation = [0.0, (a / 2.0).sin(), 0.0, (a / 2.0).cos()];
        assert!((o.yaw() - 0.4).abs() < 1e-5, "{}", o.yaw());
        // On its side.
        let a = std::f32::consts::FRAC_PI_2;
        o.rotation = [0.0, 0.0, (a / 2.0).sin(), (a / 2.0).cos()];
        assert!(o.rolled_over());
    }
}
