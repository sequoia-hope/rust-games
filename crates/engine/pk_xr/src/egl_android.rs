//! Android's EGL, as much of it as a headset's context needs: eight
//! functions, found by name in `libEGL.so`.
//!
//! Not through a binding that wants every function of an EGL version to be
//! there: an Android that is not Android's own (a compatibility layer
//! running an APK on Linux) may leave out the ones no app calls, and one
//! such has no `eglCopyBuffers` (met 2026-12-27).

use std::ffi::{CStr, CString, c_char, c_void};

use khronos_egl as egl;

type Display = *mut c_void;
type Config = *mut c_void;
type Context = *mut c_void;
type Surface = *mut c_void;

/// A handle of EGL's, as the runtime's session wants it.
#[derive(Clone, Copy)]
pub(crate) struct Handle(*mut c_void);

impl Handle {
    pub fn as_ptr(self) -> *mut c_void {
        self.0
    }
}

/// The library, for the functions of the GL extensions `glow` has no name
/// for.
pub(crate) struct Egl {
    get_proc_address: unsafe extern "C" fn(*const c_char) -> *const c_void,
}

impl Egl {
    pub fn get_proc_address(&self, name: &str) -> Option<extern "system" fn()> {
        let name = CString::new(name).ok()?;
        // SAFETY: a C string; the answer is null or a function.
        let f = unsafe { (self.get_proc_address)(name.as_ptr()) };
        // SAFETY: a function pointer of the library's, not null.
        (!f.is_null())
            .then(|| unsafe { std::mem::transmute::<*const c_void, extern "system" fn()>(f) })
    }
}

/// `name` in `lib`, as a function of type `F`.
///
/// # Safety
/// `F` is the function's type.
unsafe fn sym<F: Copy>(lib: *mut c_void, name: &CStr) -> Result<F, String> {
    // SAFETY: a library's handle and a C string.
    let p = unsafe { libc::dlsym(lib, name.as_ptr()) };
    if p.is_null() {
        return Err(format!("libEGL.so has no {}", name.to_string_lossy()));
    }
    // SAFETY: the caller's word on the type; a function pointer is a
    // pointer's size.
    Ok(unsafe { std::mem::transmute_copy::<*mut c_void, F>(&p) })
}

/// A GLES 3 context, current on this thread, with a pbuffer nothing is
/// drawn to (the eyes are the swapchain's): the library, and the display,
/// the config and the context.
pub(crate) fn context() -> Result<(Egl, Handle, Handle, Handle), String> {
    type GetDisplay = unsafe extern "C" fn(*mut c_void) -> Display;
    type Initialize = unsafe extern "C" fn(Display, *mut i32, *mut i32) -> u32;
    type ChooseConfig =
        unsafe extern "C" fn(Display, *const i32, *mut Config, i32, *mut i32) -> u32;
    type CreateContext = unsafe extern "C" fn(Display, Config, Context, *const i32) -> Context;
    type CreatePbuffer = unsafe extern "C" fn(Display, Config, *const i32) -> Surface;
    type MakeCurrent = unsafe extern "C" fn(Display, Surface, Surface, Context) -> u32;
    type GetError = unsafe extern "C" fn() -> i32;
    type GetProcAddress = unsafe extern "C" fn(*const c_char) -> *const c_void;

    // SAFETY: the system's EGL library, kept for the process's life; each
    // function has its name's signature, and every list ends in EGL_NONE.
    unsafe {
        let lib = libc::dlopen(c"libEGL.so".as_ptr(), libc::RTLD_NOW | libc::RTLD_GLOBAL);
        if lib.is_null() {
            return Err("EGL: libEGL.so won't load".into());
        }
        let get_display: GetDisplay = sym(lib, c"eglGetDisplay")?;
        let initialize: Initialize = sym(lib, c"eglInitialize")?;
        let choose_config: ChooseConfig = sym(lib, c"eglChooseConfig")?;
        let create_context: CreateContext = sym(lib, c"eglCreateContext")?;
        let create_pbuffer: CreatePbuffer = sym(lib, c"eglCreatePbufferSurface")?;
        let make_current: MakeCurrent = sym(lib, c"eglMakeCurrent")?;
        let get_error: GetError = sym(lib, c"eglGetError")?;
        let get_proc_address: GetProcAddress = sym(lib, c"eglGetProcAddress")?;
        let failed = |what: &str| format!("{what}: EGL error 0x{:x}", get_error());

        // EGL_DEFAULT_DISPLAY is null.
        let display = get_display(std::ptr::null_mut());
        if display.is_null() {
            return Err("no EGL display".into());
        }
        if initialize(display, std::ptr::null_mut(), std::ptr::null_mut()) == 0 {
            return Err(failed("eglInitialize"));
        }
        let want = [
            egl::SURFACE_TYPE,
            egl::PBUFFER_BIT,
            egl::RENDERABLE_TYPE,
            egl::OPENGL_ES3_BIT,
            egl::RED_SIZE,
            8,
            egl::GREEN_SIZE,
            8,
            egl::BLUE_SIZE,
            8,
            egl::ALPHA_SIZE,
            8,
            egl::DEPTH_SIZE,
            0,
            egl::SAMPLES,
            0,
            egl::NONE,
        ];
        let (mut config, mut n) = (std::ptr::null_mut(), 0);
        if choose_config(display, want.as_ptr(), &mut config, 1, &mut n) == 0 {
            return Err(failed("eglChooseConfig"));
        }
        if n < 1 || config.is_null() {
            return Err("no EGL config".into());
        }
        let version = [egl::CONTEXT_CLIENT_VERSION, 3, egl::NONE];
        // EGL_NO_CONTEXT is null: nothing is shared.
        let context = create_context(display, config, std::ptr::null_mut(), version.as_ptr());
        if context.is_null() {
            return Err(failed("eglCreateContext"));
        }
        let tiny = [egl::WIDTH, 16, egl::HEIGHT, 16, egl::NONE];
        let surface = create_pbuffer(display, config, tiny.as_ptr());
        if surface.is_null() {
            return Err(failed("eglCreatePbufferSurface"));
        }
        if make_current(display, surface, surface, context) == 0 {
            return Err(failed("eglMakeCurrent"));
        }
        Ok((
            Egl { get_proc_address },
            Handle(display),
            Handle(config),
            Handle(context),
        ))
    }
}
