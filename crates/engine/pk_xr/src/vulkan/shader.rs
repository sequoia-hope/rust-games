//! One GLSL source for GLES and for Vulkan: the start of a shader as
//! Vulkan wants it ([`header`], beside [`crate::gl::header`]), and SPIR-V
//! from it ([`spirv`]), compiled as the program starts by naga, which is
//! Rust and already in every build here that has wgpu.
//!
//! What a source shared with GLES 3.0 has to mind:
//!
//! - The uniform block says where it is: `FRAME_LAYOUT uniform Frame {…}`,
//!   with `FRAME_LAYOUT` the game's own macro (`layout(std140)` on GLES,
//!   `layout(std140, set = 0, binding = 0)` here).
//! - Loose uniforms (`uniform mat4 u_model;`) do not exist here: they are
//!   the members of one `layout(push_constant) uniform` block, under
//!   `#ifdef VULKAN`.
//! - What goes from the vertex stage to the fragment stage has a place:
//!   `VARYING(0) out vec3 v_world;` (`layout(location = 0)` here, nothing
//!   on GLES 3.0, which has no such layout).
//! - `VIEW` is the vertex stage's alone, and the default precisions
//!   (`precision highp float;`) are GLES's own lines, not the source's.
//! - Clip space is Vulkan's (y down, depth 0 to 1) by the matrices the
//!   game gives ([`clip`]), not by the shader.

use naga::back::spv;
use naga::valid::{Capabilities, ValidationFlags, Validator};

/// Where the view's index comes in, as the source sees it: a vertex input
/// that [`spirv`] makes the built-in (naga's GLSL has no `gl_ViewIndex`).
const VIEW_LOCATION: u32 = 15;

/// The start of a shader drawn into both eyes at once, for [`spirv`]. As
/// [`crate::gl::header`]'s: `VIEWS` is 2 and, in the vertex stage, `VIEW`
/// is the eye being drawn. `VULKAN` is defined, `VARYING(n)` is a
/// location, `gl_VertexID` reads as what it is here, and GLES's
/// `highp`, `mediump` and `lowp` read as nothing (naga's GLSL knows them
/// in some places only), so a default `precision highp float;` stays out
/// of what follows this.
pub fn header(vertex: bool) -> String {
    let mut s = String::from(
        "#version 450\n#define VULKAN 1\n#define VIEWS 2\n\
         #define VARYING(n) layout(location = n)\n\
         #define highp\n#define mediump\n#define lowp\n",
    );
    if vertex {
        s += &format!(
            "layout(location = {VIEW_LOCATION}) in uint pk_view;\n\
             #define VIEW int(pk_view)\n#define gl_VertexID int(gl_VertexIndex)\n"
        );
    }
    s
}

/// GL's clip space to Vulkan's, to multiply a projection by on the left:
/// y down, and depth from 0 to 1 where GL's runs from -1. The picture is
/// then the same way up as GL's, so a triangle that is counter-clockwise
/// to the eye is `COUNTER_CLOCKWISE` to Vulkan too.
pub fn clip() -> glam::Mat4 {
    glam::Mat4::from_cols_array(&[
        1.0, 0.0, 0.0, 0.0, //
        0.0, -1.0, 0.0, 0.0, //
        0.0, 0.0, 0.5, 0.0, //
        0.0, 0.0, 0.5, 1.0,
    ])
}

