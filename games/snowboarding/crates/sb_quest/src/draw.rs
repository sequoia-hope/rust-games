//! The game's frame for the renderer: the course uploaded once (and again
//! when another is chosen), the riders' parts placed each frame, the words.

use glam::Vec3;
use pk_xr::view::{Eye, Pose};

use crate::hud::{self, HudVertex};
use crate::mesh;
use crate::play::{Body, Play, View};
use crate::render::{Frame, Item, MeshId, Renderer};
use crate::scene::{self, Shape};
use crate::text::Atlas;
use crate::world::World;

struct ChunkIds {
    snow: MeshId,
    props: Option<MeshId>,
    props_far: Option<MeshId>,
}

pub struct Scene {
    pub world: World,
    chunks: Vec<ChunkIds>,
    furniture: MeshId,
    scenery: MeshId,
    boxed: MeshId,
    ball: MeshId,
    pub atlas: Atlas,
}

/// A frame, ready to draw.
pub struct Drawn {
    pub items: Vec<Item>,
    pub hud: Vec<HudVertex>,
    pub blobs: [glam::Vec4; 2],
}

impl Scene {
    /// The font's sheet, for [`Renderer::new`].
    pub fn atlas() -> Atlas {
        Atlas::new()
    }

    pub fn new(r: &mut Renderer, play: &Play, atlas: Atlas) -> Result<Scene, String> {
        let boxed = r.upload(&mesh::unit_box())?;
        let ball = r.upload(&mesh::unit_ball())?;
        let world = World::new(&play.session.course);
        let (chunks, furniture, scenery) = upload(r, &world)?;
        Ok(Scene {
            world,
            chunks,
            furniture,
            scenery,
            boxed,
            ball,
            atlas,
        })
    }

    /// Builds the course `play` is now on, if it is another than the one
    /// drawn, and frees the old one's meshes. A long frame: only at the
    /// menu.
    pub fn follow(&mut self, r: &mut Renderer, play: &mut Play) -> Result<(), String> {
        let stale = std::mem::take(&mut play.world_stale);
        if !stale || play.session.course.id == self.world.id {
            return Ok(());
        }
        for c in self.chunks.drain(..) {
            r.free(c.snow);
            for id in [c.props, c.props_far].into_iter().flatten() {
                r.free(id);
            }
        }
        r.free(self.furniture);
        r.free(self.scenery);
        self.world = World::new(&play.session.course);
        (self.chunks, self.furniture, self.scenery) = upload(r, &self.world)?;
        Ok(())
    }

    /// What to draw for `play` as `body` has the player, seen by `eyes` (in
    /// the world).
    pub fn frame(&self, play: &Play, body: &Body, eyes: &[Eye]) -> Drawn {
        let head = match eyes {
            [l, r, ..] => Pose::new(
                0.5 * (l.pose.position + r.pose.position),
                l.pose.orientation.slerp(r.pose.orientation, 0.5),
            ),
            [one] => one.pose,
            [] => Pose::IDENTITY,
        };
        let mut items = vec![Item::fixed(self.scenery)];
        for d in self
            .world
            .visible(head.position, head.orientation * Vec3::NEG_Z)
        {
            let ids = &self.chunks[d.chunk];
            items.push(Item {
                range: Some(self.world.chunks[d.chunk].lods[d.lod].clone()),
                ..Item::fixed(ids.snow)
            });
            let props = if d.props_near {
                ids.props
            } else {
                ids.props_far
            };
            if let Some(p) = props {
                items.push(Item::fixed(p));
            }
        }
        items.push(Item::fixed(self.furniture));
        let riders = play.riders();
        let mut pieces = Vec::new();
        for r in &riders {
            let own = r.who == 0 && play.setup.view == View::Ride;
            pieces.extend(scene::rider(r, !own));
        }
        pieces.extend(scene::hands(body, play.rig(), play.setup.character));
        items.extend(pieces.into_iter().map(|p| Item {
            mesh: match p.shape {
                Shape::Box => self.boxed,
                Shape::Ball => self.ball,
            },
            range: None,
            model: p.model,
            tint: p.tint,
        }));
        Drawn {
            items,
            hud: hud::quads(&self.atlas, &hud::panels(play), play.seat()),
            blobs: scene::blobs(&riders),
        }
    }

    /// The frame as the renderer takes it.
    pub fn draw(&self, r: &mut Renderer, play: &Play, drawn: &Drawn, eyes: &[Eye], height: i32) {
        r.draw(&Frame {
            eyes,
            items: &drawn.items,
            light: &self.world.light,
            blobs: drawn.blobs,
            hud: &drawn.hud,
            vignette: play.vignette,
            clock: play.clock(),
            height,
        });
    }
}

fn upload(r: &mut Renderer, world: &World) -> Result<(Vec<ChunkIds>, MeshId, MeshId), String> {
    let mut chunks = Vec::with_capacity(world.chunks.len());
    for c in &world.chunks {
        let some = |r: &mut Renderer, m: &mesh::Mesh| -> Result<Option<MeshId>, String> {
            if m.indices.is_empty() {
                Ok(None)
            } else {
                r.upload(m).map(Some)
            }
        };
        chunks.push(ChunkIds {
            snow: r.upload(&c.snow)?,
            props: some(r, &c.props)?,
            props_far: some(r, &c.props_far)?,
        });
    }
    Ok((
        chunks,
        r.upload(&world.furniture)?,
        r.upload(&world.scenery)?,
    ))
}
