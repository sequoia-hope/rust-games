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
    Beam,
}

/// One thing to draw, before it has a mesh on the GPU.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub shape: Shape,
    pub model: Mat4,
    pub srgb: [u8; 3],
    pub tint: Vec4,
    pub keep: bool,
}

impl Part {
    fn new(shape: Shape, model: Mat4, srgb: [u8; 3]) -> Self {
        Self {
            shape,
            model,
            srgb,
            tint: Vec4::new(0.0, 0.0, 0.0, 1.0),
            keep: false,
        }
    }
}

/// The glove colour, and the ghost's.
/// How many soft shadows a frame has (the shader's `u_blobs`).
pub const BLOBS: usize = 8;

const GLOVE: [u8; 3] = [92, 98, 110];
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
        };
        // The marker's barrel is white, its cap and tip its ink; the eraser
        // has colours of its own.
        let srgb = match p.kind {
            PropKind::Marker | PropKind::Eraser => [255; 3],
            _ => p.color,
        };
        let mut part = Part::new(shape, model, srgb);
        let glow = if p.locked {
            Vec3::new(0.5, 0.32, 0.06)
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
            own.srgb = [255; 3];
            out.push(part);
            out.push(own);
            out.extend(fixture_parts(m, p.x));
            if m == vp_sim::model::Model::Pistol {
                let mut slide = own;
                slide.shape = Shape::Model(vp_sim::model::Model::Slide, false);
                slide.model = model * Mat4::from_translation(Vec3::Z * p.x.unwrap_or(0.0));
                out.push(slide);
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
            let mut part = Part::new(Shape::Segment, pose.to_mat4() * m, GLOVE);
            part.keep = true;
            out.push(part);
        }
        blobs.push(pose.apply(GRAB_POINT).extend(0.07));
        // The ghost: where the controller is, while the hand is held back.
        if let Some(t) = v.target.filter(|_| v.lag > 0.02) {
            let a = ((v.lag - 0.02) / 0.06).clamp(0.0, 1.0) * 0.35;
            for m in hand_parts(h, v.grip, v.trigger) {
                let mut part = Part::new(Shape::Segment, t.to_mat4() * m, GHOST);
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
fn line(a: Vec3, b: Vec3, width: f32, shape: Shape, srgb: [u8; 3]) -> Option<Part> {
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
fn fixture_parts(m: vp_sim::model::Model, x: Option<f32>) -> Vec<Part> {
    use vp_sim::model::{self, Model};
    let x = x.unwrap_or(0.0);
    match m {
        Model::Lever => {
            let on = x > 0.0;
            let lamp = if on { [255, 190, 60] } else { [40, 30, 14] };
            vec![Part::new(
                Shape::Lamp,
                Mat4::from_translation(room::LEVER_LAMP),
                lamp,
            )]
        }
        Model::Valve => {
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

/// The pose a part is in, for tests: its model's translation.
pub fn origin(m: Mat4) -> Vec3 {
    m.transform_point3(Vec3::ZERO)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vp_sim::{LEFT, Sim, Tuning};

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
}
