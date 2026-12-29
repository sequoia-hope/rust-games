//! The level as one mesh for the clients: every part's triangles, cut small
//! enough to carry the baked light at their corners.

use rapier3d::prelude::*;

use super::light::{self, Light};
use super::{forest, land};
use crate::parts::{Look, Paint, Part, Shape};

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
    let mut m = LevelMesh::of(super::parts());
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

/// The trees and the ferns: too many to bake, so each corner takes the
/// light of the air it stands in and how high up it is.
pub fn flora() -> LevelMesh {
    lit(forest::flora())
}

/// The trees from far off ([`forest::far_flora`]).
pub fn far_flora() -> LevelMesh {
    lit(forest::far_flora())
}

fn lit(parts: &[Part]) -> LevelMesh {
    let mut m = LevelMesh::default();
    for p in parts {
        let from = m.verts.len();
        m.add(p);
        for v in &mut m.verts[from..] {
            let [x, y, z] = v.pos;
            let air = light::probe(x, z);
            let up = y - land::height(x, z);
            let l = match p.paint.look {
                Look::Frond => air,
                // A crown: dark underneath, in the open above.
                Look::Needles if v.normal[1] < -0.2 => Light {
                    lamps: [0.0; 3],
                    sky: [0.34; 2],
                    sun: 0.0,
                },
                Look::Needles => Light {
                    lamps: [0.0; 3],
                    sky: [0.85; 2],
                    sun: 0.7,
                },
                // A trunk: the forest floor's light at its foot, more of
                // the sky the higher it goes.
                _ => {
                    let high = land::smooth(up / 22.0);
                    let near = 1.0 - land::smooth(up / 5.0);
                    Light {
                        lamps: air.lamps.map(|c| c * near),
                        sky: air.sky.map(|s| s + (0.8 - s).max(0.0) * high),
                        sun: air.sun * 0.6 + (0.5 - air.sun * 0.6) * high,
                    }
                }
            };
            v.light = l.encode();
        }
    }
    m
}

