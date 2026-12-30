//! What grows and lies on the hillside: second-growth redwoods close
//! together with a few old ones among them, sword ferns, fallen logs, stumps
//! and rocks; and the rock garden.
//!
//! The trees and ferns ([`flora`]) are too many to bake light for: the
//! clients' mesh of them ([`super::mesh::flora`]) takes its light from the
//! air they stand in. Everything else here is part of the baked level.

use std::f32::consts::TAU;
use std::sync::OnceLock;

use rapier3d::prelude::Vector;

use super::land::{self, chance, noise, on};
use super::*;
use crate::parts::V;

pub struct Tree {
    pub at: [f32; 2],
    /// Its trunk's, at chest height.
    pub radius: f32,
    pub height: f32,
    /// One of the old ones: a flared foot, a wide crown.
    pub old: bool,
    seed: u32,
}

/// The cell trees are scattered by, m.
const CELL: f32 = 3.6;

/// Old trees with a place of their own: the ring the trail passes through,
/// and some to see from the door and the roads.
fn elders() -> Vec<Tree> {
    let mut v: Vec<(f32, f32, f32, f32)> = (0..7)
        .map(|k| {
            let a = k as f32 / 7.0 * TAU + 0.4;
            let r = 4.6 + 0.5 * chance(k, 1, 90);
            (
                land::GROVE[0] + r * a.cos(),
                land::GROVE[1] + r * a.sin(),
                0.75 + 0.35 * chance(k, 2, 90),
                40.0 + 9.0 * chance(k, 3, 90),
            )
        })
        .collect();
    v.extend([
        (-7.0, -25.5, 0.95, 46.0),
        (10.5, -27.5, 0.8, 43.0),
        (-21.5, 1.5, 0.85, 44.0),
        (20.5, -1.5, 0.7, 41.0),
        (-26.0, -29.0, 1.05, 48.0),
        (-40.5, -41.0, 0.9, 45.0),
        (-15.0, -58.5, 1.0, 47.0),
        (3.5, -75.5, 0.85, 44.0),
        (30.5, -56.5, 0.9, 45.0),
        (21.5, -40.0, 0.75, 42.0),
        (-3.0, -44.0, 1.1, 50.0),
        (37.5, 14.0, 0.8, 43.0),
        (-33.0, 21.0, 0.9, 45.0),
    ]);
    v.into_iter()
        .enumerate()
        // Not with a foot in the trail or a road: the ring gives way.
        .filter(|&(_, (x, z, radius, _))| land::room(x, z) > 1.5 * radius - 0.3)
        .map(|(i, (x, z, radius, height))| Tree {
            at: [x, z],
            radius,
            height,
            old: true,
            seed: 7000 + i as u32,
        })
        .collect()
}

pub fn trees() -> &'static [Tree] {
    static TREES: OnceLock<Vec<Tree>> = OnceLock::new();
    TREES.get_or_init(|| {
        let mut trees = elders();
        let old = trees.len();
        let cells = |a: f32, b: f32| ((a / CELL).floor() as i32, (b / CELL).ceil() as i32);
        let (x0, x1) = cells(land::X[0] - 30.0, land::X[1] + 30.0);
        let (z0, z1) = cells(land::Z[0] - 30.0, land::Z[1] + 18.0);
        for cz in z0..z1 {
            for cx in x0..x1 {
                let x = (cx as f32 + 0.1 + 0.8 * chance(cx, cz, 1)) * CELL;
                let z = (cz as f32 + 0.1 + 0.8 * chance(cx, cz, 2)) * CELL;
                // Thick here, thin there.
                let thick = 0.5 + 0.48 * noise(0.06 * x, 0.06 * z, 4);
                if chance(cx, cz, 3) > thick {
                    continue;
                }
                let u = chance(cx, cz, 5);
                let big = chance(cx, cz, 6) < 0.035;
                let radius = if big {
                    0.5 + 0.3 * u
                } else {
                    0.1 + 0.24 * u * u
                };
                let foot = if big { 1.5 * radius } else { radius };
                if land::room(x, z) < foot + 0.35 {
                    continue;
                }
                if trees[..old]
                    .iter()
                    .any(|t| (t.at[0] - x).hypot(t.at[1] - z) < t.radius + radius + 2.2)
                {
                    continue;
                }
                trees.push(Tree {
                    at: [x, z],
                    radius,
                    height: if big { 36.0 } else { 17.0 }
                        + 62.0 * radius.min(0.3)
                        + 7.0 * chance(cx, cz, 7),
                    old: big,
                    seed: (cx as u32).wrapping_mul(977) ^ (cz as u32).wrapping_mul(131),
                });
            }
        }
        trees
    })
}

