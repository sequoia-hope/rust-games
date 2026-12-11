//! What a frame draws, without the GPU: the hands' parts posed by the grip
//! and the trigger, highlights on what the hands reach and point at, the
//! gloves' beam, the shadows, and how far the room has faded.
//!
//! The hand is drawn in its own frame (`vp_sim`: palm down, fingers -Z). The
//! Touch controllers have no finger curl: the grip curls the middle, ring
//! and little fingers, the trigger the index finger, and both the thumb.

use glam::{Mat4, Quat, Vec3, Vec4};
use vp_sim::room::{self, PropKind};
use vp_sim::{ButtonView, GRAB_POINT, HandView, PropView, RIGHT};

/// A finger: its knuckle's x across the hand (times the hand's side; the
/// index toward the thumb), its two segments' lengths, its width.
const FINGERS: [(f32, f32, f32, f32); 4] = [
    (-0.027, 0.044, 0.038, 0.017),
    (-0.009, 0.048, 0.041, 0.017),
    (0.009, 0.045, 0.038, 0.016),
    (0.026, 0.036, 0.031, 0.015),
];
const KNUCKLES: Vec3 = Vec3::new(0.0, 0.012, -0.045);
const THICK: f32 = 0.017;
const PALM: Vec3 = Vec3::new(0.088, 0.026, 0.092);
/// How far the fingers curl, open and shut, at the first and second joint.
const RELAXED: f32 = 0.12;
const CURL: [f32; 2] = [80.0, 95.0];

/// The hand's parts in its own frame, as unit boxes (`mesh::segment`)
/// scaled and placed. `h` is the hand ([`vp_sim::LEFT`], [`RIGHT`]).
pub fn hand_parts(h: usize, grip: f32, trigger: f32) -> Vec<Mat4> {
    let side = if h == RIGHT { 1.0 } else { -1.0 };
    let mut out = Vec::with_capacity(11);
    // The palm: from the wrist to the knuckles.
    out.push(Mat4::from_translation(Vec3::new(0.0, KNUCKLES.y, 0.047)) * Mat4::from_scale(PALM));
    for (k, (x, l1, l2, w)) in FINGERS.into_iter().enumerate() {
        let c = if k == 0 { trigger } else { grip };
        let c = RELAXED + (1.0 - RELAXED) * c.clamp(0.0, 1.0);
        let a1 = -(c * CURL[0]).to_radians();
        let a2 = -(c * CURL[1]).to_radians();
        let base = Mat4::from_translation(Vec3::new(side * x, KNUCKLES.y, KNUCKLES.z))
            * Mat4::from_rotation_x(a1);
        out.push(base * Mat4::from_scale(Vec3::new(w, THICK, l1)));
        let tip =
            base * Mat4::from_translation(Vec3::new(0.0, 0.0, -l1)) * Mat4::from_rotation_x(a2);
        out.push(tip * Mat4::from_scale(Vec3::new(w * 0.95, THICK * 0.9, l2)));
    }
    // The thumb, on the index side, pointing ahead and in; it folds down
    // over the fist as the hand closes.
    let c = grip.max(trigger).clamp(0.0, 1.0);
    let base = Mat4::from_translation(Vec3::new(side * -0.045, 0.0, 0.0))
        * Mat4::from_rotation_y(side * (25.0 + 20.0 * c).to_radians())
        * Mat4::from_rotation_z(side * (-30.0 - 40.0 * c).to_radians());
    out.push(base * Mat4::from_scale(Vec3::new(0.019, 0.018, 0.04)));
    let tip = base
        * Mat4::from_translation(Vec3::new(0.0, 0.0, -0.04))
        * Mat4::from_rotation_x(-(c * 40.0).to_radians());
    out.push(tip * Mat4::from_scale(Vec3::new(0.017, 0.016, 0.032)));
    out
}

/// Which mesh a part uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Statics,
    Ring,
    Holes,
    Lamp,
    Cap,
    Bottle,
    Can,
    Crushed,
    Cube,
    Ball,
    /// Unit shapes scaled to a prop: `PropKind::Rod`, `Pebble`, `Dome`.
    Rod,
    Pebble,
    Dome,
    Bucket,
    Lens,
    Orb,
    Marker,
    MarkerEnds,
    Eraser,
    /// The whiteboard's ink: rebuilt as it changes (`draw::Scene::ink`).
    Ink,
    /// Where a teleport lands.
    TeleportMark,
    /// A model's parts in the prop's colour (true) or their own.
    Model(vp_sim::model::Model, bool),
    /// A glowing unit box (half extents 1): the valve's gauge.
    Gauge,
    Segment,
    /// A rounded box (`mesh::hand_part`): the hands' fingers and palms.
    HandPart,
    Beam,
    /// Minigame area static + environmental geometry.
    BowStatics,
    GunStatics,
    /// Stylized characters, FX, drones, wrist shield, glider, portals, and UI panels.
    MarenTorso,
    MarenHead,
    MarenArm,
    TinkerTorso,
    TinkerHead,
    TinkerArm,
    Flame,
    Drone,
    Carrier,
    WeakPoint,
    StunOrb,
    WristShield,
    Glider,
    /// Beacon Ridge's story: falling snow (two layers, light and heavy),
    /// the storm's front, the landing strip's lamps, the village's lights.
    Snow(u8),
    StormWall,
    StripLights,
    Lanterns,
    PortalArch,
    Smoke,
    Panel(usize),
}

/// One thing to draw, before it has a mesh on the GPU.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub shape: Shape,
    pub model: Mat4,
    pub srgb: [u8; 3],
    pub tint: Vec4,
    pub keep: bool,
    pub cull_pos: Option<Vec3>,
}

impl Part {
    pub fn new(shape: Shape, model: Mat4, srgb: [u8; 3]) -> Self {
        Self {
            shape,
            model,
            srgb,
            tint: Vec4::new(0.0, 0.0, 0.0, 1.0),
            keep: false,
            cull_pos: None,
        }
    }

    pub(crate) fn cull_at(mut self, pos: Vec3) -> Self {
        self.cull_pos = Some(pos);
        self
    }
}

/// Returns the single batched translucent smoke part for lit Beacon Ridge beacons.
pub(crate) fn smoke_part() -> Part {
    let mut part =
        Part::new(Shape::Smoke, Mat4::IDENTITY, [255; 3]).cull_at(vp_sim::area::BOW_ORIGIN);
    part.tint = Vec4::new(0.05, 0.05, 0.06, 0.36);
    part.keep = true;
    part
}

/// The glove colour, and the ghost's.
/// How many soft shadows a frame has (the shader's `u_blobs`).
pub const BLOBS: usize = 8;

/// The hands: pale blue-white, ghostly (`mesh::Look::Ghost`).
const GLOVE: [u8; 3] = [170, 205, 240];
/// How opaque the hands are face-on (the shader makes the rim solid).
const GLOVE_ALPHA: f32 = 0.92;
const GHOST: [u8; 3] = [150, 200, 255];
const BEAM: [u8; 3] = [255, 190, 90];

/// The frame's parts and soft shadows, for the sim's views at `time`
/// seconds, the head at `head`.
pub fn parts(
    props: &[PropView],
    hands: &[HandView; 2],
    buttons: &[ButtonView],
    head: Vec3,
    time: f32,
) -> (Vec<Part>, Vec<Vec4>) {
    let mut out = vec![
        Part::new(Shape::Statics, Mat4::IDENTITY, [255; 3]),
        Part::new(Shape::Ring, Mat4::IDENTITY, [120, 200, 255]),
        Part::new(Shape::Holes, Mat4::IDENTITY, [255; 3]),
        Part::new(Shape::Ink, Mat4::IDENTITY, [255; 3]),
    ];
    let (sim, blobs) = sim_parts(props, hands, buttons, head, time);
    out.extend(sim);
    (out, blobs)
}

