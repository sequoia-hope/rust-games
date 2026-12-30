//! The renderer: GLES 3.0, forward, both eyes in one multiview pass on the
//! headset (one view for a picture on the desktop). The scene is small: the
//! level, the land round it and Rover's thirteen parts, lit by the sun, the
//! sky and the workshop's baked lamps, with Rover's shadow on the ground worked out in the shader.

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
    /// How strong the sky's light is, beside its picture: fog scatters the
    /// sun's into it.
    pub sky_light: f32,
    pub horizon: Vec3,
    pub fog: f32,
    pub ground: Vec3,
}

impl Light {
    /// A level's own: open country over the test pad, fog in the forest.
    pub fn of(level: rv_sim::Level) -> Self {
        match level {
            rv_sim::Level::Pad => Self::default(),
            // A bright fog: the sun a pale warmth through it, the sky and
            // the far trees the same grey.
            rv_sim::Level::Workshop => Self {
                sun_color: Vec3::new(0.55, 0.5, 0.42),
                sky_light: 2.3,
                exposure: 0.62,
                zenith: Vec3::new(0.60, 0.66, 0.68),
                horizon: Vec3::new(0.66, 0.71, 0.70),
                fog: rv_sim::workshop::FOG,
                ground: Vec3::new(0.2, 0.19, 0.17),
                ..Self::default()
            },
        }
    }
}

pub use rv_sim::workshop::FOG_HIDES;

impl Default for Light {
    fn default() -> Self {
        Self {
            sun: Vec3::new(-30.0, 42.0, 25.0).normalize(),
            sun_color: Vec3::new(2.2, 2.05, 1.8),
            exposure: 0.55,
            zenith: Vec3::new(0.28, 0.42, 0.72),
            sky_light: 1.0,
            horizon: Vec3::new(0.62, 0.70, 0.80),
            fog: 0.0066,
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
    /// A ball round all of it, in its own frame.
    middle: Vec3,
    radius: f32,
}

/// Whether any eye could see a ball at `c`, `r` round.
fn in_view(vp: &[Mat4], c: Vec3, r: f32) -> bool {
    vp.iter().any(|m| {
        let (x, y, w) = (m.row(0), m.row(1), m.row(3));
        // Left, right, below, above, behind.
        [w + x, w - x, w + y, w - y, w].iter().all(|p| {
            let n = p.truncate();
            n.dot(c) + p.w > -r * n.length()
        })
    })
}

/// One thing drawn: its mesh, where, and the light on it.
#[derive(Clone, Copy, Debug)]
pub struct Item {
    pub mesh: MeshId,
    pub model: Mat4,
    /// The light where it is, for what moves; `None` where its own corners
    /// carry it (the level).
    pub lit: Option<Lit>,
    /// Nothing of it above this height is drawn (the door's curtain, which
    /// rolls up there).
    pub below: f32,
    /// Not drawn from farther off than this: the fog has it, or it is too
    /// small to see.
    pub far: f32,
    /// Drawn only with the eye this far (from, to) over the ground from a
    /// point: one of two meshes of the same thing, the plainer from afar.
    pub ring: Option<(Vec3, f32, f32)>,
}

/// The light on a moving thing: the lamps', and how much sky and sun.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lit {
    pub lamps: Vec3,
    pub sky: f32,
    pub sun: f32,
}

impl Item {
    pub fn new(mesh: MeshId, model: Mat4, lit: Option<Lit>) -> Self {
        Self {
            mesh,
            model,
            lit,
            below: 1.0e4,
            far: f32::MAX,
            ring: None,
        }
    }
}

/// What a frame draws.
pub struct Frame<'a> {
    /// One eye (a picture) or two (the headset), as many as the renderer's
    /// views.
    pub eyes: &'a [Eye],
    pub items: &'a [Item],
    /// How far the workshop's door is open, 0 to 1.
    pub door: f32,
    pub shadow: Option<Shadow>,
    pub light: &'a Light,
}

