//! The scene on the GPU: every mesh uploaded once, and each frame's parts
//! (`scene`) turned into the renderer's items.

use crate::char_mesh;
use crate::mesh;
use crate::render::{Item, MeshId, MeshStore};
use crate::scene::{Part, Shape};
use crate::text;

/// The wrist guide's size and its text's (they were here first).
pub use crate::panels::{WRIST_CAP_HEIGHT, WRIST_GUIDE_SIZE};

pub struct Scene {
    ids: Vec<(Shape, MeshId)>,
    /// The ink revision on the GPU.
    ink_rev: Option<u64>,
    /// Cached panel text keys so dynamic panels only re-upload on change.
    panel_keys: [String; crate::panels::PANELS],
}

impl Scene {
    /// The playground's scene.
    pub fn new(r: &mut dyn MeshStore) -> Result<Scene, String> {
        Self::build(r, None)
    }

    /// The scene of a game with a level of its own: `statics` is its fixed
    /// pieces (`mesh::pieces_mesh`), drawn as [`Shape::Statics`]; the
    /// playground's room, its story areas and their weather stay empty.
    /// The props, hands, marks and panels are the playground's.
    pub fn for_level(r: &mut dyn MeshStore, statics: &mesh::Mesh) -> Result<Scene, String> {
        Self::build(r, Some(statics))
    }

    fn build(r: &mut dyn MeshStore, level: Option<&mesh::Mesh>) -> Result<Scene, String> {
        let p = mesh::props();
        let own = level.is_none();
        let or_empty = |m: fn() -> mesh::Mesh| if own { m() } else { mesh::Mesh::default() };
        let all = [
            (Shape::Statics, level.cloned().unwrap_or_else(mesh::statics)),
            (Shape::BowStatics, or_empty(mesh::bow_statics)),
            (Shape::GunStatics, or_empty(mesh::gun_statics)),
            (Shape::Ring, or_empty(mesh::ring)),
            (Shape::Holes, or_empty(mesh::holes)),
            (Shape::Lamp, mesh::lamp()),
            (Shape::Cap, mesh::cap()),
            (Shape::Bottle, p.bottle),
            (Shape::Can, p.can),
            (Shape::Crushed, p.crushed),
            (Shape::Cube, p.cube),
            (Shape::Ball, p.ball),
            (Shape::Rod, p.rod),
            (Shape::Pebble, p.pebble),
            (Shape::Dome, p.dome),
            (Shape::Bucket, p.bucket),
            (Shape::Lens, p.lens),
            (Shape::Orb, p.orb),
            (Shape::Marker, p.marker),
            (Shape::MarkerEnds, p.marker_ends),
            (Shape::Eraser, p.eraser),
            (Shape::Ink, mesh::Mesh::default()),
            (Shape::TeleportMark, mesh::teleport_mark()),
            (
                Shape::Gauge,
                mesh::Mesh::cuboid(glam::Vec3::ONE).painted([255; 3], mesh::Look::Glow),
            ),
            (Shape::Segment, mesh::segment()),
            (Shape::HandPart, mesh::hand_part()),
            (Shape::Beam, mesh::beam()),
            (Shape::MarenTorso, char_mesh::maren_torso()),
            (Shape::MarenHead, char_mesh::maren_head()),
            (Shape::MarenArm, char_mesh::maren_arm()),
            (Shape::TinkerTorso, char_mesh::tinker_torso()),
            (Shape::TinkerHead, char_mesh::tinker_head()),
            (Shape::TinkerArm, char_mesh::tinker_arm()),
            (Shape::Flame, char_mesh::flame_mesh()),
            (Shape::Drone, char_mesh::drone_mesh()),
            (Shape::Carrier, char_mesh::carrier_mesh()),
            (Shape::WeakPoint, char_mesh::weak_point_mesh()),
            (Shape::StunOrb, char_mesh::stun_orb_mesh()),
            (Shape::WristShield, char_mesh::wrist_shield_mesh()),
            (Shape::Glider, char_mesh::glider_mesh()),
            (
                Shape::Snow(0),
                or_empty(|| crate::env_mesh::snow_mesh(700, 0x5A0F_1A4E)),
            ),
            (
                Shape::Snow(1),
                or_empty(|| crate::env_mesh::snow_mesh(900, 0x5A0F_2B5F)),
            ),
            (Shape::StormWall, or_empty(crate::env_mesh::storm_wall_mesh)),
            (
                Shape::StripLights,
                or_empty(crate::env_mesh::strip_lights_mesh),
            ),
            (Shape::Lanterns, or_empty(crate::env_mesh::lantern_mesh)),
            (Shape::PortalArch, char_mesh::portal_arch_mesh()),
            (Shape::Smoke, mesh::Mesh::default()),
            (Shape::Panel(0), mesh::Mesh::default()),
            (Shape::Panel(1), mesh::Mesh::default()),
            (Shape::Panel(2), mesh::Mesh::default()),
            (Shape::Panel(3), mesh::Mesh::default()),
            (Shape::Panel(4), mesh::Mesh::default()),
            (Shape::Panel(5), mesh::Mesh::default()),
            (Shape::Panel(6), mesh::Mesh::default()),
            (Shape::Panel(7), mesh::Mesh::default()),
            (Shape::Panel(8), mesh::Mesh::default()),
            (Shape::Panel(9), mesh::Mesh::default()),
        ];
        let models = vp_sim::model::MODELS.into_iter().flat_map(|m| {
            [true, false].map(|tinted| (Shape::Model(m, tinted), mesh::model(m, tinted)))
        });
        let mut ids = Vec::new();
        for (s, m) in all.into_iter().chain(models) {
            ids.push((s, r.upload(&m)?));
        }
        Ok(Scene {
            ids,
            ink_rev: None,
            panel_keys: Default::default(),
        })
    }

