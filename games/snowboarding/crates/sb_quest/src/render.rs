//! The renderer: GLES 3.0, forward, both eyes in one multiview pass on the
//! headset (one view for a picture on the desktop). The sky, then the
//! course and the riders lit by the sun and the sky with fog (no shadow
//! maps: the riders' shadows are worked out in the snow's shader), the
//! falling snow, the comfort vignette, and the words last, over everything.

use glam::{Mat4, Vec3, Vec4};
use glow::HasContext as _;
use pk_xr::view::Eye;

use crate::hud::HudVertex;
use crate::mesh::{Mesh, Rgb, Vertex};
use crate::text::Atlas;
use crate::world::Light;

const COMMON: &str = include_str!("glsl/common.glsl");

/// How near the eyes see: a hand may come this close.
pub const NEAR: f32 = 0.07;

/// The most flakes of falling snow.
const FLAKES: i32 = 4000;

/// A mesh on the GPU.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeshId(usize);

struct Gpu {
    vao: glow::VertexArray,
    buffers: [glow::Buffer; 2],
    count: i32,
}

/// One thing to draw: a mesh, or a run of its triangles, placed and tinted.
#[derive(Clone, Debug)]
pub struct Item {
    pub mesh: MeshId,
    /// A range of the mesh's indices; all of them if `None`.
    pub range: Option<std::ops::Range<usize>>,
    pub model: Mat4,
    pub tint: Rgb,
}

impl Item {
    pub fn fixed(mesh: MeshId) -> Item {
        Item {
            mesh,
            range: None,
            model: Mat4::IDENTITY,
            tint: [1.0; 3],
        }
    }
}

/// What a frame draws.
pub struct Frame<'a> {
    /// One eye (a picture) or two (the headset), as many as the renderer's
    /// views.
    pub eyes: &'a [Eye],
    pub items: &'a [Item],
    pub light: &'a Light,
    pub blobs: [Vec4; 2],
    pub hud: &'a [HudVertex],
    /// How dark the edge of the view is, 0 .. 1.
    pub vignette: f32,
    pub clock: f32,
    /// The target's height in pixels, for the size of a snowflake.
    pub height: i32,
}

pub struct Renderer {
    pub gl: glow::Context,
    world: glow::Program,
    sky: glow::Program,
    hud: glow::Program,
    vignette: glow::Program,
    snowfall: glow::Program,
    u_model: Option<glow::UniformLocation>,
    u_tint: Option<glow::UniformLocation>,
    ubo: glow::Buffer,
    empty: glow::VertexArray,
    meshes: Vec<Option<Gpu>>,
    hud_vao: glow::VertexArray,
    hud_vbo: glow::Buffer,
    hud_room: usize,
    atlas: glow::Texture,
    flakes: glow::VertexArray,
    /// What the last frame drew: draw calls and triangles.
    pub drawn: (u32, u32),
}