pub struct Renderer {
    pub gl: glow::Context,
    world: glow::Program,
    sky: glow::Program,
    u_model: Option<glow::UniformLocation>,
    u_lamps: Option<glow::UniformLocation>,
    u_item: Option<glow::UniformLocation>,
    ubo: glow::Buffer,
    empty: glow::VertexArray,
    meshes: Vec<Gpu>,
    /// How many meshes the last frame drew.
    pub drawn: usize,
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
            let u_lamps = gl.get_uniform_location(world, "u_lamps");
            let u_item = gl.get_uniform_location(world, "u_item");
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
                u_lamps,
                u_item,
                ubo,
                empty,
                meshes: Vec::new(),
                drawn: 0,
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
            gl.enable_vertex_attrib_array(3);
            gl.vertex_attrib_pointer_f32(3, 4, glow::UNSIGNED_BYTE, true, stride, 28);
            gl.enable_vertex_attrib_array(4);
            gl.vertex_attrib_pointer_f32(4, 2, glow::UNSIGNED_BYTE, true, stride, 32);
            let ibo = gl.create_buffer()?;
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ibo));
            let idx: Vec<u8> = m.indices.iter().flat_map(|i| i.to_le_bytes()).collect();
            gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, &idx, glow::STATIC_DRAW);
            gl.bind_vertex_array(None);
            let at = |v: &crate::mesh::Vertex| Vec3::from(v.pos);
            let lo = m.vertices.iter().map(at).fold(Vec3::MAX, Vec3::min);
            let hi = m.vertices.iter().map(at).fold(Vec3::MIN, Vec3::max);
            self.meshes.push(Gpu {
                vao,
                count: m.indices.len() as i32,
                middle: 0.5 * (lo + hi),
                radius: 0.5 * (hi - lo).length(),
            });
        }
        Ok(MeshId(self.meshes.len() - 1))
    }

    /// Draws the frame into the framebuffer bound, over its viewport.
    /// Returns how many triangles that took, an eye.
    pub fn draw(&mut self, f: &Frame) -> usize {
        let vp: Vec<Mat4> = f.eyes.iter().map(|e| e.view_projection(NEAR)).collect();
        let mut triangles = 0;
        let mut drawn = 0;
        let eye = f.eyes[0].pose.position;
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
            for i in f.items {
                let mesh = &self.meshes[i.mesh.0];
                // Only the level stands still: its pieces' balls are the world's.
                let hidden = !in_view(&vp, mesh.middle, mesh.radius)
                    || mesh.middle.distance(eye) - mesh.radius > i.far;
                if i.lit.is_none() && hidden {
                    continue;
                }
                if let Some((at, from, to)) = i.ring {
                    let d = (at - eye).with_y(0.0).length();
                    if d < from || d >= to {
                        continue;
                    }
                }
                triangles += mesh.count as usize / 3;
                drawn += 1;
                gl.uniform_matrix_4_f32_slice(
                    self.u_model.as_ref(),
                    false,
                    &i.model.to_cols_array(),
                );
                let l = i.lit.unwrap_or(Lit {
                    lamps: Vec3::ZERO,
                    sky: 0.0,
                    sun: 0.0,
                });
                let moves = f32::from(u8::from(i.lit.is_some()));
                gl.uniform_4_f32(
                    self.u_lamps.as_ref(),
                    l.lamps.x,
                    l.lamps.y,
                    l.lamps.z,
                    l.sky,
                );
                gl.uniform_4_f32(self.u_item.as_ref(), l.sun, moves, i.below, f.door);
                gl.bind_vertex_array(Some(mesh.vao));
                gl.draw_elements(glow::TRIANGLES, mesh.count, glow::UNSIGNED_INT, 0);
            }
            gl.bind_vertex_array(None);
        }
        self.drawn = drawn;
        triangles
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
        l.zenith.extend(l.sky_light),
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

#[cfg(test)]
mod tests {
    use super::*;
    use pk_xr::view::{Fov, Pose};

    #[test]
    fn only_what_is_in_view_is_drawn() {
        let eye = Eye {
            pose: Pose::new(Vec3::Y, glam::Quat::IDENTITY),
            fov: Fov::symmetric(90f32.to_radians(), 1.0),
        };
        let vp = [eye.view_projection(NEAR)];
        assert!(in_view(&vp, Vec3::new(0.0, 1.0, -5.0), 1.0));
        assert!(!in_view(&vp, Vec3::new(0.0, 1.0, 5.0), 1.0));
        assert!(in_view(&vp, Vec3::new(0.0, 1.0, 5.0), 6.0), "round the eye");
        assert!(!in_view(&vp, Vec3::new(20.0, 1.0, -5.0), 2.0));
        assert!(in_view(&vp, Vec3::new(6.0, 1.0, -5.0), 2.0), "its edge");
    }
}