/// The parts and soft shadows of the simulation's own views (the buttons,
/// the props, the hands and their beams), without the playground's room:
/// what a game on this simulation with a level of its own draws, over its
/// own statics (`draw::Scene::for_level`).
pub fn sim_parts(
    props: &[PropView],
    hands: &[HandView; 2],
    buttons: &[ButtonView],
    head: Vec3,
    time: f32,
) -> (Vec<Part>, Vec<Vec4>) {
    let mut out = Vec::new();
    for b in buttons {
        out.push(Part::new(Shape::Cap, b.cap.to_mat4(), b.color));
        let lamp = if b.on {
            b.color
        } else {
            b.color.map(|c| (c as f32 * 0.12) as u8)
        };
        out.push(Part::new(Shape::Lamp, Mat4::from_translation(b.lamp), lamp));
    }
    let pulse = 0.5 + 0.5 * (time * 6.0).sin();
    for p in props {
        if p.hidden {
            continue;
        }
        let (shape, model) = match p.kind {
            PropKind::Bottle => (Shape::Bottle, p.pose.to_mat4()),
            PropKind::Can if p.crushed => (Shape::Crushed, p.pose.to_mat4()),
            PropKind::Can => (Shape::Can, p.pose.to_mat4()),
            PropKind::Block(h) => (Shape::Cube, p.pose.to_mat4() * Mat4::from_scale(h)),
            PropKind::Ball => (Shape::Ball, p.pose.to_mat4()),
            PropKind::Bucket => (Shape::Bucket, p.pose.to_mat4()),
            PropKind::Lens => (Shape::Lens, p.pose.to_mat4()),
            PropKind::Orb => (Shape::Orb, p.pose.to_mat4()),
            PropKind::Marker => (Shape::Marker, p.pose.to_mat4()),
            PropKind::Eraser => (Shape::Eraser, p.pose.to_mat4()),
            PropKind::Model(m) => (Shape::Model(m, true), p.pose.to_mat4()),
            PropKind::Rod { radius, half } => (
                Shape::Rod,
                p.pose.to_mat4() * Mat4::from_scale(Vec3::new(radius, half, radius)),
            ),
            PropKind::Pebble(h) => (Shape::Pebble, p.pose.to_mat4() * Mat4::from_scale(h)),
            PropKind::Dome(h) => (Shape::Dome, p.pose.to_mat4() * Mat4::from_scale(h)),
        };
        // The marker's barrel is white, its cap and tip its ink; the eraser
        // has colours of its own.
        let mut srgb = match p.kind {
            PropKind::Marker | PropKind::Eraser => [255; 3],
            _ => p.color,
        };
        if p.burn_progress > 0.0 {
            let k = (1.0 - 0.78 * p.burn_progress.clamp(0.0, 1.0)).max(0.15);
            srgb = srgb.map(|c| (c as f32 * k) as u8);
        }
        let mut part = Part::new(shape, model, srgb);
        let glow = if p.locked {
            Vec3::new(0.5, 0.32, 0.06)
        } else if p.burning {
            Vec3::new(0.35, 0.14, 0.02)
        } else if p.aimed {
            Vec3::new(0.12, 0.08, 0.02) * (0.6 + 0.8 * pulse)
        } else if p.hover {
            Vec3::splat(0.06)
        } else if p.flying {
            Vec3::new(0.2, 0.14, 0.04)
        } else {
            Vec3::ZERO
        };
        part.tint = glow.extend(1.0);
        part.keep = p.kind == PropKind::Orb || p.held.is_some() || p.worn;
        if let PropKind::Model(m) = p.kind {
            let mut own = part;
            own.shape = Shape::Model(m, false);
            own.srgb = if p.burn_progress > 0.0 {
                let k = (1.0 - 0.78 * p.burn_progress.clamp(0.0, 1.0)).max(0.15);
                [255, 255, 255].map(|c| (c as f32 * k) as u8)
            } else {
                [255; 3]
            };
            out.push(part);
            out.push(own);
            out.extend(fixture_parts(m, p.pose, p.x));
            if m == vp_sim::model::Model::Pistol {
                let mut slide = own;
                slide.shape = Shape::Model(vp_sim::model::Model::Slide, false);
                slide.model = model * Mat4::from_translation(Vec3::Z * p.x.unwrap_or(0.0));
                // Loaded but not chambered: the slide glows to be racked,
                // brighter while a hand is on it.
                if p.rack_near {
                    slide.tint = Vec4::new(0.32, 0.26, 0.08, 1.0);
                } else if p.needs_rack {
                    slide.tint = (Vec3::new(0.16, 0.12, 0.03) * (0.4 + 0.6 * pulse)).extend(1.0);
                }
                out.push(slide);
                if p.held.is_some() {
                    out.extend(ammo_parts(p.pose, p.rounds));
                }
            }
            if m == vp_sim::model::Model::Bow {
                out.extend(bow_string(p.pose, p.x));
            }
            continue;
        }
        if p.kind == PropKind::Marker {
            let mut ends = part;
            ends.shape = Shape::MarkerEnds;
            ends.srgb = p.color;
            out.push(part);
            out.push(ends);
            continue;
        }
        out.push(part);
    }
    let mut blobs = Vec::new();
    for (h, v) in hands.iter().enumerate() {
        let Some(pose) = v.pose else { continue };
        for m in hand_parts(h, v.grip, v.trigger) {
            let mut part = Part::new(Shape::HandPart, pose.to_mat4() * m, GLOVE);
            part.tint = Vec4::new(0.0, 0.0, 0.0, GLOVE_ALPHA);
            part.keep = true;
            out.push(part);
        }
        blobs.push(pose.apply(GRAB_POINT).extend(0.07));
        // The ghost: where the controller is, while the hand is held back.
        if let Some(t) = v.target.filter(|_| v.lag > 0.02) {
            let a = ((v.lag - 0.02) / 0.06).clamp(0.0, 1.0) * 0.35;
            for m in hand_parts(h, v.grip, v.trigger) {
                let mut part = Part::new(Shape::HandPart, t.to_mat4() * m, GHOST);
                part.tint = Vec4::new(0.05, 0.08, 0.12, a);
                part.keep = true;
                out.push(part);
            }
        }
        // The gloves' beam, from the fingertips to what is pointed at.
        if let (Some(to), Some(t)) = (v.beam_to, v.target) {
            let from = t.apply(Vec3::new(0.0, 0.0, -0.1));
            let d = to - from;
            let len = d.length();
            if len > 0.05 {
                let turn = Quat::from_rotation_arc(Vec3::NEG_Z, d / len);
                let w = if v.locked { 0.006 } else { 0.003 };
                let mut part = Part::new(
                    Shape::Beam,
                    Mat4::from_rotation_translation(turn, from)
                        * Mat4::from_scale(Vec3::new(w, w, len)),
                    BEAM,
                );
                part.tint = Vec4::new(
                    0.0,
                    0.0,
                    0.0,
                    if v.locked { 0.7 } else { 0.25 + 0.15 * pulse },
                );
                part.keep = true;
                out.push(part);
            }
        }
    }
    // The props nearest the head cast the rest of the shadows.
    let mut near: Vec<(f32, Vec4)> = props
        .iter()
        .filter(|p| !p.worn)
        .map(|p| {
            let at = p.pose.position;
            ((at - head).length(), at.extend(p.kind.radius() * 1.4))
        })
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, b) in near {
        if blobs.len() >= BLOBS {
            break;
        }
        blobs.push(b);
    }
    (out, blobs)
}

/// The rounds counter on a held pistol: a lit bar as long as the rounds
/// left (in the magazine and the chamber) of a full load, over a dark one,
/// across the back of the slide (where the eyes are when aiming) and along
/// both sides of the frame; empty, a short red mark.
pub(crate) fn ammo_parts(pose: vp_sim::Pose, rounds: u32) -> Vec<Part> {
    let full = (vp_sim::model::MAGAZINE_ROUNDS + 1) as f32;
    let frac = (rounds as f32 / full).clamp(0.0, 1.0);
    let gun = pose.to_mat4();
    let color = if rounds == 0 {
        [255, 60, 50]
    } else {
        [255, 196, 70]
    };
    let mut out = Vec::with_capacity(6);
    // (centre of the dark bar, its half size, the axis it fills along,
    // the way out of the surface)
    const SIDE: f32 = 0.0185;
    let bars = [
        (
            Vec3::new(0.0, 0.079, 0.0405),
            Vec3::new(0.013, 0.004, 0.0008),
            Vec3::X,
            Vec3::Z,
        ),
        (
            Vec3::new(-SIDE, 0.054, -0.046),
            Vec3::new(0.0008, 0.0055, 0.05),
            Vec3::NEG_Z,
            Vec3::NEG_X,
        ),
        (
            Vec3::new(SIDE, 0.054, -0.046),
            Vec3::new(0.0008, 0.0055, 0.05),
            Vec3::NEG_Z,
            Vec3::X,
        ),
    ];
    for (c, half, along, out_of) in bars {
        out.push(Part::new(
            Shape::Cube,
            gun * Mat4::from_translation(c) * Mat4::from_scale(half),
            [20, 22, 26],
        ));
        let span = half.dot(along.abs());
        let fill = if rounds == 0 { 0.15 } else { frac };
        let across = half - along.abs() * span;
        let lit_half = across * 0.75 + along.abs() * span * fill;
        let start = c - along * span;
        let centre = start + along * span * fill + out_of * 0.0009;
        let mut lit = Part::new(
            Shape::Gauge,
            gun * Mat4::from_translation(centre) * Mat4::from_scale(lit_half),
            color,
        );
        lit.keep = true;
        out.push(lit);
    }
    out
}

