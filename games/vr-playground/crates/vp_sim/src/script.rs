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
