//! A GLES context with no window, and an offscreen picture to draw into:
//! the headset's renderer on a Linux desktop, to look at without a headset.
//! NVIDIA's EGL has devices, Mesa's the surfaceless platform; either works.

use glow::HasContext as _;
use khronos_egl as egl;

/// EGL 1.4 is enough to load: what 1.5 adds is used where it is there.
pub(crate) type Egl = egl::DynamicInstance<egl::EGL1_4>;

/// The context, current on the thread that made it, and the EGL library it
/// came from (keep it as long as the context).
pub struct Headless {
    pub gl: glow::Context,
    _egl: Egl,
}

/// A GLES 3 context (3.2 where it can be asked for) with no window, current
/// on the thread that made it, and what it was made of: for a picture ([`Headless`]) or, on Linux, for a
/// headset's session.
pub(crate) struct Surfaceless {
    pub egl: Egl,
    pub display: egl::Display,
    pub config: egl::Config,
    pub context: egl::Context,
}

impl Surfaceless {
    pub fn new() -> Result<Surfaceless, String> {
        let err = |e: egl::Error| format!("EGL: {e}");
        // SAFETY: the system's EGL library, loaded once.
        let e = unsafe { Egl::load_required() }.map_err(|e| format!("EGL: {e}"))?;
        const PLATFORM_SURFACELESS: egl::Enum = 0x31DD;
        const PLATFORM_DEVICE: egl::Enum = 0x313F;
        type Query = unsafe extern "system" fn(i32, *mut *mut std::ffi::c_void, *mut i32) -> u32;
        // A display that is no window system's is EGL 1.5's to give: one of
        // NVIDIA's devices, or Mesa's surfaceless platform.
        let modern = e.upcast::<egl::EGL1_5>();
        let platform = modern.and_then(|e5| {
            let device = e5.get_proc_address("eglQueryDevicesEXT").and_then(|f| {
                // SAFETY: the function's type is the extension's.
                let f: Query = unsafe { std::mem::transmute(f) };
                let (mut d, mut n) = ([std::ptr::null_mut(); 1], 0);
                // SAFETY: room for one device, as said.
                (unsafe { f(1, d.as_mut_ptr(), &mut n) } != 0 && n > 0).then_some(d[0])
            });
            device
                .and_then(|d| {
                    // SAFETY: the display is this device's.
                    unsafe { e5.get_platform_display(PLATFORM_DEVICE, d, &[egl::ATTRIB_NONE]) }.ok()
                })
                .or_else(|| {
                    // SAFETY: the surfaceless platform takes no native display.
                    unsafe {
                        e5.get_platform_display(
                            PLATFORM_SURFACELESS,
                            std::ptr::null_mut(),
                            &[egl::ATTRIB_NONE],
                        )
                    }
                    .ok()
                })
        });
        // An EGL 1.4 library (libhybris's, in front of an Android driver)
        // has its default display only.
        let display = platform
            // SAFETY: the default display needs no native handle.
            .or_else(|| unsafe { e.get_display(egl::DEFAULT_DISPLAY) })
            .ok_or("no EGL display")?;
        e.initialize(display).map_err(err)?;
        e.bind_api(egl::OPENGL_ES_API).map_err(err)?;
        let config = e
            .choose_first_config(
                display,
                &[
                    egl::SURFACE_TYPE,
                    egl::PBUFFER_BIT,
                    egl::RENDERABLE_TYPE,
                    egl::OPENGL_ES3_BIT,
                    egl::NONE,
                ],
            )
            .map_err(err)?
            .ok_or("no EGL config")?;
        // GLES 3.2 where a minor version can be asked for (1.5); else 3,
        // which a driver answers with the newest it has.
        let version: &[egl::Int] = if modern.is_some() {
            &[
                egl::CONTEXT_MAJOR_VERSION,
                3,
                egl::CONTEXT_MINOR_VERSION,
                2,
                egl::NONE,
            ]
        } else {
            &[egl::CONTEXT_CLIENT_VERSION, 3, egl::NONE]
        };
        let context = e
            .create_context(display, config, None, version)
            .map_err(err)?;
        // No surface where the driver does without one; else a pbuffer
        // nothing is drawn to.
        if e.make_current(display, None, None, Some(context)).is_err() {
            let tiny = [egl::WIDTH, 16, egl::HEIGHT, 16, egl::NONE];
            let surface = e
                .create_pbuffer_surface(display, config, &tiny)
                .map_err(err)?;
            e.make_current(display, Some(surface), Some(surface), Some(context))
                .map_err(err)?;
        }
        Ok(Surfaceless {
            egl: e,
            display,
            config,
            context,
        })
    }

