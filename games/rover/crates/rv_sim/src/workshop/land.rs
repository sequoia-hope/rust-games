//! The country round the workshop (milestone 3): a bench cut just under a
//! ridge. The highway runs along the ridge behind the building (+Z); in
//! front (-Z) the hillside falls away under redwoods. A driveway climbs to
//! the highway, a dirt road goes down into the forest, and a trail leaves
//! the yard past the rock garden and meets the road at the bottom.
//!
//! The ground is one grid of heights, a metre a cell: the simulation's
//! height field and the picture are both it, and [`height`] reads it the way
//! its triangles lie.

use std::sync::OnceLock;

use super::{DEPTH, HALF_WIDTH, WALL, YARD};
use crate::parts::{Look, Paint, V, paint};

/// The grid's edges (x, z), and its points each way: a metre apart.
pub const X: [f32; 2] = [-76.0, 76.0];
pub const Z: [f32; 2] = [-116.0, 56.0];
pub const NX: usize = 153;
pub const NZ: usize = 173;

/// As far as Rover can go: the map's edge, and the highway's near side.
pub const EDGE_X: [f32; 2] = [-56.0, 56.0];
pub const EDGE_Z: [f32; 2] = [-96.0, 31.6];

/// The highway: its edges (z), level along the ridge at this height.
pub const HIGHWAY_Z: [f32; 2] = [33.0, 40.0];
pub const HIGHWAY: f32 = 3.4;

/// The gravel pad: an oval about (0, `PAD_Z`), its half axes.
pub const PAD_Z: f32 = -3.0;
pub const PAD: [f32; 2] = [14.5, 15.0];

/// The rock garden, just round the corner from the door: its middle and
/// half axes.
pub const GARDEN: [f32; 2] = [23.0, -15.0];
pub const GARDEN_HALF: [f32; 2] = [5.5, 6.5];

/// The ring of old trees the trail goes through.
pub const GROVE: [f32; 2] = [43.0, -45.0];

pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// A number from 0 to 1 for a cell and a purpose: the same everywhere, with
/// no arithmetic a machine could round its own way.
pub fn chance(ix: i32, iz: i32, what: u32) -> f32 {
    let mut h = (ix as u32).wrapping_mul(0x9E37_79B1)
        ^ (iz as u32).wrapping_mul(0x85EB_CA77)
        ^ what.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h >> 8) as f32 / 16_777_216.0
}

/// Smooth noise, 0 to 1, a cell a metre.
pub fn noise(x: f32, z: f32, what: u32) -> f32 {
    let (ix, iz) = (x.floor(), z.floor());
    let (fx, fz) = (smooth(x - ix), smooth(z - iz));
    let at = |dx: i32, dz: i32| chance(ix as i32 + dx, iz as i32 + dz, what);
    mix(mix(at(0, 0), at(1, 0), fx), mix(at(0, 1), at(1, 1), fx), fz)
}

/// How far outside the pad's oval (x, z) is, m (inside: negative).
pub fn off_pad(x: f32, z: f32) -> f32 {
    let r = ((x / PAD[0]).powi(2) + ((z - PAD_Z) / PAD[1]).powi(2)).sqrt();
    (r - 1.0) * PAD[0].min(PAD[1])
}

/// How far outside the levelled bench: the pad, and round the building.
fn off_bench(x: f32, z: f32) -> f32 {
    let out = HALF_WIDTH + WALL + 2.2;
    let dx = x.abs() - out;
    let dz = (-2.0 - z).max(z - (DEPTH + WALL + 2.2));
    let rect = if dx.max(dz) < 0.0 {
        dx.max(dz)
    } else {
        dx.max(0.0).hypot(dz.max(0.0))
    };
    off_pad(x, z).min(rect)
}