/// Whether the simulation has ground at (x, z) for a thing to stand on.
fn on_the_map(x: f32, z: f32) -> bool {
    x > land::X[0] + 1.0 && x < land::X[1] - 1.0 && z > land::Z[0] + 1.0 && z < land::Z[1] - 1.0
}

/// A tree's colours: mostly redwood; a fir now and then, greyer.
fn paints(t: &Tree) -> (Paint, Paint) {
    let pick = |k: u32| chance(t.seed as i32, k as i32, 40);
    let k = 0.86 + 0.28 * pick(0);
    let bark = if pick(1) < 0.22 {
        paint(
            Look::Bark,
            (112.0 * k) as u8,
            (102.0 * k) as u8,
            (92.0 * k) as u8,
        )
    } else {
        paint(
            Look::Bark,
            (138.0 * k) as u8,
            (88.0 * k) as u8,
            (66.0 * k) as u8,
        )
    };
    let g = 0.8 + 0.4 * pick(2);
    let needles = paint(
        Look::Needles,
        (48.0 * g) as u8,
        (82.0 * g) as u8,
        (54.0 * g) as u8,
    );
    (bark, needles)
}

/// Where a tree's crown starts, above its foot, and how wide it is there.
fn crown(t: &Tree) -> (f32, f32) {
    let pick = chance(t.seed as i32, 3, 40);
    let from = t.height * (0.5 + 0.18 * pick);
    let wide = if t.old {
        3.4 + 2.8 * t.radius
    } else {
        1.3 + 5.0 * t.radius
    };
    (from, wide)
}

fn tree(b: &mut Builder, t: &Tree) {
    let [x, y, z] = on(t.at[0], t.at[1]);
    let (r, h) = (t.radius, t.height);
    let pick = |k: i32, what: u32| chance(t.seed as i32, k, what);
    let (bark, needles) = paints(t);
    let sides = if t.old { 9 } else { 5 };
    let real = on_the_map(x, z);
    // The foot, which is all of it a wheel can find.
    let (foot, top) = if t.old { (1.5 * r, 3.4) } else { (r, 2.4) };
    let p = b.round([x, y - 0.6, z], foot, r, top + 0.6, bark);
    (p.sides, p.open, p.solid) = (sides, true, real);
    let p = b.round([x, y + top, z], r, 0.3 * r, h - top, bark);
    (p.sides, p.open, p.solid) = (sides, true, false);
    // The crown: whorls of boughs drooping from the trunk, shorter the
    // higher, and a spire of foliage up its top half.
    let (from, wide) = crown(t);
    let whorls = if t.old { 7 } else { 5 };
    let mut tris = Vec::new();
    for w in 0..whorls {
        let f = w as f32 / whorls as f32;
        let at = y + from + (h - from) * (f + 0.1 * pick(w, 41)) * 0.92;
        let n = if t.old { 6 } else { 4 } + usize::from(pick(w, 42) > 0.5);
        let turn = TAU * pick(w, 43);
        for k in 0..n {
            let i = w * 16 + k as i32;
            let a = turn + (k as f32 + 0.7 * pick(i, 44)) / n as f32 * TAU;
            let len = wide * (1.0 - 0.72 * f) * (0.7 + 0.5 * pick(i, 45));
            let droop = 0.3 + 0.35 * pick(i, 46);
            let roll = 0.24 * (pick(i, 47) - 0.5);
            let (dx, dz) = (a.cos(), a.sin());
            let out = |along: f32, side: f32, down: f32| {
                [
                    x + len * (dx * along - dz * side),
                    at - len * (down - side * roll),
                    z + len * (dz * along + dx * side),
                ]
            };
            let (root, left, right, tip) = (
                out(0.0, 0.0, -0.04),
                out(0.55, 0.3, 0.3 * droop),
                out(0.6, -0.3, 0.36 * droop),
                out(1.0, 0.0, droop),
            );
            tris.push([root, left, right]);
            tris.push([left, tip, right]);
        }
    }
    b.sheet(tris, true, needles);
    let mid = 0.5 * (from + h);
    let p = b.round([x, y + mid, z], 0.34 * wide, 0.05, h - mid + 1.2, needles);
    (p.sides, p.open, p.solid) = (5, true, false);
}

