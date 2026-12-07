//! Scripted hands: inputs for tests and for pictures, so an interaction can
//! be run and checked without a headset. Hands are given in their own frame
//! (palm down, fingers ahead), at the headset's 72 frames a second.

use glam::{Quat, Vec3};

use crate::room::STATIONS;
use crate::{HandInput, Input, LEFT, Pose, RIGHT, Sim, facing};

/// The Quest 1's frame time.
pub const FRAME: f32 = 1.0 / 72.0;

/// A standing head at station `s`, 1.6 m up, facing it.
pub fn head_at(s: usize) -> Pose {
    let st = STATIONS[s];
    Pose::new(st.spot + Vec3::Y * 1.6, facing(st.yaw))
}

/// A hand at `at`, palm down, fingers along the station's facing turned by
/// `yaw` and tipped up by `pitch` (radians).
pub fn hand(s: usize, at: Vec3, yaw: f32, pitch: f32) -> Pose {
    Pose::new(
        at,
        facing(STATIONS[s].yaw + yaw) * Quat::from_rotation_x(pitch),
    )
}

/// A point `ahead`, `right` and `up` of station `s`'s spot (on the floor).
pub fn at(s: usize, right: f32, up: f32, ahead: f32) -> Vec3 {
    let st = STATIONS[s];
    st.spot + facing(st.yaw) * Vec3::new(right, up, -ahead)
}

/// Both hands, one of them maybe absent.
pub fn input(head: Pose, left: Option<(Pose, f32)>, right: Option<(Pose, f32)>) -> Input {
    let mut i = Input {
        head,
        ..Input::default()
    };
    for (h, x) in [(LEFT, left), (RIGHT, right)] {
        if let Some((p, grip)) = x {
            i.hands[h] = HandInput::from_hand(h, p, grip);
        }
    }
    i
}

/// Runs `frames` frames, each with `f(frame)`'s input.
pub fn run(sim: &mut Sim, frames: usize, mut f: impl FnMut(usize) -> Input) {
    for k in 0..frames {
        let i = f(k);
        sim.advance(FRAME, &i);
    }
}

/// Moves the right hand from `a` to `b` over `frames` frames, gripping
/// `grip`, the left hand resting by the side.
pub fn sweep(sim: &mut Sim, s: usize, a: Pose, b: Pose, grip: f32, frames: usize) {
    let head = head_at(s);
    let rest = hand(s, at(s, -0.3, 0.9, 0.1), 0.0, 0.0);
    run(sim, frames, |k| {
        let t = (k + 1) as f32 / frames as f32;
        input(head, Some((rest, 0.0)), Some((a.lerp(b, t), grip)))
    });
}

/// The right hand that puts a held marker's tip at `tip`, the hand facing
/// the whiteboard.
pub fn marker_hand(tip: Vec3) -> Pose {
    let s = crate::room::WHITEBOARD;
    let r = hand(s, Vec3::ZERO, 0.0, 0.0).rotation;
    let grip = crate::room::PropKind::Marker
        .grip()
        .expect("a marker has a grip");
    Pose::new(tip - r * grip.apply(crate::room::MARKER_TIP), r)
}

/// Frames of right-hand poses and grips through `keys`: each key is a
/// pose, a grip and how many frames it takes to get there (in a straight
/// line from the one before, from `from`).
pub fn keyframes(from: (Pose, f32), keys: &[(Pose, f32, usize)]) -> Vec<(Pose, f32)> {
    let mut out = Vec::new();
    let mut last = from;
    for &(p, g, n) in keys {
        for k in 1..=n.max(1) {
            let t = k as f32 / n.max(1) as f32;
            out.push((last.0.lerp(p, t), if t < 1.0 { last.1 } else { g }));
        }
        last = (p, g);
    }
    out
}

/// A writing demo at the whiteboard, frame by frame for the right hand:
/// pick up the first marker from the tray, write a slow wave across the
/// board, lift off, then a fast stroke under it. Starts from `from`.
pub fn writing(sim: &Sim, from: Pose) -> Vec<(Pose, f32)> {
    use crate::room::{BOARD, PropKind, WHITEBOARD};
    let m = sim
        .props_of(WHITEBOARD)
        .into_iter()
        .find(|&i| sim.prop_kind(i) == PropKind::Marker)
        .expect("a marker on the tray");
    let c = sim.prop_pose(m).position;
    let r = hand(WHITEBOARD, Vec3::ZERO, -std::f32::consts::FRAC_PI_2, 0.0).rotation;
    let over = Pose::new(c + Vec3::Y * 0.04 - r * crate::GRAB_POINT, r);
    let lifted = Pose::new(over.position + Vec3::new(-0.15, 0.15, 0.0), r);
    let tip = |u: f32, v: f32, lift: f32| marker_hand(BOARD.at(glam::Vec2::new(u, v), lift));
    let wave = |u: f32| 0.15 + 0.07 * (u * 14.0).sin();
    let press = -0.01;
    let mut keys = vec![
        (over, 0.0, 30),
        (over, 1.0, 10),
        (lifted, 1.0, 25),
        (tip(-0.45, wave(-0.45), 0.06), 1.0, 35),
        (tip(-0.45, wave(-0.45), press), 1.0, 12),
    ];
    // The wave, slowly: 90 cm in 1.5 s.
    let n = 108;
    for k in 1..=n {
        let u = -0.45 + 0.9 * k as f32 / n as f32;
        keys.push((tip(u, wave(u), press), 1.0, 1));
    }
    keys.extend([
        (tip(0.45, wave(0.45), 0.06), 1.0, 10),
        (tip(0.45, -0.18, 0.06), 1.0, 25),
        (tip(0.45, -0.18, press), 1.0, 10),
        // Fast: 90 cm in a quarter second.
        (tip(-0.45, -0.18, press), 1.0, 18),
        (tip(-0.45, -0.18, 0.08), 1.0, 10),
    ]);
    keyframes((from, 0.0), &keys)
}