    /// Rebuilds any 3D UI text panel whose content changed since last frame
    /// (`panels::panel_texts` says what each one reads).
    pub fn panels(
        &mut self,
        r: &mut dyn MeshStore,
        play: &crate::play::Play,
    ) -> Result<(), String> {
        for (idx, p) in crate::panels::panel_texts(play).into_iter().enumerate() {
            let key = format!("{}\n{}\n{}", p.title, p.body, p.footer);
            if self.panel_keys[idx] != key {
                let mesh = text::build_panel_mesh(&p.spec());
                r.replace(self.id(Shape::Panel(idx)), &mesh)?;
                self.panel_keys[idx] = key;
            }
        }
        Ok(())
    }

    /// Puts the whiteboard's ink on the GPU if it changed since the last
    /// time (`rev`: `Sim::ink_rev`).
    pub fn ink(
        &mut self,
        r: &mut dyn MeshStore,
        strokes: &[vp_sim::Stroke],
        rev: u64,
    ) -> Result<(), String> {
        if self.ink_rev != Some(rev) {
            r.replace(self.id(Shape::Ink), &mesh::ink(strokes))?;
            self.ink_rev = Some(rev);
        }
        Ok(())
    }

    /// Rebuilds the dynamic camera-facing beacon smoke billboard mesh when at
    /// least one Beacon Ridge signal beacon is lit, returning a single batched
    /// [`Part`] (`<= 1` draw call total, `None` when no beacon is lit).
    pub fn smoke(
        &mut self,
        r: &mut dyn MeshStore,
        sim: &vp_sim::Sim,
        eye_pos: glam::Vec3,
        time: f32,
    ) -> Result<Option<Part>, String> {
        let mesh = crate::env_mesh::beacon_smoke_mesh(&sim.flame_views(), eye_pos, time);
        if mesh.indices.is_empty() {
            return Ok(None);
        }
        r.replace(self.id(Shape::Smoke), &mesh)?;
        Ok(Some(crate::scene::smoke_part()))
    }

    fn id(&self, s: Shape) -> MeshId {
        self.ids
            .iter()
            .find(|(k, _)| *k == s)
            .map(|(_, id)| *id)
            .expect("every shape is uploaded")
    }

    /// The renderer's items for a frame's parts.
    pub fn items(&self, parts: &[Part]) -> Vec<Item> {
        parts
            .iter()
            .map(|p| {
                let mut it = Item::new(self.id(p.shape), p.model)
                    .srgb(p.srgb)
                    .tint(p.tint);
                if p.keep {
                    it = it.kept();
                }
                if let Some(c) = p.cull_pos {
                    it = it.cull_at(c);
                }
                it
            })
            .collect()
    }
}