/// A tree far off in the fog: a pole and a cone.
fn far_tree(b: &mut Builder, t: &Tree) {
    let [x, y, z] = on(t.at[0], t.at[1]);
    let (bark, needles) = paints(t);
    let (from, wide) = crown(t);
    let p = b.round(
        [x, y - 0.6, z],
        1.15 * t.radius,
        0.5 * t.radius,
        from + 3.0,
        bark,
    );
    (p.sides, p.open, p.solid) = (3, true, false);
    let p = b.round(
        [x, y + from - 0.2 * wide, z],
        0.8 * wide,
        0.05,
        t.height - from + 0.2 * wide + 1.0,
        needles,
    );
    (p.sides, p.open, p.solid) = (4, true, false);
}

/// What the trees' crowns keep off the ground under them, for the baked
/// light: a cone each. Some light comes through them.
pub fn shade() -> Vec<Part> {
    let mut b = Builder::default();
    for t in trees() {
        let [x, y, z] = on(t.at[0], t.at[1]);
        let (from, wide) = crown(t);
        b.round(
            [x, y + from, z],
            0.8 * wide,
            0.3,
            t.height - from,
            paints(t).1,
        )
        .sides = 6;
    }
    b.parts
}

/// A sword fern: fronds arching out from one crown.
fn fern(b: &mut Builder, [x, y, z]: V, size: f32, seed: i32) {
    let n = 6 + (3.0 * chance(seed, 1, 50)) as usize;
    let mut tris = Vec::with_capacity(2 * n);
    for k in 0..n {
        let a = (k as f32 + 0.6 * chance(seed, k as i32, 51)) / n as f32 * TAU;
        let len = size * (0.7 + 0.5 * chance(seed, k as i32, 52));
        let (dx, dz) = (a.cos(), a.sin());
        let out = |f: f32, up: f32, side: f32| {
            [
                x + dx * len * f - dz * len * side,
                y + len * up,
                z + dz * len * f + dx * len * side,
            ]
        };
        let (base, left, right, tip) = (
            out(0.02, 0.06, 0.0),
            out(0.5, 0.5, 0.13),
            out(0.5, 0.5, -0.13),
            out(1.0, 0.16, 0.0),
        );
        tris.push([base, left, right]);
        tris.push([left, tip, right]);
    }
    let g = 0.8 + 0.4 * chance(seed, 2, 50);
    b.sheet(
        tris,
        true,
        paint(
            Look::Frond,
            (50.0 * g) as u8,
            (92.0 * g) as u8,
            (46.0 * g) as u8,
        ),
    );
}