/// The right hand takes the pistol from the armory's bench and holds it
/// out, ahead and a little up, frame by frame. Starts from `from`.
pub fn pistol(sim: &Sim, from: Pose) -> Vec<(Pose, f32)> {
    use crate::model::Model;
    use crate::room::{ARMORY, PropKind};
    let g = sim
        .props_of(ARMORY)
        .into_iter()
        .find(|&i| sim.prop_kind(i) == PropKind::Model(Model::Pistol))
        .expect("a pistol on the bench");
    let c = sim.prop_pose(g).position;
    let r = hand(ARMORY, Vec3::ZERO, 0.0, 0.0).rotation;
    let over = |up: f32| Pose::new(c + Vec3::Y * up - r * crate::GRAB_POINT, r);
    // Held as a pistol is: the palm facing in (the right hand's to the
    // left), so the pistol's top is up.
    let out = hand(ARMORY, at(ARMORY, 0.12, 1.3, 0.45), 0.0, 0.05);
    let out = Pose::new(
        out.position,
        out.rotation * glam::Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2),
    );
    keyframes(
        (from, 0.0),
        &[
            (over(0.12), 0.0, 30),
            (over(0.03), 0.0, 20),
            (over(0.03), 1.0, 10),
            (over(0.25), 1.0, 20),
            (out, 1.0, 30),
            (out, 1.0, 20),
        ],
    )
}

/// Archery, frame by frame for both hands: the left takes the bow off its
/// rack and holds it out, the right takes an arrow from over the
/// shoulder, nocks it and draws. Starts from `from`.
pub fn bow(sim: &Sim, from: [Pose; 2]) -> Vec<[(Pose, f32); 2]> {
    use crate::model::{self, Model};
    use crate::room::{ARCHERY, PropKind};
    let b = sim
        .props_of(ARCHERY)
        .into_iter()
        .find(|&i| sim.prop_kind(i) == PropKind::Model(Model::Bow))
        .expect("a bow on the rack");
    let c = sim.prop_pose(b).position;
    let r = hand(ARCHERY, Vec3::ZERO, 0.0, 0.0).rotation;
    let over = |up: f32| Pose::new(c + Vec3::Y * up - r * crate::GRAB_POINT, r);
    let eye = head_at(ARCHERY);
    let held = Pose::new(
        eye.position + eye.rotation * Vec3::new(-0.12, -0.15, -0.55),
        eye.rotation * glam::Quat::from_rotation_x(0.06),
    );
    let bow_hand = held.then(Model::Bow.grip(crate::LEFT).expect("a grip").inverse());
    let arrow = Model::Arrow.grip(crate::RIGHT).expect("a grip").inverse();
    let nock = |d: f32| held.then(model::nocked(d)).then(arrow);
    let shoulder = Pose::new(
        eye.apply(Vec3::new(0.15, -0.1, 0.15)) - r * crate::GRAB_POINT,
        r,
    );
    let left = keyframes(
        (from[0], 0.0),
        &[
            (over(0.12), 0.0, 30),
            (over(0.03), 0.0, 20),
            (over(0.03), 1.0, 10),
            (over(0.25), 1.0, 20),
            (bow_hand, 1.0, 30),
            (bow_hand, 1.0, 190),
        ],
    );
    let right = keyframes(
        (from[1], 0.0),
        &[
            (from[1], 0.0, 110),
            (shoulder, 0.0, 30),
            (shoulder, 1.0, 10),
            (nock(0.15), 1.0, 30),
            (nock(0.0), 1.0, 20),
            (nock(0.5), 1.0, 60),
            (nock(0.5), 1.0, 40),
        ],
    );
    left.into_iter().zip(right).map(|(l, r)| [l, r]).collect()
}

/// The harpoon, frame by frame for the right hand: take it off its stand
/// and aim it at the first anchor plate. Starts from `from`.
pub fn harpoon(sim: &Sim, from: Pose) -> Vec<(Pose, f32)> {
    use crate::model::Model;
    use crate::room::{ANCHORS, HARPOON, PropKind};
    let g = sim
        .props_of(HARPOON)
        .into_iter()
        .find(|&i| sim.prop_kind(i) == PropKind::Model(Model::Harpoon))
        .expect("a harpoon on its stand");
    let c = sim.prop_pose(g).position;
    let r = hand(HARPOON, Vec3::ZERO, 0.0, 0.0).rotation;
    let over = |up: f32| Pose::new(c + Vec3::Y * up - r * crate::GRAB_POINT, r);
    let at = head_at(HARPOON).position + Vec3::new(-0.2, -0.35, 0.4);
    let d = (ANCHORS[0].plate + Vec3::Y * 0.1 - at).normalize();
    let aim = Pose::new(
        at,
        crate::facing(d.x.atan2(-d.z)) * glam::Quat::from_rotation_x(d.y.asin()),
    )
    .then(Model::Harpoon.grip(crate::RIGHT).expect("a grip").inverse());
    keyframes(
        (from, 0.0),
        &[
            (over(0.12), 0.0, 30),
            (over(0.03), 0.0, 20),
            (over(0.03), 1.0, 10),
            (over(0.25), 1.0, 20),
            (aim, 1.0, 30),
            (aim, 1.0, 30),
        ],
    )
}
