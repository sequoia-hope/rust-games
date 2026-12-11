//! Deck 5's program: an ore bay on an asteroid (DECISIONS H47). The
//! room the trainee stands in is the deck's own, its walls where the
//! deck's are (the tentacles meet those), dressed as a grimy steel bay;
//! its far wall is a window onto the asteroid's surface, the mining rigs
//! on it, the tube that brings the ore in, a ringed planet and the stars.
//!
//! Everything is built in the trainee's frame at the belt (X right, the
//! way the belt runs; Y up; -Z ahead, toward the window), from where they
//! stand (`level::DECK5_SPOT`).

use std::f32::consts::TAU;

use glam::{Mat4, Quat, Vec3};
use hd_sim::level;
use hd_sim::mine::{BELT_AHEAD, BELT_HALF, BELT_TOP, BIN_AHEAD, BIN_SIDE};
use vp_quest::mesh::{Look, Mesh};

/// The room, in the trainee's frame: from wall to wall across (X), from
/// the window (-Z) to the wall behind (+Z), and its height.
const LEFT: f32 = -5.5;
const RIGHT: f32 = 5.5;
const WINDOW: f32 = -6.5;
const BEHIND: f32 = 3.5;
const HEIGHT: f32 = 3.6;
/// The window: its sill, its head, and how far it runs to each side.
const SILL: f32 = 0.95;
const HEAD: f32 = 3.1;
const PANE_HALF: f32 = 4.8;

/// Where the sun is, in the trainee's frame: low, ahead and to the left,
/// so it comes in at the window.
const SUN: Vec3 = Vec3::new(-0.55, 0.55, -1.0);

const PLATE: [u8; 3] = [92, 94, 96];
const PLATE2: [u8; 3] = [102, 103, 104];
const GRIME: [u8; 3] = [84, 80, 74];
const WALL_STEEL: [u8; 3] = [74, 78, 82];
const RIB: [u8; 3] = [52, 55, 58];
const HAZARD: [u8; 3] = [226, 172, 34];
const SOOT: [u8; 3] = [24, 24, 26];
const RUST: [u8; 3] = [132, 74, 40];
const PIPE_GREEN: [u8; 3] = [64, 92, 74];
const PIPE_GREY: [u8; 3] = [112, 114, 118];
const CEILING: [u8; 3] = [36, 38, 42];
const GIRDER: [u8; 3] = [84, 88, 94];
const AMBER: [u8; 3] = [255, 170, 80];
const COLD: [u8; 3] = [214, 230, 255];
const DUST: [u8; 3] = [98, 90, 82];
const DUST_DARK: [u8; 3] = [72, 66, 60];
const REGOLITH: [u8; 3] = [138, 126, 112];

/// The trainee's frame in the world.
fn frame() -> Mat4 {
    Mat4::from_rotation_translation(vp_sim::facing(level::DECK5_YAW), level::DECK5_SPOT)
}

/// The sun's direction in the world, for the deck's light.
pub fn sun() -> Vec3 {
    frame().transform_vector3(SUN).normalize()
}

/// A box of half size `half` at `at`, turned `turn`.
fn block(m: &mut Mesh, at: Vec3, half: Vec3, turn: Quat, color: [u8; 3], look: Look) {
    m.append(
        &Mesh::cuboid(half)
            .transformed(Mat4::from_rotation_translation(turn, at))
            .painted(color, look),
    );
}

fn box_at(m: &mut Mesh, at: Vec3, half: Vec3, color: [u8; 3], look: Look) {
    block(m, at, half, Quat::IDENTITY, color, look);
}

/// A cylinder of radius `r` from `a` to `b`.
fn rod(m: &mut Mesh, a: Vec3, b: Vec3, r: f32, color: [u8; 3], look: Look) {
    let d = b - a;
    let turn = Quat::from_rotation_arc(Vec3::Y, d.normalize());
    m.append(
        &Mesh::cylinder(r, d.length(), 12)
            .transformed(Mat4::from_rotation_translation(turn, 0.5 * (a + b)))
            .painted(color, look),
    );
}

/// A number in 0..1 from `n`, the same every time.
fn hash(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0x00FF_FFFF) as f32 / 16_777_216.0
}

