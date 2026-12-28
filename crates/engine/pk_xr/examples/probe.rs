//! What the OpenXR runtime on this machine is and offers: its name, every
//! extension, the graphics a session can be made on, and, where an OpenGL
//! ES session on EGL is one of them, the eyes' sizes, the swapchain's
//! formats and the GL driver. The first thing to run on a headset or a
//! desktop this crate has not met:
//!
//! ```sh
//! cargo run -p pk_xr --example probe
//! XR_RUNTIME_JSON=/path/to/runtime.json cargo run -p pk_xr --example probe
//! ```

#[cfg(target_os = "linux")]
fn main() {
    use glow::HasContext as _;
    use pk_xr::headset::{AppInfo, Headset, graphics_offered};
    use pk_xr::openxr as xr;

    match std::env::var("XR_RUNTIME_JSON") {
        Ok(p) => println!("XR_RUNTIME_JSON: {p}"),
        Err(_) => println!("XR_RUNTIME_JSON: not set (the loader's active runtime)"),
    }
    // SAFETY: the system's OpenXR loader.
    let entry = match unsafe { xr::Entry::load(&()) } {
        Ok(e) => e,
        Err(e) => return println!("no OpenXR loader (libopenxr_loader.so.1): {e}"),
    };
    let have = match entry.enumerate_extensions() {
        Ok(h) => h,
        Err(e) => return println!("no runtime answers: {e}"),
    };
    let mut names: Vec<String> = have
        .names()
        .iter()
        .map(|n| {
            String::from_utf8_lossy(n)
                .trim_end_matches('\0')
                .to_string()
        })
        .collect();
    names.sort_unstable();
    println!("extensions ({}):", names.len());
    for n in &names {
        println!("  {n}");
    }
    println!("graphics: {}", graphics_offered(&have).join(" "));

    let info = AppInfo {
        name: "pk_xr probe",
        version: 1,
    };
    let (hs, gl) = match Headset::new(info) {
        Ok(x) => x,
        Err(e) => return println!("no session: {e}"),
    };
    println!("runtime: {}", hs.runtime);
    println!(
        "play area (stage space): {}",
        if hs.stage.is_some() { "yes" } else { "no" }
    );
    // SAFETY: queries on the context the headset made current.
    unsafe {
        println!("GL: {}", gl.get_parameter_string(glow::VERSION));
        println!("GL renderer: {}", gl.get_parameter_string(glow::RENDERER));
    }
    let mut multiview: Vec<&str> = gl
        .supported_extensions()
        .iter()
        .filter(|e| e.contains("multiview"))
        .map(String::as_str)
        .collect();
    multiview.sort_unstable();
    println!("GL multiview: {}", multiview.join(" "));
    // What a runtime whose compositor draws with Vulkan needs of the GL
    // driver to give a GL client its images (SteamVR on Linux asks for all
    // four): the extension listed, and its first function found.
    for (ext, f) in [
        ("GL_EXT_memory_object", "glCreateMemoryObjectsEXT"),
        ("GL_EXT_memory_object_fd", "glImportMemoryFdEXT"),
        ("GL_EXT_semaphore", "glGenSemaphoresEXT"),
        ("GL_EXT_semaphore_fd", "glImportSemaphoreFdEXT"),
    ] {
        println!(
            "GL sharing: {ext}: {}, {f}: {}",
            if gl.supported_extensions().contains(ext) {
                "listed"
            } else {
                "not listed"
            },
            if hs.proc(f).is_some() {
                "found"
            } else {
                "not found"
            },
        );
    }
    if let Ok(system) = hs.instance.system(xr::FormFactor::HEAD_MOUNTED_DISPLAY)
        && let Ok(views) = hs
            .instance
            .enumerate_view_configuration_views(system, xr::ViewConfigurationType::PRIMARY_STEREO)
    {
        for (i, v) in views.iter().enumerate() {
            println!(
                "eye {i}: {} × {} recommended, {} × {} at most, {} samples",
                v.recommended_image_rect_width,
                v.recommended_image_rect_height,
                v.max_image_rect_width,
                v.max_image_rect_height,
                v.recommended_swapchain_sample_count,
            );
        }
    }
    if let Ok(formats) = hs.session.enumerate_swapchain_formats() {
        let list: Vec<String> = formats.iter().map(|f| format!("{f:#x}")).collect();
        println!("swapchain formats: {}", list.join(" "));
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {
    println!("the probe is for Linux; on a headset's Android the game's own log says the same");
}
