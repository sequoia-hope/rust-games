//! The renderer: GLES 3.0, forward, both eyes in one multiview pass on the
//! headset (one view for a picture). The image's alpha is how much of the
//! virtual room covers the real one: where it is 0 (a hole, the faded room)
//! the headset's passthrough layer shows (`pk_xr::headset::Headset::
//! set_passthrough`). Colours are premultiplied.
//!
//! Two passes: everything solid, then the see-through things (the ghost
//! hands, the gloves' beam) blended over it.

use glam::{Mat4, Vec3, Vec4};
use glow::HasContext as _;
use pk_xr::view::Eye;

use crate::mesh::Mesh;

const COMMON: &str = include_str!("glsl/common.glsl");

/// The programs' sources, each a vertex and a fragment stage after
/// `COMMON`: one text for GLES and for Vulkan ([`crate::render_vk`]).
pub(crate) const WORLD: [&str; 2] = [
    include_str!("glsl/world.vert"),
    include_str!("glsl/world.frag"),
];
pub(crate) const SKY: [&str; 2] = [include_str!("glsl/sky.vert"), include_str!("glsl/sky.frag")];

/// A stage's whole source for Vulkan.
#[cfg(target_os = "linux")]
pub(crate) fn vulkan_source(vertex: bool, body: &str) -> String {
    format!("{}{COMMON}{body}", pk_xr::vulkan::header(vertex))
}

/// How near the eyes see: a worn bucket is a few centimetres away.
pub const NEAR: f32 = 0.03;

/// Soft shadows a frame can cast.
pub use crate::scene::BLOBS;

/// The light, linear: an even daylight, the sun high, for a room of
/// benches.
pub struct Light {
    pub sun: Vec3,
    pub sun_color: Vec3,
    pub exposure: f32,
    pub zenith: Vec3,
    pub horizon: Vec3,
    pub fog: f32,
    pub ground: Vec3,
    /// The wind on leaves, rain and motes (`Look::Leaf`): 0 calm, 1 a
    /// storm.
    pub wind: f32,
}

impl Default for Light {
    fn default() -> Self {
        Self {
            sun: Vec3::new(-0.35, 0.85, 0.4).normalize(),
            sun_color: Vec3::new(1.9, 1.8, 1.65),
            exposure: 0.62,
            zenith: Vec3::new(0.36, 0.48, 0.72),
            horizon: Vec3::new(0.7, 0.75, 0.82),
            fog: 0.004,
            ground: Vec3::new(0.24, 0.22, 0.2),
            wind: 0.0,
        }
    }
}

/// A mesh on the GPU.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeshId(pub(crate) usize);

/// Draw-call and triangle counts recorded for one rendered frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RenderStats {
    pub draw_calls: u32,
    pub triangles: u32,
}

/// Distance beyond which inactive areas' meshes and props are culled (m).
pub(crate) const CULL_DISTANCE: f32 = 85.0;

/// Where a frame's meshes are kept on the GPU: this renderer, or its
/// Vulkan twin (`render_vk`). What builds a scene takes this, so that it
/// serves either.
pub trait MeshStore {
    fn upload(&mut self, m: &Mesh) -> Result<MeshId, String>;
    /// Puts `m` in `id`'s place (the ink, which changes as it is drawn).
    fn replace(&mut self, id: MeshId, m: &Mesh) -> Result<(), String>;
}

impl MeshStore for Renderer {
    fn upload(&mut self, m: &Mesh) -> Result<MeshId, String> {
        Renderer::upload(self, m)
    }

    fn replace(&mut self, id: MeshId, m: &Mesh) -> Result<(), String> {
        Renderer::replace(self, id, m)
    }
}

/// One thing drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Item {
    pub mesh: MeshId,
    pub model: Mat4,
    /// Multiplies the mesh's colour (linear).
    pub color: Vec3,
    /// Light added (highlights), and the opacity: under 1 is drawn in the
    /// see-through pass.
    pub tint: Vec4,
    /// Stays when the room fades away (the orb, the hands).
    pub keep: bool,
    /// Optional world-space culling anchor (used for batched world-origin meshes).
    pub cull_pos: Option<Vec3>,
}

impl Item {
    pub fn new(mesh: MeshId, model: Mat4) -> Self {
        Self {
            mesh,
            model,
            color: Vec3::ONE,
            tint: Vec4::new(0.0, 0.0, 0.0, 1.0),
            keep: false,
            cull_pos: None,
        }
    }

    /// Coloured by an sRGB colour.
    pub fn srgb(mut self, c: [u8; 3]) -> Self {
        self.color = Vec3::from(c.map(|x| (x as f32 / 255.0).powf(2.2)));
        self
    }

    pub fn tint(mut self, t: Vec4) -> Self {
        self.tint = t;
        self
    }

