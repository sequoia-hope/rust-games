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
    /// A pistol: its origin in the middle of its grip, the barrel along -Z,
    /// its top +Y. Its slide is drawn apart (`Slide`), moved by how far it
    /// is racked.
    Pistol,
    /// The pistol's slide, in the pistol's frame at rest.
    Slide,
    /// A pistol magazine: its top (where the rounds feed) at +Y.
    Magazine,
    /// A box of loose rounds, to stash in the backpack.
    AmmoBox,
    /// A steel plate on an arm, hinged at the arm's foot: knocked flat
    /// backward (+X) by a hit; it faces -X.
    Plate,
    /// A bow: its origin in the middle of its grip, its limbs up and down
    /// (±Y), arrows shot along -Z, the string behind (+Z).
    Bow,
    /// An arrow along Z: its tip at -Z, its nock at +Z.
    Arrow,
    /// A balloon on a short string.
    Balloon,
    /// A harpoon launcher, held like the pistol: a tube along -Z over the
    /// grip.
    Harpoon,
    /// Its grappling hook, its point at -Z (drawn in the tube, or out on
    /// its line).
    Hook,
    /// A rope arrow along Z: grapple-barbed tip at -Z, coiled line collar at +Z.
    RopeArrow,
    /// A hinged wooden drawbridge across a chasm: `zero` is flat along -Z,
    /// `start` is raised upright and swings down flat to latch.
    Drawbridge,
    /// A brass padlock on a locker or cabinet hasp; breaks when shot.
    Padlock,
    /// A hinged metal locker or breaker cabinet door.
    LockerDoor,
    /// A breakable wooden supply crate.
    Crate,
    /// A breakable wooden plank barricade.
    Barricade,
    /// A breakable glass booth window pane.
    GlassPane,
    /// A short-lived shatter fragment from a broken crate, glass, or drone.
    Debris,
    /// A stone-and-iron signal beacon brazier stand.
    Beacon,
    /// A bundle of dry flammable kindling brushwood.
    Kindling,
    /// A pitch-wrapped torch.
    PitchTorch,
    /// A wooden rope/zipline anchor post.
    RopePost,
    /// A canteen tray: a plate with a low rim all round, its origin in
    /// the plate's middle, its top +Y.
    Tray,
}

pub const MODELS: [Model; 27] = [
    Model::Door,
    Model::Drawer,
    Model::Lever,
    Model::Valve,
    Model::Pistol,
    Model::Slide,
    Model::Magazine,
    Model::AmmoBox,
    Model::Plate,
    Model::Bow,
    Model::Arrow,
    Model::Balloon,
    Model::Harpoon,
    Model::Hook,
    Model::RopeArrow,
    Model::Drawbridge,
    Model::Padlock,
    Model::LockerDoor,
    Model::Crate,
    Model::Barricade,
    Model::GlassPane,
    Model::Debris,
    Model::Beacon,
    Model::Kindling,
    Model::PitchTorch,
    Model::RopePost,
    Model::Tray,
];

/// A tray's half extents over its rim; its plate's half thickness; how
/// high the rim stands over the plate, and how thick it is.
pub const TRAY_HALF: Vec3 = Vec3::new(0.23, 0.012, 0.16);
pub const TRAY_PLATE: f32 = 0.006;
pub const TRAY_RIM: f32 = 0.026;
pub const TRAY_RIM_THICK: f32 = 0.008;

/// Where the hook sits in the harpoon's tube (its base), in the harpoon's
/// frame: it leaves along -Z.
pub const HARPOON_MUZZLE: Vec3 = Vec3::new(0.0, 0.065, -0.36);
const HARPOON_TUBE: f32 = 0.024;

/// The bow's limb tips (up; down mirrors it) and where the string's
/// middle rests, an arrow nocked on it, in the bow's frame.
pub const BOW_TIP: Vec3 = Vec3::new(0.0, 0.62, 0.14);
pub const NOCK_REST: Vec3 = Vec3::new(0.0, 0.035, 0.14);
/// The longest draw, m, and an arrow's speed at it, m/s.
pub const DRAW_MAX: f32 = 0.6;
pub const ARROW_SPEED: f32 = 48.0;
/// An arrow's half length, and its nock and tip in its frame.
pub const ARROW_HALF: f32 = 0.36;
pub const BALLOON_RADIUS: f32 = 0.22;