/// Smooth noise over the plane, about 0..1.
fn noise(x: f32, z: f32) -> f32 {
    let (i, j) = (x.floor(), z.floor());
    let (u, v) = (x - i, z - j);
    let (u, v) = (u * u * (3.0 - 2.0 * u), v * v * (3.0 - 2.0 * v));
    let h = |a: f32, b: f32| hash((a as i32 as u32).wrapping_mul(7919) ^ (b as i32 as u32));
    let top = h(i, j) + (h(i + 1.0, j) - h(i, j)) * u;
    let bottom = h(i, j + 1.0) + (h(i + 1.0, j + 1.0) - h(i, j + 1.0)) * u;
    top + (bottom - top) * v
}

/// The whole program, in the world.
pub fn mine_bay() -> Mesh {
    let mut m = Mesh::default();
    floor(&mut m);
    walls(&mut m);
    ceiling(&mut m);
    chute(&mut m);
    clutter(&mut m);
    outside(&mut m);
    m.transformed(frame())
}

fn floor(m: &mut Mesh) {
    // Steel deck plates, two tones, a seam between.
    let tile = 1.1;
    let (mut x, mut k) = (LEFT, 0);
    while x < RIGHT - 0.01 {
        let mut z = WINDOW;
        while z < BEHIND - 0.01 {
            let (w, d) = ((RIGHT - x).min(tile), (BEHIND - z).min(tile));
            let color = if k % 2 == 0 { PLATE } else { PLATE2 };
            box_at(
                m,
                Vec3::new(x + 0.5 * w, 0.004, z + 0.5 * d),
                Vec3::new(0.5 * w - 0.008, 0.004, 0.5 * d - 0.008),
                color,
                Look::Metal,
            );
            z += tile;
            k += 1;
        }
        x += tile;
        k += 1;
    }
    // Grime: worn dark where people stand and rock falls.
    for n in 0..26 {
        let near = n < 14;
        let (x, z) = if near {
            (
                -3.0 + 6.0 * hash(n * 3 + 1),
                -BELT_AHEAD - 1.0 + 1.9 * hash(n * 3 + 2),
            )
        } else {
            (
                LEFT + (RIGHT - LEFT) * hash(n * 3 + 1),
                WINDOW + (BEHIND - WINDOW) * hash(n * 3 + 2),
            )
        };
        // A smear: a few flat overlapping blots.
        let s = 0.2 + 0.45 * hash(n * 3 + 3);
        for b in 0..3u32 {
            let a = TAU * hash(n * 7 + b + 200);
            let off = Vec3::new(a.cos(), 0.0, a.sin()) * s * 0.5;
            let r = s * (0.5 + 0.4 * hash(n * 7 + b + 300));
            m.append(
                &Mesh::cylinder(1.0, 2.0, 14)
                    .transformed(Mat4::from_scale_rotation_translation(
                        Vec3::new(r, 0.0008, r * 0.7),
                        Quat::from_rotation_y(a),
                        Vec3::new(x, 0.009 + 0.0005 * b as f32, z) + off,
                    ))
                    .painted(GRIME, Look::Plain),
            );
        }
    }
    // Hazard stripes along the belt's foot, both sides, and about its
    // ends.
    let len = BELT_HALF.y + 0.3;
    for side in [-1.0, 1.0] {
        let z = -BELT_AHEAD + side * (BELT_HALF.x + 0.42);
        stripe(m, Vec3::new(-len, 0.0, z), Vec3::new(len, 0.0, z));
    }
}

/// A floor stripe of yellow and black from `a` to `b`.
fn stripe(m: &mut Mesh, a: Vec3, b: Vec3) {
    let d = b - a;
    let n = (d.length() / 0.16).round().max(1.0) as usize;
    let turn = Quat::from_rotation_arc(Vec3::X, d.normalize());
    for k in 0..n {
        let at = a + d * ((k as f32 + 0.5) / n as f32) + Vec3::Y * 0.011;
        let color = if k % 2 == 0 { HAZARD } else { SOOT };
        let half = Vec3::new(0.5 * d.length() / n as f32, 0.002, 0.05);
        block(m, at, half, turn, color, Look::Plain);
    }
}

