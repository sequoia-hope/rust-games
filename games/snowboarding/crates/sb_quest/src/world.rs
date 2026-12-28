//! The course as triangles, for a headset's GPU: the snow in chunks along
//! the course, each at three levels of detail, with its trees, rocks and
//! flags baked into one mesh beside it (a draw call a tree is more than a
//! Quest 1 has to give); the gates and kickers; the valley floor and the
//! far peaks; and each course's light, which is the flat game's.
//!
//! The snow samples `sb_sim`'s height function at the course's own rows and
//! columns, as the flat game does: what is drawn is what is ridden. The
//! coarser levels drop rows and columns, but every chunk keeps its first
//! and last row whole, so neighbours at different levels still meet along
//! the same vertices and no crack opens between them.

use glam::{Mat4, Quat, Vec2, Vec3};
use sb_sim::course::{Course, CourseId, FAR, ObstacleKind, PIPE_COPING};
use sb_sim::noise::{fbm, hash, unit};

use crate::mesh::{Look, Mesh, Rgb, Vertex, mix};

/// A course's light and colour (the flat game's `world::Look`, its
/// numbers).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub sky_top: Rgb,
    pub sky_horizon: Rgb,
    pub sky_below: Rgb,
    /// Toward the sun.
    pub sun_dir: Vec3,
    pub sun_color: Rgb,
    /// How strong the sun and the sky's own light are on a surface.
    pub sun: f32,
    pub ambient: Rgb,
    pub sky: f32,
    pub fog: Rgb,
    pub fog_start: f32,
    pub fog_end: f32,
    pub snow: Rgb,
    /// Falling snow, 0 .. 1.
    pub snowfall: f32,
}

pub fn light(id: CourseId) -> Light {
    match id {
        CourseId::Crystal => Light {
            sky_top: [0.12, 0.36, 0.82],
            sky_horizon: [0.68, 0.84, 0.98],
            sky_below: [0.82, 0.88, 0.95],
            sun_dir: Vec3::new(-0.45, 0.62, 0.55).normalize(),
            sun_color: [1.0, 0.97, 0.92],
            sun: 1.0,
            ambient: [0.62, 0.74, 1.0],
            sky: 0.52,
            fog: [0.74, 0.85, 0.97],
            fog_start: 300.0,
            fog_end: 2600.0,
            snow: [0.97, 0.98, 1.0],
            snowfall: 0.0,
        },
        CourseId::Timber => Light {
            sky_top: [0.22, 0.32, 0.62],
            sky_horizon: [0.98, 0.76, 0.56],
            sky_below: [0.86, 0.74, 0.7],
            sun_dir: Vec3::new(0.75, 0.3, -0.35).normalize(),
            sun_color: [1.0, 0.8, 0.58],
            sun: 1.05,
            ambient: [0.55, 0.6, 0.9],
            sky: 0.46,
            fog: [0.9, 0.77, 0.7],
            fog_start: 200.0,
            fog_end: 2000.0,
            snow: [1.0, 0.98, 0.96],
            snowfall: 0.25,
        },
        CourseId::Avalanche => Light {
            sky_top: [0.42, 0.48, 0.58],
            sky_horizon: [0.8, 0.83, 0.88],
            sky_below: [0.8, 0.83, 0.88],
            sun_dir: Vec3::new(0.2, 0.75, 0.6).normalize(),
            sun_color: [0.92, 0.94, 1.0],
            sun: 0.5,
            ambient: [0.75, 0.8, 0.9],
            sky: 0.78,
            fog: [0.8, 0.83, 0.88],
            fog_start: 60.0,
            fog_end: 900.0,
            snow: [0.95, 0.96, 0.98],
            snowfall: 1.0,
        },
        CourseId::Pipe => Light {
            sky_top: [0.1, 0.1, 0.32],
            sky_horizon: [0.95, 0.5, 0.42],
            sky_below: [0.5, 0.36, 0.5],
            sun_dir: Vec3::new(-0.6, 0.22, -0.6).normalize(),
            sun_color: [1.0, 0.62, 0.45],
            sun: 1.1,
            ambient: [0.55, 0.5, 0.95],
            sky: 0.5,
            fog: [0.7, 0.48, 0.55],
            fog_start: 220.0,
            fog_end: 2200.0,
            snow: [1.0, 0.97, 0.98],
            snowfall: 0.0,
        },
    }
}