impl Renderer {
    /// `views` is 2 where the framebuffer is a two-layer multiview one.
    ///
    /// # Safety
    /// `gl`'s context is current on this thread and stays so for every
    /// call.
    pub unsafe fn new(gl: glow::Context, views: u32, atlas: &Atlas) -> Result<Renderer, String> {
        let src = |vertex: bool, body: &str| {
            format!(
                "{}precision highp float;\nprecision highp int;\n{COMMON}{body}",
                pk_xr::gl::header(views, vertex)
            )
        };
        let make = |name: &str, v: &str, f: &str| unsafe {
            let p = pk_xr::gl::program(&gl, name, &src(true, v), &src(false, f))?;
            if let Some(b) = gl.get_uniform_block_index(p, "Frame") {
                gl.uniform_block_binding(p, b, 0);
            }
            Ok::<_, String>(p)
        };
        unsafe {
            let world = make(
                "world",
                include_str!("glsl/world.vert"),
                include_str!("glsl/world.frag"),
            )?;
            let sky = make(
                "sky",
                include_str!("glsl/sky.vert"),
                include_str!("glsl/sky.frag"),
            )?;
            let hud = make(
                "hud",
                include_str!("glsl/hud.vert"),
                include_str!("glsl/hud.frag"),
            )?;
            let vignette = make(
                "vignette",
                include_str!("glsl/sky.vert"),
                include_str!("glsl/vignette.frag"),
            )?;
            let snowfall = make(
                "snowfall",
                include_str!("glsl/snowfall.vert"),
                include_str!("glsl/snowfall.frag"),
            )?;
            let u_model = gl.get_uniform_location(world, "u_model");
            let u_tint = gl.get_uniform_location(world, "u_tint");
            let ubo = gl.create_buffer()?;
            gl.bind_buffer(glow::UNIFORM_BUFFER, Some(ubo));
            gl.buffer_data_size(
                glow::UNIFORM_BUFFER,
                (FRAME_FLOATS * 4) as i32,
                glow::DYNAMIC_DRAW,
            );
            let empty = gl.create_vertex_array()?;

            // The words: a buffer filled each frame.
            let hud_vao = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(hud_vao));
            let hud_vbo = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(hud_vbo));
            let stride = HudVertex::SIZE as i32;
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, stride, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, stride, 12);
            gl.enable_vertex_attrib_array(2);
            gl.vertex_attrib_pointer_f32(2, 4, glow::UNSIGNED_BYTE, true, stride, 20);

            // The font's sheet.
            let tex = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::R8 as i32,
                atlas.w as i32,
                atlas.h as i32,
                0,
                glow::RED,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(&atlas.pixels)),
            );
            gl.generate_mipmap(glow::TEXTURE_2D);
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MIN_FILTER,
                glow::LINEAR_MIPMAP_LINEAR as i32,
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MAG_FILTER,
                glow::LINEAR as i32,
            );
            for wrap in [glow::TEXTURE_WRAP_S, glow::TEXTURE_WRAP_T] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, wrap, glow::CLAMP_TO_EDGE as i32);
            }
            gl.use_program(Some(hud));
            gl.uniform_1_i32(gl.get_uniform_location(hud, "u_atlas").as_ref(), 0);

            // The flakes: each a seed, the same every run.
            let flakes = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(flakes));
            let vbo = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            let seeds: Vec<u8> = (0..FLAKES as u32 * 3)
                .flat_map(|i| sb_sim::noise::unit(sb_sim::noise::hash(i ^ 0x5eed)).to_le_bytes())
                .collect();
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &seeds, glow::STATIC_DRAW);
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, 12, 0);
            gl.bind_vertex_array(None);

            Ok(Renderer {
                gl,
                world,
                sky,
                hud,
                vignette,
                snowfall,
                u_model,
                u_tint,
                ubo,
                empty,
                meshes: Vec::new(),
                hud_vao,
                hud_vbo,
                hud_room: 0,
                atlas: tex,
                flakes,
                drawn: (0, 0),
            })
        }
    }

    pub fn upload(&mut self, m: &Mesh) -> Result<MeshId, String> {
        let gl = &self.gl;
        // SAFETY: the context is current (`new`); the buffers are this VAO's.
        let gpu = unsafe {
            let vao = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(vao));
            let vbo = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &m.vertex_bytes(), glow::STATIC_DRAW);
            let stride = Vertex::SIZE as i32;
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, stride, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 3, glow::FLOAT, false, stride, 12);
            gl.enable_vertex_attrib_array(2);
            gl.vertex_attrib_pointer_f32(2, 4, glow::UNSIGNED_BYTE, true, stride, 24);
            gl.enable_vertex_attrib_array(3);
            gl.vertex_attrib_pointer_f32(3, 2, glow::FLOAT, false, stride, 28);
            let ibo = gl.create_buffer()?;
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ibo));
            let idx: Vec<u8> = m.indices.iter().flat_map(|i| i.to_le_bytes()).collect();
            gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, &idx, glow::STATIC_DRAW);
            gl.bind_vertex_array(None);
            Gpu {
                vao,
                buffers: [vbo, ibo],
                count: m.indices.len() as i32,
            }
        };
        // A freed place is used again, so a new course does not grow this.
        let at = match self.meshes.iter().position(Option::is_none) {
            Some(i) => {
                self.meshes[i] = Some(gpu);
                i
            }
            None => {
                self.meshes.push(Some(gpu));
                self.meshes.len() - 1
            }
        };
        Ok(MeshId(at))
    }

    /// Frees a mesh: its id draws nothing from now on.
    pub fn free(&mut self, id: MeshId) {
        if let Some(g) = self.meshes.get_mut(id.0).and_then(Option::take) {
            // SAFETY: the context is current; the names are this mesh's.
            unsafe {
                self.gl.delete_vertex_array(g.vao);
                for b in g.buffers {
                    self.gl.delete_buffer(b);
                }
            }
        }
    }

    /// How many meshes are on the GPU.
    pub fn meshes(&self) -> usize {
        self.meshes.iter().flatten().count()
    }

    /// Draws the frame into the framebuffer bound, over its viewport.
    pub fn draw(&mut self, f: &Frame) {
        let gl = &self.gl;
        let data = frame_data(f);
        let mut drawn = (0u32, 0u32);
        // SAFETY: the context is current; every name is this renderer's.
        unsafe {
            gl.bind_buffer(glow::UNIFORM_BUFFER, Some(self.ubo));
            let bytes: Vec<u8> = data.iter().flat_map(|x| x.to_le_bytes()).collect();
            gl.buffer_sub_data_u8_slice(glow::UNIFORM_BUFFER, 0, &bytes);
            gl.bind_buffer_base(glow::UNIFORM_BUFFER, 0, Some(self.ubo));

            gl.disable(glow::BLEND);
            gl.depth_mask(true);
            gl.clear_depth_f32(1.0);
            gl.clear(glow::DEPTH_BUFFER_BIT);

            // The sky behind everything.
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.depth_mask(false);
            gl.use_program(Some(self.sky));
            gl.bind_vertex_array(Some(self.empty));
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            drawn.0 += 1;

            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LEQUAL);
            gl.depth_mask(true);
            gl.enable(glow::CULL_FACE);
            gl.cull_face(glow::BACK);
            gl.front_face(glow::CCW);
            gl.use_program(Some(self.world));
            for item in f.items {
                let Some(mesh) = self.meshes.get(item.mesh.0).and_then(Option::as_ref) else {
                    continue;
                };
                gl.uniform_matrix_4_f32_slice(
                    self.u_model.as_ref(),
                    false,
                    &item.model.to_cols_array(),
                );
                let [r, g, b] = item.tint;
                gl.uniform_4_f32(self.u_tint.as_ref(), r, g, b, 1.0);
                gl.bind_vertex_array(Some(mesh.vao));
                let (first, count) = match &item.range {
                    Some(r) => (r.start as i32, (r.end - r.start) as i32),
                    None => (0, mesh.count),
                };
                gl.draw_elements(glow::TRIANGLES, count, glow::UNSIGNED_INT, first * 4);
                drawn.0 += 1;
                drawn.1 += count as u32 / 3;
            }

            // What is seen through: the falling snow, the vignette, the
            // words. Colours come already multiplied by how solid they are.
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            gl.depth_mask(false);
            gl.disable(glow::CULL_FACE);
            let flakes = (f.light.snowfall.clamp(0.0, 1.0) * FLAKES as f32) as i32;
            if flakes > 0 {
                gl.use_program(Some(self.snowfall));
                gl.bind_vertex_array(Some(self.flakes));
                gl.draw_arrays(glow::POINTS, 0, flakes);
                drawn.0 += 1;
            }
            gl.disable(glow::DEPTH_TEST);
            if f.vignette > 0.01 {
                gl.use_program(Some(self.vignette));
                gl.bind_vertex_array(Some(self.empty));
                gl.draw_arrays(glow::TRIANGLES, 0, 3);
                drawn.0 += 1;
            }
            if !f.hud.is_empty() {
                gl.use_program(Some(self.hud));
                gl.active_texture(glow::TEXTURE0);
                gl.bind_texture(glow::TEXTURE_2D, Some(self.atlas));
                gl.bind_vertex_array(Some(self.hud_vao));
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.hud_vbo));
                let bytes = crate::hud::bytes(f.hud);
                if bytes.len() > self.hud_room {
                    self.hud_room = bytes.len().next_power_of_two();
                    gl.buffer_data_size(
                        glow::ARRAY_BUFFER,
                        self.hud_room as i32,
                        glow::DYNAMIC_DRAW,
                    );
                }
                gl.buffer_sub_data_u8_slice(glow::ARRAY_BUFFER, 0, &bytes);
                gl.draw_arrays(glow::TRIANGLES, 0, f.hud.len() as i32);
                drawn.0 += 1;
            }
            gl.bind_vertex_array(None);
            gl.disable(glow::BLEND);
            gl.depth_mask(true);
        }
        self.drawn = drawn;
    }
}

