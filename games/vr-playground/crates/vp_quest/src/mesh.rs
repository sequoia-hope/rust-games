//! Triangles to draw, built once on the CPU: the room from the simulation's
//! own pieces, the props, the hands' parts, and the few marks (beam, ring).

use glam::{Mat4, Quat, Vec3};
use vp_sim::room::{self, Surface};

/// What a surface is drawn as: the shader picks its detail by this.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Look {
    /// Its colour, lit.
    Plain = 0,
    /// The floor: a line every metre.
    Floor = 1,
    Wood = 2,
    /// Plaster: a little mottled.
    Wall = 3,
    /// Brushed: a little shine.
    Metal = 4,
    /// Lit from within.
    Glow = 5,
    /// A hole onto the real room (passthrough).
    Hole = 6,
}

impl Look {
    pub fn of(s: Surface) -> Self {
        match s {
            Surface::Floor => Look::Floor,
            Surface::Wood => Look::Wood,
            Surface::Wall => Look::Wall,
            Surface::Metal => Look::Metal,
        }
    }
}

/// One vertex: 28 bytes. The colour is sRGB, its alpha the [`Look`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub color: [u8; 4],
}

impl Vertex {
    pub const SIZE: usize = 28;
}

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

const WHITE: [u8; 3] = [255, 255, 255];