/// The hillside as it was before anyone built on it.
fn natural(x: f32, z: f32) -> f32 {
    let roll = 0.8 * (0.045 * x + 0.3).sin() * (0.038 * z + 1.1).cos()
        + 0.45 * (0.11 * x - 0.07 * z + 1.2).sin()
        + 0.2 * (0.23 * x + 0.19 * z).sin();
    let d = HIGHWAY_Z[0] - z;
    if d <= 0.0 {
        // The highway, and the ridge's other side.
        let e = (z - HIGHWAY_Z[1]).max(0.0);
        return HIGHWAY - 0.16 * e - 0.003 * e * e + 0.6 * roll * smooth(e / 12.0);
    }
    let f = (d - 3.0).max(0.0);
    let ridge = HIGHWAY - 0.15 * smooth(d / 3.0) - 0.07 * f - 0.0005 * f * f;
    // A gully draining down the left, and a low knoll under the rock garden.
    let middle = -50.0 + 6.0 * (0.05 * z).sin();
    let gully = -1.6 * smooth((-10.0 - z) / 25.0) * (-((x - middle) / 4.5).powi(2)).exp();
    let knoll = 0.5 * (-((x - GARDEN[0]).powi(2) + (z - GARDEN[1]).powi(2)) / 60.0).exp();
    ridge + smooth((d - 4.0) / 14.0) * (roll + gully + knoll)
}

/// The bench's own surface: level, not flat.
fn bench(x: f32, z: f32) -> f32 {
    let out = HALF_WIDTH + WALL;
    let dx = (x.abs() - out).max(0.0);
    let dz = (-WALL - super::APRON - z).max(z - DEPTH - WALL).max(0.0);
    let away = (dx.hypot(dz) / 1.5).min(1.0);
    let lumps = 0.024 * (0.9 * x + 1.3).sin() * (0.7 * z + 0.4).cos()
        + 0.012 * (1.3 * x - 1.1 * z).sin() * (0.9 * z).cos();
    YARD + away * lumps
}

/// The ground with the bench cut, before the roads.
fn cut(x: f32, z: f32) -> f32 {
    let w = 1.0 - smooth((off_bench(x, z) - 0.5) / 5.0);
    mix(natural(x, z), bench(x, z), w)
}

/// A way along the ground: its middle every half metre, the height it is
/// graded to there, half its width and how far its banks run out.
pub struct Path {
    pub points: Vec<[f32; 2]>,
    pub heights: Vec<f32>,
    pub half: f32,
    pub banks: f32,
    low: [f32; 2],
    high: [f32; 2],
}

pub const PATH_STEP: f32 = 0.5;

impl Path {
    /// Through `control`, smoothly; graded over `reach` m of its length.
    fn new(control: &[[f32; 2]], half: f32, banks: f32, reach: f32) -> Path {
        // A Catmull-Rom curve, then even steps along it.
        let n = control.len();
        let at = |k: isize| control[k.clamp(0, n as isize - 1) as usize];
        let mut fine = Vec::new();
        for k in 0..n - 1 {
            let [a, b, c, d] = [-1, 0, 1, 2].map(|o| at(k as isize + o));
            for j in 0..32 {
                let t = j as f32 / 32.0;
                let f = |i: usize| {
                    0.5 * (2.0 * b[i]
                        + (c[i] - a[i]) * t
                        + (2.0 * a[i] - 5.0 * b[i] + 4.0 * c[i] - d[i]) * t * t
                        + (3.0 * b[i] - a[i] - 3.0 * c[i] + d[i]) * t * t * t)
                };
                fine.push([f(0), f(1)]);
            }
        }
        fine.push(control[n - 1]);
        let mut points = vec![fine[0]];
        let mut owed = PATH_STEP;
        for w in fine.windows(2) {
            let (dx, dz) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
            let len = dx.hypot(dz);
            let mut done = 0.0;
            while len - done >= owed {
                done += owed;
                points.push([w[0][0] + dx * done / len, w[0][1] + dz * done / len]);
                owed = PATH_STEP;
            }
            owed -= len - done;
        }
        // Its grade: the ground under it, evened out, meeting the ground at
        // its ends.
        let raw: Vec<f32> = points.iter().map(|p| cut(p[0], p[1])).collect();
        let r = (reach / PATH_STEP) as isize;
        let mut even = raw.clone();
        for _ in 0..2 {
            let from = even.clone();
            for (i, e) in even.iter_mut().enumerate() {
                let (a, b) = (
                    (i as isize - r).max(0) as usize,
                    (i + r as usize).min(from.len() - 1),
                );
                *e = from[a..=b].iter().sum::<f32>() / (b - a + 1) as f32;
            }
        }
        let last = points.len() - 1;
        let heights = (0..=last)
            .map(|i| {
                let end = i.min(last - i) as f32 * PATH_STEP;
                mix(raw[i], even[i], smooth(end / 7.0))
            })
            .collect();
        let fold =
            |f: fn(f32, f32) -> f32, k: usize| points.iter().map(|p| p[k]).fold(points[0][k], f);
        Path {
            low: [fold(f32::min, 0), fold(f32::min, 1)],
            high: [fold(f32::max, 0), fold(f32::max, 1)],
            points,
            heights,
            half,
            banks,
        }
    }