/// Where ferns grow: thick along the trail and the road's banks, round the
/// old trees and down the gully.
fn ferns(b: &mut Builder) {
    let l = land::get();
    let old: Vec<&Tree> = trees().iter().filter(|t| t.old).collect();
    let cell = 1.9;
    let cells = |a: f32, c: f32| ((a / cell).floor() as i32, (c / cell).ceil() as i32);
    let (x0, x1) = cells(land::EDGE_X[0] - 8.0, land::EDGE_X[1] + 8.0);
    let (z0, z1) = cells(land::EDGE_Z[0] - 8.0, land::EDGE_Z[1] - 2.0);
    for cz in z0..z1 {
        for cx in x0..x1 {
            let x = (cx as f32 + chance(cx, cz, 60)) * cell;
            let z = (cz as f32 + chance(cx, cz, 61)) * cell;
            let room = land::room(x, z);
            if room < 0.3 {
                continue;
            }
            let mut likely = 0.05 + 0.1 * noise(0.11 * x, 0.11 * z, 62);
            if l.trail.near(x, z, 3.5).is_some() || l.road.near(x, z, 6.0).is_some() {
                likely += 0.32;
            }
            if old
                .iter()
                .any(|t| (t.at[0] - x).hypot(t.at[1] - z) < t.radius + 2.6)
            {
                likely += 0.4;
            }
            if chance(cx, cz, 63) < likely {
                fern(b, on(x, z), 0.55 + 0.5 * chance(cx, cz, 64), cx * 7919 + cz);
            }
        }
    }
}

/// The trees as they are drawn from far off, where the fog has most of
/// them: a tenth of the triangles.
pub fn far_flora() -> &'static [Part] {
    static FLORA: OnceLock<Vec<Part>> = OnceLock::new();
    FLORA.get_or_init(|| {
        let mut b = Builder::default();
        for t in trees() {
            far_tree(&mut b, t);
        }
        b.parts
    })
}

/// The trees and the ferns.
pub fn flora() -> &'static [Part] {
    static FLORA: OnceLock<Vec<Part>> = OnceLock::new();
    FLORA.get_or_init(|| {
        let mut b = Builder::default();
        for t in trees() {
            tree(&mut b, t);
        }
        ferns(&mut b);
        b.parts
    })
}

const ROCK: Paint = paint(Look::Rock, 124, 118, 110);
const MOSSY: Paint = paint(Look::Rock, 104, 112, 92);
const LOG: Paint = paint(Look::Bark, 104, 70, 52);
const HEART: Paint = paint(Look::Timber, 156, 98, 70);

/// A rock `r` across, a third of it in the ground at (x, z).
fn rock(b: &mut Builder, seed: u64, x: f32, z: f32, r: f32, p: Paint) {
    let [gx, gy, gz] = on(x, z);
    let pts: Vec<V> = crate::pad::rock_points(seed, [r, 0.62 * r, 0.85 * r])
        .into_iter()
        .map(|q: Vector| [gx + q.x, gy + 0.3 * r + q.y, gz + q.z])
        .collect();
    b.hull(&pts, p);
}

/// A log from (x, z), `len` long, heading `yaw`, lying on the ground.
fn log(b: &mut Builder, x: f32, z: f32, yaw: f32, len: f32, r: f32) {
    let (dx, dz) = (yaw.cos() * 0.5 * len, yaw.sin() * 0.5 * len);
    let end = |s: f32| {
        let [ex, ey, ez] = on(x + s * dx, z + s * dz);
        [ex, ey + 0.7 * r, ez]
    };
    b.rod(end(-1.0), end(1.0), r, LOG).sides = 7;
}

/// What is left of an old tree: its stump, cut flat.
fn stump(b: &mut Builder, x: f32, z: f32, r: f32, h: f32) {
    let [gx, gy, gz] = on(x, z);
    let p = b.round([gx, gy - 0.5, gz], 1.25 * r, r, h + 0.5, LOG);
    (p.sides, p.open) = (9, true);
    b.round([gx, gy + h - 0.02, gz], r, r, 0.03, HEART).sides = 9;
}