fn walls(m: &mut Mesh) {
    let t = 0.03;
    // The side walls and the one behind: steel, ribbed, a band of hazard
    // paint at the foot, pipes high up, and work lights.
    let sides = [
        // (a point on its face, the way into the room, along it, from, to)
        (Vec3::new(LEFT, 0.0, 0.0), Vec3::X, Vec3::Z, WINDOW, BEHIND),
        (
            Vec3::new(RIGHT, 0.0, 0.0),
            Vec3::NEG_X,
            Vec3::Z,
            WINDOW,
            BEHIND,
        ),
        (
            Vec3::new(0.0, 0.0, BEHIND),
            Vec3::NEG_Z,
            Vec3::X,
            LEFT,
            RIGHT,
        ),
    ];
    for (face, inward, along, from, to) in sides {
        let mid = 0.5 * (from + to);
        let half_len = 0.5 * (to - from);
        let at = |s: f32, y: f32, out: f32| {
            let mut p = face + inward * out + Vec3::Y * y;
            p += along * (s - p.dot(along));
            p
        };
        let span =
            |half_y: f32, depth: f32| along * half_len + Vec3::Y * half_y + inward.abs() * depth;
        box_at(
            m,
            at(mid, 0.5 * HEIGHT, t),
            span(0.5 * HEIGHT, t),
            WALL_STEEL,
            Look::Metal,
        );
        box_at(
            m,
            at(mid, 0.18, 2.0 * t + 0.01),
            span(0.18, 0.012),
            HAZARD,
            Look::Plain,
        );
        let mut s = from + 0.6;
        while s < to - 0.3 {
            let rib = along * 0.04 + Vec3::Y * (0.5 * HEIGHT) + inward.abs() * 0.035;
            box_at(
                m,
                at(s, 0.5 * HEIGHT, 2.0 * t + 0.035),
                rib,
                RIB,
                Look::Metal,
            );
            s += 1.2;
        }
        for (y, r, color) in [
            (2.62, 0.07, RUST),
            (2.82, 0.05, PIPE_GREEN),
            (3.0, 0.09, PIPE_GREY),
        ] {
            rod(
                m,
                at(from + 0.1, y, 0.2 + r),
                at(to - 0.1, y, 0.2 + r),
                r,
                color,
                Look::Metal,
            );
        }
        let mut s = from + 1.4;
        while s < to - 0.6 {
            box_at(
                m,
                at(s, 2.35, 0.12),
                along * 0.2 + Vec3::Y * 0.08 + inward.abs() * 0.06,
                SOOT,
                Look::Metal,
            );
            box_at(
                m,
                at(s, 2.29, 0.12),
                along * 0.16 + Vec3::Y * 0.03 + inward.abs() * 0.05,
                AMBER,
                Look::Glow,
            );
            s += 2.6;
        }
    }
    // The window wall: steel below the sill and over the head and to
    // each side; mullions; the sill a ledge.
    let z = WINDOW + t;
    let wall = |m: &mut Mesh, x0: f32, x1: f32, y0: f32, y1: f32| {
        box_at(
            m,
            Vec3::new(0.5 * (x0 + x1), 0.5 * (y0 + y1), z),
            Vec3::new(0.5 * (x1 - x0), 0.5 * (y1 - y0), t),
            WALL_STEEL,
            Look::Metal,
        );
    };
    wall(m, LEFT, RIGHT, 0.0, SILL);
    wall(m, LEFT, RIGHT, HEAD, HEIGHT);
    wall(m, LEFT, -PANE_HALF, SILL, HEAD);
    wall(m, PANE_HALF, RIGHT, SILL, HEAD);
    box_at(
        m,
        Vec3::new(0.0, 0.18, z + 0.04),
        Vec3::new(0.5 * (RIGHT - LEFT), 0.18, 0.012),
        HAZARD,
        Look::Plain,
    );
    box_at(
        m,
        Vec3::new(0.0, SILL, z + 0.1),
        Vec3::new(PANE_HALF + 0.1, 0.035, 0.14),
        RIB,
        Look::Metal,
    );
    box_at(
        m,
        Vec3::new(0.0, HEAD, z + 0.06),
        Vec3::new(PANE_HALF + 0.1, 0.06, 0.1),
        RIB,
        Look::Metal,
    );
    let panes = 6;
    for k in 0..=panes {
        let x = -PANE_HALF + 2.0 * PANE_HALF * k as f32 / panes as f32;
        box_at(
            m,
            Vec3::new(x, 0.5 * (SILL + HEAD), z + 0.06),
            Vec3::new(0.05, 0.5 * (HEAD - SILL), 0.08),
            RIB,
            Look::Metal,
        );
    }
}

