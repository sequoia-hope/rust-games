//! Triangles to draw: the test pad from the simulation's own colliders, and
//! Rover's parts in their own frames. Plain data, built once on the CPU.

use glam::{Mat4, Vec3};
use rv_sim::workshop::light::Light;
use rv_sim::workshop::mesh::LevelMesh;
use rv_sim::{Config, StaticMesh, Surface};

/// What a surface is drawn as: the shader picks its detail by this.
pub use rv_sim::parts::Look;

/// The look of one of the pad's surfaces.
pub fn look_of(s: Surface) -> Look {
    match s {
        Surface::Concrete => Look::Concrete,
        Surface::Dirt => Look::Dirt,
        Surface::Wood => Look::Wood,
        Surface::Rock => Look::Rock,
        Surface::Gravel => Look::Gravel,
        Surface::Metal => Look::Metal,
    }
}

/// One vertex: 36 bytes. The colour is sRGB, its alpha the [`Look`].
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub color: [u8; 4],
    /// The light baked there (`Light::encode`), and two bytes of nothing.
    pub light: [u8; 8],
}

impl Vertex {
    pub const SIZE: usize = 36;

    /// A white corner in the open, by day.
    pub fn new(pos: Vec3, normal: Vec3) -> Self {
        Self {
            pos: pos.to_array(),
            normal: normal.to_array(),
            color: [255, 255, 255, 0],
            light: light_bytes(Light::DAY.encode()),
        }
    }
}

fn light_bytes([a, b, c, d, e, f]: [u8; 6]) -> [u8; 8] {
    [a, b, c, d, e, f, 0, 0]
}

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

