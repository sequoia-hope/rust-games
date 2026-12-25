//! Triangles to draw: plain data built on the CPU, by hand, as the flat
//! game builds its own (trees, rocks, flags and gates are made, not
//! loaded).

use glam::{Mat4, Quat, Vec3};
use sb_sim::noise::{hash, unit};
use std::f32::consts::TAU;

/// What a surface is drawn as: the shader picks its detail by this.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Look {
    /// Its colour, lit.
    Plain = 0,
    /// The snow: groomed where it is piste (`Vertex::st`), sparkling, and
    /// where the riders' shadows fall.
    Snow = 1,
    /// Bare rock and far peaks.
    Rock = 2,
    /// Its colour, unlit: flags, gates and the dye on the snow, which must
    /// read in any light.
    Bright = 3,
}

/// An sRGB colour, 0 .. 1 a component.
pub type Rgb = [f32; 3];

pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

/// One vertex: 36 bytes. The colour is sRGB, its alpha the [`Look`]; `st`
/// is the course's own coordinates on the snow (metres along, metres
/// across; the across is past 1000 off the piste), and nothing elsewhere.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub color: [u8; 4],
    pub st: [f32; 2],
}

impl Vertex {
    pub const SIZE: usize = 36;
}

fn bytes(c: Rgb, look: Look) -> [u8; 4] {
    let b = c.map(|x| (x.clamp(0.0, 1.0) * 255.0).round() as u8);
    [b[0], b[1], b[2], look as u8]
}

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl Mesh {
    /// The vertices' bytes, as the GPU takes them.
    pub fn vertex_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.vertices.len() * Vertex::SIZE);
        for v in &self.vertices {
            for x in v.pos.iter().chain(&v.normal) {
                out.extend_from_slice(&x.to_le_bytes());
            }
            out.extend_from_slice(&v.color);
            for x in &v.st {
                out.extend_from_slice(&x.to_le_bytes());
            }
        }
        out
    }

    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    pub fn append(&mut self, other: &Mesh) {
        let base = self.vertices.len() as u32;
        self.vertices.extend_from_slice(&other.vertices);
        self.indices.extend(other.indices.iter().map(|i| i + base));
    }

    /// `other`, moved by `m` (a rotation, a translation and an even
    /// scale), added to this.
    pub fn append_at(&mut self, other: &Mesh, m: Mat4) {
        let base = self.vertices.len() as u32;
        self.vertices.extend(other.vertices.iter().map(|v| {
            Vertex {
                pos: m.transform_point3(Vec3::from(v.pos)).to_array(),
                normal: m
                    .transform_vector3(Vec3::from(v.normal))
                    .normalize_or_zero()
                    .to_array(),
                ..*v
            }
        }));
        self.indices.extend(other.indices.iter().map(|i| i + base));
    }

    pub fn vertex(&mut self, p: Vec3, n: Vec3, c: Rgb, look: Look) -> u32 {
        self.vertices.push(Vertex {
            pos: p.to_array(),
            normal: n.to_array(),
            color: bytes(c, look),
            st: [0.0; 2],
        });
        (self.vertices.len() - 1) as u32
    }

    /// A flat-shaded triangle, counter-clockwise seen from its front.
    pub fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, col: Rgb, look: Look) {
        let n = (b - a).cross(c - a).normalize_or(Vec3::Y);
        let i = self.vertex(a, n, col, look);
        self.vertex(b, n, col, look);
        self.vertex(c, n, col, look);
        self.indices.extend([i, i + 1, i + 2]);
    }

    /// A flat-shaded triangle coloured by how much it faces up: `up` where
    /// it does (snow on top), `side` where it does not.
    pub fn tri_snowy(&mut self, a: Vec3, b: Vec3, c: Vec3, side: Rgb, up: Rgb, k: f32) {
        let n = (b - a).cross(c - a).normalize_or(Vec3::Y);
        let col = mix(side, up, ((n.y - 0.35) * k).clamp(0.0, 1.0));
        self.tri(a, b, c, col, Look::Plain);
    }

    pub fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, col: Rgb, look: Look) {
        let n = (b - a).cross(c - a).normalize_or(Vec3::Y);
        let i = self.vertex(a, n, col, look);
        self.vertex(b, n, col, look);
        self.vertex(c, n, col, look);
        self.vertex(d, n, col, look);
        self.indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
    }

    /// A box about `center`, turned by `rot`, with half extents `h`.
    pub fn cuboid(&mut self, center: Vec3, rot: Quat, h: Vec3, col: Rgb, look: Look) {
        let p = |x: f32, y: f32, z: f32| center + rot * Vec3::new(x * h.x, y * h.y, z * h.z);
        let faces = [
            [
                p(-1., -1., 1.),
                p(1., -1., 1.),
                p(1., 1., 1.),
                p(-1., 1., 1.),
            ],
            [
                p(1., -1., -1.),
                p(-1., -1., -1.),
                p(-1., 1., -1.),
                p(1., 1., -1.),
            ],
            [
                p(1., -1., 1.),
                p(1., -1., -1.),
                p(1., 1., -1.),
                p(1., 1., 1.),
            ],
            [
                p(-1., -1., -1.),
                p(-1., -1., 1.),
                p(-1., 1., 1.),
                p(-1., 1., -1.),
            ],
            [
                p(-1., 1., 1.),
                p(1., 1., 1.),
                p(1., 1., -1.),
                p(-1., 1., -1.),
            ],
            [
                p(-1., -1., -1.),
                p(1., -1., -1.),
                p(1., -1., 1.),
                p(-1., -1., 1.),
            ],
        ];
        for [a, b, c, d] in faces {
            self.quad(a, b, c, d, col, look);
        }
    }

    /// A cone (or a frustum, with `top_r` > 0) standing on `base`, its
    /// ring jittered by `jitter` from `seed`; `under` closes it below.
    #[allow(clippy::too_many_arguments)]
    pub fn cone(
        &mut self,
        base: Vec3,
        r: f32,
        top_r: f32,
        h: f32,
        seg: u32,
        side: Rgb,
        up: Rgb,
        jitter: f32,
        seed: u32,
        under: bool,
    ) {
        let ring = |i: u32, radius: f32, y: f32| {
            let i = i % seg;
            let a = TAU * i as f32 / seg as f32;
            let j = 1.0 + jitter * (unit(hash(seed ^ i)) - 0.5);
            base + Vec3::new(a.cos() * radius * j, y, a.sin() * radius * j)
        };
        for i in 0..seg {
            let (a0, a1) = (ring(i, r, 0.0), ring(i + 1, r, 0.0));
            if top_r > 0.0 {
                let (b0, b1) = (ring(i, top_r, h), ring(i + 1, top_r, h));
                self.tri_snowy(a0, b1, a1, side, up, 2.0);
                self.tri_snowy(a0, b0, b1, side, up, 2.0);
            } else {
                self.tri_snowy(a0, base + Vec3::Y * h, a1, side, up, 2.2);
            }
            if under {
                self.tri(a0, a1, base, mix(side, [0.0; 3], 0.4), Look::Plain);
            }
        }
    }

    /// A low-poly lumpy ball: a rock, or (smooth, `lump` 0) a head.
    pub fn ball(&mut self, center: Vec3, r: Vec3, lump: f32, seed: u32, side: Rgb, up: Rgb) {
        let t = (1.0 + 5f32.sqrt()) / 2.0;
        let mut v = [
            Vec3::new(-1., t, 0.),
            Vec3::new(1., t, 0.),
            Vec3::new(-1., -t, 0.),
            Vec3::new(1., -t, 0.),
            Vec3::new(0., -1., t),
            Vec3::new(0., 1., t),
            Vec3::new(0., -1., -t),
            Vec3::new(0., 1., -t),
            Vec3::new(t, 0., -1.),
            Vec3::new(t, 0., 1.),
            Vec3::new(-t, 0., -1.),
            Vec3::new(-t, 0., 1.),
        ];
        for (i, p) in v.iter_mut().enumerate() {
            let j = 1.0 + lump * (unit(hash(seed.wrapping_add(i as u32 * 77))) - 0.5);
            *p = p.normalize() * r * j;
        }
        const F: [[usize; 3]; 20] = [
            [0, 11, 5],
            [0, 5, 1],
            [0, 1, 7],
            [0, 7, 10],
            [0, 10, 11],
            [1, 5, 9],
            [5, 11, 4],
            [11, 10, 2],
            [10, 7, 6],
            [7, 1, 8],
            [3, 9, 4],
            [3, 4, 2],
            [3, 2, 6],
            [3, 6, 8],
            [3, 8, 9],
            [4, 9, 5],
            [2, 4, 11],
            [6, 2, 10],
            [8, 6, 7],
            [9, 8, 1],
        ];
        for [a, b, c] in F {
            self.tri_snowy(center + v[a], center + v[b], center + v[c], side, up, 2.5);
        }
    }

    /// The least and the greatest corner of a box round every vertex.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        for v in &self.vertices {
            lo = lo.min(Vec3::from(v.pos));
            hi = hi.max(Vec3::from(v.pos));
        }
        (lo, hi)
    }
}