    pub fn kept(mut self) -> Self {
        self.keep = true;
        self
    }

    pub fn cull_at(mut self, pos: Vec3) -> Self {
        self.cull_pos = Some(pos);
        self
    }
}

/// What a frame draws.
/// Another place seen through an opening in this one (a holodeck's door
/// onto its program): its `items`, drawn over the sky within `rect` (x,
/// y, width, height in pixels from the bottom left, [`portal_rect`])
/// before anything else, which then covers them wherever this place has
/// something to show. What is left of them is what the opening shows.
pub struct Portal<'a> {
    pub items: &'a [Item],
    pub rect: [i32; 4],
    /// The opening itself, drawn into the depth alone after the items:
    /// what of this place lies beyond it is hidden behind it, so that the
    /// other place shows there.
    pub plug: &'a [Item],
}

/// The pixels of a `w`×`h` view that an opening with these `corners` (in
/// the world, a flat polygon) covers as each of `eyes` sees it: their
/// union, for a [`Portal`]. `None` where no eye sees any of it.
pub fn portal_rect(corners: &[Vec3], eyes: &[Eye], w: i32, h: i32) -> Option<[i32; 4]> {
    // Clip space, cut at w = NEAR: what is behind an eye is not seen.
    let mut lo = glam::Vec2::splat(f32::MAX);
    let mut hi = glam::Vec2::splat(f32::MIN);
    for e in eyes {
        let m = e.view_projection(NEAR);
        let clip: Vec<Vec4> = corners.iter().map(|c| m * c.extend(1.0)).collect();
        let n = clip.len();
        for k in 0..n {
            let (a, b) = (clip[k], clip[(k + 1) % n]);
            let mut keep = |p: Vec4| {
                let q = glam::Vec2::new(p.x, p.y) / p.w;
                lo = lo.min(q);
                hi = hi.max(q);
            };
            if a.w >= NEAR {
                keep(a);
            }
            if (a.w >= NEAR) != (b.w >= NEAR) {
                let t = (NEAR - a.w) / (b.w - a.w);
                keep(a + (b - a) * t);
            }
        }
    }
    let lo = lo.max(glam::Vec2::splat(-1.0));
    let hi = hi.min(glam::Vec2::splat(1.0));
    if lo.x >= hi.x || lo.y >= hi.y {
        return None;
    }
    let px = |v: f32, size: i32| ((v + 1.0) * 0.5 * size as f32) as i32;
    let (x0, y0) = (px(lo.x, w), px(lo.y, h));
    let (x1, y1) = ((px(hi.x, w) + 1).min(w), (px(hi.y, h) + 1).min(h));
    Some([x0, y0, x1 - x0, y1 - y0])
}

pub struct Frame<'a> {
    /// One eye (a picture) or two (the headset), as many as the renderer's
    /// views.
    pub eyes: &'a [Eye],
    pub items: &'a [Item],
    pub light: &'a Light,
    /// How far the room has faded away (the orb's circle), 0..1.
    pub fade: f32,
    /// How dark the whole view is (a teleport's blink), 0..1.
    pub blink: f32,
    /// Whether the passthrough layer is under the image: the holes are
    /// clear if so, a dark screen if not.
    pub passthrough: bool,
    pub time: f32,
    /// Soft shadows: centre and radius.
    pub blobs: &'a [Vec4],
}

struct Gpu {
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    ibo: glow::Buffer,
    count: i32,
}

struct Uniforms {
    model: Option<glow::UniformLocation>,
    color: Option<glow::UniformLocation>,
    tint: Option<glow::UniformLocation>,
    keep: Option<glow::UniformLocation>,
}

pub struct Renderer {
    pub gl: glow::Context,
    world: glow::Program,
    sky: glow::Program,
    u: Uniforms,
    ubo: glow::Buffer,
    empty: glow::VertexArray,
    meshes: Vec<Gpu>,
}

impl Renderer {
    /// `views` is 2 where the framebuffer is a two-layer multiview one.
    ///
    /// # Safety
    /// `gl`'s context is current on this thread and stays so for every
    /// call.
    pub unsafe fn new(gl: glow::Context, views: u32) -> Result<Renderer, String> {
        let src = |vertex: bool, body: &str| {
            format!(
                "{}precision highp float;\nprecision highp int;\n{COMMON}{body}",
                pk_xr::gl::header(views, vertex)
            )
        };
        unsafe {
            let world =
                pk_xr::gl::program(&gl, "world", &src(true, WORLD[0]), &src(false, WORLD[1]))?;
            let sky = pk_xr::gl::program(&gl, "sky", &src(true, SKY[0]), &src(false, SKY[1]))?;
            for p in [world, sky] {
                if let Some(b) = gl.get_uniform_block_index(p, "Frame") {
                    gl.uniform_block_binding(p, b, 0);
                }
            }
            let u = Uniforms {
                model: gl.get_uniform_location(world, "u_model"),
                color: gl.get_uniform_location(world, "u_color"),
                tint: gl.get_uniform_location(world, "u_tint"),
                keep: gl.get_uniform_location(world, "u_keep"),
            };
            let ubo = gl.create_buffer()?;
            gl.bind_buffer(glow::UNIFORM_BUFFER, Some(ubo));
            gl.buffer_data_size(
                glow::UNIFORM_BUFFER,
                (FRAME_FLOATS * 4) as i32,
                glow::DYNAMIC_DRAW,
            );
            let empty = gl.create_vertex_array()?;
            Ok(Renderer {
                gl,
                world,
                sky,
                u,
                ubo,
                empty,
                meshes: Vec::new(),
            })
        }
    }