/// The baked part of the forest: logs, stumps, rocks, the rock garden, the
/// trail's worn surface, and what stands by the highway.
pub fn build(b: &mut Builder) {
    let l = land::get();
    // The trail's tread, from where it leaves the gravel.
    b.sheet(land::drape(&l.trail, 0.42, 0.025, 3.0), false, land::TRAIL)
        .cell = 8.0;

    // The rock garden: a slope of stones to pick a line over, the big ones
    // up the middle.
    let [cx, cz] = land::GARDEN;
    let [ax, az] = land::GARDEN_HALF;
    for k in 0..46 {
        let (u, w) = (chance(k, 1, 70), chance(k, 2, 70));
        let (a, d) = (u * TAU, w.sqrt());
        let (x, z) = (cx + ax * d * a.cos(), cz + az * d * a.sin());
        let r = 0.13 + 0.42 * (1.0 - d) * chance(k, 3, 70) + 0.1 * chance(k, 4, 70);
        rock(
            b,
            300 + k as u64,
            x,
            z,
            r,
            if k % 4 == 0 { MOSSY } else { ROCK },
        );
    }
    // Two slabs to climb in it, and a ledge.
    for (k, (x, z, r)) in [(21.5, -13.0, 0.85), (25.0, -17.5, 0.7), (22.5, -19.5, 0.6)]
        .into_iter()
        .enumerate()
    {
        rock(b, 380 + k as u64, x, z, r, ROCK);
    }

    // Boulders about the hillside.
    let cell = 12.0;
    for cz in -9..3 {
        for cx in -5..5 {
            if chance(cx, cz, 71) > 0.42 {
                continue;
            }
            let x = (cx as f32 + chance(cx, cz, 72)) * cell;
            let z = (cz as f32 + chance(cx, cz, 73)) * cell;
            let r = 0.3 + 0.8 * chance(cx, cz, 74).powi(2);
            if land::room(x, z) > r + 0.4 {
                let p = if chance(cx, cz, 75) < 0.5 {
                    MOSSY
                } else {
                    ROCK
                };
                rock(b, 500u64.wrapping_add((cx * 31 + cz) as u64), x, z, r, p);
            }
        }
    }

    // Logs: where they fell, clear of the roads.
    let cell = 13.0;
    for cz in -8..3 {
        for cx in -5..5 {
            if chance(cx, cz, 80) > 0.5 {
                continue;
            }
            let x = (cx as f32 + chance(cx, cz, 81)) * cell;
            let z = (cz as f32 + chance(cx, cz, 82)) * cell;
            let yaw = TAU * chance(cx, cz, 83);
            let len = 4.5 + 8.0 * chance(cx, cz, 84);
            let r = 0.13 + 0.3 * chance(cx, cz, 85).powi(2);
            let clear = [-0.5f32, 0.0, 0.5]
                .into_iter()
                .all(|s| land::room(x + s * len * yaw.cos(), z + s * len * yaw.sin()) > r + 0.6);
            if clear {
                log(b, x, z, yaw, len, r);
            }
        }
    }
    // One down across the trail, low enough to crawl over; one sawn through
    // to let the road by, its two halves either side.
    let (p, d) = l.trail.along(46.0);
    log(b, p[0], p[1], d[1].atan2(d[0]) + 1.35, 5.0, 0.085);
    let (p, d) = l.road.along(58.0);
    let across = d[1].atan2(d[0]) + 1.5;
    for side in [-1.0f32, 1.0] {
        let far = side * (l.road.half + 3.4);
        log(b, p[0] - d[1] * far, p[1] + d[0] * far, across, 5.6, 0.42);
    }

    // Stumps from when the old growth was cut.
    for (x, z, r, h) in [
        (-18.0, -24.5, 1.1, 1.3),
        (16.0, -36.5, 0.9, 0.9),
        (46.5, -31.0, 1.2, 1.6),
        (-42.0, -58.0, 1.0, 1.1),
        (6.0, -56.0, 1.25, 1.4),
        (-24.5, -74.0, 0.9, 0.8),
        (40.5, -72.0, 1.05, 1.2),
        (-45.0, -14.0, 1.0, 1.0),
    ] {
        stump(b, x, z, r, h);
    }

    roadside(b);
}