/// The hillside past the map's edge, picture only: the same slopes going
/// on into the fog, a little under the real ground where they overlap.
pub fn land() -> LevelMesh {
    let mut m = LevelMesh::default();
    let cell = 8.0;
    let (x0, z0) = (land::X[0] - 104.0, land::Z[0] - 104.0);
    let (nx, nz) = (46u32, 43u32);
    let at = |ix: u32, iz: u32| {
        let (x, z) = (x0 + ix as f32 * cell, z0 + iz as f32 * cell);
        Vector::new(x, land::height(x, z) - 0.3, z)
    };
    let dim = Light {
        lamps: [0.0; 3],
        sky: [0.35; 2],
        sun: 0.25,
    };
    for iz in 0..=nz {
        for ix in 0..=nx {
            let p = at(ix, iz);
            let e = 2.0;
            let slope = |dx: f32, dz: f32| {
                land::height(p.x + dx, p.z + dz) - land::height(p.x - dx, p.z - dz)
            };
            let n = Vector::new(-slope(e, 0.0), 2.0 * e, -slope(0.0, e)).normalize();
            m.verts.push(Vert {
                pos: [p.x, p.y, p.z],
                normal: [n.x, n.y, n.z],
                color: land::DUFF.color,
                look: Look::Duff as u8,
                light: dim.encode(),
            });
        }
    }
    for iz in 0..nz {
        for ix in 0..nx {
            // Not where the real ground covers it.
            let (a, b) = (at(ix, iz), at(ix + 1, iz + 1));
            if a.x > land::X[0] && b.x < land::X[1] && a.z > land::Z[0] && b.z < land::Z[1] {
                continue;
            }
            let i = iz * (nx + 1) + ix;
            let d = i + nx + 1;
            m.indices.extend([i, d, i + 1, i + 1, d, d + 1]);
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
        self.painted(p, p.paint, at, normal)
    }

    fn painted(&mut self, p: &Part, paint: Paint, at: Vector, normal: Vector) -> u32 {
        let (a, n) = (p.pose.transform_point(at), p.pose.rotation * normal);
        self.verts.push(Vert {
            pos: [a.x, a.y, a.z],
            normal: [n.x, n.y, n.z],
            color: paint.color,
            look: paint.look as u8,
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
            Shape::Sheet { tris, both } => {
                for &[a, b, c] in tris {
                    let n = (b - a).cross(c - a);
                    if n.length() < 1e-9 {
                        continue;
                    }
                    // Its upper face, and its under one.
                    let (n, t) = if n.y < 0.0 {
                        (-n.normalize(), [a, c, b])
                    } else {
                        (n.normalize(), [a, b, c])
                    };
                    // As they come: a sheet's triangles are small, or
                    // take their light whole.
                    let i = t.map(|q| self.vert(p, q, n));
                    self.indices.extend(i);
                    if *both {
                        let i = [t[0], t[2], t[1]].map(|q| self.vert(p, q, -n));
                        self.indices.extend(i);
                    }
                }
            }
            Shape::Field {
                nx,
                nz,
                size,
                heights,
                paints,
            } => self.field(p, *nx, *nz, *size, heights, paints),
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
            let (down, face) = ((p.pose.rotation * n).y, p.pose.transform_point(n * h));
            if down < -0.999 && face.y < super::floor(face.x, face.z) + 0.03 {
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
            _ if p.sides > 0 => p.sides.into(),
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
        // An end this small is a point: no cap, and one triangle a side.
        let point = 0.08;
        let base = self.verts.len() as u32;
        for k in 0..=n {
            let d = at(k % n);
            let normal = (d + Vector::Y * lean).normalize();
            self.vert(p, d * r0 - Vector::Y * half, normal);
            self.vert(p, d * r1 + Vector::Y * half, normal);
        }
        for k in 0..n {
            let a = base + 2 * k;
            if r0 >= point || r1 < point {
                self.indices.extend([a, a + 2, a + 3]);
            }
            if r1 >= point || r0 < point {
                self.indices.extend([a, a + 3, a + 1]);
            }
        }
        for (r, y, up) in [(r0, -half, false), (r1, half, true)] {
            if r < 0.008 || p.open || (r < point && r0.max(r1) >= 10.0 * point) {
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

    fn field(
        &mut self,
        p: &Part,
        nx: usize,
        nz: usize,
        size: [f32; 2],
        h: &[f32],
        paints: &[Paint],
    ) {
        let (dx, dz) = (size[0] / (nx - 1) as f32, size[1] / (nz - 1) as f32);
        let y = |ix: usize, iz: usize| h[iz * nx + ix];
        let paint = |ix: usize, iz: usize| paints.get(iz * nx + ix).copied().unwrap_or(p.paint);
        // A corner once for each look the cells round it have.
        let mut made = std::collections::HashMap::new();
        let mut corner = |m: &mut Self, ix: usize, iz: usize, look: Look| {
            *made.entry((ix, iz, look)).or_insert_with(|| {
                let (x0, x1) = (ix.saturating_sub(1), (ix + 1).min(nx - 1));
                let (z0, z1) = (iz.saturating_sub(1), (iz + 1).min(nz - 1));
                let gx = (y(x1, iz) - y(x0, iz)) / ((x1 - x0) as f32 * dx);
                let gz = (y(ix, z1) - y(ix, z0)) / ((z1 - z0) as f32 * dz);
                let at = Vector::new(
                    ix as f32 * dx - 0.5 * size[0],
                    y(ix, iz),
                    iz as f32 * dz - 0.5 * size[1],
                );
                let paint = Paint {
                    look,
                    ..paint(ix, iz)
                };
                m.painted(p, paint, at, Vector::new(-gx, 1.0, -gz).normalize())
            })
        };
        for iz in 0..nz - 1 {
            for ix in 0..nx - 1 {
                // Not the ground under the building.
                let o = p.pose.translation;
                let (x, z) = (
                    o.x + ix as f32 * dx - 0.5 * size[0],
                    o.z + iz as f32 * dz - 0.5 * size[1],
                );
                let inside = x > -super::HALF_WIDTH && x + dx < super::HALF_WIDTH;
                if inside && z > 0.0 && z + dz < super::DEPTH {
                    continue;
                }
                // The look most of its corners have.
                let at = [(ix, iz), (ix, iz + 1), (ix + 1, iz), (ix + 1, iz + 1)];
                let looks = at.map(|(i, j)| paint(i, j).look);
                let look = looks
                    .into_iter()
                    .max_by_key(|l| looks.iter().filter(|m| *m == l).count())
                    .expect("four corners");
                let [a, b, c, d] = at.map(|(i, j)| corner(self, i, j, look));
                self.indices.extend([a, b, c, c, b, d]);
            }
        }
    }
}