/// The rows of snow in a chunk.
const CHUNK: usize = 24;
/// Every how many rows and columns the three levels of detail keep.
const LOD_ROWS: [usize; 3] = [1, 4, 8];
const LOD_COLS: [usize; 3] = [1, 2, 4];
/// Nearer than this a chunk is drawn in full; nearer than the second, at
/// the middle level; and its trees in full nearer than the third.
const LOD_NEAR: f32 = 85.0;
const LOD_MID: f32 = 360.0;
const PROPS_NEAR: f32 = 150.0;

/// A stretch of the course: its snow, and what stands on it.
pub struct Chunk {
    pub snow: Mesh,
    /// Where each level of detail's triangles are in `snow.indices`.
    pub lods: [std::ops::Range<usize>; 3],
    /// The trees, rocks and flags, in full and as seen from afar.
    pub props: Mesh,
    pub props_far: Mesh,
    /// A box round all of it.
    pub lo: Vec3,
    pub hi: Vec3,
    /// Points down its centreline, to judge how far it is.
    pub line: [Vec3; 3],
}

/// What of a chunk to draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drawn {
    pub chunk: usize,
    /// Which of `Chunk::lods`.
    pub lod: usize,
    /// The props in full, or the far ones.
    pub props_near: bool,
}

pub struct World {
    pub id: CourseId,
    pub light: Light,
    pub chunks: Vec<Chunk>,
    /// The gates, the kickers' dye and cones.
    pub furniture: Mesh,
    /// The valley floor and the peaks.
    pub scenery: Mesh,
}

impl World {
    pub fn new(course: &Course) -> World {
        let light = light(course.id);
        let rows = course.mesh_rows();
        let cols = course.mesh_columns();
        let trees: Vec<(Mesh, Mesh)> = (0..3).map(|v| (tree(v, false), tree(v, true))).collect();
        let rocks: Vec<Mesh> = (0..4).map(rock).collect();
        let flags = [flag([0.15, 0.4, 0.95]), flag([0.95, 0.25, 0.15])];
        let mut chunks = Vec::new();
        let mut r0 = 0;
        while r0 + 1 < rows.len() {
            let r1 = (r0 + CHUNK).min(rows.len() - 1);
            let (snow, lods) = snow_chunk(course, &light, &rows[r0..=r1], &cols);
            let (s0, s1) = (rows[r0], rows[r1]);
            let last = r1 == rows.len() - 1;
            let mut props = Mesh::default();
            let mut props_far = Mesh::default();
            for o in course
                .obstacles
                .iter()
                .filter(|o| o.s >= s0 && (o.s < s1 || last))
            {
                let yaw = unit(hash(o.variant ^ (o.s * 7.0) as u32)) * std::f32::consts::TAU;
                let m = Mat4::from_scale_rotation_translation(
                    Vec3::splat(o.scale),
                    Quat::from_rotation_y(yaw),
                    o.pos,
                );
                match o.kind {
                    ObstacleKind::Tree => {
                        let (near, far) = &trees[o.variant as usize % 3];
                        props.append_at(near, m);
                        props_far.append_at(far, m);
                    }
                    ObstacleKind::Rock => {
                        let r = &rocks[o.variant as usize % 4];
                        props.append_at(r, m);
                        props_far.append_at(r, m);
                    }
                }
            }
            for k in course
                .markers
                .iter()
                .filter(|k| k.s >= s0 && (k.s < s1 || last))
            {
                let yaw = course.frame(k.s).theta;
                let m = Mat4::from_rotation_translation(Quat::from_rotation_y(-yaw), k.pos);
                props.append_at(&flags[usize::from(k.right_side)], m);
            }
            let (mut lo, mut hi) = snow.bounds();
            for m in [&props, &props_far] {
                if !m.vertices.is_empty() {
                    let (a, b) = m.bounds();
                    lo = lo.min(a);
                    hi = hi.max(b);
                }
            }
            let at = |s: f32| course.world(s, 0.0);
            chunks.push(Chunk {
                snow,
                lods,
                props,
                props_far,
                lo,
                hi,
                line: [at(s0), at(0.5 * (s0 + s1)), at(s1)],
            });
            r0 = r1;
        }
        World {
            id: course.id,
            light,
            chunks,
            furniture: furniture(course),
            scenery: scenery(course, &light),
        }
    }