impl Mesh {
    /// The vertices' bytes, as the GPU takes them.
    pub fn vertex_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.vertices.len() * Vertex::SIZE);
        for v in &self.vertices {
            for x in v.pos.iter().chain(&v.normal) {
                out.extend_from_slice(&x.to_le_bytes());
            }
            out.extend_from_slice(&v.color);
        }
        out
    }

    pub fn append(&mut self, other: &Mesh) {
        let base = self.vertices.len() as u32;
        self.vertices.extend_from_slice(&other.vertices);
        self.indices.extend(other.indices.iter().map(|i| i + base));
    }

    /// The mesh moved by `m` (normals by its inverse transpose).
    pub fn transformed(&self, m: Mat4) -> Mesh {
        let n = m.inverse().transpose();
        Mesh {
            vertices: self
                .vertices
                .iter()
                .map(|v| Vertex {
                    pos: m.transform_point3(Vec3::from(v.pos)).to_array(),
                    normal: n
                        .transform_vector3(Vec3::from(v.normal))
                        .normalize_or_zero()
                        .to_array(),
                    color: v.color,
                })
                .collect(),
            indices: self.indices.clone(),
        }
    }

    /// Every vertex coloured `color`, drawn as `look`.
    pub fn painted(mut self, color: [u8; 3], look: Look) -> Mesh {
        for v in &mut self.vertices {
            v.color = [color[0], color[1], color[2], look as u8];
        }
        self
    }

    /// The same triangles facing the other way (normals flipped).
    pub fn flipped(&self) -> Mesh {
        let mut m = self.clone();
        for v in &mut m.vertices {
            v.normal = (-Vec3::from(v.normal)).to_array();
        }
        for t in m.indices.chunks_mut(3) {
            t.swap(1, 2);
        }
        m
    }

    /// Seen from both sides.
    pub fn two_sided(self) -> Mesh {
        let mut m = self.flipped();
        m.append(&self);
        m
    }

    fn push(&mut self, p: Vec3, n: Vec3) -> u32 {
        self.vertices.push(Vertex {
            pos: p.to_array(),
            normal: n.to_array(),
            color: [255, 255, 255, 0],
        });
        self.vertices.len() as u32 - 1
    }

    fn quad(&mut self, corners: [Vec3; 4], normal: Vec3) {
        let i = corners.map(|c| self.push(c, normal));
        self.indices.extend([i[0], i[1], i[2], i[0], i[2], i[3]]);
    }

    /// A box of half extents `h` about the origin, flat-shaded.
    pub fn cuboid(h: Vec3) -> Mesh {
        let mut m = Mesh::default();
        for (n, u, v) in [
            (Vec3::X, Vec3::NEG_Z, Vec3::Y),
            (Vec3::NEG_X, Vec3::Z, Vec3::Y),
            (Vec3::Y, Vec3::X, Vec3::NEG_Z),
            (Vec3::NEG_Y, Vec3::X, Vec3::Z),
            (Vec3::Z, Vec3::X, Vec3::Y),
            (Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y),
        ] {
            let c = n * h;
            let (du, dv) = (u * h, v * h);
            m.quad([c - du - dv, c + du - dv, c + du + dv, c - du + dv], n);
        }
        m
    }

    /// A rectangle in the XY plane facing +Z, half extents `w`, `h`.
    pub fn rect(w: f32, h: f32) -> Mesh {
        let mut m = Mesh::default();
        m.quad(
            [
                Vec3::new(-w, -h, 0.0),
                Vec3::new(w, -h, 0.0),
                Vec3::new(w, h, 0.0),
                Vec3::new(-w, h, 0.0),
            ],
            Vec3::Z,
        );
        m
    }

    fn around(k: u32, segments: u32) -> Vec3 {
        let a = k as f32 / segments as f32 * std::f32::consts::TAU;
        Vec3::new(a.cos(), 0.0, -a.sin())
    }

    /// A tube about Y from `y0` to `y1`, `radius` round, open, facing out;
    /// smooth round its side.
    pub fn tube(radius: f32, y0: f32, y1: f32, segments: u32) -> Mesh {
        let mut m = Mesh::default();
        for k in 0..segments {
            let (a, b) = (Self::around(k, segments), Self::around(k + 1, segments));
            let i = [
                m.push(a * radius + Vec3::Y * y0, a),
                m.push(b * radius + Vec3::Y * y0, b),
                m.push(b * radius + Vec3::Y * y1, b),
                m.push(a * radius + Vec3::Y * y1, a),
            ];
            m.indices.extend([i[0], i[1], i[2], i[0], i[2], i[3]]);
        }
        m
    }

    /// A disc in the XZ plane at height `y`, facing +Y (or -Y with `down`).
    pub fn disc(radius: f32, y: f32, down: bool, segments: u32) -> Mesh {
        let mut m = Mesh::default();
        let n = if down { Vec3::NEG_Y } else { Vec3::Y };
        let c = m.push(Vec3::Y * y, n);
        let ring: Vec<u32> = (0..=segments)
            .map(|k| m.push(Self::around(k, segments) * radius + Vec3::Y * y, n))
            .collect();
        for k in 0..segments as usize {
            if down {
                m.indices.extend([c, ring[k + 1], ring[k]]);
            } else {
                m.indices.extend([c, ring[k], ring[k + 1]]);
            }
        }
        m
    }

    /// A flat ring in the XZ plane at height `y`, from `inner` to `outer`,
    /// facing +Y (or -Y with `down`).
    pub fn annulus(inner: f32, outer: f32, y: f32, down: bool, segments: u32) -> Mesh {
        let mut m = Mesh::default();
        let n = if down { Vec3::NEG_Y } else { Vec3::Y };
        for k in 0..segments {
            let (a, b) = (Self::around(k, segments), Self::around(k + 1, segments));
            let i = [
                m.push(a * inner + Vec3::Y * y, n),
                m.push(a * outer + Vec3::Y * y, n),
                m.push(b * outer + Vec3::Y * y, n),
                m.push(b * inner + Vec3::Y * y, n),
            ];
            if down {
                m.indices.extend([i[0], i[2], i[1], i[0], i[3], i[2]]);
            } else {
                m.indices.extend([i[0], i[1], i[2], i[0], i[2], i[3]]);
            }
        }
        m
    }

    /// A closed cylinder about Y, centred.
    pub fn cylinder(radius: f32, height: f32, segments: u32) -> Mesh {
        let y = 0.5 * height;
        let mut m = Self::tube(radius, -y, y, segments);
        m.append(&Self::disc(radius, y, false, segments));
        m.append(&Self::disc(radius, -y, true, segments));
        m
    }

    /// A sphere of rings and segments, smooth.
    pub fn sphere(radius: f32, rings: u32, segments: u32) -> Mesh {
        let mut m = Mesh::default();
        for r in 0..=rings {
            let t = r as f32 / rings as f32 * std::f32::consts::PI;
            for s in 0..=segments {
                let a = s as f32 / segments as f32 * std::f32::consts::TAU;
                let n = Vec3::new(t.sin() * a.cos(), t.cos(), -t.sin() * a.sin());
                m.push(n * radius, n);
            }
        }
        let row = segments + 1;
        for r in 0..rings {
            for s in 0..segments {
                let a = r * row + s;
                let b = a + row;
                m.indices.extend([a, b, b + 1, a, b + 1, a + 1]);
            }
        }
        m
    }
}