/// A box of half a metre each way about the origin, white: scaled and
/// tinted, it is every part of a rider.
pub fn unit_box() -> Mesh {
    let mut m = Mesh::default();
    m.cuboid(
        Vec3::ZERO,
        Quat::IDENTITY,
        Vec3::splat(0.5),
        [1.0; 3],
        Look::Plain,
    );
    m
}

/// A ball a metre across, white, smooth enough for a helmet.
pub fn unit_ball() -> Mesh {
    let mut m = Mesh::default();
    m.ball(Vec3::ZERO, Vec3::splat(0.5), 0.0, 0, [1.0; 3], [1.0; 3]);
    // Round, not faceted: each vertex's normal is its own direction.
    for v in &mut m.vertices {
        v.normal = Vec3::from(v.pos).normalize_or(Vec3::Y).to_array();
    }
    m
}

/// The matrix that puts [`unit_box`] from `a` to `b`, `w` wide and `d`
/// deep across that line.
pub fn limb(a: Vec3, b: Vec3, w: f32, d: f32) -> Mat4 {
    let along = b - a;
    let len = along.length().max(1e-4);
    let rot = Quat::from_rotation_arc(Vec3::Y, along / len);
    Mat4::from_scale_rotation_translation(Vec3::new(w, len, d), rot, (a + b) * 0.5)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_vertex_is_its_bytes() {
        assert_eq!(std::mem::size_of::<Vertex>(), Vertex::SIZE);
        let mut m = Mesh::default();
        m.cuboid(
            Vec3::ZERO,
            Quat::IDENTITY,
            Vec3::ONE,
            [1.0, 0.5, 0.0],
            Look::Bright,
        );
        assert_eq!(m.vertex_bytes().len(), 24 * Vertex::SIZE);
        assert_eq!(m.triangles(), 12);
        assert_eq!(m.vertices[0].color, [255, 128, 0, Look::Bright as u8]);
    }

    #[test]
    fn faces_look_outward() {
        let mut m = Mesh::default();
        m.cuboid(Vec3::ZERO, Quat::IDENTITY, Vec3::ONE, [1.0; 3], Look::Plain);
        m.cone(
            Vec3::ZERO,
            1.0,
            0.0,
            2.0,
            7,
            [0.2; 3],
            [1.0; 3],
            0.0,
            1,
            false,
        );
        for t in m.indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(m.vertices[t[i] as usize].pos));
            let n = (b - a).cross(c - a);
            let mid = (a + b + c) / 3.0 - Vec3::Y * 0.5;
            assert!(n.dot(mid) > 0.0, "a face of {a} {b} {c} looks inward");
        }
    }

    #[test]
    fn a_limb_reaches_from_end_to_end() {
        let (a, b) = (Vec3::new(1.0, 0.0, 2.0), Vec3::new(1.5, 0.9, 1.7));
        let m = limb(a, b, 0.1, 0.2);
        assert!((m.transform_point3(Vec3::new(0.0, -0.5, 0.0)) - a).length() < 1e-5);
        assert!((m.transform_point3(Vec3::new(0.0, 0.5, 0.0)) - b).length() < 1e-5);
    }
}