    /// The chunks an eye at `eye`, looking along `forward`, can see, and
    /// how finely each is to be drawn.
    pub fn visible(&self, eye: Vec3, forward: Vec3) -> Vec<Drawn> {
        // Wider than any headset's two eyes together, and as tall.
        let proj = Mat4::perspective_infinite_rh(2.2, 1.25, 0.05);
        let up = if forward.y.abs() > 0.99 {
            Vec3::Z
        } else {
            Vec3::Y
        };
        let vp = proj * Mat4::look_to_rh(eye, forward, up);
        let far = self.light.fog_end + 200.0;
        let mut out = Vec::new();
        for (i, c) in self.chunks.iter().enumerate() {
            let d = c
                .line
                .iter()
                .map(|p| (*p - eye).length())
                .fold(f32::MAX, f32::min);
            if d > far || !in_view(vp, c.lo, c.hi) {
                continue;
            }
            out.push(Drawn {
                chunk: i,
                lod: if d < LOD_NEAR {
                    0
                } else if d < LOD_MID {
                    1
                } else {
                    2
                },
                props_near: d < PROPS_NEAR,
            });
        }
        out
    }

    /// The triangles `drawn` comes to: what a frame costs.
    pub fn triangles(&self, drawn: &[Drawn]) -> usize {
        drawn
            .iter()
            .map(|d| {
                let c = &self.chunks[d.chunk];
                c.lods[d.lod].len() / 3
                    + if d.props_near {
                        c.props.triangles()
                    } else {
                        c.props_far.triangles()
                    }
            })
            .sum::<usize>()
            + self.furniture.triangles()
            + self.scenery.triangles()
    }
}

/// Whether any of the box `lo .. hi` may be inside the view `vp`: no, only
/// when all of it is beyond one side.
fn in_view(vp: Mat4, lo: Vec3, hi: Vec3) -> bool {
    let mut out = [true; 5];
    for i in 0..8 {
        let p = Vec3::new(
            if i & 1 == 0 { lo.x } else { hi.x },
            if i & 2 == 0 { lo.y } else { hi.y },
            if i & 4 == 0 { lo.z } else { hi.z },
        );
        let c = vp * p.extend(1.0);
        out[0] &= c.x < -c.w;
        out[1] &= c.x > c.w;
        out[2] &= c.y < -c.w;
        out[3] &= c.y > c.w;
        out[4] &= c.w < 0.0;
    }
    !out.iter().any(|o| *o)
}