/// Sparks where a shot struck: a few short glowing streaks flying out of
/// the surface and fading (a bullet's bright, an arrow's a dusty puff, a
/// burning one's embers). Three or four parts a hit, a third of a second.
pub fn impact_parts(views: &[vp_sim::ImpactView]) -> Vec<Part> {
    use vp_sim::HitKind;
    let mut out = Vec::with_capacity(views.len() * 4);
    for v in views {
        let (color, n, reach) = match v.kind {
            HitKind::Bullet => ([255, 226, 150], 4, 0.16),
            HitKind::FireArrow => ([255, 140, 40], 4, 0.12),
            HitKind::Arrow | HitKind::RopeArrow => ([196, 170, 130], 3, 0.07),
        };
        let normal = v.normal.normalize_or(Vec3::Y);
        let (t1, t2) = normal.any_orthonormal_pair();
        let fade = 1.0 - v.age;
        for k in 0..n {
            let h = v
                .seed
                .wrapping_add((k as u32).wrapping_mul(0x9E37_79B9))
                .wrapping_mul(0x85EB_CA6B);
            let a = (h & 0xFFFF) as f32 / 65535.0 * std::f32::consts::TAU;
            let spread = 0.5 + 0.5 * ((h >> 16) & 0xFF) as f32 / 255.0;
            let dir = (normal + spread * (t1 * a.cos() + t2 * a.sin())).normalize();
            let at = v.at + dir * (0.01 + reach * v.age.sqrt());
            let len = 0.012 + 0.035 * fade;
            let w = 0.004 + 0.003 * fade;
            let mut part = Part::new(
                Shape::Beam,
                Mat4::from_rotation_translation(Quat::from_rotation_arc(Vec3::NEG_Z, dir), at)
                    * Mat4::from_scale(Vec3::new(w, w, len)),
                color,
            );
            part.tint = Vec4::new(0.0, 0.0, 0.0, fade);
            part.keep = true;
            out.push(part);
        }
    }
    out
}

/// How much bigger than its mesh the supply glider is drawn: a light
/// aircraft of about 5 m span.
const GLIDER_SCALE: f32 = 1.8;

/// Beacon Ridge's weather and its far lights, for a frame of `sim` at
/// `time`: snow round the head thickening with the storm, the storm's dark
/// front coming down the pass, the strip's lamps and the village's lanterns.
pub fn ridge_story_parts(sim: &vp_sim::Sim, time: f32, out: &mut Vec<Part>) {
    use crate::env_mesh::SNOW_REPEAT;
    use vp_sim::area::{AreaId, BOW_ORIGIN};
    if sim.area_of_head() != AreaId::BeaconRidge {
        return;
    }
    let storm = sim.storm();
    let head = sim.head().position;
    // Snow: a light layer once the storm is under way, a heavy one as it
    // thickens, each falling at its own pace and following the head.
    for (layer, from, speed) in [(0u8, 0.15f32, 1.1f32), (1, 0.5, 1.6)] {
        let amount = ((storm - from) / 0.3).clamp(0.0, 1.0);
        if amount <= 0.0 {
            continue;
        }
        let fall = (time * speed).rem_euclid(SNOW_REPEAT);
        let at = Vec3::new(head.x, head.y + 0.5 * SNOW_REPEAT - fall, head.z);
        let mut p = Part::new(
            Shape::Snow(layer),
            Mat4::from_translation(at),
            [205, 210, 220],
        );
        p.tint = Vec4::new(0.0, 0.0, 0.0, 0.85 * amount);
        p.keep = true;
        out.push(p);
    }
    // The storm's front: far down the pass at first, over the field when it
    // closes; it pulls back a little once the glider is down.
    let front_z = BOW_ORIGIN.z - 72.0 + 30.0 * storm;
    let mut wall = Part::new(
        Shape::StormWall,
        Mat4::from_translation(Vec3::new(BOW_ORIGIN.x, 0.0, front_z)),
        [30, 34, 44],
    );
    wall.tint = Vec4::new(0.0, 0.0, 0.0, 0.85 + 0.15 * storm);
    let wall = wall.cull_at(BOW_ORIGIN);
    out.push(wall);
    // The landing strip's lamps: dim, then lit with the landing beacons.
    let lit = sim.strip_lit();
    let pulse = 0.85 + 0.15 * (time * 3.0).sin();
    let lamp = if lit {
        [255, (205.0 * pulse) as u8, (120.0 * pulse) as u8]
    } else {
        [70, 46, 30]
    };
    // (Meshes in world space: culled by the ridge's origin, not their own.)
    out.push(Part::new(Shape::StripLights, Mat4::IDENTITY, lamp).cull_at(BOW_ORIGIN));
    // The village's windows and lanterns: on once the glider is down.
    let v = sim.village_lights();
    let warm = |a: f32, b: f32| (a + (b - a) * v) as u8;
    out.push(
        Part::new(
            Shape::Lanterns,
            Mat4::IDENTITY,
            [warm(22.0, 255.0), warm(18.0, 196.0), warm(14.0, 110.0)],
        )
        .cull_at(BOW_ORIGIN),
    );
}

const ARC_OK: [u8; 3] = [90, 180, 255];
const ARC_BAD: [u8; 3] = [255, 80, 70];

/// A teleport being aimed: its arc, blue where it may land and red where
/// not, and the mark where it comes down, turned the way you will face.
pub fn teleport_parts(aim: &crate::play::Aim) -> Vec<Part> {
    let ok = aim.arc.landing.is_some_and(|l| l.ok());
    let color = if ok { ARC_OK } else { ARC_BAD };
    let mut out = Vec::new();
    for w in aim.arc.points.windows(2) {
        let d = w[1] - w[0];
        let len = d.length();
        if len < 1e-4 {
            continue;
        }
        let turn = Quat::from_rotation_arc(Vec3::NEG_Z, d / len);
        let mut part = Part::new(
            Shape::Beam,
            Mat4::from_rotation_translation(turn, w[0])
                * Mat4::from_scale(Vec3::new(0.012, 0.012, len)),
            color,
        );
        part.tint = Vec4::new(0.0, 0.0, 0.0, 0.85);
        part.keep = true;
        out.push(part);
    }
    if let Some(l) = aim.arc.landing {
        let up = Quat::from_rotation_arc(Vec3::Y, l.normal.normalize_or(Vec3::Y));
        let mut mark = Part::new(
            Shape::TeleportMark,
            Mat4::from_rotation_translation(up * vp_sim::facing(aim.yaw), l.at + l.normal * 0.01),
            color,
        );
        mark.keep = true;
        out.push(mark);
    }
    out
}

/// A thin straight line from `a` to `b`.
/// A line from `a` to `b`, `width` thick: `shape` is a unit box along -Z
/// ([`Shape::Segment`], [`Shape::Beam`]). Kept when the room fades.
pub fn line(a: Vec3, b: Vec3, width: f32, shape: Shape, srgb: [u8; 3]) -> Option<Part> {
    let len = (b - a).length();
    if len < 1e-4 {
        return None;
    }
    let turn = Quat::from_rotation_arc(Vec3::NEG_Z, (b - a) / len);
    let mut part = Part::new(
        shape,
        Mat4::from_rotation_translation(turn, a) * Mat4::from_scale(Vec3::new(width, width, len)),
        srgb,
    );
    part.keep = true;
    Some(part)
}

