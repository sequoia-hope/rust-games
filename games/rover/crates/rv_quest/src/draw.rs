//! The game's frame for the renderer: the pad and Rover's parts, uploaded
//! once, placed each frame.

use glam::Mat4;

use crate::mesh::{self, Mesh};
use crate::play::Play;
use crate::render::{MeshId, Renderer};
use crate::scene::{self, Part, Shadow};

pub struct Scene {
    pad: MeshId,
    land: MeshId,
    chassis: MeshId,
    wheel: MeshId,
    knuckle: MeshId,
    shock: MeshId,
}

impl Scene {
    /// Uploads the pad (the simulation's colliders, as one mesh), the land
    /// round it and Rover's parts.
    pub fn new(r: &mut Renderer, play: &Play) -> Result<Scene, String> {
        let mut pad = Mesh::default();
        for s in play.sim.static_meshes() {
            pad.append(&mesh::from_static(&s));
        }
        let rover = mesh::rover(play.sim.config());
        Ok(Scene {
            pad: r.upload(&pad)?,
            land: r.upload(&mesh::skirt(600.0))?,
            chassis: r.upload(&rover.chassis)?,
            wheel: r.upload(&rover.wheel)?,
            knuckle: r.upload(&rover.knuckle)?,
            shock: r.upload(&rover.shock)?,
        })
    }

    /// What to draw, where, and Rover's shadow.
    pub fn frame(&self, play: &Play) -> (Vec<(MeshId, Mat4)>, Shadow) {
        let cfg = play.sim.config();
        let (a, b, t) = (&play.prev_pose, &play.pose, play.alpha);
        let mut items = vec![(self.land, Mat4::IDENTITY), (self.pad, Mat4::IDENTITY)];
        for (part, m) in scene::parts(cfg, a, b, t) {
            let id = match part {
                Part::Chassis => self.chassis,
                Part::Wheel(_) => self.wheel,
                Part::Knuckle(_) => self.knuckle,
                Part::Shock(_) => self.shock,
            };
            items.push((id, m));
        }
        (items, scene::shadow(cfg, a, b, t))
    }
}