/// One chunk of the snow: the rows given, every column, and its triangles
/// at each level of detail. The inside of a bend is pulled in short of the
/// centre of curvature, so the ribbon of snow never folds over itself far
/// up the valley walls.
fn snow_chunk(
    course: &Course,
    light: &Light,
    rows: &[f32],
    cols: &[f32],
) -> (Mesh, [std::ops::Range<usize>; 3]) {
    let (nr, nc) = (rows.len(), cols.len());
    let mut pos = Vec::with_capacity(nr * nc);
    let mut uu = Vec::with_capacity(nr * nc);
    for &s in rows {
        let f = course.frame(s);
        for &u in cols {
            let u = if f.kappa * u > 0.6 { 0.6 / f.kappa } else { u };
            let p = f.center + f.right * u;
            pos.push(Vec3::new(p.x, course.height(s, u), p.z));
            uu.push(u);
        }
    }
    let at = |r: usize, c: usize| pos[r * nc + c];
    let snow = light.snow;
    let shade = mix(snow, [0.82, 0.88, 0.98], 0.6);
    let rock = [0.34, 0.32, 0.33];
    let rock_dark = [0.22, 0.21, 0.23];
    let dye = [0.15, 0.4, 0.95];
    let mut m = Mesh::default();
    m.vertices.reserve(nr * nc);
    for r in 0..nr {
        let s = rows[r];
        let hw = course.half_width(s);
        let pw = course.pipe_weight(s);
        for c in 0..nc {
            let du = at(r, (c + 1).min(nc - 1)) - at(r, c.saturating_sub(1));
            let u = uu[r * nc + c];
            // Chunks share their edge rows; at a chunk's edge the step
            // either side is the course's own.
            let ds = if r == 0 || r == nr - 1 {
                course.world(s + 0.5, u) - course.world(s - 0.5, u)
            } else {
                at(r + 1, c) - at(r - 1, c)
            };
            let n = du.cross(ds).normalize_or(Vec3::Y);
            let p = at(r, c);
            let off = (u.abs() - hw).max(0.0);
            // Rock where it is too steep to hold snow, and out on the walls.
            let n1 = fbm(p.x * 0.02, p.z * 0.02, 99, 3);
            let steep = ((0.62 - n.y) * 6.0 + n1 * 1.5 + if off > 60.0 { 0.3 } else { -1.0 })
                .clamp(0.0, 1.0);
            let wind = fbm(p.x * 0.06, p.z * 0.06, 7, 2) * 0.5 + 0.5;
            let mut col = mix(
                snow,
                shade,
                wind * 0.35 + if off > 1.0 { 0.15 } else { 0.0 },
            );
            let mut look = Look::Snow;
            if steep > 0.0 && pw < 0.5 {
                col = mix(col, mix(rock, rock_dark, n1 * 0.5 + 0.5), steep);
                if steep > 0.6 {
                    look = Look::Rock;
                }
            }
            // The pipe's coping and its centre line, dyed.
            if pw > 0.5 && ((u.abs() - PIPE_COPING).abs() < 0.3 || u.abs() < 0.12) {
                col = dye;
            }
            // Groomed: the piste, short of its edges; the pipe to its coping.
            let edge = if pw > 0.5 { PIPE_COPING } else { hw };
            let groomed = ((edge - u.abs()) / 2.0).clamp(0.0, 1.0);
            let i = m.vertex(p, n, col, look);
            m.vertices[i as usize].st = [u, groomed];
        }
    }
    let mut lods = [0..0, 0..0, 0..0];
    for (l, (every_row, every_col)) in LOD_ROWS.into_iter().zip(LOD_COLS).enumerate() {
        let start = m.indices.len();
        let keep = |n: usize, every: usize| {
            let mut kept: Vec<usize> = (0..n).step_by(every).collect();
            if kept.last() != Some(&(n - 1)) {
                kept.push(n - 1);
            }
            kept
        };
        let (kr, kc) = (keep(nr, every_row), keep(nc, every_col));
        let at = |r: usize, c: usize| (r * nc + c) as u32;
        for (band, w) in kr.windows(2).enumerate() {
            let edge = if every_col == 1 {
                None
            } else if band == 0 {
                Some(true)
            } else if band + 2 == kr.len() {
                Some(false)
            } else {
                None
            };
            for cw in kc.windows(2) {
                let (c0, c1) = (cw[0], cw[1]);
                match edge {
                    // A chunk's first and last rows keep every column, so
                    // it meets its neighbour vertex for vertex: a fan from
                    // the full row to the thinned one.
                    Some(first) if kr.len() > 2 => {
                        let (full, thin) = if first { (w[0], w[1]) } else { (w[1], w[0]) };
                        let mid = c0 + (c1 - c0).div_ceil(2);
                        for c in c0..c1 {
                            let to = at(thin, if c < mid { c0 } else { c1 });
                            if first {
                                m.indices.extend([at(full, c), at(full, c + 1), to]);
                            } else {
                                m.indices.extend([to, at(full, c + 1), at(full, c)]);
                            }
                        }
                        if first {
                            m.indices
                                .extend([at(full, mid), at(thin, c1), at(thin, c0)]);
                        } else {
                            m.indices
                                .extend([at(thin, c0), at(thin, c1), at(full, mid)]);
                        }
                    }
                    // Too few rows to thin the columns between.
                    Some(_) => {
                        for c in c0..c1 {
                            let (a, b) = (at(w[0], c), at(w[0], c + 1));
                            let (cc, d) = (at(w[1], c), at(w[1], c + 1));
                            m.indices.extend([a, b, d, a, d, cc]);
                        }
                    }
                    None => {
                        let (a, b) = (at(w[0], c0), at(w[0], c1));
                        let (cc, d) = (at(w[1], c0), at(w[1], c1));
                        m.indices.extend([a, b, d, a, d, cc]);
                    }
                }
            }
        }
        lods[l] = start..m.indices.len();
    }
    (m, lods)
}

