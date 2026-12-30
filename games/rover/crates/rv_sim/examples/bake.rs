//! Works out the workshop's light and writes
//! `crates/rv_sim/src/workshop/light.bin`: at every corner of the level's
//! mesh, what the lamps give it (with their shadows), how much of the sky
//! and the sun it sees, and one bounce off what is round it. Run it after
//! changing the level (a test says when), with cores booked:
//!
//! ```sh
//! ~/.claude/bin/reserve -c 12 -- cargo run --release -p rv_sim --example bake
//! ```
//!
//! `RESERVED_CORES` sets its threads, `RAYS` the rays a corner (128).

use rapier3d::prelude::*;
use rv_sim::parts::{Look, Part, Shape};
use rv_sim::workshop::{self, light, light::Light, mesh::LevelMesh};

struct Tracer {
    /// The level with the door shut and open.
    worlds: [PhysicsWorld; 2],
    /// The trees' crowns, which let some of the light through.
    crowns: PhysicsWorld,
    /// Each collider's colour, linear, by its user data.
    albedo: Vec<Vector>,
    lamps: Vec<light::Lamp>,
    sun: Vector,
    rays: usize,
}

fn world(parts: &[&Part], door: bool) -> PhysicsWorld {
    let mut w = PhysicsWorld::new();
    let body = w.insert_body(RigidBodyBuilder::fixed());
    for (i, p) in parts.iter().enumerate() {
        // Lamps' glass lets their own light out; foliage is the crowns'.
        let sheet = matches!(p.shape, Shape::Sheet { .. });
        if !sheet && !matches!(p.paint.look, Look::Glow | Look::Frond | Look::Needles) {
            w.insert_collider(p.collider().user_data(i as u128), Some(body));
        }
    }
    if door {
        w.insert_collider(
            ColliderBuilder::cuboid(
                0.5 * workshop::DOOR_WIDTH,
                0.5 * workshop::DOOR_HEIGHT,
                0.5 * workshop::DOOR_THICK,
            )
            .position(workshop::door_pose(0.0))
            .user_data(u128::MAX),
            Some(body),
        );
    }
    w.step();
    w
}

const FAR: f32 = 80.0;
/// The sun and the sky as the bounce sees them, linear: the clients' light.
const SUNLIGHT: Vector = Vector::new(1.35, 1.2, 0.95);
const SKYLIGHT: Vector = Vector::new(0.63, 0.68, 0.69);

/// How much of the light a tree's crown lets through.
const THROUGH: f32 = 0.42;

impl Tracer {
    /// How much light gets along a ray nothing solid is in the way of.
    fn through(&self, from: Vector, dir: Vector) -> f32 {
        let ray = Ray::new(from, dir);
        let hit = self
            .crowns
            .cast_ray(&ray, FAR, true, QueryFilter::default());
        if hit.is_some() { THROUGH } else { 1.0 }
    }

    fn blocked(&self, w: usize, from: Vector, dir: Vector, max: f32) -> bool {
        let ray = Ray::new(from, dir);
        self.worlds[w]
            .cast_ray(&ray, max, true, QueryFilter::default())
            .is_some()
    }

    /// The lamps' light on a surface at `p` facing `n` (any way: `None`).
    fn lamplight(&self, p: Vector, n: Option<Vector>) -> Vector {
        let mut sum = Vector::ZERO;
        for l in &self.lamps {
            let d = Vector::new(l.at[0], l.at[1], l.at[2]) - p;
            let far = d.length();
            let dir = d / far;
            let facing = n.map_or(0.5, |n| n.dot(dir));
            if far > 9.0 || facing <= 0.0 || self.blocked(1, p, dir, far - 0.02) {
                continue;
            }
            let c = Vector::new(l.color[0], l.color[1], l.color[2]);
            sum += c * (facing / (far * far + 0.12));
        }
        sum
    }

    /// `soft` rays at the sun's disc, a little widened.
    fn sun(&self, p: Vector, soft: usize) -> f32 {
        let (u, v) = basis(self.sun);
        let seen: f32 = (0..soft)
            .map(|k| {
                let a = k as f32 * 2.399_963;
                let r = 0.05 * ((k as f32 + 0.5) / soft as f32).sqrt();
                let d = (self.sun + u * (r * a.cos()) + v * (r * a.sin())).normalize();
                if self.blocked(1, p, d, FAR) {
                    0.0
                } else {
                    self.through(p, d)
                }
            })
            .sum();
        seen / soft as f32
    }

