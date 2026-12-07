//! Eyes, poses and frusta: the maths between the runtime's views and a
//! renderer's matrices. Metres, +Y up, -Z ahead (OpenXR's and GL's axes).

use glam::{Mat4, Quat, Vec3};

/// A rigid placement: where something is and which way it faces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub position: Vec3,
    pub orientation: Quat,
}

impl Pose {
    pub const IDENTITY: Pose = Pose {
        position: Vec3::ZERO,
        orientation: Quat::IDENTITY,
    };

    pub fn new(position: Vec3, orientation: Quat) -> Self {
        Self {
            position,
            orientation,
        }
    }

    /// This pose's frame to its parent's.
    pub fn to_mat4(self) -> Mat4 {
        Mat4::from_rotation_translation(self.orientation, self.position)
    }

    /// `child`, given in this pose's frame, in the parent's.
    pub fn then(self, child: Pose) -> Pose {
        Pose {
            position: self.position + self.orientation * child.position,
            orientation: (self.orientation * child.orientation).normalize(),
        }
    }

    /// A point in this pose's frame, in the parent's.
    pub fn apply(self, p: Vec3) -> Vec3 {
        self.position + self.orientation * p
    }

    /// The world to this pose's frame: a camera's view matrix.
    pub fn view_matrix(self) -> Mat4 {
        Mat4::from_quat(self.orientation.inverse()) * Mat4::from_translation(-self.position)
    }
}

impl Default for Pose {
    fn default() -> Self {
        Self::IDENTITY
    }
}

/// A view's frustum as the four angles of its sides from straight ahead,
/// radians, as OpenXR gives them: `left` and `down` are negative.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fov {
    pub left: f32,
    pub right: f32,
    pub up: f32,
    pub down: f32,
}

impl Fov {
    /// A desktop camera's frustum: `vertical` radians top to bottom, as wide
    /// as `aspect` (width over height) makes it.
    pub fn symmetric(vertical: f32, aspect: f32) -> Self {
        let t = (0.5 * vertical).tan();
        let h = (t * aspect).atan();
        Self {
            left: -h,
            right: h,
            up: 0.5 * vertical,
            down: -0.5 * vertical,
        }
    }
}

/// The frustum's projection out to infinity, GL's clip space (depth -1 at
/// `near`, toward 1 far away).
pub fn projection(fov: Fov, near: f32) -> Mat4 {
    let [l, r, u, d] = [fov.left, fov.right, fov.up, fov.down].map(f32::tan);
    Mat4::from_cols_array(&[
        2.0 / (r - l),
        0.0,
        0.0,
        0.0,
        0.0,
        2.0 / (u - d),
        0.0,
        0.0,
        (r + l) / (r - l),
        (u + d) / (u - d),
        -1.0,
        -1.0,
        0.0,
        0.0,
        -2.0 * near,
        0.0,
    ])
}

/// One eye: where it is in the world, and what it sees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    pub pose: Pose,
    pub fov: Fov,
}

impl Eye {
    /// World to clip space.
    pub fn view_projection(&self, near: f32) -> Mat4 {
        projection(self.fov, near) * self.pose.view_matrix()
    }

    /// Eyes the runtime located in its tracking space, placed in the world
    /// by `rig` (the tracking space's pose in the world).
    pub fn placed(rig: Pose, eyes: &[Eye]) -> Vec<Eye> {
        eyes.iter()
            .map(|e| Eye {
                pose: rig.then(e.pose),
                fov: e.fov,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(m: Mat4, p: Vec3) -> Vec3 {
        let c = m * p.extend(1.0);
        c.truncate() / c.w
    }

    #[test]
    fn the_frustum_maps_its_edges_to_the_screens() {
        let fov = Fov {
            left: -0.9,
            right: 0.7,
            up: 0.8,
            down: -0.85,
        };
        let m = projection(fov, 0.1);
        let at = |yaw: f32, pitch: f32| Vec3::new(yaw.tan(), pitch.tan(), -1.0) * 5.0;
        assert!((clip(m, at(fov.left, 0.0)).x + 1.0).abs() < 1e-5);
        assert!((clip(m, at(fov.right, 0.0)).x - 1.0).abs() < 1e-5);
        assert!((clip(m, at(0.0, fov.up)).y - 1.0).abs() < 1e-5);
        assert!((clip(m, at(0.0, fov.down)).y + 1.0).abs() < 1e-5);
        // Depth: -1 at the near plane, toward 1 far off, never past it.
        assert!((clip(m, Vec3::new(0.0, 0.0, -0.1)).z + 1.0).abs() < 1e-5);
        let far = clip(m, Vec3::new(0.0, 0.0, -1.0e5)).z;
        assert!(far > 0.999 && far <= 1.0);
    }

    #[test]
    fn a_symmetric_frustum_has_its_aspect() {
        let f = Fov::symmetric(1.2, 2.0);
        assert!((f.up - 0.6).abs() < 1e-6 && f.down == -f.up);
        assert!((f.right.tan() / f.up.tan() - 2.0).abs() < 1e-5);
    }

    #[test]
    fn a_placed_eye_sees_what_is_ahead_of_the_rig() {
        // The rig turned to face +X, at (10, 0, 0); the eye 1.6 m up in it.
        let rig = Pose::new(
            Vec3::new(10.0, 0.0, 0.0),
            Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2),
        );
        let eye = Eye {
            pose: Pose::new(Vec3::new(0.0, 1.6, 0.0), Quat::IDENTITY),
            fov: Fov::symmetric(1.5, 1.0),
        };
        let placed = Eye::placed(rig, &[eye])[0];
        assert!((placed.pose.position - Vec3::new(10.0, 1.6, 0.0)).length() < 1e-5);
        let ahead = clip(placed.view_projection(0.1), Vec3::new(15.0, 1.6, 0.0));
        assert!(ahead.x.abs() < 1e-5 && ahead.y.abs() < 1e-5 && ahead.z < 1.0);
        let behind = placed.pose.view_matrix() * Vec3::new(5.0, 1.6, 0.0).extend(1.0);
        assert!(behind.z > 0.0, "behind the eye is +Z in view space");
    }
}