/// A tree in its own frame, as the flat game's; `far` is the few triangles
/// it is from across the valley.
fn tree(variant: u32, far: bool) -> Mesh {
    let mut b = Mesh::default();
    let trunk = [0.32, 0.2, 0.12];
    let green = [[0.06, 0.2, 0.12], [0.08, 0.24, 0.13], [0.05, 0.17, 0.14]][variant as usize % 3];
    let snow = [0.92, 0.95, 1.0];
    let layers = 3 + variant % 2;
    let mut y = 1.3;
    let mut r = 2.3 - 0.2 * variant as f32;
    if far {
        // One cone to the top, its snow where the real one's is.
        let top = y
            + (0..layers)
                .map(|l| (3.3 - 0.35 * l as f32) * 0.55)
                .sum::<f32>()
            + 1.2;
        b.cone(
            Vec3::Y * 0.6,
            r * 0.9,
            0.0,
            top - 0.6,
            5,
            green,
            mix(green, snow, 0.9),
            0.2,
            variant,
            false,
        );
        return b;
    }
    b.cone(Vec3::ZERO, 0.32, 0.18, 2.2, 5, trunk, trunk, 0.0, 0, false);
    for l in 0..layers {
        let h = 3.3 - 0.35 * l as f32;
        b.cone(
            Vec3::Y * y,
            r,
            0.0,
            h,
            8,
            green,
            mix(green, snow, 0.9),
            0.25,
            variant * 31 + l,
            // Only the lowest skirt is ever seen from under.
            l == 0,
        );
        y += h * 0.55;
        r *= 0.74;
    }
    b
}

fn rock(variant: u32) -> Mesh {
    let mut b = Mesh::default();
    b.ball(
        Vec3::Y * 0.4,
        Vec3::new(1.0, 0.7, 1.0),
        0.5,
        variant * 101 + 3,
        [0.36, 0.34, 0.35],
        [0.93, 0.95, 1.0],
    );
    b
}

fn flag(color: Rgb) -> Mesh {
    let mut b = Mesh::default();
    let q = Quat::IDENTITY;
    b.cuboid(
        Vec3::Y * 1.0,
        q,
        Vec3::new(0.035, 1.0, 0.035),
        [0.95; 3],
        Look::Plain,
    );
    b.cuboid(
        Vec3::new(0.0, 1.68, 0.32),
        q,
        Vec3::new(0.01, 0.28, 0.32),
        color,
        Look::Bright,
    );
    b
}

/// The kickers' dyed lips and cones, and the start and finish gates.
fn furniture(course: &Course) -> Mesh {
    let mut b = Mesh::default();
    let dye = [0.1, 0.35, 0.95];
    for k in &course.kickers {
        let n = 12;
        for i in 0..n {
            let u0 = k.u - k.half_width + 2.0 * k.half_width * i as f32 / n as f32;
            let u1 = k.u - k.half_width + 2.0 * k.half_width * (i + 1) as f32 / n as f32;
            let s = k.s - 0.12;
            let lift = Vec3::Y * 0.03;
            let a = course.world(s, u0) + lift;
            let bb = course.world(s, u1) + lift;
            let c = course.world(s - 0.7, u1) + lift;
            let d = course.world(s - 0.7, u0) + lift;
            b.quad(a, d, c, bb, dye, Look::Bright);
        }
        for side in [-1.0, 1.0] {
            let base = course.world(k.s - 0.5, k.u + side * (k.half_width + 1.6));
            b.cone(
                base,
                0.25,
                0.0,
                0.8,
                8,
                [1.0, 0.45, 0.05],
                [1.0, 0.6, 0.2],
                0.0,
                1,
                false,
            );
        }
    }
    for (s, finish) in [(course.start_s + 1.0, false), (course.finish_s, true)] {
        let f = course.frame(s);
        let hw = if course.pipe_weight(s) > 0.5 {
            PIPE_COPING
        } else {
            course.half_width(s)
        }
        .min(16.0);
        let ground = course
            .world(s, 0.0)
            .y
            .min(course.world(s, -hw).y)
            .min(course.world(s, hw).y);
        let m = Mat4::from_rotation_translation(
            Quat::from_rotation_y(-f.theta),
            Vec3::new(f.center.x, ground - 0.5, f.center.z),
        );
        b.append_at(&gate(hw, finish), m);
    }
    b
}