    pub fn upload(&mut self, m: &Mesh) -> Result<MeshId, String> {
        let g = self.make(m)?;
        self.meshes.push(g);
        Ok(MeshId(self.meshes.len() - 1))
    }

    /// Puts `m` on the GPU in `id`'s place (the ink, which changes as it is
    /// drawn), freeing what was there.
    pub fn replace(&mut self, id: MeshId, m: &Mesh) -> Result<(), String> {
        let g = self.make(m)?;
        let old = std::mem::replace(&mut self.meshes[id.0], g);
        // SAFETY: the context is current (`new`); these were this mesh's.
        unsafe {
            self.gl.delete_vertex_array(old.vao);
            self.gl.delete_buffer(old.vbo);
            self.gl.delete_buffer(old.ibo);
        }
        Ok(())
    }

    fn make(&self, m: &Mesh) -> Result<Gpu, String> {
        let gl = &self.gl;
        // SAFETY: the context is current (`new`); the buffers are this VAO's.
        unsafe {
            let vao = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(vao));
            let vbo = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &m.vertex_bytes(), glow::STATIC_DRAW);
            let stride = crate::mesh::Vertex::SIZE as i32;
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, stride, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 3, glow::FLOAT, false, stride, 12);
            gl.enable_vertex_attrib_array(2);
            gl.vertex_attrib_pointer_f32(2, 4, glow::UNSIGNED_BYTE, true, stride, 24);
            let ibo = gl.create_buffer()?;
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ibo));
            let idx: Vec<u8> = m.indices.iter().flat_map(|i| i.to_le_bytes()).collect();
            gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, &idx, glow::STATIC_DRAW);
            gl.bind_vertex_array(None);
            Ok(Gpu {
                vao,
                vbo,
                ibo,
                count: m.indices.len() as i32,
            })
        }
    }

    /// Draws the frame into the framebuffer bound, over its viewport, returning
    /// the rendered draw-call and triangle totals.
    pub fn draw(&mut self, f: &Frame) -> RenderStats {
        self.draw_portal(f, None)
    }

    /// As [`Renderer::draw`], with another place seen through an opening
    /// in this one ([`Portal`]).
    pub fn draw_portal(&mut self, f: &Frame, portal: Option<&Portal>) -> RenderStats {
        let gl = &self.gl;
        let data = frame_data(f, Mat4::IDENTITY);
        let cam = f.eyes.first().map_or(Vec3::ZERO, |e| e.pose.position);
        let visible = |it: &Item| {
            let p = it
                .cull_pos
                .unwrap_or_else(|| it.model.transform_point3(Vec3::ZERO));
            (p - cam).length() <= CULL_DISTANCE
        };
        let mut stats = RenderStats::default();
        // SAFETY: the context is current; every name is this renderer's.
        unsafe {
            gl.bind_buffer(glow::UNIFORM_BUFFER, Some(self.ubo));
            let bytes: Vec<u8> = data.iter().flat_map(|x| x.to_le_bytes()).collect();
            gl.buffer_sub_data_u8_slice(glow::UNIFORM_BUFFER, 0, &bytes);
            gl.bind_buffer_base(glow::UNIFORM_BUFFER, 0, Some(self.ubo));

            gl.disable(glow::BLEND);
            gl.depth_mask(true);
            gl.color_mask(true, true, true, true);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear_depth_f32(1.0);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);

            // The sky behind everything, unless the room is all gone.
            if f.fade < 1.0 {
                gl.disable(glow::DEPTH_TEST);
                gl.disable(glow::CULL_FACE);
                gl.depth_mask(false);
                gl.use_program(Some(self.sky));
                gl.bind_vertex_array(Some(self.empty));
                gl.draw_arrays(glow::TRIANGLES, 0, 3);
                stats.draw_calls += 1;
                stats.triangles += 1;
            }

            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LEQUAL);
            gl.depth_mask(true);
            gl.enable(glow::CULL_FACE);
            gl.cull_face(glow::BACK);
            gl.front_face(glow::CCW);
            gl.use_program(Some(self.world));
            let gone = f.fade >= 1.0;
            // The place through the opening, over the sky, and its depth
            // forgotten: this place is drawn over it.
            if let Some(p) = portal.filter(|_| !gone) {
                let [x, y, w, h] = p.rect;
                gl.enable(glow::SCISSOR_TEST);
                gl.scissor(x, y, w, h);
                for it in p.items.iter().filter(|i| i.tint.w >= 1.0 && visible(i)) {
                    self.item(it, &mut stats);
                }
                gl.clear(glow::DEPTH_BUFFER_BIT);
                gl.disable(glow::SCISSOR_TEST);
                gl.color_mask(false, false, false, false);
                gl.disable(glow::CULL_FACE);
                for it in p.plug {
                    self.item(it, &mut stats);
                }
                gl.enable(glow::CULL_FACE);
                gl.color_mask(true, true, true, true);
            }
            for it in f.items.iter().filter(|i| i.tint.w >= 1.0) {
                if (gone && !it.keep) || !visible(it) {
                    continue;
                }
                self.item(it, &mut stats);
            }
            // The see-through things over it, premultiplied.
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            gl.depth_mask(false);
            for it in f.items.iter().filter(|i| i.tint.w < 1.0) {
                if (gone && !it.keep) || !visible(it) {
                    continue;
                }
                self.item(it, &mut stats);
            }
            gl.depth_mask(true);
            gl.disable(glow::BLEND);
            gl.bind_vertex_array(None);
        }
        stats
    }

    /// # Safety
    /// Inside `draw`: the world program bound.
    unsafe fn item(&self, it: &Item, stats: &mut RenderStats) {
        let gl = &self.gl;
        let mesh = &self.meshes[it.mesh.0];
        if mesh.count == 0 {
            return;
        }
        stats.draw_calls += 1;
        stats.triangles += (mesh.count / 3) as u32;
        unsafe {
            gl.uniform_matrix_4_f32_slice(self.u.model.as_ref(), false, &it.model.to_cols_array());
            gl.uniform_3_f32(self.u.color.as_ref(), it.color.x, it.color.y, it.color.z);
            gl.uniform_4_f32(
                self.u.tint.as_ref(),
                it.tint.x,
                it.tint.y,
                it.tint.z,
                it.tint.w,
            );
            gl.uniform_1_f32(self.u.keep.as_ref(), if it.keep { 1.0 } else { 0.0 });
            gl.bind_vertex_array(Some(mesh.vao));
            gl.draw_elements(glow::TRIANGLES, mesh.count, glow::UNSIGNED_INT, 0);
        }
    }
}

