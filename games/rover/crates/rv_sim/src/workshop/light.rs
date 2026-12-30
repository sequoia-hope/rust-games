//! The workshop's light: where the lamps and the sun are, and how much of
//! them reaches every corner of the level's mesh.
//!
//! Tracing that takes many rays, far too many for a headset, so it is
//! done ahead: `cargo run --release -p rv_sim --example bake` writes
//! `light.bin`, which is built in. A test fails when the level has changed
//! and the file has not.

use super::land;
use super::mesh::LevelMesh;

/// What a lamp hangs in: the rooms draw its stand or shade by this.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fixture {
    /// The shop's high-bay shades.
    Bay,
    /// Over the sign, outside.
    Barn,
    /// On the bench.
    Desk,
    Floor,
    Table,
    /// One of the string's.
    String,
    /// The wood stove's fire.
    Stove,
}

#[derive(Clone, Copy, Debug)]
pub struct Lamp {
    pub at: [f32; 3],
    /// What it gives a surface facing it 1 m away, linear.
    pub color: [f32; 3],
    pub fixture: Fixture,
}

const BAY: [f32; 3] = [2.3, 1.95, 1.45];
const BULB: [f32; 3] = [1.25, 0.8, 0.4];

pub fn lamps() -> Vec<Lamp> {
    use Fixture::*;
    let l = |at, color, fixture| Lamp { at, color, fixture };
    vec![
        l([-2.7, 2.72, 2.4], BAY, Bay),
        l([1.9, 2.72, 2.4], BAY, Bay),
        l([-2.7, 2.72, 6.6], BAY, Bay),
        l([1.9, 2.72, 6.6], BAY, Bay),
        l([-4.595, 1.31, 5.3], [0.42, 0.33, 0.2], Desk),
        l([-2.5, 3.6, -0.7], [0.5, 0.36, 0.2], Barn),
        l([-0.3, 3.6, -0.7], [0.5, 0.36, 0.2], Barn),
        l([-0.05, 1.5, 13.5], [2.7, 1.72, 0.82], Floor),
        l([-3.05, 0.87, 13.45], [1.5, 0.92, 0.42], Table),
        l([-3.85, 0.46, 12.9], [2.3, 0.95, 0.27], Stove),
        l([-4.5, 2.45, 9.5], BULB, String),
        l([-1.6, 2.45, 13.6], BULB, String),
        l([1.4, 2.45, 9.5], BULB, String),
        l([4.5, 2.45, 13.4], BULB, String),
    ]
}

/// Toward the sun (not a unit vector): over the back left corner of the
/// building, so it comes in at the shop's left windows.
pub const SUN: [f32; 3] = [-30.0, 42.0, 25.0];

/// The light at a point, or on a corner of the mesh.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Light {
    /// From lamps, and everything's bounce, linear.
    pub lamps: [f32; 3],
    /// How much of the sky it sees, 0 to 1: with the door shut, and open.
    pub sky: [f32; 2],
    /// How much of the sun.
    pub sun: f32,
}

/// The brightest lamp light kept.
const TOP: f32 = 4.0;

impl Light {
    /// Out in the open, by day.
    pub const DAY: Light = Light {
        lamps: [0.0; 3],
        sky: [1.0; 2],
        sun: 1.0,
    };

    /// Six bytes; square roots, so the dark end keeps its steps.
    pub fn encode(&self) -> [u8; 6] {
        let e = |x: f32| (x.clamp(0.0, 1.0).sqrt() * 255.0).round() as u8;
        let [r, g, b] = self.lamps.map(|x| e(x / TOP));
        [r, g, b, e(self.sky[0]), e(self.sky[1]), e(self.sun)]
    }

    pub fn decode(b: [u8; 6]) -> Light {
        let d = |x: u8| {
            let v = x as f32 / 255.0;
            v * v
        };
        Light {
            lamps: [d(b[0]) * TOP, d(b[1]) * TOP, d(b[2]) * TOP],
            sky: [d(b[3]), d(b[4])],
            sun: d(b[5]),
        }
    }

    /// The sky it sees with the door `open` 0 to 1.
    pub fn sky_at(&self, open: f32) -> f32 {
        self.sky[0] + (self.sky[1] - self.sky[0]) * open
    }