    pub fn length(&self) -> f32 {
        (self.points.len() - 1) as f32 * PATH_STEP
    }

    /// How far (x, z) is from its middle, and the nearest point's index;
    /// `None` when farther than `within`.
    pub fn near(&self, x: f32, z: f32, within: f32) -> Option<(f32, usize)> {
        if x < self.low[0] - within
            || x > self.high[0] + within
            || z < self.low[1] - within
            || z > self.high[1] + within
        {
            return None;
        }
        let mut best = (within * within, usize::MAX);
        for (i, p) in self.points.iter().enumerate() {
            let d = (p[0] - x).powi(2) + (p[1] - z).powi(2);
            if d < best.0 {
                best = (d, i);
            }
        }
        if best.1 == usize::MAX {
            return None;
        }
        // Between that point and its neighbours, so the distance is smooth.
        let i = best.1;
        let mut d = best.0;
        for (a, b) in [
            (i.saturating_sub(1), i),
            (i, (i + 1).min(self.points.len() - 1)),
        ] {
            let (p, q) = (self.points[a], self.points[b]);
            let (ex, ez) = (q[0] - p[0], q[1] - p[1]);
            let len = ex * ex + ez * ez;
            if len > 0.0 {
                let t = (((x - p[0]) * ex + (z - p[1]) * ez) / len).clamp(0.0, 1.0);
                d = d.min((p[0] + ex * t - x).powi(2) + (p[1] + ez * t - z).powi(2));
            }
        }
        Some((d.sqrt(), i))
    }

    /// The point `s` m along, and which way the path heads there (x, z).
    pub fn along(&self, s: f32) -> ([f32; 2], [f32; 2]) {
        let last = self.points.len() - 1;
        let i = ((s / PATH_STEP) as usize).min(last - 1);
        let (p, q) = (self.points[i], self.points[i + 1]);
        let t = (s / PATH_STEP - i as f32).clamp(0.0, 1.0);
        let (dx, dz) = (q[0] - p[0], q[1] - p[1]);
        let len = dx.hypot(dz).max(1e-6);
        ([p[0] + dx * t, p[1] + dz * t], [dx / len, dz / len])
    }
}

pub struct Land {
    pub heights: Vec<f32>,
    pub paints: Vec<Paint>,
    /// The driveway up to the highway's gate.
    pub drive: Path,
    /// The dirt road down into the forest.
    pub road: Path,
    /// The trail: out past the rock garden, through the grove, to the road.
    pub trail: Path,
}