/// An arrow's pose in the bow's frame, nocked and drawn back `draw`.
pub fn nocked(draw: f32) -> Pose {
    Pose::at(NOCK_REST + Vec3::Z * (draw - ARROW_HALF))
}

pub const PLATE_RADIUS: f32 = 0.11;
/// From the plate's middle down to its hinge.
pub const PLATE_ARM: f32 = 0.3;
/// How fast a hit knocks a plate over, rad/s.
pub const PLATE_KNOCK: f32 = 9.0;

/// The pistol's grip leans back this far from its frame's Y, radians.
pub const GRIP_LEAN: f32 = 0.25;
/// The muzzle, in the pistol's frame (it fires along -Z).
pub const MUZZLE: Vec3 = Vec3::new(0.0, 0.07, -0.14);
/// How far the slide racks back, m.
pub const SLIDE_TRAVEL: f32 = 0.04;
/// The slide's rear, where a hand takes it to rack it, in the pistol's
/// frame.
pub const SLIDE_REAR: Vec3 = Vec3::new(0.0, 0.084, 0.02);
pub const MAGAZINE_HALF: Vec3 = Vec3::new(0.013, 0.045, 0.019);
pub const MAGAZINE_ROUNDS: u32 = 10;
pub const AMMO_BOX_HALF: Vec3 = Vec3::new(0.04, 0.025, 0.03);
pub const AMMO_BOX_ROUNDS: u32 = 20;

/// A seated magazine's pose in the pistol's frame: up the grip.
pub fn magazine_seat() -> Pose {
    Pose::new(
        Vec3::new(0.0, -0.012, 0.003),
        Quat::from_rotation_x(-GRIP_LEAN),
    )
}

/// The magazine well's mouth, at the foot of the grip, in the pistol's
/// frame, and the way into it (up the grip).
pub fn magazine_well() -> (Vec3, Vec3) {
    let seat = magazine_seat();
    (
        seat.apply(Vec3::Y * -MAGAZINE_HALF.y),
        seat.rotation * Vec3::Y,
    )
}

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