/// SPIR-V for one stage from GLSL that starts with [`header`]. `name` is
/// for the error.
pub fn spirv(name: &str, vertex: bool, source: &str) -> Result<Vec<u32>, String> {
    let stage = if vertex {
        naga::ShaderStage::Vertex
    } else {
        naga::ShaderStage::Fragment
    };
    let what = if vertex { "vertex" } else { "fragment" };
    let mut module = naga::front::glsl::Frontend::default()
        .parse(&naga::front::glsl::Options::from(stage), source)
        .map_err(|e| format!("{name} ({what}): {}", e.emit_to_string(source)))?;
    for point in &mut module.entry_points {
        for a in &mut point.function.arguments {
            if matches!(a.binding, Some(naga::Binding::Location { location, .. }) if location == VIEW_LOCATION)
            {
                a.binding = Some(naga::Binding::BuiltIn(naga::BuiltIn::ViewIndex));
            }
        }
    }
    let info = Validator::new(
        ValidationFlags::all(),
        Capabilities::MULTIVIEW | Capabilities::IMMEDIATES,
    )
    .validate(&module)
    .map_err(|e| format!("{name} ({what}): {}", e.emit_to_string(source)))?;
    let options = spv::Options {
        // Vulkan 1.0's, which every driver reads.
        lang_version: (1, 0),
        // The coordinates are the caller's ([`clip`]).
        flags: spv::WriterFlags::empty(),
        ..Default::default()
    };
    let pipeline = spv::PipelineOptions {
        shader_stage: stage,
        entry_point: "main".into(),
    };
    spv::write_vec(&module, &info, &options, Some(&pipeline))
        .map_err(|e| format!("{name} ({what}): {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLOCKS: &str = "
        layout(std140, set = 0, binding = 0) uniform Frame { highp mat4 u_vp[2]; highp vec4 u_eye[2]; };
        layout(push_constant) uniform Item { highp mat4 u_model; highp vec3 u_color; highp float u_keep; };
    ";

    /// The words of every instruction with this opcode.
    fn instructions(words: &[u32], opcode: u32) -> Vec<&[u32]> {
        let mut found = Vec::new();
        let mut at = 5;
        while at < words.len() {
            let n = (words[at] >> 16) as usize;
            if words[at] & 0xffff == opcode {
                found.push(&words[at..at + n]);
            }
            at += n.max(1);
        }
        found
    }

    #[test]
    fn a_shared_source_becomes_spirv_with_the_view_built_in() {
        let vertex = format!(
            "{}{BLOCKS}
            layout(location = 0) in vec3 a_pos;
            VARYING(0) out vec3 v_world;
            VARYING(1) flat out int v_look;
            void main() {{
                vec4 w = u_model * vec4(a_pos, 1.0);
                v_world = w.xyz - u_eye[VIEW].xyz;
                v_look = gl_VertexID & 3;
                gl_Position = u_vp[VIEW] * w;
            }}",
            header(true)
        );
        let words = spirv("test", true, &vertex).unwrap();
        assert_eq!(words[0], 0x0723_0203);
        // OpDecorate … BuiltIn ViewIndex (4440), and no input left at the
        // view's stand-in location.
        let decorations = instructions(&words, 71);
        assert!(decorations.iter().any(|d| d[2] == 11 && d[3] == 4440));
        assert!(
            !decorations
                .iter()
                .any(|d| d[2] == 30 && d[3] == VIEW_LOCATION)
        );
        let fragment = format!(
            "{}{BLOCKS}
            VARYING(0) in vec3 v_world;
            VARYING(1) flat in int v_look;
            layout(location = 0) out vec4 o_color;
            void main() {{ o_color = vec4(u_color * v_world, u_keep + float(v_look)); }}",
            header(false)
        );
        spirv("test", false, &fragment).unwrap();
    }

    #[test]
    fn a_mistake_is_named() {
        let bad = format!("{}void main() {{ gl_Position = nothing; }}", header(true));
        let e = spirv("sky", true, &bad).unwrap_err();
        assert!(e.starts_with("sky (vertex)"), "{e}");
    }

    #[test]
    fn clip_turns_gl_depth_into_vulkans() {
        let near = clip() * glam::Vec4::new(0.3, 0.5, -1.0, 1.0);
        let far = clip() * glam::Vec4::new(0.3, 0.5, 1.0, 1.0);
        assert_eq!((near.y, near.z, far.z), (-0.5, 0.0, 1.0));
    }
}