/// The room's fixed pieces and the buttons' bases, as one mesh.
pub fn statics() -> Mesh {
    let mut m = Mesh::default();
    for p in room::pieces() {
        m.append(
            &Mesh::cuboid(p.half)
                .transformed(Mat4::from_translation(p.center))
                .painted(p.color, Look::of(p.surface)),
        );
    }
    for b in room::buttons() {
        let h = room::BUTTON_BASE;
        m.append(
            &Mesh::cuboid(h)
                .transformed(Mat4::from_translation(b.at - Vec3::Y * h.y))
                .painted([60, 62, 70], Look::Metal),
        );
    }
    m
}

/// The glowing ring round the orb's circle, on the floor.
pub fn ring() -> Mesh {
    let n = 48;
    let r = room::VOID_RADIUS;
    let half = r * (std::f32::consts::PI / n as f32).tan() + 0.002;
    let mut m = Mesh::default();
    for k in 0..n {
        let a = (k as f32 + 0.5) / n as f32 * std::f32::consts::TAU;
        let at = room::VOID_CENTER + Vec3::new(a.cos() * r, 0.003, a.sin() * r);
        m.append(&Mesh::cuboid(Vec3::new(0.02, 0.003, half)).transformed(
            Mat4::from_rotation_translation(Quat::from_rotation_y(-a), at),
        ));
    }
    m.painted(WHITE, Look::Glow)
}

/// The fixed holes onto the real room, seen from both sides.
pub fn holes() -> Mesh {
    let mut m = Mesh::default();
    for h in room::holes() {
        let turn = Quat::from_rotation_arc(Vec3::Z, h.normal);
        m.append(
            &Mesh::rect(h.half[0], h.half[1])
                .two_sided()
                .transformed(Mat4::from_rotation_translation(turn, h.center)),
        );
    }
    m.painted(WHITE, Look::Hole)
}

/// The props' meshes, white (each is coloured as it is drawn).
pub struct PropMeshes {
    pub bottle: Mesh,
    pub can: Mesh,
    pub crushed: Mesh,
    /// A cube of half extent 1, scaled to each block.
    pub cube: Mesh,
    pub ball: Mesh,
    pub bucket: Mesh,
    pub lens: Mesh,
    pub orb: Mesh,
}

pub fn props() -> PropMeshes {
    let seg = 16;
    let mut bottle = Mesh::cylinder(room::BOTTLE_RADIUS, 0.16, seg)
        .transformed(Mat4::from_translation(Vec3::Y * -0.03));
    bottle.append(
        &Mesh::cylinder(0.014, 0.08, 10).transformed(Mat4::from_translation(Vec3::Y * 0.09)),
    );
    // The bucket: its wall seen from outside and in, its floor, a lip.
    let (r, hh) = (room::BUCKET_RADIUS, room::BUCKET_HALF_HEIGHT);
    let mut bucket = Mesh::tube(r, -hh, hh, 20);
    bucket.append(&Mesh::tube(r - room::BUCKET_WALL, -hh, hh, 20).flipped());
    bucket.append(&Mesh::disc(r, -hh, true, 20));
    bucket.append(&Mesh::disc(
        r - room::BUCKET_WALL,
        -hh + room::BUCKET_WALL,
        false,
        20,
    ));
    bucket.append(&Mesh::tube(r + 0.006, hh - 0.015, hh, 20));
    // The lens: a dark rim and handle round two holes onto the room.
    let (lr, lt) = (room::LENS_RADIUS, room::LENS_HALF_THICK);
    let rim = 0.014;
    let mut lens = Mesh::tube(lr, -lt, lt, 24);
    lens.append(&Mesh::tube(lr - rim, -lt, lt, 24).flipped());
    lens.append(&Mesh::annulus(lr - rim, lr, lt, false, 24));
    lens.append(&Mesh::annulus(lr - rim, lr, -lt, true, 24));
    lens.append(
        &Mesh::cylinder(room::LENS_HANDLE_RADIUS, room::LENS_HANDLE, 10).transformed(
            Mat4::from_rotation_translation(
                Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
                Vec3::new(0.0, 0.0, -lr - 0.5 * room::LENS_HANDLE),
            ),
        ),
    );
    let mut faces = Mesh::disc(lr - rim, lt * 0.6, false, 24);
    faces.append(&Mesh::disc(lr - rim, -lt * 0.6, true, 24));
    lens = lens.painted(WHITE, Look::Metal);
    lens.append(&faces.painted(WHITE, Look::Hole));
    PropMeshes {
        bottle: bottle.painted(WHITE, Look::Plain),
        can: Mesh::cylinder(room::CAN_RADIUS, 2.0 * room::CAN_HALF_HEIGHT, seg)
            .painted(WHITE, Look::Metal),
        crushed: Mesh::cylinder(room::CAN_RADIUS * 1.15, 2.0 * room::CAN_CRUSHED, 9)
            .painted(WHITE, Look::Metal),
        cube: Mesh::cuboid(Vec3::ONE).painted(WHITE, Look::Wood),
        ball: Mesh::sphere(room::BALL_RADIUS, 8, 14).painted(WHITE, Look::Plain),
        bucket: bucket.painted(WHITE, Look::Metal),
        lens,
        orb: Mesh::sphere(room::ORB_RADIUS, 12, 20).painted(WHITE, Look::Glow),
    }
}