    fn mix(a: Light, b: Light, t: f32) -> Light {
        let m = |x: f32, y: f32| x + (y - x) * t;
        Light {
            lamps: [0, 1, 2].map(|k| m(a.lamps[k], b.lamps[k])),
            sky: [m(a.sky[0], b.sky[0]), m(a.sky[1], b.sky[1])],
            sun: m(a.sun, b.sun),
        }
    }
}

/// The probes: light in the air Rover moves through, at its height, for
/// lighting Rover itself and the trees. Round the building they are on a
/// grid every half metre; out on the hillside, every two.
pub const PROBE_STEP: f32 = 0.5;
pub const PROBE_HEIGHT: f32 = 0.45;
pub const PROBES: [usize; 2] = [
    (2.0 * super::YARD_HALF / PROBE_STEP) as usize + 1,
    ((super::YARD_Z[1] - super::YARD_Z[0]) / PROBE_STEP) as usize + 1,
];
pub const FAR_STEP: f32 = 2.0;
pub const FAR: [usize; 2] = [(land::NX - 1) / 2 + 1, (land::NZ - 1) / 2 + 1];

/// Where probe (ix, iz) is.
pub fn probe_at(ix: usize, iz: usize) -> [f32; 3] {
    let x = -super::YARD_HALF + ix as f32 * PROBE_STEP;
    let z = super::YARD_Z[0] + iz as f32 * PROBE_STEP;
    [x, super::floor(x, z) + PROBE_HEIGHT, z]
}

/// Where the hillside's probe (ix, iz) is.
pub fn far_at(ix: usize, iz: usize) -> [f32; 3] {
    let x = land::X[0] + ix as f32 * FAR_STEP;
    let z = land::Z[0] + iz as f32 * FAR_STEP;
    [x, super::floor(x, z) + PROBE_HEIGHT, z]
}

static BAKED: &[u8] = include_bytes!("light.bin");
/// The file's head: the mesh's fingerprint and its corner count.
pub const HEAD: usize = 16;

/// The mesh's corners' light, if the file is this mesh's.
pub fn baked(m: &LevelMesh) -> Option<&'static [u8]> {
    let head = BAKED.get(..HEAD)?;
    let n = u64::from_le_bytes(head[8..].try_into().ok()?) as usize;
    (n == m.verts.len() && BAKED.len() == HEAD + 6 * (n + probes()))
        .then(|| &BAKED[HEAD..HEAD + 6 * n])
}

/// The fingerprint of the mesh the file was made for.
pub fn baked_for() -> Option<u64> {
    Some(u64::from_le_bytes(BAKED.get(..8)?.try_into().ok()?))
}

/// How many probes the file ends with: the near grid, then the far one.
fn probes() -> usize {
    PROBES[0] * PROBES[1] + FAR[0] * FAR[1]
}

/// The light in the air at (x, z), at Rover's height.
pub fn probe(x: f32, z: f32) -> Light {
    let Some(from) = BAKED.len().checked_sub(6 * probes()) else {
        return Light::DAY;
    };
    // One grid's light at (u, w) cells into it.
    let read = |from: usize, n: [usize; 2], u: f32, w: f32| {
        let at = |ix: usize, iz: usize| {
            let i = from + 6 * (iz * n[0] + ix);
            Light::decode(BAKED[i..i + 6].try_into().expect("six bytes"))
        };
        let grid = |v: f32, n: usize| {
            let v = v.clamp(0.0, (n - 1) as f32 - 1e-3);
            (v as usize, v.fract())
        };
        let ((ix, fx), (iz, fz)) = (grid(u, n[0]), grid(w, n[1]));
        Light::mix(
            Light::mix(at(ix, iz), at(ix + 1, iz), fx),
            Light::mix(at(ix, iz + 1), at(ix + 1, iz + 1), fx),
            fz,
        )
    };
    let near = x.abs() <= super::YARD_HALF && (super::YARD_Z[0]..=super::YARD_Z[1]).contains(&z);
    if near {
        read(
            from,
            PROBES,
            (x + super::YARD_HALF) / PROBE_STEP,
            (z - super::YARD_Z[0]) / PROBE_STEP,
        )
    } else {
        read(
            from + 6 * PROBES[0] * PROBES[1],
            FAR,
            (x - land::X[0]) / FAR_STEP,
            (z - land::Z[0]) / FAR_STEP,
        )
    }
}
