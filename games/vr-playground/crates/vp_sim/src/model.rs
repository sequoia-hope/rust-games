//! Props built from simple parts: boxes, cylinders and balls. One list of
//! parts gives both the collider (`sim`) and the mesh (the client), so a new
//! prop is described once. A model can name where a hand takes it (`zones`)
//! and the joint that ties it to the room (`joint`): a door's hinge, a
//! drawer's rail.

use glam::{Quat, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

use crate::Pose;

/// A part's shape, about its own centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Prim {
    /// Half extents.
    Box(Vec3),
    /// Along its Y.
    Cylinder {
        radius: f32,
        half: f32,
    },
    Ball(f32),
}

/// How a part looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finish {
    Plain,
    Metal,
    Wood,
    Glow,
}

/// One part of a model, in the model's frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub prim: Prim,
    pub at: Pose,
    /// Its own colour; `None` takes the prop's.
    pub color: Option<[u8; 3]>,
    pub finish: Finish,
}

const STEEL: [u8; 3] = [150, 156, 166];
const DARK: [u8; 3] = [52, 54, 60];

fn part(prim: Prim, at: Vec3, color: Option<[u8; 3]>, finish: Finish) -> Part {
    Part {
        prim,
        at: Pose::at(at),
        color,
        finish,
    }
}

fn turned(mut p: Part, turn: Quat) -> Part {
    p.at.rotation = turn;
    p
}

/// A cylinder from `a` to `b`.
fn rod(a: Vec3, b: Vec3, radius: f32, color: Option<[u8; 3]>, finish: Finish) -> Part {
    let d = b - a;
    Part {
        prim: Prim::Cylinder {
            radius,
            half: 0.5 * d.length(),
        },
        at: Pose::new(
            0.5 * (a + b),
            Quat::from_rotation_arc(Vec3::Y, d.normalize()),
        ),
        color,
        finish,
    }
}

/// Where a hand can take a model, in its frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Zone {
    /// Round a segment, this thick.
    Segment(Vec3, Vec3, f32),
    /// Round a ring: a wheel's rim.
    Ring {
        center: Vec3,
        axis: Vec3,
        radius: f32,
        thick: f32,
    },
}

impl Zone {
    /// How far `p` (in the model's frame) is from the zone's surface.
    pub fn distance(self, p: Vec3) -> f32 {
        match self {
            Zone::Segment(a, b, r) => {
                let d = b - a;
                let t = ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0);
                (p - (a + d * t)).length() - r
            }
            Zone::Ring {
                center,
                axis,
                radius,
                thick,
            } => {
                let r = p - center;
                let along = r.dot(axis);
                let flat = (r - axis * along).length();
                Vec3::new(flat - radius, along, 0.0).length() - thick
            }
        }
    }
}

/// How a joint moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    /// Turns about the axis through the anchor: its position is an angle
    /// (radians, positive by the right hand about the axis).
    Hinge,
    /// Slides along the axis: its position is a distance, m.
    Slide,
}

/// A joint tying a model to the room. Positions run from `range.0` to
/// `range.1` with 0 where it starts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Joint {
    pub motion: Motion,
    /// In the model's frame.
    pub anchor: Vec3,
    pub axis: Vec3,
    pub range: (f32, f32),
    /// Positions it settles into when let go near them: each with how near
    /// it pulls from.
    pub detents: &'static [(f32, f32)],
    /// How hard a detent pulls (per second squared per unit off it).
    pub snap: f32,
    /// Closed (at 0) and let go, it latches: it only opens in a hand.
    pub latch: bool,
    /// A click every this far (a ratchet); 0 for none.
    pub click: f32,
    /// How fast it slows on its own, per second.
    pub friction: f32,
    /// Where it starts, and goes back to on a reset.
    pub start: f32,
}

/// The models.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Model {
    /// A door on a hinge at its left edge (-X), opening toward +Z; a lever
    /// handle on both faces at the right edge.
    Door,
    /// A drawer: an open box sliding out along +Z, its handle on the front.
    Drawer,
    /// A lever pivoting about X at its foot (its arm along +Y), thrown
    /// between two stops.
    Lever,
    /// A valve wheel turning about Z: three turns from shut to open.
    Valve,
}

pub const MODELS: [Model; 4] = [Model::Door, Model::Drawer, Model::Lever, Model::Valve];

pub const DOOR_HALF: Vec3 = Vec3::new(0.44, 1.0, 0.02);
/// The door's handle, in its frame: the end of the lever, on both faces.
const DOOR_HANDLE: Vec3 = Vec3::new(0.3, -0.03, 0.06);
pub const DOOR_OPEN: f32 = 1.75;

pub const DRAWER_HALF: Vec3 = Vec3::new(0.255, 0.1, 0.22);
/// The drawer's front, proud of the box, and how far it pulls out.
pub const DRAWER_FRONT: Vec3 = Vec3::new(0.28, 0.125, 0.01);
pub const DRAWER_OUT: f32 = 0.36;
const DRAWER_WALL: f32 = 0.008;

