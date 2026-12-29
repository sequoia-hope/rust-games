//! The level as one mesh for the clients: every part's triangles, cut small
//! enough to carry the baked light at their corners.

use rapier3d::prelude::*;

use super::light::{self, Light};
use crate::parts::{Part, Shape};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vert {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    /// sRGB.
    pub color: [u8; 3],
    /// [`crate::parts::Look`].
    pub look: u8,
    /// [`Light::encode`]d.
    pub light: [u8; 6],
}

#[derive(Clone, Debug, Default)]
pub struct LevelMesh {
    pub verts: Vec<Vert>,
    pub indices: Vec<u32>,
}

/// The workshop and its yard, lit.
pub fn level() -> LevelMesh {
    let mut m = LevelMesh::of(&super::parts());
    if let Some(bytes) = light::baked(&m) {
        for (v, l) in m.verts.iter_mut().zip(bytes.as_chunks::<6>().0) {
            v.light = *l;
        }
    }
    m
}

/// The door's curtain, in its own frame (its clients light it by probe).
pub fn curtain() -> LevelMesh {
    LevelMesh::of(&super::building::curtain())
}

/// The country past the fence, picture only: open ground to low hills. The
/// roads and the forest come with milestone 3.
pub fn land() -> LevelMesh {
    let mut m = LevelMesh::default();
    let rings = [
        6.0f32, 24.0, 32.0, 44.0, 62.0, 85.0, 115.0, 150.0, 190.0, 240.0, 320.0,
    ];
    let n = 72u32;
    let at = |r: f32, k: u32| {
        let a = k as f32 / n as f32 * std::f32::consts::TAU;
        let rise = ((r - 60.0) / 130.0).clamp(0.0, 1.0);
        let hills = 11.0 + 6.0 * (3.0 * a + 0.5).sin() + 4.0 * (7.0 * a + 0.02 * r).sin();
        let y = -0.45 + rise * rise * (3.0 - 2.0 * rise) * hills;
        Vector::new(r * a.cos(), y, -3.0 - r * a.sin())
    };
    for (j, &r) in rings.iter().enumerate() {
        for k in 0..n {
            let out = at(r + 2.0, k) - at(r - 2.0, k);
            let round = at(r, k + 1) - at(r, (k + n - 1) % n);
            let g = out.cross(round).normalize();
            let p = at(r, k);
            let far = j as f32 / rings.len() as f32;
            m.verts.push(Vert {
                pos: [p.x, p.y, p.z],
                normal: [g.x, g.y, g.z],
                color: [118 - (34.0 * far) as u8, 118 - (14.0 * far) as u8, 70],
                look: crate::parts::Look::Grass as u8,
                light: Light::DAY.encode(),
            });
            if j > 0 {
                let (a, b) = ((j as u32 - 1) * n + k, (j as u32 - 1) * n + (k + 1) % n);
                m.indices.extend([a, a + n, b + n, a, b + n, b]);
            }
        }
    }
    m
}

impl LevelMesh {
    pub fn of(parts: &[Part]) -> Self {
        let mut m = Self::default();
        for p in parts {
            m.add(p);
        }
        m
    }

    /// Changes when any corner moves by a millimetre or changes its paint.
    pub fn fingerprint(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut eat = |x: i64| {
            h ^= x as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        };
        for v in &self.verts {
            for x in v.pos {
                eat((x * 1e3).round() as i64);
            }
            for c in v.color {
                eat(c.into());
            }
            eat(v.look.into());
        }
        for l in light::lamps() {
            for x in l.at.into_iter().chain(l.color) {
                eat((x * 1e3).round() as i64);
            }
        }
        h
    }

    fn vert(&mut self, p: &Part, at: Vector, normal: Vector) -> u32 {
        let (a, n) = (p.pose.transform_point(at), p.pose.rotation * normal);
        self.verts.push(Vert {
            pos: [a.x, a.y, a.z],
            normal: [n.x, n.y, n.z],
            color: p.paint.color,
            look: p.paint.look as u8,
            light: Light::DAY.encode(),
        });
        self.verts.len() as u32 - 1
    }

    fn add(&mut self, p: &Part) {
        match &p.shape {
            Shape::Box([x, y, z]) => self.cuboid(p, Vector::new(*x, *y, *z)),
            Shape::Round { bottom, top, half } => self.round(p, *bottom, *top, *half),
            Shape::Ball(r) => self.ball(p, *r),
            Shape::Hull(points) => {
                let hull = ColliderBuilder::convex_hull(points)
                    .expect("a hull")
                    .build();
                let (v, t) = hull
                    .shape()
                    .as_convex_polyhedron()
                    .expect("a hull")
                    .to_trimesh();
                for [a, b, c] in t {
                    let t = [v[a as usize], v[b as usize], v[c as usize]];
                    let n = (t[1] - t[0]).cross(t[2] - t[0]);
                    if n.length() > 1e-9 {
                        self.triangle(p, t, n.normalize());
                    }
                }
            }
            Shape::Field {
                nx,
                nz,
                size,
                heights,
            } => self.field(p, *nx, *nz, *size, heights),
        }
    }

    /// A flat triangle, cut in four until its edges are short enough.
    fn triangle(&mut self, p: &Part, [a, b, c]: [Vector; 3], n: Vector) {
        let long = (b - a).length().max((c - b).length()).max((a - c).length());
        if long > 1.6 * p.cell {
            let (ab, bc, ca) = (0.5 * (a + b), 0.5 * (b + c), 0.5 * (c + a));
            for t in [[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]] {
                self.triangle(p, t, n);
            }
            return;
        }
        let i = [a, b, c].map(|q| self.vert(p, q, n));
        self.indices.extend(i);
    }