/// The highway's lines, the wire fence along its near side, the gate at the
/// top of the driveway, and a mailbox.
fn roadside(b: &mut Builder) {
    let (y, [z0, z1]) = (land::HIGHWAY, land::HIGHWAY_Z);
    let (mid, len) = (0.5 * (land::X[0] + land::X[1]), land::X[1] - land::X[0]);
    let white = paint(Look::Plain, 214, 212, 204);
    let yellow = paint(Look::Plain, 212, 168, 40);
    for (z, p) in [
        (z0 + 0.3, white),
        (z1 - 0.3, white),
        (0.5 * (z0 + z1) - 0.11, yellow),
        (0.5 * (z0 + z1) + 0.11, yellow),
    ] {
        b.decal([mid, y + 0.004, z], [len, 0.008, 0.11], p).cell = 6.0;
    }
    // Posts and three wires, with a gap for the gate.
    let gate = land::get().drive.points.last().expect("a driveway")[0];
    let z = land::EDGE_Z[1];
    let post = paint(Look::Wood, 122, 104, 86);
    let wire = paint(Look::Metal, 96, 98, 100);
    let mut x = land::X[0] + 2.0;
    while x < land::X[1] - 2.0 {
        let next = x + 4.0;
        let open = |x: f32| (x - gate).abs() < 2.4;
        if !open(x) {
            let [px, py, pz] = on(x, z);
            b.stand([px, py - 0.3, pz], [0.11, 1.55, 0.11], post);
            if !open(next) && next < land::X[1] - 2.0 {
                let [qx, qy, qz] = on(next, z);
                for up in [0.45, 0.8, 1.15] {
                    let p = b.rod([px, py + up, pz], [qx, qy + up, qz], 0.007, wire);
                    (p.sides, p.solid, p.open) = (3, false, true);
                }
            }
        }
        x = next;
    }
    // The gate, shut: the highway is not Rover's to drive.
    let [gx, gy, gz] = on(gate, z - 0.6);
    b.at([gx, gy, gz], 0.0, |b| {
        let half = 2.0;
        for y in [0.2, 0.62, 1.05] {
            b.slab([0.0, y, 0.0], [2.0 * half - 0.24, 0.05, 0.05], STEEL);
        }
        for k in 0..5 {
            let px = (k as f32 - 2.0) * (half - 0.16) / 2.0;
            b.slab([px, 0.62, 0.0], [0.05, 0.9, 0.05], STEEL);
        }
        for side in [-1.0f32, 1.0] {
            b.stand([side * half, -0.3, 0.0], [0.2, 1.95, 0.2], post);
        }
        b.at([0.0, 0.84, -0.05], std::f32::consts::PI, |b| {
            b.slab([0.0, 0.0, 0.0], [1.5, 0.3, 0.02], YELLOW);
            b.at([0.0, 0.0, 0.012], 0.0, |b| {
                letters(b, "KEEP GATE SHUT", 0.11, BLACK)
            });
        });
    });
    // The mailbox, on the highway's side of the gate.
    let [mx, my, mz] = on(gate + 3.3, z + 0.7);
    b.stand([mx, my - 0.2, mz], [0.09, 1.25, 0.09], post);
    b.slab(
        [mx, my + 1.17, mz],
        [0.2, 0.22, 0.48],
        paint(Look::Metal, 60, 66, 74),
    );
    b.slab([mx + 0.11, my + 1.2, mz + 0.1], [0.012, 0.13, 0.09], RED);
    // Reflectors on stakes along the far side.
    let mut x = land::X[0] + 9.0;
    while x < land::X[1] {
        let [px, py, pz] = on(x, z1 + 1.1);
        b.stand([px, py - 0.2, pz], [0.035, 1.15, 0.09], WHITE);
        x += 19.0;
    }
}