pub const LEVER_LENGTH: f32 = 0.3;
/// The lever's stops, either side of upright: off (toward -Z) and on.
pub const LEVER_THROW: f32 = 0.6;

pub const VALVE_RADIUS: f32 = 0.17;
pub const VALVE_TURNS: f32 = 3.0;

impl Model {
    pub fn parts(self) -> Vec<Part> {
        use Finish::*;
        match self {
            Model::Door => {
                let h = DOOR_HALF;
                let mut v = vec![part(Prim::Box(h), Vec3::ZERO, None, Wood)];
                for side in [-1.0, 1.0] {
                    let face = side * h.z;
                    // The rose, the neck out of it, and the lever back
                    // toward the hinge.
                    let rose = Vec3::new(DOOR_HANDLE.x + 0.06, DOOR_HANDLE.y, face);
                    v.push(turned(
                        part(
                            Prim::Cylinder {
                                radius: 0.028,
                                half: 0.006,
                            },
                            rose + Vec3::Z * side * 0.006,
                            Some(STEEL),
                            Metal,
                        ),
                        Quat::from_rotation_x(FRAC_PI_2),
                    ));
                    let out = Vec3::new(rose.x, rose.y, side * DOOR_HANDLE.z);
                    v.push(rod(rose, out, 0.01, Some(STEEL), Metal));
                    v.push(rod(
                        out,
                        Vec3::new(DOOR_HANDLE.x - 0.06, out.y, out.z),
                        0.011,
                        Some(STEEL),
                        Metal,
                    ));
                }
                v
            }
            Model::Drawer => {
                let (h, w) = (DRAWER_HALF, DRAWER_WALL);
                let mut v = vec![
                    part(
                        Prim::Box(Vec3::new(h.x, w, h.z)),
                        Vec3::Y * (-h.y + w),
                        None,
                        Wood,
                    ),
                    part(
                        Prim::Box(Vec3::new(h.x, h.y, w)),
                        Vec3::Z * (-h.z + w),
                        None,
                        Wood,
                    ),
                    part(
                        Prim::Box(Vec3::new(h.x, h.y, w)),
                        Vec3::Z * (h.z - w),
                        None,
                        Wood,
                    ),
                    part(
                        Prim::Box(DRAWER_FRONT),
                        Vec3::new(0.0, 0.0, h.z + DRAWER_FRONT.z),
                        None,
                        Wood,
                    ),
                ];
                for sx in [-1.0, 1.0] {
                    v.push(part(
                        Prim::Box(Vec3::new(w, h.y, h.z)),
                        Vec3::X * sx * (h.x - w),
                        None,
                        Wood,
                    ));
                    v.push(rod(
                        Vec3::new(sx * 0.07, 0.03, h.z + 2.0 * DRAWER_FRONT.z),
                        Vec3::new(sx * 0.07, 0.03, h.z + 0.05),
                        0.007,
                        Some(STEEL),
                        Metal,
                    ));
                }
                let z = h.z + 0.05;
                v.push(rod(
                    Vec3::new(-0.09, 0.03, z),
                    Vec3::new(0.09, 0.03, z),
                    0.01,
                    Some(STEEL),
                    Metal,
                ));
                v
            }
            Model::Lever => vec![
                rod(
                    Vec3::new(-0.04, 0.0, 0.0),
                    Vec3::new(0.04, 0.0, 0.0),
                    0.03,
                    Some(DARK),
                    Metal,
                ),
                rod(
                    Vec3::ZERO,
                    Vec3::Y * (LEVER_LENGTH - 0.02),
                    0.012,
                    Some(STEEL),
                    Metal,
                ),
                part(Prim::Ball(0.035), Vec3::Y * LEVER_LENGTH, None, Plain),
            ],
            Model::Valve => {
                let r = VALVE_RADIUS;
                let n = 16;
                let mut v = vec![rod(
                    Vec3::new(0.0, 0.0, -0.03),
                    Vec3::new(0.0, 0.0, 0.03),
                    0.035,
                    Some(DARK),
                    Metal,
                )];
                for k in 0..n {
                    let a0 = k as f32 / n as f32 * TAU;
                    let a1 = (k + 1) as f32 / n as f32 * TAU;
                    let p = |a: f32| Vec3::new(a.cos(), a.sin(), 0.0) * r;
                    let d = (p(a1) - p(a0)).normalize() * 0.003;
                    v.push(rod(p(a0) - d, p(a1) + d, 0.014, None, Metal));
                }
                for k in 0..3 {
                    let a = k as f32 / 3.0 * TAU + 0.5 * PI;
                    let tip = Vec3::new(a.cos(), a.sin(), 0.0) * r;
                    v.push(rod(Vec3::ZERO, tip, 0.009, None, Metal));
                }
                v
            }
        }
    }