    fn cuboid(&mut self, p: &Part, h: Vector) {
        for (n, u, v) in [
            (Vector::X, Vector::NEG_Z, Vector::Y),
            (Vector::NEG_X, Vector::Z, Vector::Y),
            (Vector::Y, Vector::X, Vector::NEG_Z),
            (Vector::NEG_Y, Vector::X, Vector::Z),
            (Vector::Z, Vector::X, Vector::Y),
            (Vector::NEG_Z, Vector::NEG_X, Vector::Y),
        ] {
            // Nobody sees the underside of what stands on the ground.
            let (down, face) = ((p.pose.rotation * n).y, p.pose.transform_point(n * h).y);
            if down < -0.999 && face < 0.03 {
                continue;
            }
            let (lu, lv) = ((u * h).length(), (v * h).length());
            let cuts = |half: f32| (2.0 * half / p.cell - 0.2).ceil().max(1.0) as u32;
            let (nu, nv) = (cuts(lu), cuts(lv));
            let base = self.verts.len() as u32;
            for j in 0..=nv {
                for i in 0..=nu {
                    let s = 2.0 * i as f32 / nu as f32 - 1.0;
                    let t = 2.0 * j as f32 / nv as f32 - 1.0;
                    self.vert(p, n * h + u * h * s + v * h * t, n);
                }
            }
            for j in 0..nv {
                for i in 0..nu {
                    let a = base + j * (nu + 1) + i;
                    let d = a + nu + 1;
                    self.indices.extend([a, a + 1, d + 1, a, d + 1, d]);
                }
            }
        }
    }

    fn round(&mut self, p: &Part, r0: f32, r1: f32, half: f32) {
        let r = r0.max(r1);
        let n: u32 = match r {
            _ if r < 0.02 => 5,
            _ if r < 0.05 => 8,
            _ if r < 0.12 => 12,
            _ => 20,
        };
        let at = |k: u32| {
            let a = k as f32 / n as f32 * std::f32::consts::TAU;
            Vector::new(a.cos(), 0.0, -a.sin())
        };
        // The side leans with the radii.
        let lean = (r0 - r1) / (2.0 * half);
        let base = self.verts.len() as u32;
        for k in 0..=n {
            let d = at(k % n);
            let normal = (d + Vector::Y * lean).normalize();
            self.vert(p, d * r0 - Vector::Y * half, normal);
            self.vert(p, d * r1 + Vector::Y * half, normal);
        }
        for k in 0..n {
            let a = base + 2 * k;
            self.indices.extend([a, a + 2, a + 3, a, a + 3, a + 1]);
        }
        for (r, y, up) in [(r0, -half, false), (r1, half, true)] {
            if r < 0.008 {
                continue;
            }
            let normal = if up { Vector::Y } else { Vector::NEG_Y };
            let base = self.verts.len() as u32;
            for k in 0..n {
                self.vert(p, at(k) * r + Vector::Y * y, normal);
            }
            for k in 1..n - 1 {
                let (a, b) = if up { (k, k + 1) } else { (k + 1, k) };
                self.indices.extend([base, base + a, base + b]);
            }
        }
    }

    fn ball(&mut self, p: &Part, r: f32) {
        let (rings, n) = if r < 0.06 { (4u32, 7u32) } else { (8, 14) };
        let base = self.verts.len() as u32;
        for j in 0..=rings {
            let t = j as f32 / rings as f32 * std::f32::consts::PI;
            for k in 0..=n {
                let a = k as f32 / n as f32 * std::f32::consts::TAU;
                let d = Vector::new(t.sin() * a.cos(), t.cos(), -t.sin() * a.sin());
                self.vert(p, d * r, d);
            }
        }
        for j in 0..rings {
            for k in 0..n {
                let a = base + j * (n + 1) + k;
                let b = a + n + 1;
                if j + 1 < rings {
                    self.indices.extend([a, b, b + 1]);
                }
                if j > 0 {
                    self.indices.extend([a, b + 1, a + 1]);
                }
            }
        }
    }

    fn field(&mut self, p: &Part, nx: usize, nz: usize, size: [f32; 2], h: &[f32]) {
        let (dx, dz) = (size[0] / (nx - 1) as f32, size[1] / (nz - 1) as f32);
        let y = |ix: usize, iz: usize| h[iz * nx + ix];
        let base = self.verts.len() as u32;
        for iz in 0..nz {
            for ix in 0..nx {
                let (x0, x1) = (ix.saturating_sub(1), (ix + 1).min(nx - 1));
                let (z0, z1) = (iz.saturating_sub(1), (iz + 1).min(nz - 1));
                let gx = (y(x1, iz) - y(x0, iz)) / ((x1 - x0) as f32 * dx);
                let gz = (y(ix, z1) - y(ix, z0)) / ((z1 - z0) as f32 * dz);
                let at = Vector::new(
                    ix as f32 * dx - 0.5 * size[0],
                    y(ix, iz),
                    iz as f32 * dz - 0.5 * size[1],
                );
                self.vert(p, at, Vector::new(-gx, 1.0, -gz).normalize());
            }
        }
        let n = nx as u32;
        for iz in 0..nz as u32 - 1 {
            for ix in 0..n - 1 {
                let a = base + iz * n + ix;
                // Nor the ground under the building.
                let [x, _, z] = self.verts[a as usize].pos;
                let inside = x > -super::HALF_WIDTH && x + dx < super::HALF_WIDTH;
                if inside && z > 0.0 && z + dz < super::DEPTH {
                    continue;
                }
                self.indices
                    .extend([a, a + n, a + 1, a + 1, a + n, a + n + 1]);
            }
        }
    }
}