/// The `Frame` block's floats (std140: mat4 is 16, vec4 is 4).
const FRAME_FLOATS: usize = 4 * 16 + 14 * 4;

/// An sRGB colour as the light it is.
fn linear(c: Rgb) -> Vec3 {
    Vec3::from(c.map(|x| x.max(0.0).powf(2.2)))
}

fn frame_data(f: &Frame) -> Vec<f32> {
    let mut d = Vec::with_capacity(FRAME_FLOATS);
    let eye = |i: usize| f.eyes[i.min(f.eyes.len() - 1)];
    let vp: Vec<Mat4> = (0..2).map(|i| eye(i).view_projection(NEAR)).collect();
    for m in &vp {
        d.extend_from_slice(&m.to_cols_array());
    }
    for m in &vp {
        d.extend_from_slice(&m.inverse().to_cols_array());
    }
    for i in 0..2 {
        d.extend_from_slice(&eye(i).pose.position.extend(1.0).to_array());
    }
    for i in 0..2 {
        d.extend_from_slice(
            &(eye(i).pose.orientation * Vec3::NEG_Z)
                .extend(0.0)
                .to_array(),
        );
    }
    let l = f.light;
    let fov = eye(0).fov;
    let pixels = f.height as f32 / (fov.up.tan() - fov.down.tan()).max(1e-3);
    for v in [
        l.sun_dir.extend(l.sun),
        linear(l.sun_color).extend(EXPOSURE),
        linear(l.sky_top).extend(l.sky),
        linear(l.sky_horizon).extend(l.fog_start),
        linear(l.sky_below).extend(l.fog_end),
        linear(l.fog).extend(f.clock % 3600.0),
        linear(l.ambient).extend(l.snowfall),
        f.blobs[0],
        f.blobs[1],
        Vec4::new(f.vignette, pixels, 0.0, 0.0),
    ] {
        d.extend_from_slice(&v.to_array());
    }
    debug_assert_eq!(d.len(), FRAME_FLOATS);
    d
}

/// How bright the world is drawn.
const EXPOSURE: f32 = 1.0;