/// The belt a hauling line's reel rides on: how far round the body it
/// runs, m, and its colours (webbing, the reel's drum and its cheeks, the
/// line's grip mark).
const BELT_RADIUS: f32 = 0.17;
const BELT_SIDES: usize = 12;
const BELT_WEBBING: [u8; 3] = [52, 56, 64];
const REEL_DRUM: [u8; 3] = [196, 158, 96];
const REEL_CHEEK: [u8; 3] = [70, 76, 88];
const GRIP_MARK: [u8; 3] = [235, 190, 80];

/// Ropes as drawn: each line's sagging run; and for a line to haul on (or
/// a rope arrow in flight) the reel on the player's belt it ends at, the
/// belt itself round the hips under the head at `head`, and the mark on
/// the line where a hand takes it. A line never ends in the air: seeing
/// the reel is what says so.
pub fn rope_parts(ropes: &[vp_sim::RopeView], head: Vec3) -> Vec<Part> {
    let mut out = Vec::new();
    let mut belt_at: Option<f32> = None;
    for r in ropes {
        let color = if r.is_zipline {
            [90, 210, 235]
        } else {
            [196, 158, 96]
        };
        let thick = if r.is_zipline { 0.012 } else { 0.008 };
        for w in r.points.windows(2) {
            out.extend(line(w[0], w[1], thick, Shape::Segment, color));
        }
        if let Some(mark) = r.tail {
            let mut knot = Part::new(
                Shape::Ball,
                Mat4::from_translation(mark) * Mat4::from_scale(Vec3::splat(0.8)),
                GRIP_MARK,
            );
            knot.keep = true;
            out.push(knot);
        }
        if let Some(reel) = r.reel {
            belt_at = Some(reel.y);
            // A drum on its side between two cheeks, its axle across the
            // way the line runs out.
            let away = Vec3::new(reel.x - head.x, 0.0, reel.z - head.z).normalize_or(Vec3::NEG_Z);
            let turn = Quat::from_rotation_arc(Vec3::NEG_Z, away);
            let at = Mat4::from_rotation_translation(turn, reel);
            let mut part = |half: Vec3, offset: Vec3, srgb| {
                let mut p = Part::new(
                    Shape::Cube,
                    at * Mat4::from_translation(offset) * Mat4::from_scale(half),
                    srgb,
                );
                p.keep = true;
                out.push(p);
            };
            part(Vec3::new(0.022, 0.028, 0.028), Vec3::ZERO, REEL_DRUM);
            for side in [-1.0, 1.0] {
                part(
                    Vec3::new(0.005, 0.036, 0.036),
                    Vec3::X * side * 0.027,
                    REEL_CHEEK,
                );
            }
        }
    }
    // One belt, however many lines: a band round the hips.
    if let Some(y) = belt_at {
        let corner = |k: f32| {
            let a = k / BELT_SIDES as f32 * std::f32::consts::TAU;
            Vec3::new(
                head.x + BELT_RADIUS * a.sin(),
                y,
                head.z + BELT_RADIUS * a.cos(),
            )
        };
        // Each side runs a little past its corners, so the band has no
        // gaps at them.
        for k in 0..BELT_SIDES {
            let k = k as f32;
            out.extend(line(
                corner(k - 0.08),
                corner(k + 1.08),
                0.02,
                Shape::Segment,
                BELT_WEBBING,
            ));
        }
    }
    out
}

/// The harpoons' hooks, in their tubes or out on their lines, and where
/// a hook fired now would go: green into an anchor plate, red elsewhere.
pub fn harpoon_parts(sim: &vp_sim::Sim) -> Vec<Part> {
    use vp_sim::model::{HARPOON_MUZZLE, Model};
    const STEEL: [u8; 3] = [170, 172, 180];
    let mut out = Vec::new();
    let hook = sim.hook();
    let mut hook_part = |pose: vp_sim::Pose| {
        let mut p = Part::new(Shape::Model(Model::Hook, true), pose.to_mat4(), STEEL);
        p.keep = true;
        out.push(p);
        let mut own = p;
        own.shape = Shape::Model(Model::Hook, false);
        own.srgb = [255; 3];
        out.push(own);
    };
    match hook {
        Some(h) => hook_part(h.pose),
        None => {
            for p in sim.prop_views() {
                if p.kind == PropKind::Model(Model::Harpoon) && !p.hidden {
                    hook_part(p.pose.then(vp_sim::Pose::at(HARPOON_MUZZLE)));
                }
            }
        }
    }
    if let Some(h) = hook {
        out.extend(line(
            h.from,
            h.pose.position,
            0.004,
            Shape::Segment,
            [40, 40, 44],
        ));
    }
    for hand in 0..2 {
        let Some(aim) = sim.hook_aim(hand) else {
            continue;
        };
        let color = if aim.anchor.is_some() {
            ARC_OK
        } else {
            ARC_BAD
        };
        for w in aim.points.windows(2) {
            if let Some(mut part) = line(w[0], w[1], 0.005, Shape::Beam, color) {
                part.tint = Vec4::new(0.0, 0.0, 0.0, 0.6);
                out.push(part);
            }
        }
    }
    out
}

/// A bow's string: tip to tip, or to the nock of an arrow drawn back `x`.
fn bow_string(bow: vp_sim::Pose, x: Option<f32>) -> Vec<Part> {
    use vp_sim::model::{BOW_TIP, NOCK_REST};
    let tips = [BOW_TIP, BOW_TIP * Vec3::new(1.0, -1.0, 1.0)];
    let path: Vec<Vec3> = match x {
        Some(d) => vec![tips[0], NOCK_REST + Vec3::Z * d, tips[1]],
        None => tips.to_vec(),
    };
    path.windows(2)
        .map(|w| {
            let (a, b) = (bow.apply(w[0]), bow.apply(w[1]));
            let len = (b - a).length();
            let turn = Quat::from_rotation_arc(Vec3::NEG_Z, (b - a) / len);
            let mut part = Part::new(
                Shape::Segment,
                Mat4::from_rotation_translation(turn, a)
                    * Mat4::from_scale(Vec3::new(0.003, 0.003, len)),
                [235, 230, 215],
            );
            part.keep = true;
            part
        })
        .collect()
}

/// What a fixture shows besides itself: the lamp the lever lights, the
/// gauge the valve fills.
fn fixture_parts(m: vp_sim::model::Model, pose: vp_sim::Pose, x: Option<f32>) -> Vec<Part> {
    use vp_sim::model::{self, Model};
    let x = x.unwrap_or(0.0);
    let in_hub = pose.position.length() < 30.0;
    match m {
        Model::Lever => {
            let on = x > 0.0;
            let lamp = if on { [255, 190, 60] } else { [40, 30, 14] };
            let at = if in_hub {
                room::LEVER_LAMP
            } else {
                pose.position + Vec3::new(0.0, 0.17, -0.04)
            };
            vec![Part::new(Shape::Lamp, Mat4::from_translation(at), lamp)]
        }
        Model::Valve => {
            if !in_hub {
                return Vec::new();
            }
            let open = (x / (model::VALVE_TURNS * std::f32::consts::TAU)).clamp(0.0, 1.0);
            let h = 0.5 * room::GAUGE_HEIGHT * open.max(0.01);
            let g = room::GAUGE_BOTTOM;
            let fill = Part::new(
                Shape::Gauge,
                Mat4::from_translation(g + Vec3::Y * h)
                    * Mat4::from_scale(Vec3::new(room::GAUGE_HALF_WIDTH, h, 0.01)),
                [60, 170, 255],
            );
            vec![fill]
        }
        _ => Vec::new(),
    }
}