pub const DUFF: Paint = paint(Look::Duff, 108, 90, 72);
pub const GRAVEL: Paint = paint(Look::Gravel, 176, 152, 116);
// The road and the trail are the forest's floor worn bare: its look, so
// that no seam shows where one becomes the other.
pub const TRACK: Paint = paint(Look::Duff, 134, 108, 84);
pub const TRAIL: Paint = paint(Look::Duff, 138, 114, 90);
pub const ASPHALT: Paint = paint(Look::Asphalt, 58, 59, 62);
pub const SHOULDER: Paint = paint(Look::Gravel, 138, 130, 118);

fn blend(a: Paint, b: Paint, t: f32) -> Paint {
    let t = t.clamp(0.0, 1.0);
    Paint {
        look: if t > 0.5 { b.look } else { a.look },
        color: [0, 1, 2].map(|k| mix(a.color[k] as f32, b.color[k] as f32, t).round() as u8),
    }
}

pub fn get() -> &'static Land {
    static LAND: OnceLock<Land> = OnceLock::new();
    LAND.get_or_init(Land::new)
}

impl Land {
    fn new() -> Land {
        let drive = Path::new(
            &[
                [11.0, 2.0],
                [18.0, 5.5],
                [24.5, 12.0],
                [28.5, 20.0],
                [30.0, 27.0],
                [30.0, HIGHWAY_Z[0]],
            ],
            1.7,
            2.6,
            6.0,
        );
        let road = Path::new(
            &[
                [-11.5, -7.0],
                [-20.0, -11.0],
                [-29.0, -20.0],
                [-35.0, -34.0],
                [-33.0, -50.0],
                [-23.0, -62.0],
                [-8.0, -68.0],
                [10.0, -70.0],
                [26.0, -76.0],
                [33.0, -86.0],
            ],
            1.7,
            2.8,
            9.0,
        );
        let trail = Path::new(
            &[
                [8.5, -14.0],
                [14.5, -21.5],
                [24.0, -25.0],
                [34.0, -31.0],
                [41.0, -39.0],
                [44.5, -50.0],
                [39.0, -60.0],
                [27.0, -65.5],
                [14.0, -69.0],
            ],
            0.45,
            1.3,
            4.0,
        );
        let mut heights = Vec::with_capacity(NX * NZ);
        let mut paints = Vec::with_capacity(NX * NZ);
        for iz in 0..NZ {
            for ix in 0..NX {
                let (x, z) = (X[0] + ix as f32, Z[0] + iz as f32);
                let mut h = cut(x, z);
                let shade = 0.82 + 0.36 * noise(0.31 * x, 0.31 * z, 7);
                let mut p = Paint {
                    look: Look::Duff,
                    color: DUFF.color.map(|c| (c as f32 * shade).min(255.0) as u8),
                };
                // The pad's gravel, thinning out into the duff at its edge.
                let ragged = off_pad(x, z) + 1.6 * (noise(0.45 * x, 0.45 * z, 3) - 0.5);
                p = blend(p, GRAVEL, 1.0 - smooth((ragged + 0.9) / 1.8));
                for (path, worn) in [(&road, TRACK), (&drive, TRACK), (&trail, TRAIL)] {
                    let reach = path.half + path.banks;
                    if let Some((d, i)) = path.near(x, z, reach) {
                        h = mix(
                            h,
                            path.heights[i],
                            1.0 - smooth((d - path.half) / path.banks),
                        );
                        let on = 1.0 - smooth((d - path.half + 0.5) / 1.1);
                        // On the pad the gravel covers the way.
                        let off = smooth((off_pad(x, z) + 1.0) / 2.0);
                        p = blend(p, worn, on * off * if path.half < 1.0 { 0.55 } else { 1.0 });
                    }
                }
                // The highway, and its shoulders.
                if (HIGHWAY_Z[0] - 3.0..=HIGHWAY_Z[1] + 2.0).contains(&z) {
                    p = blend(p, SHOULDER, 0.85);
                }
                if (HIGHWAY_Z[0]..=HIGHWAY_Z[1]).contains(&z) {
                    p = ASPHALT;
                }
                // Under the slab it stays out of the way.
                if x.abs() < HALF_WIDTH && z > 0.0 && z < DEPTH {
                    h -= 0.1;
                }
                heights.push(h);
                paints.push(p);
            }
        }
        Land {
            heights,
            paints,
            drive,
            road,
            trail,
        }
    }

