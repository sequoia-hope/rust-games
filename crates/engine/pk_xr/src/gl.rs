//! GLES helpers: one GLSL source for a single view (a desktop picture) or
//! both eyes at once (multiview), and a program compiled from it.

use glow::HasContext as _;

/// The start of a GLSL ES 3.0 shader drawn into `views` views (1 or 2). With
/// two, the vertex stage is `GL_OVR_multiview2`'s; in either, `VIEW` is the
/// view being drawn (0 with one) and `VIEWS` how many there are, so one
/// source serves both: `u_view_proj[VIEW]`.
pub fn header(views: u32, vertex: bool) -> String {
    let mut s = String::from("#version 300 es\n");
    if views == 2 {
        s += "#extension GL_OVR_multiview2 : require\n";
        if vertex {
            s += "layout(num_views = 2) in;\n";
        }
        s += "#define VIEWS 2\n#define VIEW int(gl_ViewID_OVR)\n";
    } else {
        s += "#define VIEWS 1\n#define VIEW 0\n";
    }
    s
}

/// A linked program from a vertex and a fragment source (each with its
/// [`header`] already on). `name` is for the error.
///
/// # Safety
/// `gl`'s context is current on this thread.
pub unsafe fn program(
    gl: &glow::Context,
    name: &str,
    vertex: &str,
    fragment: &str,
) -> Result<glow::Program, String> {
    unsafe {
        let id = gl.create_program()?;
        let mut made = Vec::new();
        for (ty, src, stage) in [
            (glow::VERTEX_SHADER, vertex, "vertex"),
            (glow::FRAGMENT_SHADER, fragment, "fragment"),
        ] {
            let sh = gl.create_shader(ty)?;
            gl.shader_source(sh, src);
            gl.compile_shader(sh);
            if !gl.get_shader_compile_status(sh) {
                return Err(format!("{name} ({stage}): {}", gl.get_shader_info_log(sh)));
            }
            gl.attach_shader(id, sh);
            made.push(sh);
        }
        gl.link_program(id);
        if !gl.get_program_link_status(id) {
            return Err(format!("{name}: {}", gl.get_program_info_log(id)));
        }
        for sh in made {
            gl.detach_shader(id, sh);
            gl.delete_shader(sh);
        }
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_header_says_how_many_views() {
        let two = header(2, true);
        assert!(two.starts_with("#version 300 es\n"));
        assert!(two.contains("GL_OVR_multiview2") && two.contains("num_views = 2"));
        assert!(!header(2, false).contains("num_views"));
        let one = header(1, true);
        assert!(!one.contains("multiview") && one.contains("#define VIEW 0"));
    }
}