    /// The context's functions, for `glow`.
    pub fn gl(&self) -> glow::Context {
        // SAFETY: the context is current; the loader is its own.
        unsafe {
            glow::Context::from_loader_function(|n| {
                self.egl
                    .get_proc_address(n)
                    .map_or(std::ptr::null(), |f| f as *const _)
            })
        }
    }
}

impl Headless {
    /// A surfaceless GLES 3.2 context, current on this thread.
    pub fn new() -> Result<Headless, String> {
        let s = Surfaceless::new()?;
        Ok(Headless {
            gl: s.gl(),
            _egl: s.egl,
        })
    }
}

/// An sRGB picture `w` by `h`, drawn at 4× MSAA and resolved to be read.
pub struct Picture {
    pub w: i32,
    pub h: i32,
    multisampled: glow::Framebuffer,
    resolved: glow::Framebuffer,
}

impl Picture {
    /// # Safety
    /// `gl`'s context is current.
    pub unsafe fn new(gl: &glow::Context, w: i32, h: i32) -> Result<Picture, String> {
        unsafe {
            let target = |samples: i32, format: u32| -> Result<glow::Renderbuffer, String> {
                let b = gl.create_renderbuffer()?;
                gl.bind_renderbuffer(glow::RENDERBUFFER, Some(b));
                gl.renderbuffer_storage_multisample(glow::RENDERBUFFER, samples, format, w, h);
                Ok(b)
            };
            let make = |samples: i32| -> Result<glow::Framebuffer, String> {
                let f = gl.create_framebuffer()?;
                let c = target(samples, glow::SRGB8_ALPHA8)?;
                let d = target(samples, glow::DEPTH_COMPONENT24)?;
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(f));
                for (at, b) in [(glow::COLOR_ATTACHMENT0, c), (glow::DEPTH_ATTACHMENT, d)] {
                    gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, at, glow::RENDERBUFFER, Some(b));
                }
                let s = gl.check_framebuffer_status(glow::FRAMEBUFFER);
                if s != glow::FRAMEBUFFER_COMPLETE {
                    return Err(format!("the picture's framebuffer is incomplete: 0x{s:x}"));
                }
                Ok(f)
            };
            Ok(Picture {
                w,
                h,
                multisampled: make(4)?,
                resolved: make(0)?,
            })
        }
    }

    /// Makes the picture what is drawn into, the whole of it.
    ///
    /// # Safety
    /// As [`Picture::new`].
    pub unsafe fn bind(&self, gl: &glow::Context) {
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.multisampled));
            gl.viewport(0, 0, self.w, self.h);
        }
    }

    /// What was drawn: RGBA, sRGB, the top row first.
    ///
    /// # Safety
    /// As [`Picture::new`].
    pub unsafe fn read(&self, gl: &glow::Context) -> Result<Vec<u8>, String> {
        let (w, h) = (self.w, self.h);
        let px = unsafe {
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(self.multisampled));
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(self.resolved));
            gl.blit_framebuffer(
                0,
                0,
                w,
                h,
                0,
                0,
                w,
                h,
                glow::COLOR_BUFFER_BIT,
                glow::NEAREST,
            );
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.resolved));
            let mut px = vec![0u8; (w * h * 4) as usize];
            gl.read_pixels(
                0,
                0,
                w,
                h,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut px)),
            );
            let e = gl.get_error();
            if e != glow::NO_ERROR {
                return Err(format!("GL error 0x{e:x}"));
            }
            px
        };
        let row = (w * 4) as usize;
        Ok(px.chunks(row).rev().flatten().copied().collect())
    }
}

/// Writes RGBA pixels, the top row first, as a PNG.
pub fn save_png(path: &std::path::Path, w: u32, h: u32, rgba: &[u8]) -> Result<(), String> {
    let say = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let f = std::fs::File::create(path).map_err(|e| say(&e))?;
    let mut e = png::Encoder::new(std::io::BufWriter::new(f), w, h);
    e.set_color(png::ColorType::Rgba);
    e.write_header()
        .and_then(|mut w| w.write_image_data(rgba))
        .map_err(|e| say(&e))
}
