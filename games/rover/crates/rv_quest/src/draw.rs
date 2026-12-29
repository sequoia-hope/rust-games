//! The game's frame for the renderer: both levels and Rover's parts,
//! uploaded once, placed each frame.

use glam::{Mat4, Vec3};
use rv_sim::workshop::{self, light};
use rv_sim::{Config, Level, Sim};

use crate::mesh::{self, Mesh};
use crate::play::Play;
use crate::render::{FOG_HIDES, Item, Lit, MeshId, Renderer};
use crate::scene::{self, Part, Shadow};

pub struct Scene {
    pad: MeshId,
    pad_land: MeshId,
    /// The workshop and its hillside, in pieces.
    shop: Vec<MeshId>,
    /// The trees, each square's from near and from far and where it is;
    /// the ferns; and the hillside past the map.
    trees: Vec<(MeshId, bool, Vec3)>,
    ferns: Vec<MeshId>,
    shop_land: Vec<MeshId>,
    curtain: MeshId,
    chassis: MeshId,
    wheel: MeshId,
    knuckle: MeshId,
    shock: MeshId,
}

/// The light in the air at (x, z) in `level`, with its door `open`.
fn lit(level: Level, x: f32, z: f32, open: f32) -> Lit {
    let l = match level {
        Level::Pad => light::Light::DAY,
        Level::Workshop => light::probe(x, z),
    };
    Lit {
        lamps: Vec3::from(l.lamps),
        sky: l.sky_at(open),
        sun: l.sun,
    }
}

impl Scene {
    /// Uploads the levels (the pad from the simulation's colliders, the
    /// workshop from the parts its colliders are made of) and Rover.
    pub fn new(r: &mut Renderer, play: &Play) -> Result<Scene, String> {
        let mut pad = Mesh::default();
        for s in Sim::new(Config::default()).static_meshes() {
            pad.append(&mesh::from_static(&s));
        }
        let rover = mesh::rover(play.sim.config());
        let from = |m| mesh::from_level(&m);
        let mut pieces = |m: Mesh, size: f32| {
            mesh::split(&m, size)
                .iter()
                .map(|m| r.upload(m))
                .collect::<Result<Vec<_>, _>>()
        };
        let flora = from(workshop::mesh::flora());
        let frond = rv_sim::parts::Look::Frond as u8;
        // Small pieces where the building and the yard's things are, large
        // ones of the open hillside: few to draw, little drawn unseen.
        let level = from(workshop::mesh::level());
        let (x, z) = ([-21.0, 21.0], [-28.0, 21.0]);
        let mut shop = pieces(mesh::within(&level, x, z, true), 7.0)?;
        shop.extend(pieces(mesh::within(&level, x, z, false), 28.0)?);
        let ferns = pieces(mesh::only(&flora, |look| look == frond), 21.0)?;
        let shop_land = pieces(from(workshop::mesh::land()), 48.0)?;
        let mut trees = Vec::new();
        let near = mesh::only(&flora, |look| look != frond);
        for (m, far) in [(near, false), (from(workshop::mesh::far_flora()), true)] {
            for ([x, z], m) in mesh::cells(&m, 21.0) {
                trees.push((r.upload(&m)?, far, Vec3::new(x, 0.0, z)));
            }
        }
        Ok(Scene {
            pad: r.upload(&pad)?,
            pad_land: r.upload(&mesh::skirt(600.0))?,
            shop,
            trees,
            ferns,
            shop_land,
            curtain: r.upload(&from(workshop::mesh::curtain()))?,
            chassis: r.upload(&rover.chassis)?,
            wheel: r.upload(&rover.wheel)?,
            knuckle: r.upload(&rover.knuckle)?,
            shock: r.upload(&rover.shock)?,
        })
    }

    /// What to draw, where, and Rover's shadow.
    pub fn frame(&self, play: &Play) -> (Vec<Item>, Shadow) {
        let cfg = play.sim.config();
        let (a, b, t) = (&play.prev_pose, &play.pose, play.alpha);
        let (level, open) = (play.sim.level(), play.sim.door());
        let still = |m| Item::new(m, Mat4::IDENTITY, None);
        let mut items = match level {
            Level::Pad => vec![still(self.pad), still(self.pad_land)],
            Level::Workshop => {
                let at = workshop::door_pose(open * workshop::DOOR_HEIGHT).translation;
                // Lit from inside or out by which side it is seen from.
                let z = if play.eye.z > workshop::DOOR_Z {
                    0.7
                } else {
                    -0.9
                };
                // What the fog hides is not drawn, nor ferns too far to see.
                let within = |far: f32| move |&m: &MeshId| Item { far, ..still(m) };
                let mut v: Vec<Item> = self.shop.iter().map(within(FOG_HIDES)).collect();
                // Trees whole close by, plain past where the fog thickens.
                let swap = 48.0;
                v.extend(self.trees.iter().map(|&(m, far, at)| Item {
                    far: FOG_HIDES,
                    ring: Some(if far {
                        (at, swap, f32::MAX)
                    } else {
                        (at, 0.0, swap)
                    }),
                    ..still(m)
                }));
                v.extend(self.ferns.iter().map(within(40.0)));
                v.extend(self.shop_land.iter().map(within(FOG_HIDES)));
                v.extend([Item {
                    below: workshop::DOOR_HEIGHT + 0.02,
                    ..Item::new(
                        self.curtain,
                        Mat4::from_translation(Vec3::new(at.x, at.y, at.z)),
                        Some(lit(level, workshop::DOOR_X, z, open)),
                    )
                }]);
                v
            }
        };
        let [x, _, z] = play.pose.chassis.position;
        let here = lit(level, x, z, open);
        for (part, m) in scene::parts(cfg, a, b, t) {
            let id = match part {
                Part::Chassis => self.chassis,
                Part::Wheel(_) => self.wheel,
                Part::Knuckle(_) => self.knuckle,
                Part::Shock(_) => self.shock,
            };
            items.push(Item::new(id, m, Some(here)));
        }
        (items, scene::shadow(cfg, a, b, t))
    }
}