/// Where the world's panels hang, so that none is on a line of sight from
/// where a step is done to what it has the player look at
/// (`tests/sightlines.rs`; before 2026-12-09 the depot's two stood either
/// side of the way ahead at eye height, over its cabinets and in front of
/// its drones).
///
/// Maren's line: this far over her feet (over her cap), turned to the
/// player.
const MAREN_PANEL_UP: f32 = 2.26;
/// Beacon Ridge's objectives: from its start spot, to the right of the
/// way on and turned to the start (its yaw), over the supply cabinet.
const BOW_OBJECTIVES_AT: Vec3 = Vec3::new(1.80, 2.00, -2.05);
const BOW_OBJECTIVES_YAW: f32 = -0.72;
/// Tinker-7's line: from Tinker-7, over the supply locker beside it and
/// turned to the start, its foot above the locker's top.
const TINKER_PANEL_AT: Vec3 = Vec3::new(0.79, 2.33, 0.72);
const TINKER_PANEL_YAW: f32 = -0.94;
/// Relay Depot's objectives: from its start spot, high over the breaker
/// cabinet's side of the yard, 62° left of the way ahead and turned to the
/// start: left of where the drones fly, above the cabinet and the valve.
const GUN_OBJECTIVES_AT: Vec3 = Vec3::new(-2.21, 2.42, -1.17);
const GUN_OBJECTIVES_YAW: f32 = 1.08;
/// The hub's portal sign, from the portal spot: over the two arches.
const HUB_SIGN_AT: Vec3 = Vec3::new(0.0, 3.30, -2.05);

/// The first of the two exit-door signs' panels, and the wrist guide's.
pub const EXIT_SIGN_PANEL: usize = 5;
pub const WRIST_GUIDE_PANEL: usize = 7;
/// How high over the floor the exit sign's middle hangs, m.
const EXIT_SIGN_HEIGHT: f32 = 3.55;
/// The back of the wrist, in the hand's frame (+Y the back of the hand,
/// +Z toward the elbow).
const WRIST: Vec3 = Vec3::new(0.0, 0.03, 0.10);
/// How far the guide sits out from the wrist to that hand's side of the
/// view (away from the other hand, never over the fingers), and toward the
/// eyes, m.
const GUIDE_OUT: f32 = 0.19;
const GUIDE_TOWARD: f32 = 0.04;
/// How squarely the back of the wrist faces the eyes for the guide to show
/// (cosine), and how near it is, m: a wrist raised to be read, as a watch.
const GUIDE_FACING: f32 = 0.45;
const GUIDE_NEAR: f32 = 0.5;
/// How far below the eyes the wrist may be, m: a hand reaching low for a
/// prop on a bench is not being read.
const GUIDE_LOW: f32 = 0.6;
/// How near the middle of the view the wrist is for the guide to show
/// (cosine of the angle off the way the head faces, about 28°): a hand
/// resting low, palm down, is not being looked at.
const GUIDE_GAZE: f32 = 0.88;
/// A hand this near a prop it could take is reaching for it, m.
const GUIDE_CLEAR: f32 = 0.25;

/// The wrist a player in a minigame is reading, and where its guide goes:
/// an empty hand, raised near the eyes, the back of its wrist turned to
/// them and looked at, not reaching for a prop. `None` otherwise. The
/// client shows it after [`crate::hud::WRIST_DWELL`] of this.
pub fn wrist_guide_candidate(sim: &vp_sim::Sim) -> Option<(usize, Mat4)> {
    sim.minigame_here()?;
    wrist_candidate(sim)
}

/// The wrist being read, wherever the player is: [`wrist_guide_candidate`]
/// without its minigame, for a game with a wrist panel of its own.
pub fn wrist_candidate(sim: &vp_sim::Sim) -> Option<(usize, Mat4)> {
    let head = sim.head();
    let eye = head.position;
    let ahead = head.rotation * Vec3::NEG_Z;
    let hands = sim.hand_views();
    let props = sim.prop_views();
    let mut best: Option<(f32, usize, Mat4)> = None;
    for h in [vp_sim::LEFT, RIGHT] {
        if sim.holding(h).is_some() {
            continue;
        }
        let Some(hp) = hands[h].pose else { continue };
        let wrist = hp.apply(WRIST);
        let back = hp.rotation * Vec3::Y;
        let to_eye = eye - wrist;
        let d = to_eye.length();
        if d > GUIDE_NEAR || d < 1e-3 || wrist.y < eye.y - GUIDE_LOW {
            continue;
        }
        if ahead.dot(-to_eye / d) < GUIDE_GAZE {
            continue;
        }
        let facing = back.dot(to_eye / d);
        if facing < GUIDE_FACING || best.is_some_and(|(f, _, _)| f >= facing) {
            continue;
        }
        let palm = sim.palm(h);
        let reaching = props.iter().any(|p| {
            !p.hidden
                && p.held.is_none()
                && !p.worn
                && (p.pose.position - palm).length() < GUIDE_CLEAR
        });
        if reaching {
            continue;
        }
        // Beside the wrist, out to that hand's side of the view (away from
        // the other hand and the fingers), a little toward the eyes,
        // upright, turned to face them.
        let side = if h == RIGHT { 1.0 } else { -1.0 };
        let right = head.rotation * Vec3::X;
        let out = Vec3::new(right.x, 0.0, right.z).normalize_or(Vec3::X) * side;
        let at = wrist + out * GUIDE_OUT + to_eye / d * GUIDE_TOWARD;
        let m = Mat4::from_rotation_translation(crate::hud::facing_eye(at, eye), at);
        best = Some((facing, h, m));
    }
    best.map(|(_, h, m)| (h, m))
}

/// [`wrist_guide_candidate`]'s place alone.
pub fn wrist_guide_model(sim: &vp_sim::Sim) -> Option<Mat4> {
    wrist_guide_candidate(sim).map(|(_, m)| m)
}