fn ceiling(m: &mut Mesh) {
    let w = 0.5 * (RIGHT - LEFT);
    let d = 0.5 * (BEHIND - WINDOW);
    let cz = 0.5 * (BEHIND + WINDOW);
    box_at(
        m,
        Vec3::new(0.0, HEIGHT - 0.02, cz),
        Vec3::new(w, 0.02, d),
        CEILING,
        Look::Metal,
    );
    let mut z = WINDOW + 1.0;
    while z < BEHIND {
        box_at(
            m,
            Vec3::new(0.0, HEIGHT - 0.17, z),
            Vec3::new(w, 0.15, 0.06),
            GIRDER,
            Look::Metal,
        );
        z += 2.0;
    }
    for x in [-1.6, 1.6] {
        box_at(
            m,
            Vec3::new(x, HEIGHT - 0.36, cz),
            Vec3::new(0.09, 0.025, d - 0.6),
            SOOT,
            Look::Metal,
        );
        box_at(
            m,
            Vec3::new(x, HEIGHT - 0.39, cz),
            Vec3::new(0.06, 0.01, d - 0.7),
            COLD,
            Look::Glow,
        );
    }
}

/// The hopper over the belt's left end, where the rocks come down, and
/// the tube that brings them in through the window wall.
fn chute(m: &mut Mesh) {
    let x = -BELT_HALF.y + 0.35;
    let z = -BELT_AHEAD;
    let mouth = BELT_TOP + 0.55;
    // The hopper: a box narrowing to its mouth, and its frame.
    for (y, h, half) in [
        (mouth + 0.1, 0.1, 0.22),
        (mouth + 0.3, 0.1, 0.3),
        (mouth + 0.5, 0.1, 0.36),
    ] {
        box_at(
            m,
            Vec3::new(x, y, z),
            Vec3::new(half, h, half),
            RUST,
            Look::Metal,
        );
    }
    box_at(
        m,
        Vec3::new(x, mouth + 0.015, z),
        Vec3::new(0.2, 0.012, 0.2),
        SOOT,
        Look::Plain,
    );
    for (dx, dz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let foot = Vec3::new(x + dx * 0.45, 0.0, z + dz * 0.45);
        rod(
            m,
            foot,
            foot + Vec3::Y * (mouth + 0.6),
            0.03,
            GIRDER,
            Look::Metal,
        );
    }
    // The tube: up from the hopper and away through the wall.
    let top = Vec3::new(x, mouth + 0.6, z);
    let bend = Vec3::new(x - 0.6, 2.9, z - 1.2);
    let wall = Vec3::new(x - 1.4, 3.0, WINDOW - 0.2);
    rod(m, top, bend, 0.2, RUST, Look::Metal);
    rod(m, bend, wall, 0.2, RUST, Look::Metal);
    for p in [
        top.lerp(bend, 0.5),
        bend,
        bend.lerp(wall, 0.33),
        bend.lerp(wall, 0.66),
    ] {
        let d = if p == bend {
            (wall - top).normalize()
        } else {
            (bend - top).normalize()
        };
        rod(m, p - d * 0.04, p + d * 0.04, 0.23, SOOT, Look::Metal);
    }
    // A warning lamp on the hopper.
    box_at(
        m,
        Vec3::new(x + 0.37, mouth + 0.55, z + 0.2),
        Vec3::splat(0.04),
        AMBER,
        Look::Glow,
    );
}

