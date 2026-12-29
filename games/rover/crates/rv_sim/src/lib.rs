//! Rover's simulation: the robot as a Rapier multibody on the test pad
//! or in the workshop, deterministic and independent of any renderer, so the same code drives
//! the game and a headless, faster-than-real-time environment.
//!
//! ```no_run
//! use rv_sim::{Action, Config, Sim};
//! let mut sim = Sim::new(Config::default());
//! let obs = sim.step_n(Action::drive(0.5, 0.0), 24); // 0.1 s at 240 Hz
//! println!("{} m/s", obs.forward_speed());
//! ```
//!
//! The rules: no engine, clock, threads or ambient randomness here (deps.toml
//! enforces the dependency half); a fixed timestep and fixed solver
//! iterations; the same actions from the same start give the same bits.

pub mod config;
pub mod drive;
pub mod level;
pub mod obs;
pub mod pad;
pub mod parts;
pub mod sim;
pub mod workshop;

pub use config::{Config, SteerMode};
pub use drive::{Action, WHEEL_NAMES};
pub use level::{Level, SPOTS, Spot, spot_named};
pub use obs::Observation;
pub use pad::Surface;
pub use sim::{BodyPose, RoverPose, Sim, StaticMesh};