/// A gate across the piste, `hw` either side of the centre, in the gate's
/// own frame (x across, -z downhill).
fn gate(hw: f32, finish: bool) -> Mesh {
    let mut b = Mesh::default();
    let q = Quat::IDENTITY;
    let h = 7.5;
    for side in [-1.0, 1.0] {
        b.cuboid(
            Vec3::new(side * (hw + 0.6), h * 0.5, 0.0),
            q,
            Vec3::new(0.35, h * 0.5, 0.35),
            [0.85, 0.85, 0.9],
            Look::Plain,
        );
    }
    let n = 24;
    let w = 2.0 * (hw + 0.6) / n as f32;
    for i in 0..n {
        let x = -(hw + 0.6) + w * (i as f32 + 0.5);
        for row in 0..2 {
            let c = if finish {
                if (i + row) % 2 == 0 {
                    [0.05; 3]
                } else {
                    [0.97; 3]
                }
            } else if i % 2 == 0 {
                [0.9, 0.12, 0.1]
            } else {
                [0.98, 0.95, 0.9]
            };
            b.cuboid(
                Vec3::new(x, h - 0.45 - row as f32 * 0.7, 0.0),
                q,
                Vec3::new(w * 0.5, 0.35, 0.12),
                c,
                Look::Bright,
            );
        }
    }
    b
}

/// The valley's floor far below, and a ring of peaks, each pushed out until
/// its foot is clear of the whole valley the course runs down.
fn scenery(course: &Course, light: &Light) -> Mesh {
    let top = course.world(0.0, 0.0);
    let bottom = course.world(course.length, 0.0);
    let mid = (top + bottom) * 0.5;
    let snow = light.snow;
    let rock = [0.3, 0.29, 0.32];
    let mut b = Mesh::default();
    let y = bottom.y - 25.0;
    let e = 6000.0;
    b.quad(
        Vec3::new(mid.x - e, y, mid.z + e),
        Vec3::new(mid.x + e, y, mid.z + e),
        Vec3::new(mid.x + e, y, mid.z - e),
        Vec3::new(mid.x - e, y, mid.z - e),
        mix(snow, [0.8, 0.86, 0.96], 0.3),
        Look::Plain,
    );
    let span = (top - bottom).length().max(600.0);
    let path: Vec<Vec3> = (0..=(course.length / 25.0) as usize)
        .map(|k| course.frame(k as f32 * 25.0).center)
        .collect();
    let clearance = FAR + course.half_width(course.finish_s) + 120.0;
    for i in 0..26u32 {
        let a = std::f32::consts::TAU * (i as f32 + unit(hash(i * 3 + course.seed)) * 0.6) / 26.0;
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let mut dist = span * 0.6 + 500.0 + unit(hash(i * 7 + 1)) * 900.0;
        let h = top.y - y + 250.0 + unit(hash(i * 11 + 5)) * 700.0;
        let r = h * (0.8 + unit(hash(i * 13)) * 0.5);
        for _ in 0..40 {
            let base = Vec3::new(mid.x, y, mid.z) + out * dist;
            let near = path
                .iter()
                .map(|p| Vec2::new(p.x - base.x, p.z - base.z).length())
                .fold(f32::MAX, f32::min);
            let need = r + clearance;
            if near >= need {
                break;
            }
            dist += need - near + 10.0;
        }
        let base = Vec3::new(mid.x, y, mid.z) + out * dist;
        b.cone(base, r, 0.0, h, 9, rock, snow, 0.45, i, false);
    }
    for v in &mut b.vertices {
        if v.color[3] == Look::Plain as u8 && v.pos[1] > y + 1.0 {
            v.color[3] = Look::Rock as u8;
        }
    }
    b
}

