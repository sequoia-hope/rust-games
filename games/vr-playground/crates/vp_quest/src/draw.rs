//! The scene on the GPU: every mesh uploaded once, and each frame's parts
//! (`scene`) turned into the renderer's items.

use crate::mesh;
use crate::render::{Item, MeshId, Renderer};
use crate::scene::{Part, Shape};

pub struct Scene {
    ids: Vec<(Shape, MeshId)>,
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
            (Shape::Segment, mesh::segment()),
            (Shape::Beam, mesh::beam()),
        ];
        let mut ids = Vec::new();
        for (s, m) in all {
            ids.push((s, r.upload(&m)?));
        }
        Ok(Scene { ids })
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