    /// Its weight, kg.
    pub fn mass(self) -> f32 {
        match self {
            Model::Door => 8.0,
            Model::Drawer => 1.5,
            Model::Lever => 0.4,
            Model::Valve => 1.0,
        }
    }

    /// Where a hand can take it; empty, anywhere.
    pub fn zones(self) -> Vec<Zone> {
        match self {
            Model::Door => [-1.0, 1.0]
                .map(|side| {
                    let z = side * DOOR_HANDLE.z;
                    Zone::Segment(
                        Vec3::new(DOOR_HANDLE.x - 0.06, DOOR_HANDLE.y, z),
                        Vec3::new(DOOR_HANDLE.x + 0.06, DOOR_HANDLE.y, z),
                        0.012,
                    )
                })
                .to_vec(),
            Model::Drawer => {
                let z = DRAWER_HALF.z + 0.05;
                vec![Zone::Segment(
                    Vec3::new(-0.09, 0.03, z),
                    Vec3::new(0.09, 0.03, z),
                    0.01,
                )]
            }
            Model::Lever => vec![Zone::Segment(
                Vec3::Y * (LEVER_LENGTH - 0.1),
                Vec3::Y * LEVER_LENGTH,
                0.035,
            )],
            Model::Valve => vec![Zone::Ring {
                center: Vec3::ZERO,
                axis: Vec3::Z,
                radius: VALVE_RADIUS,
                thick: 0.014,
            }],
        }
    }

    /// The joint that ties it to the room, if it is tied.
    pub fn joint(self) -> Option<Joint> {
        let joint = match self {
            Model::Door => Joint {
                motion: Motion::Hinge,
                anchor: Vec3::new(-DOOR_HALF.x, 0.0, DOOR_HALF.z),
                axis: Vec3::NEG_Y,
                range: (0.0, DOOR_OPEN),
                detents: &[],
                snap: 0.0,
                latch: true,
                click: 0.0,
                friction: 1.2,
                start: 0.0,
            },
            Model::Drawer => Joint {
                motion: Motion::Slide,
                anchor: Vec3::ZERO,
                axis: Vec3::Z,
                range: (0.0, DRAWER_OUT),
                detents: &[(0.0, 0.04)],
                snap: 120.0,
                latch: false,
                click: 0.0,
                friction: 4.0,
                start: 0.0,
            },
            Model::Lever => Joint {
                motion: Motion::Hinge,
                anchor: Vec3::ZERO,
                // Its arm points out from the wall at 0: positive throws it
                // up (on), negative down (off, where it starts).
                axis: Vec3::NEG_X,
                range: (-LEVER_THROW, LEVER_THROW),
                detents: &[(-LEVER_THROW, LEVER_THROW), (LEVER_THROW, LEVER_THROW)],
                snap: 150.0,
                latch: false,
                click: 0.0,
                friction: 3.0,
                start: -LEVER_THROW,
            },
            Model::Valve => Joint {
                motion: Motion::Hinge,
                anchor: Vec3::ZERO,
                axis: Vec3::Z,
                range: (0.0, VALVE_TURNS * TAU),
                detents: &[],
                snap: 0.0,
                latch: false,
                click: PI / 6.0,
                friction: 6.0,
                start: 0.0,
            },
        };
        Some(joint)
    }

    /// From its centre down to what it stands on (a loose model).
    pub fn rest_height(self) -> f32 {
        match self {
            Model::Door => DOOR_HALF.y,
            Model::Drawer => DRAWER_HALF.y,
            Model::Lever | Model::Valve => 0.0,
        }
    }

    /// About how far its surface is from its centre.
    pub fn radius(self) -> f32 {
        match self {
            Model::Door => DOOR_HALF.z,
            Model::Drawer => DRAWER_HALF.y,
            Model::Lever => 0.03,
            Model::Valve => VALVE_RADIUS,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Model::Door => "door",
            Model::Drawer => "drawer",
            Model::Lever => "lever",
            Model::Valve => "valve wheel",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_are_near_their_parts() {
        // Each zone touches a part: the hand takes something there.
        for m in MODELS {
            for z in m.zones() {
                let probe = match z {
                    Zone::Segment(a, b, _) => 0.5 * (a + b),
                    Zone::Ring { radius, .. } => Vec3::X * radius,
                };
                assert!(z.distance(probe) < 0.0, "{m:?}: inside its zone");
            }
        }
    }

    #[test]
    fn a_ring_zone_measures_from_the_rim() {
        let z = Zone::Ring {
            center: Vec3::ZERO,
            axis: Vec3::Z,
            radius: 0.2,
            thick: 0.01,
        };
        assert!((z.distance(Vec3::new(0.0, 0.3, 0.0)) - 0.09).abs() < 1e-5);
        assert!((z.distance(Vec3::new(0.0, 0.2, 0.05)) - 0.04).abs() < 1e-5);
    }
}