/// A vertex of the snow nearest a point of the course: for tests.
pub fn snow_under(chunk: &Chunk, p: Vec3) -> Option<&Vertex> {
    chunk.snow.vertices.iter().min_by(|a, b| {
        let d = |v: &Vertex| Vec2::new(v.pos[0] - p.x, v.pos[2] - p.z).length_squared();
        d(a).total_cmp(&d(b))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_drawn_is_what_is_ridden() {
        for id in CourseId::ALL {
            let course = Course::new(id);
            let w = World::new(&course);
            let mut checked = 0;
            for c in &w.chunks {
                for v in c.snow.vertices.iter().step_by(97) {
                    let p = Vec3::from(v.pos);
                    let (s, u) = course.locate(p, 0.5 * (course.start_s + course.finish_s));
                    // Out on the walls of a bend the ribbon is pulled in,
                    // and `locate` has more than one answer.
                    if u.abs() > course.half_width(s) + 20.0 {
                        continue;
                    }
                    let g = course.ground(p, s);
                    assert!((g.height - p.y).abs() < 0.05, "{id:?} at s {s:.0} u {u:.0}");
                    checked += 1;
                }
            }
            assert!(checked > 200, "{id:?}: {checked} vertices checked");
        }
    }

    #[test]
    fn chunks_meet_along_the_same_vertices_at_every_level() {
        let course = Course::new(CourseId::Timber);
        let w = World::new(&course);
        let nc = course.mesh_columns().len();
        for pair in w.chunks.windows(2) {
            let (a, b) = (&pair[0].snow, &pair[1].snow);
            let last = &a.vertices[a.vertices.len() - nc..];
            let first = &b.vertices[..nc];
            for (x, y) in last.iter().zip(first) {
                assert_eq!(x.pos, y.pos);
            }
            // Every level of each uses all of those edge vertices.
            for (m, edge) in [(a, a.vertices.len() - nc..a.vertices.len()), (b, 0..nc)] {
                for l in 0..3 {
                    let lod = &pair[usize::from(std::ptr::eq(m, b))].lods[l];
                    let used: std::collections::BTreeSet<u32> =
                        m.indices[lod.clone()].iter().copied().collect();
                    assert!(edge.clone().all(|i| used.contains(&(i as u32))));
                }
            }
        }
    }

    #[test]
    fn a_frame_fits_a_headset() {
        // From the gate to the finish, looking down the course: the
        // triangles of a frame stay within a budget (a guess at what a
        // Quest 1 draws at 72 Hz, to be corrected by the headset's own
        // frame times: `stats=1` in dev.txt).
        for id in CourseId::ALL {
            let course = Course::new(id);
            let w = World::new(&course);
            let mut worst = 0;
            let mut s = course.start_s;
            while s < course.finish_s {
                let f = course.frame(s);
                let eye = course.world(s, 0.0) + Vec3::Y * 1.7;
                let drawn = w.visible(eye, f.dir);
                assert!(
                    drawn.iter().any(|d| d.lod == 0),
                    "{id:?}: the snow underfoot is drawn"
                );
                worst = worst.max(w.triangles(&drawn));
                s += 60.0;
            }
            let s = 0.4 * (course.start_s + course.finish_s);
            let drawn = w.visible(course.world(s, 0.0) + Vec3::Y * 1.7, course.frame(s).dir);
            let snow: usize = drawn
                .iter()
                .map(|d| w.chunks[d.chunk].lods[d.lod].len() / 3)
                .sum();
            let props =
                w.triangles(&drawn) - snow - w.furniture.triangles() - w.scenery.triangles();
            println!(
                "{id:?}: {} chunks, {} obstacles, {} columns; mid-course {} drawn: snow {snow}, props {props}, furniture {}, scenery {}; at most {worst} triangles a frame",
                w.chunks.len(),
                course.obstacles.len(),
                course.mesh_columns().len(),
                drawn.len(),
                w.furniture.triangles(),
                w.scenery.triangles()
            );
            assert!(worst < 120_000, "{id:?}: {worst} triangles in a frame");
        }
    }

    #[test]
    fn what_is_behind_is_not_drawn_and_what_is_ahead_is() {
        let course = Course::new(CourseId::Crystal);
        let w = World::new(&course);
        let s = 0.5 * (course.start_s + course.finish_s);
        let f = course.frame(s);
        let eye = course.world(s, 0.0) + Vec3::Y * 1.7;
        let ahead = w.visible(eye, f.dir);
        let behind = w.visible(eye, -f.dir);
        let here = w
            .chunks
            .iter()
            .position(|c| (c.line[1] - eye).length() < 60.0)
            .expect("a chunk here");
        assert!(ahead.iter().any(|d| d.chunk == here + 2));
        assert!(
            !ahead.iter().any(|d| d.chunk + 3 < here),
            "far uphill is behind"
        );
        assert!(behind.iter().any(|d| d.chunk + 2 == here));
        assert!(!behind.iter().any(|d| d.chunk > here + 3));
    }
}
