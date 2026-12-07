//! Where Rover's parts are drawn this frame: between the simulation's last
//! two steps, as the desktop client places them.

use glam::{Mat4, Quat, Vec3};
use rv_sim::drive::{is_front, is_left};
use rv_sim::{BodyPose, Config, RoverPose};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Chassis,
    Wheel(usize),
    Knuckle(usize),
    /// From its mount on the chassis to the knuckle.
    Shock(usize),
}

fn lerp(a: &BodyPose, b: &BodyPose, t: f32) -> (Vec3, Quat) {
    (
        Vec3::from(a.position).lerp(Vec3::from(b.position), t),
        Quat::from_array(a.rotation).slerp(Quat::from_array(b.rotation), t),
    )
}

/// Every part's model matrix.
pub fn parts(cfg: &Config, a: &RoverPose, b: &RoverPose, t: f32) -> Vec<(Part, Mat4)> {
    let (cp, cq) = lerp(&a.chassis, &b.chassis, t);
    let mut out = vec![(Part::Chassis, Mat4::from_rotation_translation(cq, cp))];
    for i in 0..4 {
        let (wp, wq) = lerp(&a.wheels[i], &b.wheels[i], t);
        out.push((Part::Wheel(i), Mat4::from_rotation_translation(wq, wp)));
        let (kp, kq) = lerp(&a.knuckles[i], &b.knuckles[i], t);
        out.push((Part::Knuckle(i), Mat4::from_rotation_translation(kq, kp)));
        // From the chassis, above the wheel's mount, to the knuckle, set
        // inboard of the tire.
        let side = if is_left(i) { -1.0 } else { 1.0 };
        let x = side * (0.5 * cfg.wheels.track - 0.5 * cfg.wheels.width - 0.03);
        let z = if is_front(i) { -0.5 } else { 0.5 } * cfg.wheels.wheelbase;
        let top = cp + cq * Vec3::new(x, cfg.chassis.half_extents[1], z);
        let bottom = kp + cq * Vec3::new(-side * 0.09, 0.0, 0.0);
        let d = top - bottom;
        out.push((
            Part::Shock(i),
            Mat4::from_scale_rotation_translation(
                Vec3::new(1.0, d.length(), 1.0),
                Quat::from_rotation_arc(Vec3::Y, d.normalize_or(Vec3::Y)),
                0.5 * (top + bottom),
            ),
        ));
    }
    out
}

/// Rover's shadow on the ground, for the shader: the chassis's centre and
/// its flat forward, and the footprint's half length and width (wheels
/// included).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shadow {
    pub centre: Vec3,
    pub forward: Vec3,
    pub half_length: f32,
    pub half_width: f32,
}

pub fn shadow(cfg: &Config, a: &RoverPose, b: &RoverPose, t: f32) -> Shadow {
    let (p, q) = lerp(&a.chassis, &b.chassis, t);
    let f = q * Vec3::NEG_Z;
    let flat = Vec3::new(f.x, 0.0, f.z).normalize_or(Vec3::NEG_Z);
    Shadow {
        centre: p,
        forward: flat,
        half_length: 0.5 * cfg.wheels.wheelbase + cfg.wheels.radius,
        half_width: 0.5 * cfg.wheels.track + 0.5 * cfg.wheels.width,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rv_sim::Sim;

    #[test]
    fn shocks_span_the_chassis_to_the_knuckles() {
        let cfg = Config::default();
        let sim = Sim::new(cfg.clone());
        let pose = sim.pose();
        let parts = parts(&cfg, &pose, &pose, 1.0);
        assert_eq!(parts.len(), 13);
        for (part, m) in &parts {
            if let Part::Shock(i) = part {
                let top = m.transform_point3(Vec3::new(0.0, 0.5, 0.0));
                let bottom = m.transform_point3(Vec3::new(0.0, -0.5, 0.0));
                let k = Vec3::from(pose.knuckles[*i].position);
                assert!(
                    (bottom - k).length() < 0.12,
                    "the shock's foot is at its knuckle"
                );
                assert!(top.y > bottom.y + 0.05, "and stands up from it");
                let c = Vec3::from(pose.chassis.position);
                assert!((top - c).length() < 0.6);
            }
        }
    }

    #[test]
    fn the_shadow_follows_rovers_heading() {
        let cfg = Config::default();
        let mut sim = Sim::new(cfg.clone());
        sim.place(1.0, 2.0, std::f32::consts::FRAC_PI_2);
        let p = sim.pose();
        let s = shadow(&cfg, &p, &p, 1.0);
        assert!((s.forward - Vec3::X).length() < 1e-3, "{:?}", s.forward);
        assert!((s.centre.x - 1.0).abs() < 1e-3 && (s.centre.z - 2.0).abs() < 1e-3);
        assert!(s.half_length > s.half_width);
    }
}