pub const DRAWBRIDGE_HALF: Vec3 = Vec3::new(0.85, 0.06, 1.65);
pub const LOCKER_DOOR_HALF: Vec3 = Vec3::new(0.28, 0.42, 0.02);
const LOCKER_HANDLE: Vec3 = Vec3::new(0.20, 0.0, 0.05);
pub const CRATE_HALF: Vec3 = Vec3::splat(0.28);
pub const BARRICADE_HALF: Vec3 = Vec3::new(0.60, 0.45, 0.045);
pub const GLASS_PANE_HALF: Vec3 = Vec3::new(0.45, 0.36, 0.015);
pub const DEBRIS_HALF: Vec3 = Vec3::new(0.06, 0.04, 0.03);
pub const KINDLING_HALF: Vec3 = Vec3::new(0.22, 0.10, 0.22);
pub const ROPE_POST_HALF: Vec3 = Vec3::new(0.10, 0.55, 0.10);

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
            Model::Pistol => {
                let grip = Part {
                    prim: Prim::Box(Vec3::new(0.016, 0.05, 0.022)),
                    at: Pose::new(
                        Vec3::new(0.0, 0.0, 0.004),
                        Quat::from_rotation_x(-GRIP_LEAN),
                    ),
                    color: Some(DARK),
                    finish: Plain,
                };
                vec![
                    grip,
                    part(
                        Prim::Box(Vec3::new(0.017, 0.016, 0.07)),
                        Vec3::new(0.0, 0.054, -0.06),
                        None,
                        Metal,
                    ),
                    // The trigger guard and the trigger.
                    rod(
                        Vec3::new(0.0, 0.036, -0.016),
                        Vec3::new(0.0, 0.03, -0.07),
                        0.004,
                        Some(DARK),
                        Metal,
                    ),
                    part(
                        Prim::Box(Vec3::new(0.003, 0.01, 0.004)),
                        Vec3::new(0.0, 0.034, -0.038),
                        Some(STEEL),
                        Metal,
                    ),
                ]
            }
            Model::Slide => vec![
                part(
                    Prim::Box(Vec3::new(0.0155, 0.014, 0.09)),
                    Vec3::new(0.0, 0.084, -0.05),
                    Some([70, 74, 82]),
                    Metal,
                ),
                // The sights, and grooves at the rear to take it by.
                part(
                    Prim::Box(Vec3::new(0.003, 0.004, 0.003)),
                    Vec3::new(0.0, 0.1, -0.13),
                    Some([240, 240, 240]),
                    Plain,
                ),
                part(
                    Prim::Box(Vec3::new(0.008, 0.004, 0.003)),
                    Vec3::new(0.0, 0.1, 0.03),
                    Some(DARK),
                    Plain,
                ),
                part(
                    Prim::Box(Vec3::new(0.016, 0.012, 0.012)),
                    Vec3::new(0.0, 0.084, 0.02),
                    Some(DARK),
                    Metal,
                ),
            ],
            Model::Magazine => {
                let h = MAGAZINE_HALF;
                vec![
                    part(Prim::Box(h), Vec3::ZERO, None, Metal),
                    part(
                        Prim::Box(Vec3::new(h.x + 0.002, 0.004, h.z + 0.002)),
                        Vec3::Y * (-h.y - 0.003),
                        Some(DARK),
                        Plain,
                    ),
                    part(
                        Prim::Box(Vec3::new(0.005, 0.004, h.z - 0.004)),
                        Vec3::Y * (h.y + 0.003),
                        Some([200, 160, 70]),
                        Metal,
                    ),
                ]
            }
            Model::Plate => vec![
                turned(
                    part(
                        Prim::Cylinder {
                            radius: PLATE_RADIUS,
                            half: 0.006,
                        },
                        Vec3::ZERO,
                        None,
                        Plain,
                    ),
                    Quat::from_rotation_z(FRAC_PI_2),
                ),
                rod(
                    Vec3::new(0.01, -PLATE_RADIUS + 0.02, 0.0),
                    Vec3::new(0.01, -PLATE_ARM, 0.0),
                    0.012,
                    Some(DARK),
                    Metal,
                ),
                rod(
                    Vec3::new(0.01, -PLATE_ARM, -0.05),
                    Vec3::new(0.01, -PLATE_ARM, 0.05),
                    0.02,
                    Some(DARK),
                    Metal,
                ),
            ],
            Model::Bow => {
                let tip = BOW_TIP;
                let mid = Vec3::new(0.0, 0.3, -0.02);
                let mut v = vec![rod(
                    Vec3::new(0.0, -0.08, 0.0),
                    Vec3::new(0.0, 0.08, 0.0),
                    0.017,
                    Some([70, 48, 34]),
                    Wood,
                )];
                for y in [1.0, -1.0] {
                    let m = Vec3::new(mid.x, y * mid.y, mid.z);
                    let t = Vec3::new(tip.x, y * tip.y, tip.z);
                    v.push(rod(Vec3::new(0.0, y * 0.07, 0.0), m, 0.012, None, Wood));
                    v.push(rod(m, t, 0.009, None, Wood));
                }
                v
            }
            Model::Arrow => {
                let h = ARROW_HALF;
                let mut v = vec![
                    rod(
                        Vec3::Z * (-h + 0.03),
                        Vec3::Z * h,
                        0.004,
                        Some([200, 180, 140]),
                        Wood,
                    ),
                    rod(
                        Vec3::Z * -h,
                        Vec3::Z * (-h + 0.035),
                        0.007,
                        Some([120, 124, 132]),
                        Metal,
                    ),
                ];
                for a in [0.0, 2.1, 4.2f32] {
                    let out = Vec3::new(a.cos(), a.sin(), 0.0) * 0.012;
                    v.push(Part {
                        prim: Prim::Box(Vec3::new(0.0015, 0.008, 0.04)),
                        at: Pose::new(
                            Vec3::Z * (h - 0.06) + out,
                            Quat::from_rotation_z(a - FRAC_PI_2),
                        ),
                        color: None,
                        finish: Plain,
                    });
                }
                v
            }
            Model::Harpoon => {
                let grip = Part {
                    prim: Prim::Box(Vec3::new(0.017, 0.05, 0.022)),
                    at: Pose::new(
                        Vec3::new(0.0, 0.0, 0.004),
                        Quat::from_rotation_x(-GRIP_LEAN),
                    ),
                    color: Some(DARK),
                    finish: Plain,
                };
                vec![
                    grip,
                    rod(
                        Vec3::new(0.0, 0.065, 0.08),
                        HARPOON_MUZZLE,
                        HARPOON_TUBE,
                        None,
                        Metal,
                    ),
                    // A reel under the tube, ahead of the grip, and the
                    // trigger.
                    rod(
                        Vec3::new(-0.03, 0.02, -0.12),
                        Vec3::new(0.03, 0.02, -0.12),
                        0.035,
                        Some(DARK),
                        Metal,
                    ),
                    part(
                        Prim::Box(Vec3::new(0.003, 0.01, 0.004)),
                        Vec3::new(0.0, 0.034, -0.038),
                        Some(STEEL),
                        Metal,
                    ),
                ]
            }
            Model::Hook => {
                let mut v = vec![rod(Vec3::ZERO, Vec3::Z * -0.12, 0.01, None, Metal)];
                for a in [0.0, 2.1, 4.2f32] {
                    let out = Vec3::new(a.cos(), a.sin(), 0.0);
                    v.push(rod(
                        Vec3::Z * -0.11,
                        out * 0.05 + Vec3::Z * -0.05,
                        0.006,
                        None,
                        Metal,
                    ));
                }
                v
            }
            Model::Balloon => vec![
                part(Prim::Ball(BALLOON_RADIUS), Vec3::ZERO, None, Plain),
                part(
                    Prim::Ball(0.03),
                    Vec3::Y * (-BALLOON_RADIUS - 0.01),
                    None,
                    Plain,
                ),
                rod(
                    Vec3::Y * (-BALLOON_RADIUS - 0.02),
                    Vec3::Y * (-BALLOON_RADIUS - 0.5),
                    0.002,
                    Some([230, 230, 230]),
                    Plain,
                ),
            ],
            Model::AmmoBox => {
                let h = AMMO_BOX_HALF;
                vec![
                    part(Prim::Box(h), Vec3::ZERO, None, Plain),
                    part(
                        Prim::Box(Vec3::new(h.x + 0.002, 0.004, h.z * 0.5)),
                        Vec3::Y * 0.004,
                        Some([230, 210, 120]),
                        Plain,
                    ),
                ]
            }
            Model::RopeArrow => {
                let h = ARROW_HALF;
                let mut v = vec![
                    rod(
                        Vec3::Z * (-h + 0.04),
                        Vec3::Z * h,
                        0.0045,
                        Some([182, 152, 108]),
                        Wood,
                    ),
                    // Heavy grapple tip + barb collar.
                    rod(
                        Vec3::Z * -h,
                        Vec3::Z * (-h + 0.045),
                        0.011,
                        Some(STEEL),
                        Metal,
                    ),
                    // Coiled braided rope collar near the nock.
                    rod(
                        Vec3::Z * (h - 0.12),
                        Vec3::Z * (h - 0.05),
                        0.011,
                        None,
                        Plain,
                    ),
                ];
                for a in [0.0, 2.1, 4.2f32] {
                    let out = Vec3::new(a.cos(), a.sin(), 0.0) * 0.013;
                    v.push(Part {
                        prim: Prim::Box(Vec3::new(0.0015, 0.009, 0.04)),
                        at: Pose::new(
                            Vec3::Z * (h - 0.06) + out,
                            Quat::from_rotation_z(a - FRAC_PI_2),
                        ),
                        color: Some([240, 195, 70]),
                        finish: Plain,
                    });
                }
                v
            }
            Model::Drawbridge => {
                let h = DRAWBRIDGE_HALF;
                vec![
                    part(Prim::Box(h), Vec3::ZERO, None, Wood),
                    // Side stringers and the rope-hold crossbar at the far end (-Z).
                    part(
                        Prim::Box(Vec3::new(0.06, h.y + 0.03, h.z)),
                        Vec3::new(-h.x + 0.06, 0.02, 0.0),
                        Some([98, 68, 42]),
                        Wood,
                    ),
                    part(
                        Prim::Box(Vec3::new(0.06, h.y + 0.03, h.z)),
                        Vec3::new(h.x - 0.06, 0.02, 0.0),
                        Some([98, 68, 42]),
                        Wood,
                    ),
                    part(
                        Prim::Box(Vec3::new(h.x, 0.05, 0.08)),
                        Vec3::new(0.0, 0.10, -h.z + 0.14),
                        Some([210, 155, 75]),
                        Wood,
                    ),
                ]
            }
            Model::Padlock => vec![
                part(
                    Prim::Box(Vec3::new(0.028, 0.030, 0.014)),
                    Vec3::new(0.0, -0.01, 0.0),
                    None,
                    Metal,
                ),
                rod(
                    Vec3::new(-0.016, 0.018, 0.0),
                    Vec3::new(-0.016, 0.045, 0.0),
                    0.005,
                    Some(STEEL),
                    Metal,
                ),
                rod(
                    Vec3::new(0.016, 0.018, 0.0),
                    Vec3::new(0.016, 0.045, 0.0),
                    0.005,
                    Some(STEEL),
                    Metal,
                ),
                rod(
                    Vec3::new(-0.018, 0.045, 0.0),
                    Vec3::new(0.018, 0.045, 0.0),
                    0.005,
                    Some(STEEL),
                    Metal,
                ),
            ],
            Model::LockerDoor => {
                let h = LOCKER_DOOR_HALF;
                vec![
                    part(Prim::Box(h), Vec3::ZERO, None, Metal),
                    rod(
                        Vec3::new(LOCKER_HANDLE.x, LOCKER_HANDLE.y - 0.08, LOCKER_HANDLE.z),
                        Vec3::new(LOCKER_HANDLE.x, LOCKER_HANDLE.y + 0.08, LOCKER_HANDLE.z),
                        0.011,
                        Some(STEEL),
                        Metal,
                    ),
                ]
            }
            Model::Crate => {
                let h = CRATE_HALF;
                vec![
                    part(Prim::Box(h), Vec3::ZERO, None, Wood),
                    part(
                        Prim::Box(Vec3::new(h.x + 0.006, 0.035, h.z + 0.006)),
                        Vec3::Y * (h.y - 0.035),
                        Some([112, 82, 50]),
                        Wood,
                    ),
                    part(
                        Prim::Box(Vec3::new(h.x + 0.006, 0.035, h.z + 0.006)),
                        Vec3::Y * (-h.y + 0.035),
                        Some([112, 82, 50]),
                        Wood,
                    ),
                ]
            }
            Model::Barricade => {
                let h = BARRICADE_HALF;
                vec![
                    part(Prim::Box(h), Vec3::ZERO, None, Wood),
                    part(
                        Prim::Box(Vec3::new(h.x + 0.02, 0.07, 0.02)),
                        Vec3::new(0.0, 0.20, h.z + 0.015),
                        Some([124, 90, 56]),
                        Wood,
                    ),
                    part(
                        Prim::Box(Vec3::new(h.x + 0.02, 0.07, 0.02)),
                        Vec3::new(0.0, -0.18, h.z + 0.015),
                        Some([124, 90, 56]),
                        Wood,
                    ),
                ]
            }
            Model::GlassPane => vec![part(Prim::Box(GLASS_PANE_HALF), Vec3::ZERO, None, Metal)],
            Model::Debris => vec![part(Prim::Box(DEBRIS_HALF), Vec3::ZERO, None, Plain)],
            Model::Beacon => vec![
                // Pedestal base and column (bottom at -0.55, bowl rim at +0.50).
                part(
                    Prim::Box(Vec3::new(0.38, 0.08, 0.38)),
                    Vec3::new(0.0, -0.47, 0.0),
                    Some([96, 100, 108]),
                    Plain,
                ),
                part(
                    Prim::Cylinder {
                        radius: 0.16,
                        half: 0.38,
                    },
                    Vec3::new(0.0, -0.02, 0.0),
                    Some([110, 114, 122]),
                    Plain,
                ),
                // Iron brazier bowl at top.
                part(
                    Prim::Cylinder {
                        radius: 0.34,
                        half: 0.12,
                    },
                    Vec3::new(0.0, 0.42, 0.0),
                    None,
                    Metal,
                ),
                // Glowing coals heaped in the bowl, so a beacon reads as a
                // brazier waiting for fire even before it is lit.
                part(
                    Prim::Cylinder {
                        radius: 0.27,
                        half: 0.035,
                    },
                    Vec3::new(0.0, 0.555, 0.0),
                    Some([255, 116, 40]),
                    Glow,
                ),
                // A glowing band round the rim.
                part(
                    Prim::Cylinder {
                        radius: 0.355,
                        half: 0.02,
                    },
                    Vec3::new(0.0, 0.50, 0.0),
                    Some([255, 160, 70]),
                    Glow,
                ),
            ],
            Model::Tray => {
                let h = TRAY_HALF;
                let (plate, rim, t) = (TRAY_PLATE, TRAY_RIM, TRAY_RIM_THICK);
                // The rim from the plate's underside to over its top.
                let up = 0.5 * (rim + plate);
                let mid = Vec3::Y * (up - plate);
                vec![
                    part(
                        Prim::Box(Vec3::new(h.x, plate, h.z)),
                        Vec3::ZERO,
                        None,
                        Plain,
                    ),
                    part(
                        Prim::Box(Vec3::new(h.x, up, 0.5 * t)),
                        mid + Vec3::Z * (h.z - 0.5 * t),
                        None,
                        Plain,
                    ),
                    part(
                        Prim::Box(Vec3::new(h.x, up, 0.5 * t)),
                        mid - Vec3::Z * (h.z - 0.5 * t),
                        None,
                        Plain,
                    ),
                    part(
                        Prim::Box(Vec3::new(0.5 * t, up, h.z - t)),
                        mid + Vec3::X * (h.x - 0.5 * t),
                        None,
                        Plain,
                    ),
                    part(
                        Prim::Box(Vec3::new(0.5 * t, up, h.z - t)),
                        mid - Vec3::X * (h.x - 0.5 * t),
                        None,
                        Plain,
                    ),
                ]
            }
            Model::Kindling => {
                let h = KINDLING_HALF;
                vec![
                    part(Prim::Box(h), Vec3::ZERO, None, Wood),
                    turned(
                        part(
                            Prim::Cylinder {
                                radius: 0.035,
                                half: 0.24,
                            },
                            Vec3::new(0.0, 0.07, 0.0),
                            Some([138, 100, 62]),
                            Wood,
                        ),
                        Quat::from_rotation_z(FRAC_PI_2),
                    ),
                ]
            }
            Model::PitchTorch => vec![
                part(
                    Prim::Cylinder {
                        radius: 0.018,
                        half: 0.22,
                    },
                    Vec3::new(0.0, -0.04, 0.0),
                    Some([118, 84, 52]),
                    Wood,
                ),
                part(
                    Prim::Cylinder {
                        radius: 0.038,
                        half: 0.06,
                    },
                    Vec3::new(0.0, 0.20, 0.0),
                    None,
                    Plain,
                ),
            ],
            Model::RopePost => {
                let h = ROPE_POST_HALF;
                vec![
                    part(Prim::Box(h), Vec3::ZERO, None, Wood),
                    part(
                        Prim::Box(Vec3::new(h.x + 0.025, 0.04, h.z + 0.025)),
                        Vec3::new(0.0, h.y + 0.02, 0.0),
                        Some([210, 155, 75]),
                        Wood,
                    ),
                ]
            }
        }
    }

    /// Where a hand holds it, if it has a grip of its own: its pose in hand
    /// `h`'s frame (palm down, fingers -Z).
    pub fn grip(self, h: usize) -> Option<Pose> {
        match self {
            // The barrel along the fingers, its top on the thumb's side:
            // -X for the right hand, +X for the left.
            Model::Pistol | Model::Harpoon => {
                let side = if h == crate::RIGHT { 1.0 } else { -1.0 };
                Some(Pose::new(
                    crate::GRAB_POINT,
                    Quat::from_rotation_z(side * FRAC_PI_2),
                ))
            }
            // Held like the pistol: the limbs along the handle (the top
            // one on the thumb's side), arrows shot where the fist points.
            Model::Bow => {
                let side = if h == crate::RIGHT { 1.0 } else { -1.0 };
                Some(Pose::new(
                    crate::GRAB_POINT,
                    Quat::from_rotation_z(side * FRAC_PI_2),
                ))
            }
            // Upright in the fist, whichever way it was taken: its top out
            // of the thumb's side, its front where the fingers point, so
            // it goes straight up into a grip held level.
            Model::Magazine => {
                let side = if h == crate::RIGHT { 1.0 } else { -1.0 };
                let turn = Quat::from_rotation_z(side * FRAC_PI_2);
                Some(Pose::new(crate::GRAB_POINT + turn * Vec3::Y * 0.035, turn))
            }
            // Pinched at the nock, pointing where the fist points.
            Model::Arrow | Model::RopeArrow => {
                Some(Pose::at(crate::GRAB_POINT + Vec3::Z * (0.02 - ARROW_HALF)))
            }
            _ => None,
        }
    }

    /// What it holds in rounds when it starts: a magazine's, a box's.
    pub fn rounds(self) -> u32 {
        match self {
            Model::Magazine => MAGAZINE_ROUNDS,
            Model::AmmoBox => AMMO_BOX_ROUNDS,
            _ => 0,
        }
    }

    /// Stays in the hand once taken: letting the grip go keeps it, and
    /// squeezing the grip again drops it. The things held to use (a
    /// trigger, a string to draw), not just carried.
    pub fn sticky(self) -> bool {
        matches!(self, Model::Pistol | Model::Bow | Model::Harpoon)
    }

    /// Small enough for a wrist pocket and the backpack.
    pub fn pocketable(self) -> bool {
        matches!(self, Model::Magazine | Model::AmmoBox)
    }

    /// Its weight, kg.
    pub fn mass(self) -> f32 {
        match self {
            Model::Door => 8.0,
            Model::Drawer => 1.5,
            Model::Lever => 0.4,
            Model::Valve => 1.0,
            Model::Pistol | Model::Slide => 0.8,
            Model::Magazine => 0.15,
            Model::AmmoBox => 0.3,
            Model::Plate => 3.0,
            Model::Bow => 0.7,
            Model::Arrow | Model::RopeArrow => 0.035,
            Model::Balloon => 0.01,
            Model::Harpoon => 1.2,
            Model::Hook => 0.2,
            Model::Drawbridge => 45.0,
            Model::Padlock => 0.25,
            Model::LockerDoor => 4.0,
            Model::Crate => 8.0,
            Model::Barricade => 14.0,
            Model::GlassPane => 3.0,
            Model::Debris => 0.4,
            Model::Beacon => 40.0,
            Model::Kindling => 1.5,
            Model::PitchTorch => 0.5,
            Model::RopePost => 25.0,
            Model::Tray => 0.6,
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
            Model::LockerDoor => vec![Zone::Segment(
                Vec3::new(LOCKER_HANDLE.x, LOCKER_HANDLE.y - 0.08, LOCKER_HANDLE.z),
                Vec3::new(LOCKER_HANDLE.x, LOCKER_HANDLE.y + 0.08, LOCKER_HANDLE.z),
                0.016,
            )],
            _ => Vec::new(),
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
            // Up it stays until hit; knocked past a little, it goes down.
            Model::Plate => Joint {
                motion: Motion::Hinge,
                anchor: Vec3::new(0.0, -PLATE_ARM, 0.0),
                axis: Vec3::NEG_Z,
                range: (0.0, FRAC_PI_2),
                detents: &[(0.0, 0.1), (FRAC_PI_2, FRAC_PI_2 - 0.1)],
                snap: 120.0,
                latch: false,
                click: 0.0,
                friction: 1.0,
                start: 0.0,
            },
            Model::Drawbridge => Joint {
                motion: Motion::Hinge,
                anchor: Vec3::new(0.0, 0.0, DRAWBRIDGE_HALF.z),
                axis: Vec3::X,
                range: (0.0, 1.38),
                detents: &[],
                snap: 0.0,
                latch: true,
                click: 0.0,
                friction: 2.5,
                start: 1.32,
            },
            Model::LockerDoor => Joint {
                motion: Motion::Hinge,
                anchor: Vec3::new(-LOCKER_DOOR_HALF.x, 0.0, LOCKER_DOOR_HALF.z),
                axis: Vec3::NEG_Y,
                range: (0.0, 1.85),
                detents: &[],
                snap: 0.0,
                latch: false,
                click: 0.0,
                friction: 1.4,
                start: 0.0,
            },
            _ => return None,
        };
        Some(joint)
    }

    /// From its centre down to what it stands on (a loose model).
    pub fn rest_height(self) -> f32 {
        match self {
            Model::Door => DOOR_HALF.y,
            Model::Drawer => DRAWER_HALF.y,
            Model::Lever | Model::Valve => 0.0,
            // Lying on their sides.
            Model::Pistol | Model::Slide => 0.0175,
            Model::Magazine => MAGAZINE_HALF.x + 0.002,
            Model::AmmoBox => AMMO_BOX_HALF.y,
            Model::Plate => PLATE_ARM,
            // Lying flat.
            Model::Bow => 0.018,
            Model::Arrow | Model::RopeArrow => 0.012,
            Model::Balloon => BALLOON_RADIUS,
            // On its side.
            Model::Harpoon => HARPOON_TUBE + 0.035,
            Model::Hook => 0.01,
            Model::Drawbridge => DRAWBRIDGE_HALF.y,
            Model::Padlock => 0.04,
            Model::LockerDoor => LOCKER_DOOR_HALF.y,
            Model::Crate => CRATE_HALF.y,
            Model::Barricade => BARRICADE_HALF.y,
            Model::GlassPane => GLASS_PANE_HALF.y,
            Model::Debris => DEBRIS_HALF.y,
            Model::Beacon => 0.55,
            Model::Kindling => KINDLING_HALF.y,
            Model::PitchTorch => 0.26,
            Model::RopePost => ROPE_POST_HALF.y,
            Model::Tray => TRAY_PLATE,
        }
    }

    /// About how far its surface is from its centre.
    pub fn radius(self) -> f32 {
        match self {
            Model::Door => DOOR_HALF.z,
            Model::Drawer => DRAWER_HALF.y,
            Model::Lever => 0.03,
            Model::Valve => VALVE_RADIUS,
            Model::Pistol | Model::Slide => 0.03,
            Model::Magazine => MAGAZINE_HALF.x,
            Model::AmmoBox => AMMO_BOX_HALF.y,
            Model::Plate => PLATE_RADIUS,
            Model::Bow => 0.02,
            Model::Arrow | Model::RopeArrow => 0.01,
            Model::Balloon => BALLOON_RADIUS,
            Model::Harpoon => 0.04,
            Model::Hook => 0.05,
            Model::Drawbridge => DRAWBRIDGE_HALF.y,
            Model::Padlock => 0.04,
            Model::LockerDoor => LOCKER_DOOR_HALF.z,
            Model::Crate => CRATE_HALF.y,
            Model::Barricade => BARRICADE_HALF.y,
            Model::GlassPane => GLASS_PANE_HALF.y,
            Model::Debris => DEBRIS_HALF.x,
            Model::Beacon => 0.35,
            Model::Kindling => KINDLING_HALF.y,
            Model::PitchTorch => 0.04,
            Model::RopePost => ROPE_POST_HALF.x,
            Model::Tray => TRAY_HALF.z,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Model::Door => "door",
            Model::Drawer => "drawer",
            Model::Lever => "lever",
            Model::Valve => "valve wheel",
            Model::Pistol => "pistol",
            Model::Slide => "slide",
            Model::Magazine => "magazine",
            Model::AmmoBox => "box of rounds",
            Model::Plate => "plate",
            Model::Bow => "bow",
            Model::Arrow => "arrow",
            Model::Balloon => "balloon",
            Model::Harpoon => "harpoon",
            Model::Hook => "hook",
            Model::RopeArrow => "rope arrow",
            Model::Drawbridge => "drawbridge",
            Model::Padlock => "padlock",
            Model::LockerDoor => "locker door",
            Model::Crate => "crate",
            Model::Barricade => "barricade",
            Model::GlassPane => "glass pane",
            Model::Debris => "debris",
            Model::Beacon => "signal beacon",
            Model::Kindling => "kindling",
            Model::PitchTorch => "torch",
            Model::RopePost => "rope post",
            Model::Tray => "tray",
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