/// A unit box from z = 0 to z = -1, x and y ±0.5: scaled into a finger's
/// segment, a palm, a beam.
pub fn segment() -> Mesh {
    Mesh::cuboid(Vec3::splat(0.5))
        .transformed(Mat4::from_translation(Vec3::new(0.0, 0.0, -0.5)))
        .painted(WHITE, Look::Plain)
}

/// A unit cylinder from z = 0 to z = -1, radius 0.5: the beam.
pub fn beam() -> Mesh {
    Mesh::cylinder(0.5, 1.0, 8)
        .transformed(Mat4::from_rotation_translation(
            Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
            Vec3::new(0.0, 0.0, -0.5),
        ))
        .painted(WHITE, Look::Glow)
}

/// A lamp's face on the wall: a flat glowing box.
pub fn lamp() -> Mesh {
    Mesh::cuboid(Vec3::new(0.045, 0.045, 0.012)).painted(WHITE, Look::Glow)
}

/// A button's cap.
pub fn cap() -> Mesh {
    Mesh::cuboid(room::BUTTON_CAP).painted(WHITE, Look::Plain)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn closed(m: &Mesh) -> bool {
        m.indices.len().is_multiple_of(3)
            && m.indices.iter().all(|&i| (i as usize) < m.vertices.len())
    }

    #[test]
    fn meshes_are_whole() {
        let p = props();
        for m in [
            &statics(),
            &ring(),
            &holes(),
            &p.bottle,
            &p.can,
            &p.crushed,
            &p.cube,
            &p.ball,
            &p.bucket,
            &p.lens,
            &p.orb,
            &segment(),
            &beam(),
        ] {
            assert!(closed(m) && !m.indices.is_empty());
        }
        assert!(
            p.lens
                .vertices
                .iter()
                .any(|v| v.color[3] == Look::Hole as u8),
            "the lens has its holes"
        );
    }

    #[test]
    fn triangles_face_their_normals() {
        // Every triangle's winding agrees with its vertices' normals.
        let p = props();
        for m in [
            Mesh::cuboid(Vec3::ONE),
            Mesh::cylinder(1.0, 1.0, 8),
            Mesh::annulus(0.5, 1.0, 0.0, false, 8),
            Mesh::annulus(0.5, 1.0, 0.0, true, 8),
            p.bucket,
            p.lens,
            holes(),
        ] {
            for t in m.indices.chunks(3) {
                let v = [t[0], t[1], t[2]].map(|i| Vec3::from(m.vertices[i as usize].pos));
                let face = (v[1] - v[0]).cross(v[2] - v[0]);
                let n = Vec3::from(m.vertices[t[0] as usize].normal);
                assert!(face.dot(n) >= -1e-6, "{face:?} against {n:?}");
            }
        }
    }
}