    pub fn paths(&self) -> [&Path; 3] {
        [&self.drive, &self.road, &self.trail]
    }
}

/// The ground's height at (x, z): on the grid as its triangles lie, and
/// past its edge as the hillside goes on.
pub fn height(x: f32, z: f32) -> f32 {
    let (u, w) = (x - X[0], z - Z[0]);
    if u < 0.0 || w < 0.0 || u > (NX - 1) as f32 || w > (NZ - 1) as f32 {
        return natural(x, z);
    }
    let (ix, iz) = ((u as usize).min(NX - 2), (w as usize).min(NZ - 2));
    let (fx, fz) = (u - ix as f32, w - iz as f32);
    let h = &get().heights;
    let at = |dx: usize, dz: usize| h[(iz + dz) * NX + ix + dx];
    // Each cell is two triangles, split from its (x+1, z) corner to its
    // (x, z+1) one: as the height field's are.
    if fx + fz <= 1.0 {
        at(0, 0) + fx * (at(1, 0) - at(0, 0)) + fz * (at(0, 1) - at(0, 0))
    } else {
        at(1, 1) + (1.0 - fx) * (at(0, 1) - at(1, 1)) + (1.0 - fz) * (at(1, 0) - at(1, 1))
    }
}

/// `(x, z)` on the ground.
pub fn on(x: f32, z: f32) -> V {
    [x, height(x, z), z]
}

/// How far (x, z) is from anything a tree must keep off: the bench, the
/// roads, the trail, the rock garden, the highway. Negative inside one.
pub fn room(x: f32, z: f32) -> f32 {
    let land = get();
    let mut d = off_bench(x, z) - 2.5;
    for (path, clear) in [(&land.drive, 1.4), (&land.road, 1.4), (&land.trail, 0.9)] {
        if let Some((far, _)) = path.near(x, z, path.half + clear + 3.0) {
            d = d.min(far - path.half - clear);
        }
    }
    let g =
        ((x - GARDEN[0]) / (GARDEN_HALF[0] + 1.0)).hypot((z - GARDEN[1]) / (GARDEN_HALF[1] + 1.0));
    d = d.min((g - 1.0) * GARDEN_HALF[0]);
    d.min((HIGHWAY_Z[0] - 2.5 - z).max(z - HIGHWAY_Z[1] - 2.5))
}

/// A path's surface laid on the ground `lift` above it, `half` wide each
/// side of its middle, from `from` m along it to its end.
pub fn drape(path: &Path, half: f32, lift: f32, from: f32) -> Vec<[V; 3]> {
    let mut tris = Vec::new();
    let n = (path.length() / PATH_STEP) as usize;
    let row = |k: usize| {
        let (p, d) = path.along(k as f32 * PATH_STEP);
        // Its edges wander a little, as a worn path's do.
        let w = half * (0.85 + 0.3 * noise(0.4 * p[0], 0.4 * p[1], 11));
        [-1.0f32, 0.0, 1.0].map(|s| {
            let (x, z) = (p[0] - d[1] * s * w, p[1] + d[0] * s * w);
            [x, height(x, z) + lift, z]
        })
    };
    let first = (from / PATH_STEP) as usize;
    for k in first..n {
        let (a, b) = (row(k), row(k + 1));
        for s in 0..2 {
            tris.push([a[s], a[s + 1], b[s + 1]]);
            tris.push([a[s], b[s + 1], b[s]]);
        }
    }
    tris
}