    fn light(&self, p: Vector, n: Option<Vector>) -> Light {
        let mut lamps = self.lamplight(p, n);
        let up = n.unwrap_or(Vector::Y);
        let (u, v) = basis(up);
        let mut sky = [0.0f32; 2];
        let mut bounce = Vector::ZERO;
        for k in 0..self.rays {
            // Cosine-weighted about the normal; for a probe, the upper half.
            let t = (k as f32 + 0.5) / self.rays as f32;
            let a = k as f32 * 2.399_963;
            let d = if n.is_some() {
                let r = t.sqrt();
                u * (r * a.cos()) + v * (r * a.sin()) + up * (1.0 - t).sqrt()
            } else {
                let y = 1.0 - t;
                let r = (1.0 - y * y).max(0.0).sqrt();
                u * (r * a.cos()) + v * (r * a.sin()) + up * y
            };
            let through = self.through(p, d);
            for (w, sky) in sky.iter_mut().enumerate() {
                let hit = self.worlds[w].cast_ray_and_get_normal(
                    &Ray::new(p, d),
                    FAR,
                    true,
                    QueryFilter::default(),
                );
                let Some((h, hit)) = hit else {
                    *sky += through;
                    continue;
                };
                if w == 1 && hit.time_of_impact > 0.0 {
                    let i = self.worlds[w].colliders[h].user_data as usize;
                    let at = p + d * hit.time_of_impact + hit.normal * 0.01;
                    let sun = hit.normal.dot(self.sun).max(0.0);
                    let mut e = self.lamplight(at, Some(hit.normal));
                    if sun > 0.0 && !self.blocked(1, at, self.sun, FAR) {
                        e += SUNLIGHT * sun * self.through(at, self.sun);
                    }
                    // And a little of the sky, where the sky is over it.
                    if !self.blocked(1, at, Vector::Y, FAR) {
                        e += SKYLIGHT * 0.7 * self.through(at, Vector::Y);
                    }
                    bounce += self.albedo[i] * e;
                }
            }
        }
        lamps += bounce / self.rays as f32;
        let sky = sky.map(|s| s / self.rays as f32);
        Light {
            lamps: [lamps.x, lamps.y, lamps.z],
            sky,
            sun: self.sun(p, 16),
        }
    }
}

fn basis(n: Vector) -> (Vector, Vector) {
    let a = if n.y.abs() < 0.9 {
        Vector::Y
    } else {
        Vector::X
    };
    let u = a.cross(n).normalize();
    (u, n.cross(u))
}

fn main() {
    let num = |k: &str, d: usize| {
        std::env::var(k)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    };
    let start = std::time::Instant::now();
    let mesh = LevelMesh::of(workshop::parts());
    // The trees shade the ground, though their own light is not baked.
    let parts: Vec<&Part> = workshop::parts()
        .iter()
        .chain(workshop::forest::flora())
        .collect();
    let shade = workshop::forest::shade();
    let crowns = {
        let mut w = PhysicsWorld::new();
        let body = w.insert_body(RigidBodyBuilder::fixed());
        for p in &shade {
            w.insert_collider(p.collider(), Some(body));
        }
        w.step();
        w
    };
    let t = Tracer {
        worlds: [world(&parts, true), world(&parts, false)],
        crowns,
        albedo: parts
            .iter()
            .map(|p| {
                let [r, g, b] = p.paint.color.map(|c| (c as f32 / 255.0).powf(2.2));
                Vector::new(r, g, b)
            })
            .collect(),
        lamps: light::lamps(),
        sun: Vector::new(light::SUN[0], light::SUN[1], light::SUN[2]).normalize(),
        rays: num("RAYS", 128),
    };
    let v = |a: [f32; 3]| Vector::new(a[0], a[1], a[2]);
    let mut points: Vec<(Vector, Option<Vector>)> = mesh
        .verts
        .iter()
        .map(|x| (v(x.pos) + v(x.normal) * 0.012, Some(v(x.normal))))
        .collect();
    for iz in 0..light::PROBES[1] {
        for ix in 0..light::PROBES[0] {
            points.push((v(light::probe_at(ix, iz)), None));
        }
    }
    for iz in 0..light::FAR[1] {
        for ix in 0..light::FAR[0] {
            points.push((v(light::far_at(ix, iz)), None));
        }
    }
    let threads = num("RESERVED_CORES", 4);
    let mut out = vec![[0u8; 6]; points.len()];
    // Small shares, taken in turn: the rooms cost more than the yard.
    let share = 256;
    std::thread::scope(|s| {
        let mut lanes: Vec<Vec<_>> = (0..threads).map(|_| Vec::new()).collect();
        for (k, job) in points.chunks(share).zip(out.chunks_mut(share)).enumerate() {
            lanes[k % threads].push(job);
        }
        for lane in lanes {
            let t = &t;
            s.spawn(move || {
                for (points, out) in lane {
                    for (&(p, n), o) in points.iter().zip(out) {
                        *o = t.light(p, n).encode();
                    }
                }
            });
        }
    });
    let mut file = mesh.fingerprint().to_le_bytes().to_vec();
    file.extend((mesh.verts.len() as u64).to_le_bytes());
    assert_eq!(file.len(), light::HEAD);
    file.extend(out.iter().flatten());
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/workshop/light.bin");
    std::fs::write(path, &file).expect("light.bin");
    println!(
        "{} parts ({} solid), {} corners, {} triangles: {} KB in {:.1} s",
        parts.len(),
        parts.iter().filter(|p| p.solid).count(),
        mesh.verts.len(),
        mesh.indices.len() / 3,
        file.len() / 1024,
        start.elapsed().as_secs_f32()
    );
}
