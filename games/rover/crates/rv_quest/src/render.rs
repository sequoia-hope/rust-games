//! The renderer: GLES 3.0, forward, both eyes in one multiview pass on the
//! headset (one view for a picture on the desktop). The scene is small: the
//! pad, the land round it and Rover's thirteen parts, lit by the sun and the
//! sky, with Rover's shadow on the ground worked out in the shader.

use glam::{Mat4, Vec3, Vec4};
use glow::HasContext as _;
use pk_xr::view::Eye;

use crate::mesh::Mesh;
use crate::scene::Shadow;

const COMMON: &str = include_str!("glsl/common.glsl");

/// How near the eyes see: the ride sits a few centimetres over Rover's deck.
pub const NEAR: f32 = 0.04;

/// The light, linear. The sun is the desktop client's, a little lower, so
/// the bumps' relief shows without shadow maps.
pub struct Light {
    pub sun: Vec3,
    pub sun_color: Vec3,
    pub exposure: f32,
    pub zenith: Vec3,
    pub horizon: Vec3,
    pub fog: f32,
    pub ground: Vec3,
}

impl Default for Light {
    fn default() -> Self {
        Self {
            sun: Vec3::new(-30.0, 42.0, 25.0).normalize(),
            sun_color: Vec3::new(2.2, 2.05, 1.8),
            exposure: 0.55,
            zenith: Vec3::new(0.28, 0.42, 0.72),
            horizon: Vec3::new(0.62, 0.70, 0.80),
            fog: 0.009,
            ground: Vec3::new(0.16, 0.15, 0.12),
        }
    }
}

/// A mesh on the GPU.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeshId(usize);

struct Gpu {
    vao: glow::VertexArray,
    count: i32,
}

/// What a frame draws.
pub struct Frame<'a> {
    /// One eye (a picture) or two (the headset), as many as the renderer's
    /// views.
    pub eyes: &'a [Eye],
    pub items: &'a [(MeshId, Mat4)],
    pub shadow: Option<Shadow>,
    pub light: &'a Light,
}

pub struct Renderer {
    pub gl: glow::Context,
    world: glow::Program,
    sky: glow::Program,
    u_model: Option<glow::UniformLocation>,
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
            let world = pk_xr::gl::program(
                &gl,
                "world",
                &src(true, include_str!("glsl/world.vert")),
                &src(false, include_str!("glsl/world.frag")),
            )?;
            let sky = pk_xr::gl::program(
                &gl,
                "sky",
                &src(true, include_str!("glsl/sky.vert")),
                &src(false, include_str!("glsl/sky.frag")),
            )?;
            for p in [world, sky] {
                if let Some(b) = gl.get_uniform_block_index(p, "Frame") {
                    gl.uniform_block_binding(p, b, 0);
                }
            }
            let u_model = gl.get_uniform_location(world, "u_model");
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
                u_model,
                ubo,
                empty,
                meshes: Vec::new(),
            })
        }
    }

    pub fn upload(&mut self, m: &Mesh) -> Result<MeshId, String> {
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
            self.meshes.push(Gpu {
                vao,
                count: m.indices.len() as i32,
            });
        }
        Ok(MeshId(self.meshes.len() - 1))
    }

    /// Draws the frame into the framebuffer bound, over its viewport.
    pub fn draw(&mut self, f: &Frame) {
        let gl = &self.gl;
        let data = frame_data(f);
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

            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LEQUAL);
            gl.depth_mask(true);
            gl.enable(glow::CULL_FACE);
            gl.cull_face(glow::BACK);
            gl.front_face(glow::CCW);
            gl.use_program(Some(self.world));
            for (id, m) in f.items {
                let mesh = &self.meshes[id.0];
                gl.uniform_matrix_4_f32_slice(self.u_model.as_ref(), false, &m.to_cols_array());
                gl.bind_vertex_array(Some(mesh.vao));
                gl.draw_elements(glow::TRIANGLES, mesh.count, glow::UNSIGNED_INT, 0);
            }
            gl.bind_vertex_array(None);
        }
    }
}

/// The `Frame` block's floats (std140: mat4 is 16, vec4 is 4).
const FRAME_FLOATS: usize = 4 * 16 + 2 * 4 + 7 * 4;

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
    let l = f.light;
    let s = f.shadow.unwrap_or_default();
    for v in [
        l.sun.extend(0.0),
        l.sun_color.extend(l.exposure),
        l.zenith.extend(0.0),
        l.horizon.extend(l.fog),
        l.ground.extend(0.0),
        s.centre.extend(if f.shadow.is_some() { 1.0 } else { 0.0 }),
        Vec4::new(s.forward.x, s.forward.z, s.half_length, s.half_width),
    ] {
        d.extend_from_slice(&v.to_array());
    }
    debug_assert_eq!(d.len(), FRAME_FLOATS);
    d
}
