//! The scene on the GPU: every mesh uploaded once, and each frame's parts
//! (`scene`) turned into the renderer's items.

use crate::mesh;
use crate::render::{Item, MeshId, Renderer};
use crate::scene::{Part, Shape};

pub struct Scene {
    ids: Vec<(Shape, MeshId)>,
    /// The ink revision on the GPU.
    ink_rev: Option<u64>,
}

impl Scene {
    pub fn new(r: &mut Renderer) -> Result<Scene, String> {
        let p = mesh::props();
        let all = [
            (Shape::Statics, mesh::statics()),
            (Shape::Ring, mesh::ring()),
            (Shape::Holes, mesh::holes()),
            (Shape::Lamp, mesh::lamp()),
            (Shape::Cap, mesh::cap()),
            (Shape::Bottle, p.bottle),
            (Shape::Can, p.can),
            (Shape::Crushed, p.crushed),
            (Shape::Cube, p.cube),
            (Shape::Ball, p.ball),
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
            (Shape::Beam, mesh::beam()),
        ];
        let models = vp_sim::model::MODELS.into_iter().flat_map(|m| {
            [true, false].map(|tinted| (Shape::Model(m, tinted), mesh::model(m, tinted)))
        });
        let mut ids = Vec::new();
        for (s, m) in all.into_iter().chain(models) {
            ids.push((s, r.upload(&m)?));
        }
        Ok(Scene { ids, ink_rev: None })
    }

    /// Puts the whiteboard's ink on the GPU if it changed since the last
    /// time (`rev`: `Sim::ink_rev`).
    pub fn ink(
        &mut self,
        r: &mut Renderer,
        strokes: &[vp_sim::Stroke],
        rev: u64,
    ) -> Result<(), String> {
        if self.ink_rev != Some(rev) {
            r.replace(self.id(Shape::Ink), &mesh::ink(strokes))?;
            self.ink_rev = Some(rev);
        }
        Ok(())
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
                it
            })
            .collect()
    }
}
