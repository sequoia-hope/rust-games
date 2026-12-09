//! Teleporting: the arc a pointing hand throws, and whether where it lands
//! is somewhere to stand.
//!
//! The arc is ballistic: it leaves the hand at `ARC_SPEED` along the way the
//! hand points and falls, stepped in short pieces each cast against the
//! fixed pieces until one hits. A landing is good on a walkable surface
//! (`room::Surface::walkable`: the floor and platforms, not tables) no
//! steeper than `MAX_SLOPE_DEG`, with a standing body's room above it.

use glam::Vec3;
use rapier3d::prelude::*;

use crate::Sim;
use crate::sim::{gv, rv};

/// How fast the arc leaves the hand, m/s: about 5 m of reach from the
/// waist on level ground.
pub const ARC_SPEED: f32 = 7.0;
/// The steepest ground a landing takes, degrees.
pub const MAX_SLOPE_DEG: f32 = 30.0;
/// A standing body: its radius and the clear height it needs, m.
pub const BODY_RADIUS: f32 = 0.2;
pub const HEADROOM: f32 = 1.6;
/// Ledges lower than this beside a landing don't stand in the way (a step
/// up onto the platform from the floor beside it), m.
pub const KNEE: f32 = 0.4;
const STEP: f32 = 0.03;
const STEPS: usize = 100;
const GRAVITY: f32 = 9.81;

/// Why a landing won't do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Not the floor or a platform: a table, a shelf, a wall.
    NotFloor,
    TooSteep,
    NoHeadroom,
    /// Across a gap in Beacon Ridge that its tool has not crossed yet: the
    /// chasm before the drawbridge is down, the gorge before the line is
    /// ridden.
    NotYet,
}

/// Where an arc came down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Landing {
    pub at: Vec3,
    pub normal: Vec3,
    pub refusal: Option<Refusal>,
}

impl Landing {
    pub fn ok(&self) -> bool {
        self.refusal.is_none()
    }
}

/// An arc: its points from the hand, and where it came down, if it did.
#[derive(Clone, Debug, PartialEq)]
pub struct Arc {
    pub points: Vec<Vec3>,
    pub landing: Option<Landing>,
}

impl Sim {
    /// The arc thrown from `from` along `dir` (the way the hand points).
    pub fn teleport_arc(&self, from: Vec3, dir: Vec3) -> Arc {
        let g = Vec3::new(0.0, -GRAVITY, 0.0);
        let mut v = dir.normalize_or(Vec3::NEG_Z) * ARC_SPEED;
        let mut p = from;
        let mut points = vec![p];
        for _ in 0..STEPS {
            let next = p + v * STEP + 0.5 * g * STEP * STEP;
            v += g * STEP;
            let d = next - p;
            let len = d.length();
            let ray = Ray::new(rv(p), rv(d / len));
            let hit = self.first_fixed_hit(&ray, len);
            if let Some((c, hit)) = hit {
                let at = p + d / len * hit.time_of_impact;
                points.push(at);
                let walkable =
                    self.world.colliders[c].user_data == 1 || self.is_drawbridge_walkable(c);
                let landing = self.landing(at, gv(hit.normal), walkable);
                return Arc {
                    points,
                    landing: Some(landing),
                };
            }
            points.push(next);
            p = next;
            // Far below anything to stand on (Beacon Ridge's landing field
            // is the lowest floor, 7 m down).
            if p.y < from.y.min(0.0) - 14.0 {
                break;
            }
        }
        Arc {
            points,
            landing: None,
        }
    }

    /// [`Sim::teleport_arc`] for a hand the eye at `eye` can see: with a
    /// fixed piece between them (a hand pushed through a wall), the arc
    /// is no more than its start and lands nowhere.
    pub fn teleport_arc_seen(&self, eye: Vec3, from: Vec3, dir: Vec3) -> Arc {
        let d = from - eye;
        let len = d.length();
        if len > 1e-3 {
            let ray = Ray::new(rv(eye), rv(d / len));
            if self.first_fixed_hit(&ray, len).is_some() {
                return Arc {
                    points: vec![from],
                    landing: None,
                };
            }
        }
        self.teleport_arc(from, dir)
    }

    fn landing(&self, at: Vec3, normal: Vec3, walkable: bool) -> Landing {
        let refusal = if !walkable {
            Some(Refusal::NotFloor)
        } else if normal.y < MAX_SLOPE_DEG.to_radians().cos() {
            Some(Refusal::TooSteep)
        } else if !self.room_to_stand(at) {
            Some(Refusal::NoHeadroom)
        } else if self.ridge_crossing_closed(at) {
            Some(Refusal::NotYet)
        } else {
            None
        };
        Landing {
            at,
            normal,
            refusal,
        }
    }

    /// Fixed pieces plus dynamic Drawbridges (walkable once lowered/latched).
    fn fixed(&self) -> impl Iterator<Item = (ColliderHandle, &Collider)> {
        self.world.colliders.iter().filter(|(h, c)| {
            c.parent().is_none_or(|b| self.world.bodies[b].is_fixed()) || self.is_drawbridge(*h)
        })
    }

    fn first_fixed_hit(&self, ray: &Ray, max: f32) -> Option<(ColliderHandle, RayIntersection)> {
        self.fixed()
            .filter_map(|(h, c)| {
                c.shape()
                    .cast_ray_and_get_normal(c.position(), ray, max, true)
                    .map(|hit| (h, hit))
            })
            .min_by(|a, b| a.1.time_of_impact.total_cmp(&b.1.time_of_impact))
    }

    /// Whether a body standing at `at` fits: a capsule from the knee to
    /// `HEADROOM`, clear of the fixed pieces (excluding lowered drawbridges stood on).
    fn room_to_stand(&self, at: Vec3) -> bool {
        let r = BODY_RADIUS;
        let body = Capsule::new(rv(Vec3::Y * (KNEE + r)), rv(Vec3::Y * (HEADROOM - r)), r);
        let pose = rapier3d::prelude::Pose::from_translation(rv(at));
        !self.fixed().any(|(h, c)| {
            !self.is_drawbridge_walkable(h)
                && rapier3d::parry::query::intersection_test(&pose, &body, c.position(), c.shape())
                    .is_ok_and(|i| i.intersecting)
        })
    }
}