/// A skip where missed rocks fall, rubble, drums, a panel.
fn clutter(m: &mut Mesh) {
    let end = BELT_HALF.y + 0.55;
    // The skip, open, past the belt's right end.
    let (c, h) = (
        Vec3::new(end, 0.0, -BELT_AHEAD),
        Vec3::new(0.35, 0.32, 0.45),
    );
    box_at(
        m,
        c + Vec3::Y * 0.03,
        Vec3::new(h.x, 0.03, h.z),
        HAZARD,
        Look::Metal,
    );
    for (o, half) in [
        (Vec3::new(h.x, h.y, 0.0), Vec3::new(0.02, h.y, h.z)),
        (Vec3::new(-h.x, h.y, 0.0), Vec3::new(0.02, h.y, h.z)),
        (Vec3::new(0.0, h.y, h.z), Vec3::new(h.x, h.y, 0.02)),
        (Vec3::new(0.0, h.y, -h.z), Vec3::new(h.x, h.y, 0.02)),
    ] {
        box_at(m, c + o, half, HAZARD, Look::Metal);
    }
    // Rubble: rock swept into heaps by the walls and spilled by the bins.
    let heaps = [
        (Vec3::new(-4.6, 0.0, -5.6), 9),
        (Vec3::new(4.7, 0.0, -2.0), 7),
        (Vec3::new(c.x, 0.1, c.z), 10),
        (Vec3::new(-BIN_SIDE, 0.0, -BIN_AHEAD - 0.35), 4),
        (Vec3::new(BIN_SIDE, 0.0, -BIN_AHEAD - 0.35), 4),
    ];
    let mut n = 0;
    for (at, count) in heaps {
        for _ in 0..count {
            n += 1;
            let r = 0.04 + 0.08 * hash(n * 5 + 1);
            let a = TAU * hash(n * 5 + 2);
            let d = 0.35 * hash(n * 5 + 3);
            let p = at + Vec3::new(a.cos() * d, r * 0.6, a.sin() * d);
            let color = if hash(n * 5 + 4) > 0.5 {
                DUST
            } else {
                DUST_DARK
            };
            m.append(
                &Mesh::sphere(1.0, 4, 6)
                    .transformed(Mat4::from_scale_rotation_translation(
                        Vec3::new(r * 1.2, r * 0.7, r),
                        Quat::from_rotation_y(a),
                        p,
                    ))
                    .painted(color, Look::Plain),
            );
        }
    }
    // Drums in the corners.
    for (k, at) in [
        Vec3::new(-4.9, 0.0, 2.9),
        Vec3::new(-4.3, 0.0, 3.0),
        Vec3::new(4.9, 0.0, -5.9),
    ]
    .into_iter()
    .enumerate()
    {
        let color = if k == 1 { [40, 80, 130] } else { HAZARD };
        rod(m, at, at + Vec3::Y * 0.88, 0.29, color, Look::Metal);
        rod(
            m,
            at + Vec3::Y * 0.3,
            at + Vec3::Y * 0.34,
            0.3,
            SOOT,
            Look::Metal,
        );
    }
    // The belt's panel, by its right end: a grey box, its lamps lit.
    let p = Vec3::new(BELT_HALF.y - 0.2, 0.0, -BELT_AHEAD - BELT_HALF.x - 0.45);
    box_at(
        m,
        p + Vec3::Y * 0.55,
        Vec3::new(0.25, 0.55, 0.12),
        PIPE_GREY,
        Look::Metal,
    );
    for (k, color) in [[90, 255, 120], AMBER, [255, 70, 50]]
        .into_iter()
        .enumerate()
    {
        let x = p.x - 0.12 + 0.12 * k as f32;
        box_at(
            m,
            Vec3::new(x, 0.95, p.z + 0.125),
            Vec3::new(0.03, 0.03, 0.01),
            color,
            Look::Glow,
        );
    }
}