/// Minigame world additions: per-area environment meshes, hub portals, friendly
/// characters, fire flames, sagging ropes, drones/orbs, wrist shield, supply
/// glider, and 3D UI panels.
pub fn minigame_parts(sim: &vp_sim::Sim, time: f32) -> Vec<Part> {
    use vp_sim::area::{
        BOW_ORIGIN, BOW_START_SPOT, EXIT_PORTALS, GUN_ORIGIN, GUN_START_SPOT, MAREN_POS,
        PORTAL_SPOT, PORTALS, TINKER7_POS,
    };
    use vp_sim::minigame::{CharacterId, MinigameId, MinigameState};

    let mut out = Vec::new();

    // 1. Batched static + environmental area meshes (culled when > 85 m away).
    out.push(Part::new(Shape::BowStatics, Mat4::IDENTITY, [255; 3]).cull_at(BOW_ORIGIN));
    out.push(Part::new(Shape::GunStatics, Mat4::IDENTITY, [255; 3]).cull_at(GUN_ORIGIN));

    // 2. Portal arches and translucent shimmering portal curtains: the hub's
    // two, and each minigame's exit door behind its start (turned to face it).
    for (k, p) in PORTALS
        .into_iter()
        .chain(EXIT_PORTALS)
        .chain([vp_sim::area::FIELD_EXIT])
        .enumerate()
    {
        let turn = if k < PORTALS.len() {
            Quat::IDENTITY
        } else {
            Quat::from_rotation_y(std::f32::consts::PI)
        };
        let mut arch = Part::new(
            Shape::PortalArch,
            Mat4::from_rotation_translation(turn, p.arch),
            [255; 3],
        );
        if k >= PORTALS.len() {
            arch = arch.cull_at(p.arch);
        }
        out.push(arch);
        let mut curtain = Part::new(
            Shape::Cube,
            Mat4::from_translation(p.arch + Vec3::Y * 1.10)
                * Mat4::from_scale(Vec3::new(0.62, 1.04, 0.03)),
            p.color,
        );
        let shimmer = 0.25 + 0.12 * (time * 3.0).sin();
        curtain.tint = Vec4::new(0.15, 0.18, 0.22, shimmer);
        out.push(curtain);
    }

    // 3. Friendly characters (Maren at Beacon Ridge, Tinker-7 at Relay Depot).
    for ch in sim.character_views() {
        let base = ch.pose.to_mat4();
        let (torso_s, head_s, arm_s, neck_y, sh_y, sh_x) = match ch.id {
            CharacterId::Maren => (
                Shape::MarenTorso,
                Shape::MarenHead,
                Shape::MarenArm,
                1.36,
                1.28,
                0.21,
            ),
            CharacterId::Tinker7 => (
                Shape::TinkerTorso,
                Shape::TinkerHead,
                Shape::TinkerArm,
                1.02,
                0.96,
                0.22,
            ),
        };
        out.push(Part::new(torso_s, base, [255; 3]));
        let head_m = Mat4::from_rotation_translation(
            vp_sim::facing(ch.head_yaw),
            ch.pose.position + Vec3::Y * neck_y,
        );
        out.push(Part::new(head_s, head_m, [255; 3]));

        let wave_r = if ch.speaking {
            0.35 + 0.55 * ch.gesture
        } else {
            0.08 * (time * 1.5).sin()
        };
        let wave_l = if ch.speaking {
            0.15 + 0.25 * ch.gesture
        } else {
            -0.06 * (time * 1.5).sin()
        };
        for (side, pitch) in [(-1.0f32, wave_l), (1.0f32, wave_r)] {
            let arm_m = base
                * Mat4::from_translation(Vec3::new(side * sh_x, sh_y, 0.0))
                * Mat4::from_rotation_x(pitch);
            out.push(Part::new(arm_s, arm_m, [255; 3]));
        }
    }

    // 4. Flames on braziers, torches, beacons, kindling, and burning arrows.
    for f in sim.flame_views() {
        let flick = f.scale * (0.9 + 0.16 * (time * 14.0 + f.pos.x * 3.1).sin());
        let mut part = Part::new(
            Shape::Flame,
            Mat4::from_translation(f.pos) * Mat4::from_scale(Vec3::splat(flick)),
            [255; 3],
        );
        part.keep = true;
        out.push(part);
    }

    // 4b. Where the next step is done: a soft beam over it, seen from afar,
    // and a bobbing chevron pointing down at it.
    if let Some(at) = sim.objective_marker() {
        out.extend(objective_marker_parts(at, sim.head().position, time));
    }

    // 5. Sagging ropes and ziplines, and the belt's reel a hauling line
    // runs to.
    out.extend(rope_parts(&sim.rope_views(), sim.head().position));

    // 6. Unmanned drones, carrier weak points, and stun orbs.
    for d in sim.drone_views() {
        let shape = if d.is_carrier {
            Shape::Carrier
        } else {
            Shape::Drone
        };
        let mut p = Part::new(shape, d.pose.to_mat4(), [255; 3]);
        if d.telegraph > 0.0 {
            let flash = 0.4 + 0.6 * (time * 18.0).sin().abs();
            p.tint = Vec4::new(0.8 * flash, 0.25 * flash, 0.05, 1.0);
        }
        out.push(p);
        for wp in d.weak_points {
            out.push(Part::new(
                Shape::WeakPoint,
                Mat4::from_translation(wp),
                [255; 3],
            ));
        }
    }
    for orb in sim.stun_orb_views() {
        out.push(Part::new(
            Shape::StunOrb,
            Mat4::from_translation(orb.pos),
            [255; 3],
        ));
    }

    // 7. Wrist shield HUD on the non-pistol hand (or left hand) in Relay Depot.
    let gun_view = sim.minigame_view(MinigameId::Gun);
    let hands = sim.hand_views();
    let shield_hand = if sim
        .holding(vp_sim::LEFT)
        .is_some_and(|p| sim.prop_kind(p) == PropKind::Model(vp_sim::model::Model::Pistol))
    {
        vp_sim::RIGHT
    } else {
        vp_sim::LEFT
    };
    if let Some(hp) = hands[shield_hand].pose
        && (sim.area_of_head() == vp_sim::area::AreaId::RelayDepot
            || gun_view.state == MinigameState::Playing)
    {
        let wrist = hp.to_mat4()
            * Mat4::from_translation(Vec3::new(0.0, 0.048, 0.085))
            * Mat4::from_rotation_x(-0.35);
        out.push(Part::new(Shape::WristShield, wrist, [255; 3]));
        let angles = [-0.24_f32, 0.0, 0.24];
        for pip in 0..gun_view.max_shield.min(3) {
            let idx = pip as usize;
            let offset = (pip as f32 - 1.0) * 0.036;
            let lift = if pip == 1 { 0.004 } else { 0.0 };
            let seg_xf = wrist
                * Mat4::from_rotation_translation(
                    Quat::from_rotation_z(-angles[idx]),
                    Vec3::new(offset, lift, 0.0),
                )
                * Mat4::from_translation(Vec3::new(0.0, 0.007, 0.0))
                * Mat4::from_scale(Vec3::new(0.013, 0.005, 0.011));
            let active = pip < gun_view.shield;
            let (shape, col) = if active {
                (Shape::Gauge, [78, 224, 255])
            } else {
                (Shape::Cube, [36, 40, 48])
            };
            out.push(Part::new(shape, seg_xf, col));
        }
    }

    // 8. Beacon Ridge's story: the supply glider circling in the cloud (and
    // coming down onto the strip once the landing beacons burn), the storm
    // coming down the pass, the strip's lamps, the village's lights.
    let bow_view = sim.minigame_view(MinigameId::Bow);
    if bow_view.state != MinigameState::Lost
        && let Some(g) = sim.glider_pose()
    {
        out.push(
            Part::new(
                Shape::Glider,
                g.to_mat4() * Mat4::from_scale(Vec3::splat(GLIDER_SCALE)),
                [255; 3],
            )
            .cull_at(BOW_ORIGIN),
        );
    }
    ridge_story_parts(sim, time, &mut out);

    // 9. World-space 3D text panels (dialogue, objectives, score, hub portals sign).
    // Note: panels face local `+Z`, so positive Y-rotation aims toward `+X`.
    // Panel 0: Maren dialogue panel above her cap, wherever on the ridge
    // she is, turned to the player.
    let maren = sim
        .character_views()
        .iter()
        .find(|c| c.id == CharacterId::Maren)
        .map_or(MAREN_POS, |c| c.pose.position);
    // Away from the ridge, it faces the start.
    let viewer = match sim.area_of_head() {
        vp_sim::area::AreaId::BeaconRidge => sim.head().position,
        _ => BOW_START_SPOT + Vec3::Y * 1.6,
    };
    let to_head = viewer - maren;
    out.push(Part::new(
        Shape::Panel(0),
        Mat4::from_rotation_translation(
            Quat::from_rotation_y(to_head.x.atan2(to_head.z)),
            maren + Vec3::Y * MAREN_PANEL_UP,
        ),
        [255; 3],
    ));
    // Panel 1: Beacon Ridge objectives & score panel.
    out.push(Part::new(
        Shape::Panel(1),
        Mat4::from_rotation_translation(
            Quat::from_rotation_y(BOW_OBJECTIVES_YAW),
            BOW_START_SPOT + BOW_OBJECTIVES_AT,
        ),
        [255; 3],
    ));
    // Panel 2: Tinker-7 dialogue panel beside Tinker-7.
    out.push(Part::new(
        Shape::Panel(2),
        Mat4::from_rotation_translation(
            Quat::from_rotation_y(TINKER_PANEL_YAW),
            TINKER7_POS + TINKER_PANEL_AT,
        ),
        [255; 3],
    ));
    // Panel 3: Relay Depot objectives, wave & score panel.
    out.push(Part::new(
        Shape::Panel(3),
        Mat4::from_rotation_translation(
            Quat::from_rotation_y(GUN_OBJECTIVES_YAW),
            GUN_START_SPOT + GUN_OBJECTIVES_AT,
        ),
        [255; 3],
    ));
    // Panel 4: Hub portal alcove header sign.
    out.push(Part::new(
        Shape::Panel(4),
        Mat4::from_translation(PORTAL_SPOT + HUB_SIGN_AT),
        [255; 3],
    ));
    // Panels 5 and 6: "back to the hub" over each minigame's exit door,
    // facing the start.
    for (k, p) in EXIT_PORTALS
        .into_iter()
        .chain([vp_sim::area::FIELD_EXIT])
        .enumerate()
    {
        // The field's door shares Beacon Ridge's sign (the same words).
        let k = k % EXIT_PORTALS.len();
        out.push(Part::new(
            Shape::Panel(EXIT_SIGN_PANEL + k),
            Mat4::from_rotation_translation(
                Quat::from_rotation_y(std::f32::consts::PI),
                p.arch + Vec3::new(0.0, EXIT_SIGN_HEIGHT, -0.25),
            ),
            [255; 3],
        ));
    }

    // Sparks where shots struck.
    out.extend(impact_parts(&sim.impact_views()));
    out
}

/// Where on the thumb's last segment (its unit box: half extents 0.5, from
/// z 0 to -1) the button light sits: on the nail, near the tip, where the
/// thumb rests on the face button.
const THUMB_NAIL: Vec3 = Vec3::new(0.0, 0.75, -0.8);
const RAY_IDLE: [u8; 3] = [150, 175, 205];
const RAY_ON: [u8; 3] = [120, 220, 255];
const MENU_HOVER: [u8; 3] = [40, 95, 140];