/// An sRGB colour from 0..1 components.
pub fn rgb(r: f32, g: f32, b: f32) -> [u8; 3] {
    [r, g, b].map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8)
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
            out.extend_from_slice(&v.light);
        }
        out
    }

    pub fn append(&mut self, other: &Mesh) {
        let base = self.vertices.len() as u32;
        self.vertices.extend_from_slice(&other.vertices);
        self.indices.extend(other.indices.iter().map(|i| i + base));
    }

    /// The mesh moved by `m` (a rotation, translation and scale; normals
    /// are carried by its inverse transpose).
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
                    ..*v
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

    fn quad(&mut self, corners: [Vec3; 4], normal: Vec3) {
        let base = self.vertices.len() as u32;
        for c in corners {
            self.vertices.push(Vertex::new(c, normal));
        }
        self.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    /// A box of half-extents `h` about the origin, flat-shaded.
    pub fn cuboid(h: Vec3) -> Mesh {
        let mut m = Mesh::default();
        // Each face: its normal, and two axes along it (u × v = normal).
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

    /// A cylinder about the Y axis, `radius` round and `height` tall,
    /// centred on the origin, with caps; smooth round its side.
    pub fn cylinder(radius: f32, height: f32, segments: u32) -> Mesh {
        let mut m = Mesh::default();
        let y = 0.5 * height;
        let at = |k: u32| {
            let a = k as f32 / segments as f32 * std::f32::consts::TAU;
            Vec3::new(a.cos(), 0.0, -a.sin())
        };
        for k in 0..segments {
            let (a, b) = (at(k), at(k + 1));
            let base = m.vertices.len() as u32;
            for (p, n) in [
                (a * radius - Vec3::Y * y, a),
                (b * radius - Vec3::Y * y, b),
                (b * radius + Vec3::Y * y, b),
                (a * radius + Vec3::Y * y, a),
            ] {
                m.vertices.push(Vertex::new(p, n));
            }
            m.indices
                .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
        for (sign, n) in [(1.0f32, Vec3::Y), (-1.0, Vec3::NEG_Y)] {
            let base = m.vertices.len() as u32;
            m.vertices.push(Vertex::new(n * y, n));
            for k in 0..=segments {
                m.vertices.push(Vertex::new(at(k) * radius + n * y, n));
            }
            for k in 0..segments {
                let (a, b) = (base + 1 + k, base + 2 + k);
                if sign > 0.0 {
                    m.indices.extend([base, a, b]);
                } else {
                    m.indices.extend([base, b, a]);
                }
            }
        }
        m
    }

    /// A low sphere (rings of longitude and latitude), smooth.
    pub fn sphere(radius: f32) -> Mesh {
        let mut m = Mesh::default();
        let (rings, segs) = (6u32, 10u32);
        for r in 0..=rings {
            let t = r as f32 / rings as f32 * std::f32::consts::PI;
            for s in 0..=segs {
                let a = s as f32 / segs as f32 * std::f32::consts::TAU;
                let n = Vec3::new(t.sin() * a.cos(), t.cos(), -t.sin() * a.sin());
                m.vertices.push(Vertex::new(n * radius, n));
            }
        }
        for r in 0..rings {
            for s in 0..segs {
                let a = r * (segs + 1) + s;
                let b = a + segs + 1;
                // No sliver at a pole, where one ring is a point.
                if r + 1 < rings {
                    m.indices.extend([a, b, b + 1]);
                }
                if r > 0 {
                    m.indices.extend([a, b + 1, a + 1]);
                }
            }
        }
        m
    }
}

/// The colours of the pad's surfaces (the shader adds their detail).
pub fn surface_color(s: Surface) -> [u8; 3] {
    match s {
        Surface::Concrete => rgb(0.60, 0.59, 0.57),
        Surface::Dirt => rgb(0.50, 0.39, 0.28),
        Surface::Wood => rgb(0.69, 0.53, 0.35),
        Surface::Rock => rgb(0.48, 0.46, 0.43),
        Surface::Gravel => rgb(0.69, 0.60, 0.45),
        Surface::Metal => rgb(0.62, 0.64, 0.66),
    }
}

/// A collider's triangles as a mesh: each corner's normal is the average of
/// the faces round it that are within 40° of its own face, so a box's edges
/// stay sharp and a height field or a rock's hull is smooth.
pub fn from_static(s: &StaticMesh) -> Mesh {
    let p = |i: u32| Vec3::from(s.positions[i as usize]);
    let faces: Vec<Vec3> = s
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| (p(t[1]) - p(t[0])).cross(p(t[2]) - p(t[0])))
        .collect();
    // Corners at the same place are one vertex here, whatever the indices
    // say (a height field's triangles each have their own).
    let mut welded = std::collections::HashMap::new();
    let at: Vec<usize> = s
        .positions
        .iter()
        .map(|q| {
            let key = q.map(|x| (x * 1e4).round() as i64);
            let n = welded.len();
            *welded.entry(key).or_insert(n)
        })
        .collect();
    // The faces round each vertex.
    let mut around = vec![Vec::new(); welded.len()];
    for k in 0..faces.len() {
        for &i in &s.indices[3 * k..3 * k + 3] {
            around[at[i as usize]].push(k);
        }
    }
    let unit: Vec<Vec3> = faces.iter().map(|n| n.normalize_or_zero()).collect();
    let crease = 40f32.to_radians().cos();
    let color = surface_color(s.surface);
    let look = look_of(s.surface) as u8;
    let mut m = Mesh::default();
    for (k, face) in unit.iter().enumerate() {
        if *face == Vec3::ZERO {
            continue;
        }
        for &i in &s.indices[3 * k..3 * k + 3] {
            // The faces round the corner near this one's, weighted by
            // area (the cross product's length).
            let normal = around[at[i as usize]]
                .iter()
                .filter(|&&j| unit[j].dot(*face) > crease)
                .map(|&j| faces[j])
                .sum::<Vec3>()
                .normalize_or(*face);
            m.indices.push(m.vertices.len() as u32);
            m.vertices.push(Vertex {
                color: [color[0], color[1], color[2], look],
                ..Vertex::new(p(i), normal)
            });
        }
    }
    m
}

/// The workshop's mesh, as it comes: its colours, looks and baked light.
pub fn from_level(l: &LevelMesh) -> Mesh {
    Mesh {
        vertices: l
            .verts
            .iter()
            .map(|v| Vertex {
                pos: v.pos,
                normal: v.normal,
                color: [v.color[0], v.color[1], v.color[2], v.look],
                light: light_bytes(v.light),
            })
            .collect(),
        indices: l.indices.clone(),
    }
}

/// The triangles of `m` whose look `keep` takes.
pub fn only(m: &Mesh, keep: impl Fn(u8) -> bool) -> Mesh {
    sift(m, |m, t| keep(m.vertices[t[0] as usize].color[3]))
}

/// The triangles of `m` whose middles are (`inside` true) or are not within
/// `x` and `z`, from and to.
pub fn within(m: &Mesh, x: [f32; 2], z: [f32; 2], inside: bool) -> Mesh {
    sift(m, |m, t| {
        let mid = |k: usize| {
            t.iter()
                .map(|&i| m.vertices[i as usize].pos[k])
                .sum::<f32>()
                / 3.0
        };
        let (mx, mz) = (mid(0), mid(2));
        (mx >= x[0] && mx < x[1] && mz >= z[0] && mz < z[1]) == inside
    })
}

fn sift(m: &Mesh, keep: impl Fn(&Mesh, &[u32; 3]) -> bool) -> Mesh {
    let mut out = Mesh::default();
    let mut at = std::collections::HashMap::new();
    for t in m.indices.as_chunks::<3>().0 {
        if !keep(m, t) {
            continue;
        }
        for &i in t {
            let n = *at.entry(i).or_insert_with(|| {
                out.vertices.push(m.vertices[i as usize]);
                out.vertices.len() as u32 - 1
            });
            out.indices.push(n);
        }
    }
    out
}

/// A mesh cut into the pieces of it in each `size` m square of the ground, so
/// that what is behind the player needn't be drawn.
pub fn split(m: &Mesh, size: f32) -> Vec<Mesh> {
    cells(m, size).into_iter().map(|(_, m)| m).collect()
}

/// [`split`], with where each square's middle is (x, z).
pub fn cells(m: &Mesh, size: f32) -> Vec<([f32; 2], Mesh)> {
    let mut cells: std::collections::BTreeMap<(i32, i32), Vec<[u32; 3]>> = Default::default();
    for t in m.indices.as_chunks::<3>().0 {
        let mid = |k: usize| {
            t.iter()
                .map(|&i| m.vertices[i as usize].pos[k])
                .sum::<f32>()
                / 3.0
        };
        let cell = |x: f32| (x / size).floor() as i32;
        cells
            .entry((cell(mid(0)), cell(mid(2))))
            .or_default()
            .push(*t);
    }
    cells
        .into_iter()
        .map(|((cx, cz), tris)| {
            let mut out = Mesh::default();
            let mut at = std::collections::HashMap::new();
            for i in tris.into_iter().flatten() {
                let n = *at.entry(i).or_insert_with(|| {
                    out.vertices.push(m.vertices[i as usize]);
                    out.vertices.len() as u32 - 1
                });
                out.indices.push(n);
            }
            let mid = |c: i32| (c as f32 + 0.5) * size;
            ([mid(cx), mid(cz)], out)
        })
        .collect()
}

/// The land round the pad, past its edge: a wide, flat field a little
/// below the pad's top, so the pad never ends at the sky.
pub fn skirt(half: f32) -> Mesh {
    let mut m = Mesh::default();
    let y = -0.03;
    m.quad(
        [
            Vec3::new(-half, y, half),
            Vec3::new(half, y, half),
            Vec3::new(half, y, -half),
            Vec3::new(-half, y, -half),
        ],
        Vec3::Y,
    );
    m.painted(rgb(0.36, 0.42, 0.24), Look::Grass)
}

/// Rover's parts, each in its own body's frame (as `rv_sim::RoverPose`
/// places them), drawn as the desktop client draws them.
pub struct RoverMeshes {
    pub chassis: Mesh,
    pub wheel: Mesh,
    pub knuckle: Mesh,
    /// A unit-long rod along Y: scaled to span the strut each frame.
    pub shock: Mesh,
}

pub const PAINT: [u8; 3] = [237, 140, 31];
const DARK: [u8; 3] = [33, 36, 38];
const METAL: [u8; 3] = [158, 163, 168];
const RUBBER: [u8; 3] = [18, 18, 19];
const LAMP: [u8; 3] = [255, 245, 217];

/// The chassis's mast and the sensor head on it, in the chassis's frame:
/// the head's centre.
pub fn sensor_head(cfg: &Config) -> Vec3 {
    let [_, hy, hz] = cfg.chassis.half_extents;
    Vec3::new(0.0, hy + 0.30, -hz * 0.55)
}

pub fn rover(cfg: &Config) -> RoverMeshes {
    let [hx, hy, hz] = cfg.chassis.half_extents;
    let t = Mat4::from_translation;
    let mut chassis = Mesh::cuboid(Vec3::new(hx, hy, hz)).painted(PAINT, Look::Plain);
    let part = |m: Mesh, at: Vec3, c: [u8; 3], look: Look| m.transformed(t(at)).painted(c, look);
    chassis.append(&part(
        Mesh::cuboid(Vec3::new(hx * 0.86, 0.012, hz * 0.8)),
        Vec3::new(0.0, hy + 0.012, 0.04),
        DARK,
        Look::Plain,
    ));
    // The mast and its sensor head, two lamps for eyes.
    let head = sensor_head(cfg);
    chassis.append(&part(
        Mesh::cylinder(0.022, 0.28, 10),
        Vec3::new(0.0, hy + 0.14, head.z),
        METAL,
        Look::Plain,
    ));
    chassis.append(&part(
        Mesh::cuboid(Vec3::new(0.11, 0.045, 0.05)),
        head,
        DARK,
        Look::Plain,
    ));
    for x in [-0.05, 0.05] {
        chassis.append(&part(
            Mesh::sphere(0.018),
            head + Vec3::new(x, 0.0, -0.05),
            LAMP,
            Look::Glow,
        ));
    }
    // Lamps on the nose, bumper bars front and back.
    for x in [-hx * 0.7, hx * 0.7] {
        chassis.append(&part(
            Mesh::cuboid(Vec3::new(0.04, 0.022, 0.006)),
            Vec3::new(x, hy * 0.35, -hz - 0.006),
            LAMP,
            Look::Glow,
        ));
    }
    for z in [-hz - 0.03, hz + 0.03] {
        chassis.append(&part(
            Mesh::cuboid(Vec3::new(hx * 0.9, 0.02, 0.02)),
            Vec3::new(0.0, -hy * 0.5, z),
            DARK,
            Look::Plain,
        ));
    }

    // A wheel: tire, hub and tread lugs, its axle along X.
    let w = &cfg.wheels;
    let axle = Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2);
    let mut wheel = Mesh::cylinder(w.radius - 0.012, w.width, 24)
        .transformed(axle)
        .painted(RUBBER, Look::Plain);
    wheel.append(
        &Mesh::cylinder(w.radius * 0.55, w.width + 0.01, 16)
            .transformed(axle)
            .painted(METAL, Look::Plain),
    );
    let lug = Mesh::cuboid(Vec3::new(0.45 * w.width, 0.012, 0.022));
    let n = 14;
    for k in 0..n {
        let a = k as f32 / n as f32 * std::f32::consts::TAU;
        let r = w.radius - 0.008;
        wheel.append(
            &lug.transformed(
                t(Vec3::new(0.0, r * a.cos(), r * a.sin())) * Mat4::from_rotation_x(a),
            )
            .painted(RUBBER, Look::Plain),
        );
    }
    RoverMeshes {
        chassis,
        wheel,
        knuckle: Mesh::cuboid(Vec3::new(0.03, 0.06, 0.04)).painted(DARK, Look::Plain),
        shock: Mesh::cylinder(0.018, 1.0, 8).painted(METAL, Look::Plain),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every triangle's winding agrees with its normals, outward.
    fn faces_out(m: &Mesh) {
        for t in m.indices.as_chunks::<3>().0.iter() {
            let v = |i: u32| m.vertices[i as usize];
            let p = |i: u32| Vec3::from(v(i).pos);
            let face = (p(t[1]) - p(t[0])).cross(p(t[2]) - p(t[0]));
            if face.length() < 1e-9 {
                continue;
            }
            let n = Vec3::from(v(t[0]).normal)
                + Vec3::from(v(t[1]).normal)
                + Vec3::from(v(t[2]).normal);
            assert!(face.dot(n) > 0.0, "a triangle faces in: {t:?}");
        }
        for v in &m.vertices {
            assert!((Vec3::from(v.normal).length() - 1.0).abs() < 1e-4);
        }
    }

    #[test]
    fn shapes_face_outward() {
        faces_out(&Mesh::cuboid(Vec3::new(0.3, 0.1, 0.4)));
        faces_out(&Mesh::cylinder(0.2, 0.1, 12));
        faces_out(&Mesh::sphere(0.5));
        faces_out(&skirt(10.0));
        let cfg = Config::default();
        let r = rover(&cfg);
        for m in [&r.chassis, &r.wheel, &r.knuckle, &r.shock] {
            faces_out(m);
            assert!(m.indices.iter().all(|&i| (i as usize) < m.vertices.len()));
        }
    }

    #[test]
    fn the_pad_is_the_simulations_own_and_faces_up() {
        let sim = rv_sim::Sim::new(Config::default());
        let statics = sim.static_meshes();
        let mut ground_up = false;
        for s in &statics {
            let m = from_static(s);
            assert_eq!(m.indices.len(), s.indices.len(), "no triangle lost");
            faces_out(&m);
            // The ground's top: flat-shaded, straight up.
            ground_up |= m.vertices.iter().any(|v| {
                v.pos[1] == 0.0 && v.normal == [0.0, 1.0, 0.0] && v.color[3] == Look::Concrete as u8
            });
        }
        assert!(ground_up);
    }

    #[test]
    fn a_box_keeps_its_edges_and_a_bump_field_is_smooth() {
        let sim = rv_sim::Sim::new(Config::default());
        let statics = sim.static_meshes();
        let bumps = statics.iter().find(|s| s.surface == Surface::Dirt).unwrap();
        let m = from_static(bumps);
        let faceted = m
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .filter(|t| {
                let n = |i: u32| Vec3::from(m.vertices[i as usize].normal);
                n(t[0]) == n(t[1]) && n(t[1]) == n(t[2]) && n(t[0]).y < 0.9999
            })
            .count();
        assert!(
            faceted * 10 < m.indices.len() / 3,
            "the bumps are smooth-shaded"
        );
        let ground = from_static(&statics[0]);
        for v in &ground.vertices {
            let n = Vec3::from(v.normal);
            assert!(
                n.abs().max_element() > 0.9999,
                "a box's normals are its faces'"
            );
        }
    }

    #[test]
    fn a_split_mesh_loses_nothing() {
        let m = from_level(&rv_sim::workshop::mesh::level());
        // As the scene cuts it: small pieces where the building is, large
        // ones of the open hillside.
        let (x, z) = ([-21.0, 21.0], [-28.0, 21.0]);
        let mut parts = split(&within(&m, x, z, true), 7.0);
        parts.extend(split(&within(&m, x, z, false), 28.0));
        assert!((40..110).contains(&parts.len()), "{} pieces", parts.len());
        let n: usize = parts.iter().map(|p| p.indices.len()).sum();
        assert_eq!(n, m.indices.len());
        for p in &parts {
            assert!(p.indices.iter().all(|&i| (i as usize) < p.vertices.len()));
        }
    }

    #[test]
    fn vertex_bytes_are_36_each() {
        let m = Mesh::cuboid(Vec3::ONE).painted([1, 2, 3], Look::Wood);
        let b = m.vertex_bytes();
        assert_eq!(b.len(), m.vertices.len() * Vertex::SIZE);
        assert_eq!(&b[24..28], &[1, 2, 3, Look::Wood as u8]);
    }
}
