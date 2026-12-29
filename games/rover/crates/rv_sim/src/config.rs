//! Rover's numbers, from `assets/rover.toml`: every dimension, mass, spring,
//! motor and tire figure of the vehicle model. The file is embedded as the
//! default; [`Config::from_toml`] reads another.

use serde::{Deserialize, Serialize};

/// The default config, `games/rover/assets/rover.toml`.
pub const DEFAULT_TOML: &str = include_str!("../../../assets/rover.toml");

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub sim: SimConfig,
    pub chassis: Chassis,
    pub wheels: Wheels,
    pub suspension: Suspension,
    pub drive: Drive,
    pub steering: Steering,
    pub tire: Tire,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SimConfig {
    pub physics_hz: u32,
    pub solver_iterations: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chassis {
    pub half_extents: [f32; 3],
    pub mass: f32,
    pub com_offset: [f32; 3],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wheels {
    pub radius: f32,
    pub width: f32,
    pub mass: f32,
    pub wheelbase: f32,
    pub track: f32,
    pub mount_drop: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Suspension {
    pub travel: f32,
    pub stiffness: f32,
    pub damping: f32,
    pub preload: f32,
    pub upright_mass: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Drive {
    pub max_torque: f32,
    pub max_speed: f32,
    pub speed_gain: f32,
    pub hold_gain: f32,
    pub hold_speed: f32,
    pub ramp_time: f32,
    pub armature: f32,
}

/// How throttle and steer become wheel commands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SteerMode {
    /// Left and right sides at different speeds; no wheel turns.
    #[default]
    Skid,
    /// The front wheels steer (Ackermann geometry, speeds by radius).
    Front,
    /// Front and rear steer opposite ways about the middle.
    FourWheel,
}

impl SteerMode {
    pub const ALL: [SteerMode; 3] = [SteerMode::Skid, SteerMode::Front, SteerMode::FourWheel];

    pub fn name(self) -> &'static str {
        match self {
            SteerMode::Skid => "skid",
            SteerMode::Front => "front",
            SteerMode::FourWheel => "four_wheel",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.name() == s)
    }

    /// The next mode, for a toggle key.
    pub fn next(self) -> Self {
        match self {
            SteerMode::Skid => SteerMode::Front,
            SteerMode::Front => SteerMode::FourWheel,
            SteerMode::FourWheel => SteerMode::Skid,
        }
    }

    /// Whether the wheels have steering knuckles.
    pub fn steers(self) -> bool {
        self != SteerMode::Skid
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Steering {
    pub mode: SteerMode,
    pub max_angle: f32,
    pub servo_stiffness: f32,
    pub servo_damping: f32,
    pub servo_max_torque: f32,
    pub skid_turn_share: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tire {
    pub friction: f32,
    pub edge_radius: f32,
}

/// A config that cannot be used, and why.
#[derive(Debug)]
pub struct ConfigError(pub String);

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ConfigError {}

impl Default for Config {
    fn default() -> Self {
        Self::from_toml(DEFAULT_TOML).expect("assets/rover.toml is valid")
    }
}

impl Config {
    /// Parses and checks a config.
    pub fn from_toml(text: &str) -> Result<Self, ConfigError> {
        let c: Config = toml::from_str(text).map_err(|e| ConfigError(e.to_string()))?;
        c.validate()?;
        Ok(c)
    }

    pub fn to_toml(&self) -> String {
        toml::to_string(self).expect("a config serializes")
    }

    /// The physics step, s.
    pub fn dt(&self) -> f32 {
        1.0 / self.sim.physics_hz as f32
    }

    /// Mass of everything, kg.
    pub fn total_mass(&self) -> f32 {
        self.chassis.mass + 4.0 * (self.wheels.mass + self.suspension.upright_mass)
    }

    /// The suspension's coordinate at rest on flat ground: 0 is full bump
    /// (the wheel as high as it goes), `-travel` full droop.
    pub fn static_suspension(&self) -> f32 {
        let load = self.chassis.mass * 9.81 / 4.0;
        let s = &self.suspension;
        let sag_from_droop = ((load - s.preload) / s.stiffness).max(0.0);
        (-s.travel + sag_from_droop).min(0.0)
    }

    /// Wheel surface speed to the wheel's angular speed.
    pub fn max_wheel_rate(&self) -> f32 {
        self.drive.max_speed / self.wheels.radius
    }

    fn validate(&self) -> Result<(), ConfigError> {
        let mut bad = Vec::new();
        let mut positive = |name: &str, v: f32| {
            if !(v > 0.0 && v.is_finite()) {
                bad.push(format!("{name} must be positive (is {v})"));
            }
        };
        positive("sim.physics_hz", self.sim.physics_hz as f32);
        positive("sim.solver_iterations", self.sim.solver_iterations as f32);
        for (i, h) in self.chassis.half_extents.iter().enumerate() {
            positive(&format!("chassis.half_extents[{i}]"), *h);
        }
        positive("chassis.mass", self.chassis.mass);
        positive("wheels.radius", self.wheels.radius);
        positive("wheels.width", self.wheels.width);
        positive("wheels.mass", self.wheels.mass);
        positive("wheels.wheelbase", self.wheels.wheelbase);
        positive("wheels.track", self.wheels.track);
        positive("suspension.travel", self.suspension.travel);
        positive("suspension.stiffness", self.suspension.stiffness);
        positive("suspension.upright_mass", self.suspension.upright_mass);
        positive("drive.max_torque", self.drive.max_torque);
        positive("drive.max_speed", self.drive.max_speed);
        positive("drive.speed_gain", self.drive.speed_gain);
        positive("drive.ramp_time", self.drive.ramp_time);
        positive("drive.hold_speed", self.drive.hold_speed);
        positive("drive.armature", self.drive.armature);
        positive("steering.max_angle", self.steering.max_angle);
        positive("steering.servo_stiffness", self.steering.servo_stiffness);
        positive("steering.servo_max_torque", self.steering.servo_max_torque);
        positive("tire.friction", self.tire.friction);
        if !(self.drive.hold_gain >= 0.0 && self.drive.hold_gain.is_finite()) {
            bad.push("drive.hold_gain must be zero (off) or more".into());
        }
        if self.tire.edge_radius * 2.0 >= self.wheels.width
            || self.tire.edge_radius >= self.wheels.radius
        {
            bad.push("tire.edge_radius must be under half the wheel's width and its radius".into());
        }
        if self.wheels.track * 0.5 - self.wheels.width * 0.5 < self.chassis.half_extents[0] {
            bad.push("the wheels overlap the chassis: widen wheels.track".into());
        }
        if bad.is_empty() {
            Ok(())
        } else {
            Err(ConfigError(bad.join("; ")))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_parses_and_round_trips() {
        let c = Config::default();
        assert_eq!(Config::from_toml(&c.to_toml()).unwrap(), c);
    }

    #[test]
    fn the_rover_sits_inside_its_travel() {
        let c = Config::default();
        let s = c.static_suspension();
        assert!(s > -c.suspension.travel + 0.02, "{s}: on the droop stop");
        assert!(s < -0.02, "{s}: on the bump stop");
    }

    #[test]
    fn a_bad_config_says_what_is_wrong() {
        let text = DEFAULT_TOML.replace("radius = 0.17", "radius = -1.0");
        let e = Config::from_toml(&text).unwrap_err();
        assert!(e.0.contains("wheels.radius"), "{e}");
        let e = Config::from_toml("[sim]\nphysics_hz = 10").unwrap_err();
        assert!(e.0.contains("missing"), "{e}");
    }
}
