//! The places Rover can be: the workshop, its yard and the forest round
//! them (where the game starts), and the test pad. Each is fixed geometry; a [`crate::Sim`] is in
//! one of them.

use crate::{pad, workshop};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Level {
    /// The test pad (milestone 1): what the vehicle model is tuned on, and
    /// what [`crate::Sim::new`] gives a headless run.
    #[default]
    Pad,
    /// The workshop, its lounge and the yard (milestone 2), and the forest
    /// hillside they stand on (milestone 3).
    Workshop,
}

impl Level {
    pub const ALL: [Level; 2] = [Level::Pad, Level::Workshop];

    /// Where Rover starts: (x, z), facing -Z.
    pub fn start(self) -> [f32; 2] {
        match self {
            Level::Pad => pad::START,
            Level::Workshop => workshop::START,
        }
    }

    /// The height of the floor or the ground at (x, z), under whatever
    /// stands on it.
    pub fn floor(self, x: f32, z: f32) -> f32 {
        match self {
            Level::Pad => 0.0,
            Level::Workshop => workshop::floor(x, z),
        }
    }
}

/// A place worth starting from.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub name: &'static str,
    pub level: Level,
    /// (x, z), and the heading: positive turns right from -Z.
    pub at: [f32; 2],
    pub yaw: f32,
    pub what: &'static str,
}

const fn spot(
    name: &'static str,
    level: Level,
    at: [f32; 2],
    yaw: f32,
    what: &'static str,
) -> Spot {
    Spot {
        name,
        level,
        at,
        yaw,
        what,
    }
}

/// Every spot, in the order the clients offer them; the game starts at the
/// first.
pub const SPOTS: [Spot; 13] = [
    spot(
        "workshop",
        Level::Workshop,
        workshop::START,
        0.0,
        "the shop floor",
    ),
    spot(
        "yard",
        Level::Workshop,
        [-1.4, -6.0],
        0.0,
        "out in the yard",
    ),
    spot(
        "lounge",
        Level::Workshop,
        // Facing the couch and the stove, down the room.
        [1.7, 11.3],
        -std::f32::consts::FRAC_PI_2,
        "the lounge behind the shop",
    ),
    spot(
        "garden",
        Level::Workshop,
        [16.2, -15.2],
        std::f32::consts::FRAC_PI_2,
        "the rock garden, round the corner from the door",
    ),
    spot(
        "road",
        Level::Workshop,
        [-29.0, -20.0],
        -0.4,
        "the dirt road down into the forest",
    ),
    spot(
        "grove",
        Level::Workshop,
        [41.0, -39.0],
        0.31,
        "the trail, at the ring of old trees",
    ),
    spot(
        "gate",
        Level::Workshop,
        [30.0, 26.0],
        std::f32::consts::PI,
        "the top of the driveway, at the highway",
    ),
    spot("start", Level::Pad, pad::START, 0.0, "the open test pad"),
    spot(
        "ramp",
        Level::Pad,
        [5.0, 1.8],
        0.0,
        "the ramp up to the deck",
    ),
    spot("ledges", Level::Pad, [0.8, -5.0], 0.0, "8 to 32 cm ledges"),
    spot(
        "rocks",
        Level::Pad,
        [3.0, 6.2],
        std::f32::consts::FRAC_PI_2,
        "the rocks",
    ),
    spot("bumps", Level::Pad, [-6.0, 1.8], 0.0, "the bump field"),
    spot(
        "wall",
        Level::Pad,
        [pad::WALL[0], pad::WALL[1] + 2.5],
        0.0,
        "the wall: drive into it and climb",
    ),
];

/// The spot called `name`.
pub fn spot_named(name: &str) -> Option<usize> {
    SPOTS.iter().position(|s| s.name == name)
}
