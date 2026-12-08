//! The VR Interaction Playground's simulation: a room of stations, two hands
//! that are physics bodies, and the props they push, grab, throw, pull and
//! catch. No engine, clock or randomness: the headset client hands it the
//! controllers' poses each frame and draws what it says; tests drive it
//! headless with scripted hands (`script`).
//!
//! Stations 1 to 3 are built: the hand bench (hands that stop at surfaces,
//! push buttons), the prop table (grab, throw, crush, wear the bucket) and
//! the gravity-glove range (point, lock, flick, catch).
//!
//! Metres, +Y up, -Z ahead at the start; the room's floor is y = 0.

pub mod area;
pub mod bow_area;
pub mod guide;
pub mod gun_area;
pub mod lines;
pub mod minigame;
pub mod model;
pub mod room;
pub mod script;
mod sim;
pub mod teleport;
pub mod tuning;

pub use glam::{Quat, Vec2, Vec3};
pub use sim::{
    ArcheryStats, BACKPACK_START, ButtonView, DroneView, Event, FlameView, GRAB_POINT,
    HAND_ROLL_DEG, HOOK_LINE, HandInput, HandView, HitKind, HookAim, HookView, ImpactView, Input,
    LaneStats, MAX_DEBRIS, MAX_IMPACTS, MAX_INK, PropView, PullStats, RopeView, Sim, Stroke,
    StunOrbView,
};
pub use tuning::{HAND_PITCH_DEG, Tuning};

/// Which hand: an index into `[left, right]`.
pub const LEFT: usize = 0;
pub const RIGHT: usize = 1;

/// A rigid placement: where something is and which way it faces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub position: Vec3,
    pub rotation: Quat,
}

impl Default for Pose {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Pose {
    pub const IDENTITY: Pose = Pose {
        position: Vec3::ZERO,
        rotation: Quat::IDENTITY,
    };

    pub fn new(position: Vec3, rotation: Quat) -> Self {
        Self { position, rotation }
    }

    pub fn at(position: Vec3) -> Self {
        Self::new(position, Quat::IDENTITY)
    }

    /// `child`, given in this pose's frame, in the outer frame.
    pub fn then(self, child: Pose) -> Pose {
        Pose::new(
            self.position + self.rotation * child.position,
            (self.rotation * child.rotation).normalize(),
        )
    }

    /// A point in this pose's frame, in the outer frame.
    pub fn apply(self, p: Vec3) -> Vec3 {
        self.position + self.rotation * p
    }

    pub fn inverse(self) -> Pose {
        let r = self.rotation.inverse();
        Pose::new(-(r * self.position), r)
    }

    /// Part of the way to `other`.
    pub fn lerp(self, other: Pose, t: f32) -> Pose {
        Pose::new(
            self.position.lerp(other.position, t),
            self.rotation.slerp(other.rotation, t),
        )
    }

    pub fn to_mat4(self) -> glam::Mat4 {
        glam::Mat4::from_rotation_translation(self.rotation, self.position)
    }

    /// Which way it faces flat: its yaw, positive turning right from -Z.
    pub fn yaw(self) -> f32 {
        let f = self.rotation * Vec3::NEG_Z;
        f.x.atan2(-f.z)
    }
}

/// The turn about Y that faces `yaw` (positive right from -Z).
pub fn facing(yaw: f32) -> Quat {
    Quat::from_rotation_y(-yaw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn poses_compose_and_invert() {
        let a = Pose::new(Vec3::new(1.0, 2.0, 3.0), Quat::from_rotation_y(0.7));
        let b = Pose::new(Vec3::new(-0.5, 0.1, 0.2), Quat::from_rotation_x(-0.3));
        let ab = a.then(b);
        let back = a.inverse().then(ab);
        assert!((back.position - b.position).length() < 1e-5);
        assert!(back.rotation.angle_between(b.rotation) < 1e-4);
        assert!(
            (facing(0.4) * Vec3::NEG_Z).x > 0.0,
            "positive yaw turns right"
        );
        assert!((Pose::new(Vec3::ZERO, facing(0.4)).yaw() - 0.4).abs() < 1e-5);
    }
}