/// What is through the window: the asteroid's surface, curving away
/// fast; rigs on it; the tube from the far rig to the bay; a ringed
/// planet; the stars.
fn outside(m: &mut Mesh) {
    // The ground: under the bay's floor, falling away as a small world's
    // does, cratered and lumpy, more so further out.
    let (n, near, far, wide) = (72, WINDOW - 0.4, -420.0f32, 300.0f32);
    let radius = 900.0;
    let height = |x: f32, z: f32| {
        let d = (x * x + (z - WINDOW).powi(2)).sqrt();
        let rough = 0.9 + d * 0.03;
        let mut y = -1.4 - d * d / (2.0 * radius);
        y += rough * (noise(x * 0.05, z * 0.05) - 0.5) * 2.0;
        y += 0.3 * rough * (noise(x * 0.17 + 3.1, z * 0.17) - 0.5);
        y += 0.35 * (noise(x * 0.6 + 9.3, z * 0.6 + 1.7) - 0.5);
        // Craters: rims and bowls.
        for k in 0..18u32 {
            let cx = (hash(k * 3 + 100) - 0.5) * 2.0 * wide * 0.8;
            let cz = near + (far - near) * hash(k * 3 + 101).powf(0.7);
            let cr = 4.0 + 22.0 * hash(k * 3 + 102);
            let r = ((x - cx).powi(2) + (z - cz).powi(2)).sqrt() / cr;
            if r < 1.4 {
                let bowl = if r < 1.0 { -(1.0 - r * r) * 0.35 } else { 0.0 };
                let rim = (-(r - 1.0).powi(2) * 18.0).exp() * 0.12;
                y += cr * (bowl + rim);
            }
        }
        y
    };
    // Rows nearer the window closer together.
    let zs: Vec<f32> = (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            near + (far - near) * t * t
        })
        .collect();
    let xs: Vec<f32> = (0..=n)
        .map(|j| {
            let t = j as f32 / n as f32 * 2.0 - 1.0;
            wide * t * t.abs()
        })
        .collect();
    let mut ground = Mesh::default();
    let mut ids = Vec::new();
    for &z in &zs {
        for &x in &xs {
            let e = 0.5;
            let p = Vec3::new(x, height(x, z), z);
            let dx = height(x + e, z) - height(x - e, z);
            let dz = height(x, z + e) - height(x, z - e);
            let normal = Vec3::new(-dx, 2.0 * e, -dz).normalize();
            ids.push(ground.vertices.len() as u32);
            ground.vertices.push(vp_quest::mesh::Vertex {
                pos: p.to_array(),
                normal: normal.to_array(),
                color: [255, 255, 255, 0],
            });
        }
    }
    let row = (n + 1) as u32;
    for i in 0..n as u32 {
        for j in 0..n as u32 {
            let a = i * row + j;
            let (b, c, d) = (a + 1, a + row, a + row + 1);
            ground.indices.extend([a, b, c, b, d, c]);
        }
    }
    m.append(&ground.painted(REGOLITH, Look::Plain));
    // Boulders, for size: thick near the bay, thinning out.
    for k in 0..90u32 {
        let d = 5.0 + 150.0 * hash(k * 5 + 500).powi(2);
        let a = (hash(k * 5 + 501) - 0.5) * 2.4;
        let (x, z) = (d * a.sin(), WINDOW - d * a.cos());
        let r = (0.15 + 1.0 * hash(k * 5 + 502).powi(3)) * (0.5 + d / 30.0);
        let turn = Quat::from_rotation_y(6.0 * hash(k * 5 + 503))
            * Quat::from_rotation_x(0.6 * hash(k * 5 + 504));
        let color = if k % 3 == 0 { DUST_DARK } else { REGOLITH };
        m.append(
            &Mesh::sphere(1.0, 5, 7)
                .transformed(Mat4::from_scale_rotation_translation(
                    Vec3::new(r * 1.3, r * 0.75, r),
                    turn,
                    Vec3::new(x, height(x, z) + 0.2 * r, z),
                ))
                .painted(color, Look::Plain),
        );
    }
    // The rigs: lattice towers with lamps.
    let rigs = [
        (Vec3::new(-28.0, 0.0, -42.0), 16.0),
        (Vec3::new(30.0, 0.0, -75.0), 24.0),
        (Vec3::new(-75.0, 0.0, -120.0), 30.0),
        (Vec3::new(90.0, 0.0, -170.0), 22.0),
    ];
    for (k, &(at, tall)) in rigs.iter().enumerate() {
        let foot = Vec3::new(at.x, height(at.x, at.z), at.z);
        let w = 0.08 * tall;
        let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        for &(a, b) in &corners {
            let low = foot + Vec3::new(a * w, -0.5, b * w);
            let high = foot + Vec3::new(a * w * 0.4, tall, b * w * 0.4);
            rod(m, low, high, 0.02 * tall, GIRDER, Look::Metal);
        }
        let mut y = 0.2;
        while y < 0.95 {
            let s = 1.0 - 0.6 * y;
            for i in 0..4 {
                let (a, b) = corners[i];
                let (c, d) = corners[(i + 1) % 4];
                rod(
                    m,
                    foot + Vec3::new(a * w * s, y * tall, b * w * s),
                    foot + Vec3::new(c * w * s, y * tall, d * w * s),
                    0.012 * tall,
                    GIRDER,
                    Look::Metal,
                );
            }
            y += 0.2;
        }
        let top = foot + Vec3::Y * (tall + 0.02 * tall);
        box_at(
            m,
            top,
            Vec3::splat(0.05 * tall),
            if k % 2 == 0 { AMBER } else { [255, 80, 60] },
            Look::Glow,
        );
        // A drill head at its foot, a housing over it.
        box_at(
            m,
            foot + Vec3::Y * 0.08 * tall,
            Vec3::new(w * 1.4, 0.08 * tall, w * 1.4),
            RUST,
            Look::Metal,
        );
    }
    // The ore tube: from the nearest rig, on trestles, to the bay over
    // the hopper.
    let from = {
        let (at, _) = rigs[0];
        Vec3::new(at.x + 2.0, height(at.x, at.z) + 3.0, at.z + 2.0)
    };
    let to = Vec3::new(-BELT_HALF.y + 0.35 - 1.4, 3.0, WINDOW - 0.3);
    let steps = 6;
    let mut last = from;
    for k in 1..=steps {
        let t = k as f32 / steps as f32;
        let mut p = from.lerp(to, t);
        p.y += 2.0 * (t * std::f32::consts::PI).sin();
        rod(m, last, p, 0.45, RUST, Look::Metal);
        if k < steps {
            let ground_y = height(p.x, p.z);
            rod(
                m,
                Vec3::new(p.x, ground_y - 0.5, p.z),
                p,
                0.12,
                GIRDER,
                Look::Metal,
            );
            box_at(m, p + Vec3::Y * 0.5, Vec3::splat(0.12), AMBER, Look::Glow);
        }
        last = p;
    }
    // The planet: big, low on the right, banded, lit from the left, with
    // its ring.
    let toward = Vec3::new(0.55, 0.2, -1.0).normalize();
    let center = toward * 5200.0;
    let r = 950.0;
    let mut planet = Mesh::sphere(r, 32, 48).painted([255; 3], Look::Plain);
    for v in &mut planet.vertices {
        // Bands by latitude, softly wavering.
        let lat = v.pos[1] / r;
        let lon = v.pos[2].atan2(v.pos[0]);
        let b = (lat * 9.0 + 0.4 * (lon * 3.0).sin() * lat).sin() * 0.5 + 0.5;
        let c = Vec3::new(176.0, 126.0, 90.0).lerp(Vec3::new(214.0, 178.0, 132.0), b);
        v.color = [c.x as u8, c.y as u8, c.z as u8, v.color[3]];
    }
    m.append(&planet.transformed(Mat4::from_translation(center)));
    let tilt = Quat::from_rotation_z(0.35) * Quat::from_rotation_x(0.22);
    m.append(
        &ring(1.35 * r, 2.05 * r, 96)
            .transformed(Mat4::from_rotation_translation(tilt, center))
            .painted([214, 196, 160], Look::Plain),
    );
    // The stars: over the whole sky, though the ground and the bay hide
    // most of them.
    for k in 0..900u32 {
        let u = hash(k * 4 + 11);
        let v = hash(k * 4 + 12);
        let y = 2.0 * u - 1.0;
        let a = TAU * v;
        let s = (1.0 - y * y).sqrt();
        let dir = Vec3::new(s * a.cos(), y, s * a.sin());
        let bright = hash(k * 4 + 13);
        let half = 7.0 + 14.0 * bright * bright;
        let tint = hash(k * 4 + 14);
        let color = if tint < 0.15 {
            [170, 190, 255]
        } else if tint > 0.9 {
            [255, 220, 170]
        } else {
            [235, 235, 240]
        };
        block(
            m,
            dir * 9000.0,
            Vec3::splat(half),
            Quat::from_rotation_arc(Vec3::Z, dir),
            color,
            Look::Glow,
        );
    }
}

/// A flat ring about Y, faced both ways.
fn ring(inner: f32, outer: f32, segments: u32) -> Mesh {
    let mut m = Mesh::default();
    for face in [1.0f32, -1.0] {
        let base = m.vertices.len() as u32;
        for s in 0..=segments {
            let a = s as f32 / segments as f32 * std::f32::consts::TAU;
            let (c, sn) = (a.cos(), a.sin());
            for r in [inner, outer] {
                m.vertices.push(vp_quest::mesh::Vertex {
                    pos: [r * c, 0.0, r * sn],
                    normal: [0.0, face, 0.0],
                    color: [255, 255, 255, 0],
                });
            }
        }
        for s in 0..segments {
            let a = base + 2 * s;
            if face > 0.0 {
                m.indices.extend([a, a + 1, a + 2, a + 1, a + 3, a + 2]);
            } else {
                m.indices.extend([a, a + 2, a + 1, a + 1, a + 2, a + 3]);
            }
        }
    }
    m
}