/// The `Frame` block's floats (std140: mat4 is 16, vec4 is 4).
pub(crate) const FRAME_FLOATS: usize = 4 * 16 + 2 * 4 + 6 * 4 + BLOBS * 4;

/// `clip` turns GL's clip space, which the eyes' projections are in, into
/// the one drawn in (the identity for GLES).
pub(crate) fn frame_data(f: &Frame, clip: Mat4) -> Vec<f32> {
    let mut d = Vec::with_capacity(FRAME_FLOATS);
    let eye = |i: usize| f.eyes[i.min(f.eyes.len() - 1)];
    let vp: Vec<Mat4> = (0..2)
        .map(|i| clip * eye(i).view_projection(NEAR))
        .collect();
    for m in &vp {
        d.extend_from_slice(&m.to_cols_array());
    }
    for m in &vp {
        d.extend_from_slice(&m.inverse().to_cols_array());
    }
    for i in 0..2 {
        d.extend_from_slice(&eye(i).pose.position.extend(1.0).to_array());
    }
    let l = f.light;
    for v in [
        l.sun.extend(0.0),
        l.sun_color.extend(l.exposure),
        l.zenith.extend(0.0),
        l.horizon.extend(l.fog),
        l.ground.extend(l.wind),
        Vec4::new(
            f.fade.clamp(0.0, 1.0),
            if f.passthrough { 1.0 } else { 0.0 },
            f.time,
            f.blink.clamp(0.0, 1.0),
        ),
    ] {
        d.extend_from_slice(&v.to_array());
    }
    for i in 0..BLOBS {
        d.extend_from_slice(&f.blobs.get(i).copied().unwrap_or(Vec4::ZERO).to_array());
    }
    debug_assert_eq!(d.len(), FRAME_FLOATS);
    d
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn every_stage_compiles_for_vulkan() {
        for (name, [vertex, fragment]) in [("world", WORLD), ("sky", SKY)] {
            for (is_vertex, body) in [(true, vertex), (false, fragment)] {
                let words = pk_xr::vulkan::spirv(name, is_vertex, &vulkan_source(is_vertex, body));
                assert!(words.is_ok(), "{}", words.unwrap_err());
            }
        }
    }
}