/// What floats near the player (`hud`): the wrist guide once dwelt on, a
/// distant speaker's subtitle, the open menu with its highlight and the
/// hands' rays, and a pulsing light on a button the next step needs.
pub fn hud_parts(play: &crate::play::Play) -> Vec<Part> {
    use crate::hud::{MENU_PANEL, SUBTITLE_PANEL, menu_body, menu_spec};
    let mut out = Vec::new();
    if let Some(m) = play.wrist.shown {
        out.push(Part::new(Shape::Panel(WRIST_GUIDE_PANEL), m, [255; 3]));
    }
    if let Some(m) = play.subtitle.model() {
        let mut p = Part::new(Shape::Panel(SUBTITLE_PANEL), m, [255; 3]);
        p.keep = true;
        out.push(p);
    }
    if let Some(menu) = &play.menu {
        let m = Mat4::from_rotation_translation(menu.pose.rotation, menu.pose.position);
        let mut p = Part::new(Shape::Panel(MENU_PANEL), m, [255; 3]);
        p.keep = true;
        out.push(p);
        if let Some(k) = menu.hover {
            let body = menu_body(&menu.items);
            let spec = menu_spec(&body);
            let y = crate::text::body_line_center_y(&spec, k);
            let half = Vec3::new(
                0.5 * spec.width - 0.02,
                0.5 * crate::text::body_line_step(&spec) - 0.002,
                0.0008,
            );
            let mut hl = Part::new(
                Shape::Gauge,
                m * Mat4::from_translation(Vec3::new(0.0, y, 0.002)) * Mat4::from_scale(half),
                MENU_HOVER,
            );
            hl.keep = true;
            out.push(hl);
        }
        for r in menu.rays.iter().flatten() {
            let color = if r.item.is_some() { RAY_ON } else { RAY_IDLE };
            out.extend(line(r.from, r.to, 0.004, Shape::Beam, color));
        }
    }
    if let Some(hint) = play.sim.button_hint()
        && let v = play.sim.hand_views()[hint.hand]
        && let Some(hp) = v.pose
        && let Some(tip) = hand_parts(hint.hand, v.grip, v.trigger).last()
    {
        let at = hp.apply(tip.transform_point3(THUMB_NAIL));
        // A soft pulse, twice a second, so it catches the eye.
        let pulse = 0.5 + 0.5 * (play.time * std::f32::consts::TAU * 2.0).sin();
        let r = 0.010 + 0.005 * pulse;
        let glow = [
            255,
            (190.0 + 50.0 * pulse) as u8,
            (60.0 + 80.0 * pulse) as u8,
        ];
        let mut p = Part::new(
            Shape::Gauge,
            Mat4::from_rotation_translation(hp.rotation, at)
                * Mat4::from_scale(Vec3::new(r, 0.004, r)),
            glow,
        );
        p.keep = true;
        out.push(p);
    }
    out
}

/// The marker over `at`, the head at `head`: a tall soft beam of light (left
/// out up close, where it would fill the view) and a chevron bobbing over
/// it, sized to stay visible from across the area.
pub fn objective_marker_parts(at: Vec3, head: Vec3, time: f32) -> Vec<Part> {
    const GOLD: [u8; 3] = [255, 214, 120];
    let mut out = Vec::new();
    let dist = (at - head).length();
    if dist > 3.0
        && let Some(mut beam) = line(at, at + Vec3::Y * 9.0, 0.16, Shape::Beam, GOLD)
    {
        beam.tint = Vec4::new(0.0, 0.0, 0.0, 0.22 + 0.06 * (time * 2.0).sin());
        out.push(beam);
    }
    let size = (dist * 0.035).clamp(0.08, 0.5);
    let above = at + Vec3::Y * (0.25 + 0.8 * size + 0.06 * (time * 3.0).sin());
    let to_head = head - above;
    let face = Quat::from_rotation_y(to_head.x.atan2(to_head.z));
    for side in [-1.0f32, 1.0] {
        let arm = Mat4::from_rotation_translation(
            // Each arm leans out to its side: a V pointing down.
            face * Quat::from_rotation_z(-side * std::f32::consts::FRAC_PI_4),
            above + face * Vec3::new(side * 0.32 * size, 0.32 * size, 0.0),
        ) * Mat4::from_scale(Vec3::new(0.09 * size, 0.45 * size, 0.03 * size));
        let mut part = Part::new(Shape::Gauge, arm, GOLD);
        part.keep = true;
        out.push(part);
    }
    out
}

/// The pose a part is in, for tests: its model's translation.
pub fn origin(m: Mat4) -> Vec3 {
    m.transform_point3(Vec3::ZERO)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vp_sim::{LEFT, Sim, Tuning};

    #[test]
    fn every_guide_and_exit_sign_fits_its_panel() {
        use crate::draw::{WRIST_CAP_HEIGHT, WRIST_GUIDE_SIZE};
        use crate::text::{DEFAULT_CAP_HEIGHT, PanelSpec, fits};
        let sim = Sim::new(Tuning::default());
        for g in vp_sim::guide::all_guides(&sim) {
            let title = g.step.to_uppercase();
            let body = crate::panels::wrist_body(g.how);
            let spec = PanelSpec {
                title: &title,
                body: &body,
                footer: "",
                width: WRIST_GUIDE_SIZE.0,
                height: WRIST_GUIDE_SIZE.1,
                cap_height: WRIST_CAP_HEIGHT,
                accent: [255; 3],
                bg: [0; 3],
            };
            assert!(fits(&spec), "{g:?} does not fit the wrist");
        }
        let exit = PanelSpec {
            title: "BACK TO HUB",
            body: "Walk through this door to leave the game.",
            footer: "",
            width: crate::panels::EXIT_SIGN_SIZE.0,
            height: crate::panels::EXIT_SIGN_SIZE.1,
            cap_height: DEFAULT_CAP_HEIGHT,
            accent: [255; 3],
            bg: [0; 3],
        };
        assert!(fits(&exit));
    }

    #[test]
    fn the_wrist_guide_shows_when_you_look_at_your_wrist() {
        use vp_sim::area::BOW_STATION;
        use vp_sim::script::input;
        let mut sim = Sim::new(Tuning::default());
        let feet = room::STATIONS[BOW_STATION].spot;
        let eye = feet + Vec3::Y * 1.6;
        let wrist_at = eye + Vec3::new(-0.05, -0.35, -0.3);
        // Looking down at the wrist.
        let head = vp_sim::Pose::new(eye, Quat::from_rotation_x(-0.85));
        // The back of the left hand up toward the eyes, fingers to the right.
        let up = vp_sim::Pose::new(
            wrist_at,
            Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2),
        );
        // The palm up: its back faces the floor.
        let down = vp_sim::Pose::new(
            wrist_at,
            Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2)
                * Quat::from_rotation_z(std::f32::consts::PI),
        );
        for _ in 0..30 {
            sim.advance(1.0 / 72.0, &input(head, Some((up, 0.0)), None));
        }
        let m = wrist_guide_model(&sim).expect("shown when looking at the wrist");
        let at = origin(m);
        let normal = m.transform_vector3(Vec3::Z);
        assert!(
            normal.dot((head.position - at).normalize()) > 0.99,
            "it faces the eyes"
        );
        assert!((at - head.position).length() < 0.6, "near: {at}");
        for _ in 0..30 {
            sim.advance(1.0 / 72.0, &input(head, Some((down, 0.0)), None));
        }
        assert!(wrist_guide_model(&sim).is_none(), "hidden palm up");
        // Back up again, but looking ahead, not at it.
        let ahead = vp_sim::Pose::new(eye, Quat::IDENTITY);
        for _ in 0..30 {
            sim.advance(1.0 / 72.0, &input(ahead, Some((up, 0.0)), None));
        }
        assert!(
            wrist_guide_model(&sim).is_none(),
            "hidden when not looked at"
        );
        // Never in the hub.
        let mut hub = Sim::new(Tuning::default());
        let hub_head = vp_sim::Pose::new(Vec3::Y * 1.6, Quat::from_rotation_x(-0.85));
        for _ in 0..30 {
            hub.advance(
                1.0 / 72.0,
                &input(
                    hub_head,
                    Some((
                        vp_sim::Pose::new(
                            hub_head.position + Vec3::new(-0.05, -0.35, -0.3),
                            up.rotation,
                        ),
                        0.0,
                    )),
                    None,
                ),
            );
        }
        assert!(wrist_guide_model(&hub).is_none(), "not in the hub");
    }

    #[test]
    fn a_closing_hand_curls_its_fingers_under_the_palm() {
        let open = hand_parts(RIGHT, 0.0, 0.0);
        let shut = hand_parts(RIGHT, 1.0, 1.0);
        assert_eq!(open.len(), 11);
        // A fingertip segment's far end: ahead when open, under when shut.
        let tip = |m: &Mat4| m.transform_point3(Vec3::new(0.0, 0.0, -1.0));
        let (o, s) = (tip(&open[4]), tip(&shut[4]));
        assert!(o.z < -0.1, "open: ahead {o:?}");
        assert!(
            s.y < o.y - 0.025 && s.z > o.z + 0.06,
            "shut: under {s:?} (open {o:?})"
        );
        // The trigger curls only the index finger.
        let point = hand_parts(RIGHT, 1.0, 0.0);
        assert!(tip(&point[2]).z < -0.1, "the index points");
        assert!(tip(&point[4]).z > tip(&open[4]).z + 0.06, "the others curl");
    }

    #[test]
    fn the_hands_mirror() {
        let r = hand_parts(RIGHT, 0.3, 0.3);
        let l = hand_parts(LEFT, 0.3, 0.3);
        for (a, b) in r.iter().zip(&l) {
            let (a, b) = (origin(*a), origin(*b));
            assert!((a.x + b.x).abs() < 1e-5 && (a.y - b.y).abs() < 1e-5);
        }
        // The index finger is on the thumb's side, and the right thumb is on
        // the hand's left (-x) with the palm down.
        assert!(origin(r[1]).x < 0.0 && origin(r[9]).x < 0.0);
    }

    #[test]
    fn a_frame_has_every_prop_hand_and_shadow() {
        let sim = Sim::new(Tuning::default());
        let (parts, blobs) = parts(
            &sim.prop_views(),
            &sim.hand_views(),
            &sim.button_views(),
            Vec3::new(0.0, 1.6, 0.0),
            0.0,
        );
        let props = parts
            .iter()
            .filter(|p| {
                !matches!(
                    p.shape,
                    Shape::Statics
                        | Shape::Ring
                        | Shape::Holes
                        | Shape::Ink
                        | Shape::MarkerEnds
                        | Shape::Lamp
                        | Shape::Cap
                        | Shape::Segment
                        | Shape::Beam
                        | Shape::Gauge
                        | Shape::Model(_, false)
                )
            })
            .count();
        assert_eq!(props, sim.prop_views().iter().filter(|v| !v.hidden).count());
        assert_eq!(blobs.len(), BLOBS);
        assert!(
            parts.iter().any(|p| p.shape == Shape::Orb && p.keep),
            "the orb stays"
        );
    }

    #[test]
    fn s3_panels_unoccluded_from_start_poses() {
        use crate::text::{DEFAULT_CAP_HEIGHT, cap_height_per_meter};
        use vp_sim::area::{BOW_START_SPOT, GUN_START_SPOT};

        let sim = Sim::new(Tuning::default());
        use crate::panels::{BOW_OBJECTIVES_SIZE, DIALOGUE_SIZE, GUN_OBJECTIVES_SIZE};
        let panel_dims: [(usize, f32, f32); 4] = [
            (0, DIALOGUE_SIZE.0, DIALOGUE_SIZE.1),
            (1, BOW_OBJECTIVES_SIZE.0, BOW_OBJECTIVES_SIZE.1),
            (2, DIALOGUE_SIZE.0, DIALOGUE_SIZE.1),
            (3, GUN_OBJECTIVES_SIZE.0, GUN_OBJECTIVES_SIZE.1),
        ];

        // Shortest distance from `pt` to the sightline frustum from `eye` to the
        // front-face rectangle centered at `panel_model` with extents `(w, h)`.
        // Returns `None` if `pt` is behind the eye or behind the panel plane.
        let frustum_clearance =
            |eye: Vec3, panel_model: Mat4, w: f32, h: f32, pt: Vec3| -> Option<f32> {
                let center = panel_model.transform_point3(Vec3::ZERO);
                let right = panel_model.transform_vector3(Vec3::X).normalize();
                let up = panel_model.transform_vector3(Vec3::Y).normalize();
                let normal = panel_model.transform_vector3(Vec3::Z).normalize();

                let eye_to_plane = (center - eye).dot(normal);
                // Eye must be on the front (+Z) side of the panel.
                assert!(eye_to_plane < 0.0, "eye not in front of panel");

                let v = pt - eye;
                let denom = v.dot(normal);
                if denom >= -1e-4 {
                    // Point is behind the eye relative to the panel plane.
                    return None;
                }
                let t_plane = eye_to_plane / denom;
                if t_plane <= 1.0 {
                    // Point lies on or behind the panel plane; cannot occlude front face.
                    return None;
                }

                let hit = eye + v * t_plane;
                let rel = hit - center;
                let lx = rel.dot(right);
                let ly = rel.dot(up);
                let hw = 0.5 * w;
                let hh = 0.5 * h;
                if lx.abs() <= hw && ly.abs() <= hh {
                    return Some(0.0);
                }
                let clamped = center + right * lx.clamp(-hw, hw) + up * ly.clamp(-hh, hh);
                let seg = clamped - eye;
                let seg_len = seg.length();
                let dir = seg / seg_len;
                let proj = v.dot(dir).clamp(0.0, seg_len);
                Some((pt - (eye + dir * proj)).length())
            };

        let stations = [
            ("BeaconRidge", BOW_START_SPOT + Vec3::Y * 1.6, [0usize, 1]),
            ("RelayDepot", GUN_START_SPOT + Vec3::Y * 1.6, [2usize, 3]),
        ];

        for (area_name, head, panel_ids) in stations {
            let (mut all_parts, _) = parts(
                &sim.prop_views(),
                &sim.hand_views(),
                &sim.button_views(),
                head,
                0.0,
            );
            all_parts.extend(minigame_parts(&sim, 0.0));

            let lamps: Vec<Vec3> = all_parts
                .iter()
                .filter(|p| p.shape == Shape::Lamp)
                .map(|p| origin(p.model))
                .filter(|&pos| (pos - head).length() < 20.0)
                .collect();

            let stationary_props: Vec<(String, Vec3)> = sim
                .prop_views()
                .into_iter()
                .filter(|p| !p.hidden && (p.pose.position - head).length() < 20.0)
                .map(|p| (format!("{:?}", p.kind), p.pose.position))
                .collect();

            for pid in panel_ids {
                let &(_, w, h) = panel_dims.iter().find(|&&(id, _, _)| id == pid).unwrap();
                let panel = all_parts
                    .iter()
                    .find(|p| p.shape == Shape::Panel(pid))
                    .expect("panel present");
                let center = origin(panel.model);
                let dist = (center - head).length();
                if matches!(pid, 1 | 3) {
                    let ch_per_m = cap_height_per_meter(DEFAULT_CAP_HEIGHT, dist);
                    assert!(
                        ch_per_m >= 0.025,
                        "{area_name} Panel({pid}) cap height/m {ch_per_m:.4} < 0.025 (dist {dist:.2} m)"
                    );
                }

                for &lamp_pos in &lamps {
                    if let Some(clear) = frustum_clearance(head, panel.model, w, h, lamp_pos) {
                        assert!(
                            clear >= 0.20,
                            "{area_name} Panel({pid}) occluded by Shape::Lamp at {lamp_pos:?} (clearance {clear:.3} m < 0.20 m)"
                        );
                    }
                }
                for (label, prop_pos) in &stationary_props {
                    if let Some(clear) = frustum_clearance(head, panel.model, w, h, *prop_pos) {
                        assert!(
                            clear >= 0.20,
                            "{area_name} Panel({pid}) occluded by prop {label} at {prop_pos:?} (clearance {clear:.3} m < 0.20 m)"
                        );
                    }
                }
            }
        }
    }
}
