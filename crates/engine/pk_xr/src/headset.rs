//! The headset: its OpenXR runtime, the EGL context, the session and its
//! frame loop, the eyes' swapchain with its multisampled multiview
//! framebuffers, and the Touch controllers. On Android, and on Linux (a
//! desktop's runtime, SteamOS in a headset): what differs is where the
//! runtime comes from, the EGL context and the session's binding to it
//! ([`Headset::new`]); the rest is the same.
//!
//! A frame, in a game's loop:
//!
//! ```ignore
//! if !hs.poll()? { return Ok(()) }                // the runtime's events
//! if !hs.running { sleep; continue }
//! let state = hs.begin_frame()?;
//! let t = state.predicted_display_time;
//! let touch = hs.touch(t, Space::Stage);                 // the controllers
//! // ... the game's update ...
//! if state.should_render {
//!     let (views, eyes_now) = hs.locate(t, Space::Stage)?;
//!     let fbo = eyes.acquire()?;                  // both eyes, one draw
//!     // ... draw with `eyes_now` into `fbo` ...
//!     eyes.release()?;
//!     hs.end_frame(t, Space::Stage, Some((&eyes, &views)))?;
//! } else {
//!     hs.end_frame(t, Space::Stage, None)?;
//! }
//! ```

use glam::{Quat, Vec2, Vec3};
#[cfg(target_os = "linux")]
use khronos_egl as egl;
use openxr as xr;

use crate::note;
#[cfg(target_os = "android")]
pub use crate::runtime::{Activity, Loader, prefer_loader, runtime_found};
#[cfg(target_os = "android")]
use crate::runtime::{Platform, load, proc_addr};
use crate::touch::{Hand, Touch, button};
use crate::view::{Eye, Fov, Pose};

/// The GLES context a session is made on, current on this thread.
#[cfg(target_os = "linux")]
pub(crate) struct Gles {
    egl: crate::headless::Egl,
    display: egl::Display,
    config: egl::Config,
    context: egl::Context,
}

/// The GLES context a session is made on, current on this thread.
#[cfg(target_os = "android")]
pub(crate) struct Gles {
    egl: crate::egl_android::Egl,
    display: crate::egl_android::Handle,
    config: crate::egl_android::Handle,
    context: crate::egl_android::Handle,
}

/// On Linux the context is put away when the headset goes (after the
/// session, which is made on it): a driver that finds it still current as
/// the process exits can crash in its own exit handler (NVIDIA's EGL,
/// 580). On Android the process ends with the activity.
#[cfg(target_os = "linux")]
impl Drop for Gles {
    fn drop(&mut self) {
        let _ = self.egl.make_current(self.display, None, None, None);
        let _ = self.egl.destroy_context(self.display, self.context);
        let _ = self.egl.terminate(self.display);
    }
}

/// Which of the headset's spaces poses are given in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Space {
    /// Seated: its origin where the head was at the start (or the last
    /// recentre), its height unknown.
    Local,
    /// The play area: its origin on the floor at the area's middle. Where
    /// the runtime has none, [`Space::Local`] stands in.
    Stage,
}

/// The app's name as the runtime is told it.
#[derive(Clone, Copy, Debug)]
pub struct AppInfo {
    pub name: &'static str,
    pub version: u32,
}

/// The controllers' actions.
struct Controls {
    set: xr::ActionSet,
    stick: [xr::Action<xr::Vector2f>; 2],
    trigger: [xr::Action<f32>; 2],
    squeeze: [xr::Action<f32>; 2],
    buttons: Vec<(u32, xr::Action<bool>)>,
    haptic: [xr::Action<xr::Haptic>; 2],
    /// The hands' pose actions. Kept, though only their spaces are read:
    /// a handle let go is destroyed, and SteamVR then no longer locates
    /// the space made from it (OpenXR says it should; a Quest's runtime
    /// and Monado do).
    hand: [xr::Action<xr::Posef>; 2],
    grip: [xr::Space; 2],
}

/// What a session is made on, kept as long as it.
pub(crate) enum Backing {
    Gles(Box<Gles>),
    /// Held, not used: the device must outlive the session.
    #[cfg(target_os = "linux")]
    Vulkan {
        _device: std::sync::Arc<crate::vulkan::Gpu>,
    },
}

/// The graphics a runtime's instance is asked for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Api {
    Gles,
    #[cfg(target_os = "linux")]
    Vulkan,
}

/// A runtime's instance and what it said of itself.
pub(crate) struct Runtime {
    pub instance: xr::Instance,
    pub system: xr::SystemId,
    pub extensions: Vec<String>,
    pub name: String,
}

/// The headset, its session drawn with `G`: OpenGL ES where nothing is
/// said ([`Headset::new`]), or Vulkan (`Headset::vulkan`, in
/// [`crate::vulkan`]). All but the making and the eyes is the same.
pub struct Headset<G: xr::Graphics = xr::OpenGlEs> {
    /// The passthrough feature and its layer, once started (dropped before
    /// the session).
    passthrough: Option<(xr::Passthrough, xr::PassthroughLayerFB)>,
    /// Whether the layer is shown under the eyes now.
    passthrough_on: bool,
    /// Every extension the runtime offers, by name (`XR_FB_passthrough`…):
    /// what this headset can do, for a game to log or test.
    pub extensions: Vec<String>,
    /// The runtime's own name and version ("Oculus 60.0.0", "SteamVR/OpenXR
    /// 2.19.3", "Monado(XRT) 25.0.0").
    pub runtime: String,
    pub instance: xr::Instance,
    pub session: xr::Session<G>,
    pub waiter: xr::FrameWaiter,
    pub stream: xr::FrameStream<G>,
    /// Seated space: its origin where the head was at the start (or the
    /// last recentre), its height unknown.
    pub local: xr::Space,
    /// The play area's space, its origin on the floor at the area's middle,
    /// where the runtime has one (the Quest does, once Guardian is set up).
    pub stage: Option<xr::Space>,
    /// Between the runtime's READY and STOPPING: frames are wanted.
    pub running: bool,
    /// The app has the controllers (not under the system's menu).
    pub focused: bool,
    controls: Controls,
    events: xr::EventDataBuffer,
    /// The last field: dropped after the session made on it.
    backing: Backing,
}

pub(crate) fn e<T, E: std::fmt::Display>(what: &str, r: Result<T, E>) -> Result<T, String> {
    r.map_err(|e| format!("{what}: {e}"))
}

/// The graphics a runtime offers a session, by extension name: what to
/// say when it is not the one asked for.
pub fn graphics_offered(have: &xr::ExtensionSet) -> Vec<&'static str> {
    [
        (have.khr_opengl_es_enable, "XR_KHR_opengl_es_enable"),
        (have.mndx_egl_enable, "XR_MNDX_egl_enable"),
        (have.khr_opengl_enable, "XR_KHR_opengl_enable"),
        (have.khr_vulkan_enable, "XR_KHR_vulkan_enable"),
        (have.khr_vulkan_enable2, "XR_KHR_vulkan_enable2"),
    ]
    .into_iter()
    .filter_map(|(on, name)| on.then_some(name))
    .collect()
}

/// A pose from the runtime's.
/// A space as the runtime wrote it, flags and all.
struct Located {
    flags: xr::SpaceLocationFlags,
    pose: xr::Posef,
}

impl Located {
    fn turned(&self) -> bool {
        let q = self.pose.orientation;
        let n = q.x * q.x + q.y * q.y + q.z * q.z + q.w * q.w;
        self.flags
            .contains(xr::SpaceLocationFlags::ORIENTATION_VALID)
            && (n - 1.0).abs() < 0.1
    }

    /// The runtime vouches for the position.
    fn placed(&self) -> bool {
        self.flags.contains(xr::SpaceLocationFlags::POSITION_VALID)
    }

    /// It wrote a position all the same: finite, and not the zeros it
    /// was handed.
    fn wrote_a_place(&self) -> bool {
        let p = self.pose.position;
        [p.x, p.y, p.z].iter().all(|v| v.is_finite()) && (p.x != 0.0 || p.y != 0.0 || p.z != 0.0)
    }

    /// The pose a hand is held at, if this is enough for one.
    fn held(&self) -> Option<Pose> {
        (self.turned() && (self.placed() || self.wrote_a_place())).then(|| pose(self.pose))
    }

    /// In words, for [`Headset::input_report`].
    fn place(&self) -> &'static str {
        match (self.placed(), self.turned()) {
            (true, true) => "located",
            (false, true) if self.wrote_a_place() => "located (the position not vouched for)",
            (false, true) => "turned but not placed",
            (true, false) => "placed but not turned",
            (false, false) => "not located",
        }
    }
}

pub fn pose(p: xr::Posef) -> Pose {
    let (o, q) = (p.position, p.orientation);
    Pose::new(
        Vec3::new(o.x, o.y, o.z),
        Quat::from_xyzw(q.x, q.y, q.z, q.w).normalize(),
    )
}

/// A frustum from the runtime's.
pub fn fov(f: xr::Fovf) -> Fov {
    Fov {
        left: f.angle_left,
        right: f.angle_right,
        up: f.angle_up,
        down: f.angle_down,
    }
}

/// Android's EGL, and a context with a pbuffer nothing is drawn to: the
/// eyes are the swapchain's.
#[cfg(target_os = "android")]
fn gles() -> Result<Gles, String> {
    let (egl, display, config, context) = crate::egl_android::context()?;
    Ok(Gles {
        egl,
        display,
        config,
        context,
    })
}

/// A context with no surface at all, as the picture tools make it
/// ([`crate::headless`]): no window system is asked for one.
#[cfg(target_os = "linux")]
fn gles() -> Result<Gles, String> {
    let s = crate::headless::Surfaceless::new()?;
    Ok(Gles {
        egl: s.egl,
        display: s.display,
        config: s.config,
        context: s.context,
    })
}

/// The session, on Android's EGL.
///
/// # Safety
/// `g`'s context is current on this thread and outlives the session.
#[cfg(target_os = "android")]
unsafe fn session(
    instance: &xr::Instance,
    system: xr::SystemId,
    g: &Gles,
) -> Result<
    (
        xr::Session<xr::OpenGlEs>,
        xr::FrameWaiter,
        xr::FrameStream<xr::OpenGlEs>,
    ),
    String,
> {
    e("xrCreateSession", unsafe {
        instance.create_session::<xr::OpenGlEs>(
            system,
            &xr::opengles::SessionCreateInfo::Android {
                display: g.display.as_ptr(),
                config: g.config.as_ptr(),
                context: g.context.as_ptr(),
            },
        )
    })
}

/// The session, on an EGL context through `XR_MNDX_egl_enable`: the one
/// way OpenXR has to an OpenGL ES session off Android. The `openxr` crate
/// has no name for it (0.22), so the call is made by hand.
///
/// # Safety
/// `g`'s context is current on this thread and outlives the session.
#[cfg(target_os = "linux")]
unsafe fn session(
    instance: &xr::Instance,
    system: xr::SystemId,
    g: &Gles,
) -> Result<
    (
        xr::Session<xr::OpenGlEs>,
        xr::FrameWaiter,
        xr::FrameStream<xr::OpenGlEs>,
    ),
    String,
> {
    use xr::sys::{self, Handle as _};
    // The runtime asks EGL for its functions through the library's own
    // `eglGetProcAddress`, kept loaded for the process's life.
    let get_proc_address = unsafe {
        let lib = e("libEGL.so.1", libloading::Library::new("libEGL.so.1"))?;
        let f: sys::platform::EglGetProcAddressMNDX = *e(
            "eglGetProcAddress",
            lib.get::<sys::platform::EglGetProcAddressMNDX>(b"eglGetProcAddress\0"),
        )?;
        std::mem::forget(lib);
        f
    };
    let binding = sys::GraphicsBindingEGLMNDX {
        ty: sys::GraphicsBindingEGLMNDX::TYPE,
        next: std::ptr::null(),
        get_proc_address: Some(get_proc_address),
        display: g.display.as_ptr(),
        config: g.config.as_ptr(),
        context: g.context.as_ptr(),
    };
    let info = sys::SessionCreateInfo {
        ty: sys::SessionCreateInfo::TYPE,
        next: &binding as *const _ as *const _,
        create_flags: Default::default(),
        system_id: system,
    };
    let mut raw = sys::Session::NULL;
    // SAFETY: the structures are whole and outlive the call; the handle is
    // the new session's only owner.
    unsafe {
        let r = (instance.fp().create_session)(instance.as_raw(), &info, &mut raw);
        if r.into_raw() < 0 {
            return Err(format!("xrCreateSession: {r:?}"));
        }
        Ok(xr::Session::from_raw(instance.clone(), raw, Box::new(())))
    }
}

impl Headset<xr::OpenGlEs> {
    /// The runtime, a GLES 3 context for it (current on this thread from
    /// here on), a session, its spaces and the controllers.
    ///
    /// # Safety
    /// `a` is the running activity, and this thread is attached to its VM.
    #[cfg(target_os = "android")]
    pub unsafe fn new(a: Activity, app: AppInfo) -> Result<(Headset, glow::Context), String> {
        let g = gles()?;
        let entry = unsafe {
            load(a)?;
            e(
                "the runtime's entry points",
                xr::Entry::from_get_instance_proc_addr(proc_addr, &Platform(a)),
            )?
        };
        Self::open(g, entry, &Platform(a), app)
    }

    /// The runtime, a GLES 3 context for it (current on this thread from
    /// here on), a session, its spaces and the controllers.
    ///
    /// The runtime is the one the system's OpenXR loader
    /// (`libopenxr_loader.so.1`) finds: `XR_RUNTIME_JSON`, else the active
    /// runtime's manifest. It must offer an OpenGL ES session on EGL
    /// (`XR_KHR_opengl_es_enable` with `XR_MNDX_egl_enable`); the error
    /// names what it offers instead.
    #[cfg(target_os = "linux")]
    pub fn new(app: AppInfo) -> Result<(Headset, glow::Context), String> {
        // SAFETY: the system's OpenXR loader.
        let entry = e("the OpenXR loader (libopenxr_loader.so.1)", unsafe {
            xr::Entry::load(&())
        })?;
        // Before a context is made: a runtime that cannot take one says so
        // without the GPU's help.
        let have = e("extensions", entry.enumerate_extensions())?;
        if !(have.khr_opengl_es_enable && have.mndx_egl_enable) {
            return Err(format!(
                "the runtime offers no OpenGL ES session on EGL \
                 (XR_KHR_opengl_es_enable with XR_MNDX_egl_enable); for graphics it offers: {}",
                graphics_offered(&have).join(" ")
            ));
        }
        Self::open(gles()?, entry, &(), app)
    }

    fn open(
        g: Gles,
        entry: xr::Entry,
        platform: &impl xr::PlatformInfo,
        app: AppInfo,
    ) -> Result<(Headset, glow::Context), String> {
        let gl = unsafe {
            glow::Context::from_loader_function(|n| {
                g.egl
                    .get_proc_address(n)
                    .map_or(std::ptr::null(), |f| f as *const _)
            })
        };
        let rt = runtime(&entry, platform, app, Api::Gles)?;
        // Asking is compulsory before a session.
        e(
            "graphics requirements",
            rt.instance.graphics_requirements::<xr::OpenGlEs>(rt.system),
        )?;
        // SAFETY: the context is current here and is kept in the headset.
        let (session, waiter, stream) = unsafe { session(&rt.instance, rt.system, &g)? };
        let hs = Headset::assemble(rt, session, waiter, stream, Backing::Gles(Box::new(g)))?;
        Ok((hs, gl))
    }

    /// A function of the GL extensions `glow` has no name for.
    pub fn proc(&self, name: &str) -> Option<extern "system" fn()> {
        match &self.backing {
            Backing::Gles(g) => g.egl.get_proc_address(name),
            #[cfg(target_os = "linux")]
            Backing::Vulkan { .. } => None,
        }
    }

    /// Ends the frame: shows the eyes' images drawn for `views`, or nothing
    /// (when the runtime said not to render).
    pub fn end_frame(
        &mut self,
        time: xr::Time,
        space: Space,
        shown: Option<(&Eyes, &[xr::View])>,
    ) -> Result<(), String> {
        self.end_with(
            time,
            space,
            shown.map(|(eyes, views)| (&eyes.swapchain, eyes.w, eyes.h, views)),
        )
    }
}

/// The runtime's instance for `api`, with what this crate uses of it
/// enabled where offered.
pub(crate) fn runtime(
    entry: &xr::Entry,
    platform: &impl xr::PlatformInfo,
    app: AppInfo,
    api: Api,
) -> Result<Runtime, String> {
    let have = e("extensions", entry.enumerate_extensions())?;
    let mut ext = xr::ExtensionSet::default();
    match api {
        Api::Gles => {
            if !have.khr_opengl_es_enable {
                return Err("the runtime can't show OpenGL ES".into());
            }
            ext.khr_opengl_es_enable = true;
            #[cfg(target_os = "linux")]
            {
                ext.mndx_egl_enable = true;
            }
            // The eyes' sharpness by region: GLES's swapchain asks for it.
            ext.fb_swapchain_update_state = have.fb_swapchain_update_state;
            ext.fb_foveation = have.fb_foveation && have.fb_foveation_configuration;
            ext.fb_foveation_configuration = ext.fb_foveation;
        }
        #[cfg(target_os = "linux")]
        Api::Vulkan => {
            if !have.khr_vulkan_enable2 {
                return Err(format!(
                    "the runtime offers no Vulkan session (XR_KHR_vulkan_enable2); \
                     for graphics it offers: {}",
                    graphics_offered(&have).join(" ")
                ));
            }
            ext.khr_vulkan_enable2 = true;
        }
    }
    let extensions: Vec<String> = have
        .names()
        .iter()
        .map(|n| {
            String::from_utf8_lossy(n)
                .trim_end_matches('\0')
                .to_string()
        })
        .collect();
    // Enabled where offered; it costs nothing until started.
    ext.fb_passthrough = have.fb_passthrough;
    #[cfg(target_os = "android")]
    {
        ext.khr_android_create_instance = true;
    }
    ext.ext_performance_settings = have.ext_performance_settings;
    let info = xr::ApplicationInfo {
        application_name: app.name,
        application_version: app.version,
        engine_name: "pk_xr",
        engine_version: 1,
        api_version: xr::Version::new(1, 0, 0),
    };
    let instance = e(
        "xrCreateInstance",
        entry.create_instance(&info, &ext, &[], platform),
    )?;
    let name = instance.properties().map_or_else(
        |_| "?".into(),
        |p| format!("{} {}", p.runtime_name, p.runtime_version),
    );
    note(&format!("the runtime is {name}"));
    let system = e(
        "xrGetSystem",
        instance.system(xr::FormFactor::HEAD_MOUNTED_DISPLAY),
    )?;
    Ok(Runtime {
        instance,
        system,
        extensions,
        name,
    })
}

impl<G: xr::Graphics> Headset<G> {
    /// The headset around a session just made: its spaces and the
    /// controllers.
    pub(crate) fn assemble(
        rt: Runtime,
        session: xr::Session<G>,
        waiter: xr::FrameWaiter,
        stream: xr::FrameStream<G>,
        backing: Backing,
    ) -> Result<Headset<G>, String> {
        let local = e(
            "xrCreateReferenceSpace",
            session.create_reference_space(xr::ReferenceSpaceType::LOCAL, xr::Posef::IDENTITY),
        )?;
        let stage = session
            .enumerate_reference_spaces()
            .ok()
            .filter(|s| s.contains(&xr::ReferenceSpaceType::STAGE))
            .and_then(|_| {
                session
                    .create_reference_space(xr::ReferenceSpaceType::STAGE, xr::Posef::IDENTITY)
                    .ok()
            });
        let controls = e("the controllers", controls(&rt.instance, &session))?;
        Ok(Headset {
            passthrough: None,
            passthrough_on: false,
            extensions: rt.extensions,
            runtime: rt.name,
            instance: rt.instance,
            session,
            waiter,
            stream,
            local,
            stage,
            running: false,
            focused: false,
            controls,
            events: xr::EventDataBuffer::new(),
            backing,
        })
    }

    /// The runtime's space for `s` (the stage falls back to the local one).
    pub fn space(&self, s: Space) -> &xr::Space {
        match s {
            Space::Stage => self.stage.as_ref().unwrap_or(&self.local),
            Space::Local => &self.local,
        }
    }

    /// The CPU's clocks held high (`busy`) or low; the GPU's high.
    pub fn clocks(&self, busy: bool) {
        use xr::sys::{PerfSettingsDomainEXT as D, PerfSettingsLevelEXT as L};
        let Some(f) = self.instance.exts().ext_performance_settings else {
            return;
        };
        let cpu = if busy {
            L::SUSTAINED_HIGH
        } else {
            L::SUSTAINED_LOW
        };
        for (d, level) in [(D::CPU, cpu), (D::GPU, L::SUSTAINED_HIGH)] {
            // SAFETY: the session is alive; a refusal only means other clocks.
            unsafe { (f.perf_settings_set_performance_level)(self.session.as_raw(), d, level) };
        }
    }

    /// The runtime's events. False once the app should end.
    pub fn poll(&mut self) -> Result<bool, String> {
        while let Some(ev) = e("xrPollEvent", self.instance.poll_event(&mut self.events))? {
            match ev {
                xr::Event::SessionStateChanged(s) => match s.state() {
                    xr::SessionState::READY => {
                        e(
                            "xrBeginSession",
                            self.session
                                .begin(xr::ViewConfigurationType::PRIMARY_STEREO),
                        )?;
                        self.running = true;
                    }
                    xr::SessionState::FOCUSED => self.focused = true,
                    xr::SessionState::VISIBLE => self.focused = false,
                    xr::SessionState::STOPPING => {
                        self.running = false;
                        self.focused = false;
                        e("xrEndSession", self.session.end())?;
                    }
                    xr::SessionState::EXITING | xr::SessionState::LOSS_PENDING => {
                        return Ok(false);
                    }
                    _ => {}
                },
                xr::Event::InstanceLossPending(_) => return Ok(false),
                _ => {}
            }
        }
        Ok(true)
    }

    /// Waits for the runtime's moment to start a frame, and starts it.
    pub fn begin_frame(&mut self) -> Result<xr::FrameState, String> {
        let state = e("xrWaitFrame", self.waiter.wait())?;
        e("xrBeginFrame", self.stream.begin())?;
        Ok(state)
    }

    /// The eyes at `time` in `space`: the runtime's views (for
    /// [`Headset::end_frame`]) and the same as [`Eye`]s, left then right.
    pub fn locate(
        &self,
        time: xr::Time,
        space: Space,
    ) -> Result<(Vec<xr::View>, Vec<Eye>), String> {
        let space = self.space(space);
        let (_, views) = e(
            "xrLocateViews",
            self.session
                .locate_views(xr::ViewConfigurationType::PRIMARY_STEREO, time, space),
        )?;
        let eyes = views
            .iter()
            .map(|v| Eye {
                pose: pose(v.pose),
                fov: fov(v.fov),
            })
            .collect();
        Ok((views, eyes))
    }

    /// Ends a frame with nothing shown (the runtime said not to render):
    /// `end_frame` with no eyes, whatever the session draws with.
    pub fn skip_frame(&mut self, time: xr::Time, space: Space) -> Result<(), String> {
        self.end_with(time, space, None)
    }

    /// Ends the frame: shows the images of this swapchain (of this width
    /// and height) drawn for the views, or nothing.
    pub(crate) fn end_with(
        &mut self,
        time: xr::Time,
        space: Space,
        shown: Option<(&xr::Swapchain<G>, i32, i32, &[xr::View])>,
    ) -> Result<(), String> {
        // The fields themselves, not `space()`: the stream is borrowed too.
        let space = match (space, &self.stage) {
            (Space::Stage, Some(s)) => s,
            _ => &self.local,
        };
        let Some((swapchain, width, height, views)) = shown else {
            return e(
                "xrEndFrame",
                self.stream.end(time, xr::EnvironmentBlendMode::OPAQUE, &[]),
            );
        };
        let rect = xr::Rect2Di {
            offset: xr::Offset2Di { x: 0, y: 0 },
            extent: xr::Extent2Di { width, height },
        };
        let layers: Vec<_> = views
            .iter()
            .enumerate()
            .map(|(i, v)| {
                xr::CompositionLayerProjectionView::new()
                    .pose(v.pose)
                    .fov(v.fov)
                    .sub_image(
                        xr::SwapchainSubImage::new()
                            .swapchain(swapchain)
                            .image_array_index(i as u32)
                            .image_rect(rect),
                    )
            })
            .collect();
        let eyes_layer = xr::CompositionLayerProjection::new()
            .space(space)
            .views(&layers);
        match (&self.passthrough, self.passthrough_on) {
            // The room under the eyes, showing where their alpha is low
            // (premultiplied: a hole is (0, 0, 0, 0)).
            (Some((_, layer)), true) => {
                // The crate's builder for this layer is private (0.22): the
                // raw struct, seen as the layers' common header, as its own
                // `Deref` does.
                let raw = xr::sys::CompositionLayerPassthroughFB {
                    ty: xr::sys::CompositionLayerPassthroughFB::TYPE,
                    next: std::ptr::null(),
                    flags: xr::CompositionLayerFlags::EMPTY,
                    space: <xr::sys::Space as xr::sys::Handle>::NULL,
                    layer_handle: layer.as_raw(),
                };
                // SAFETY: `CompositionLayerBase` is a transparent wrapper of
                // the header every layer struct starts with; `raw` outlives
                // the call.
                let under: &xr::CompositionLayerBase<'_, G> =
                    unsafe { &*(&raw as *const _ as *const xr::CompositionLayerBase<'_, _>) };
                let eyes_layer =
                    eyes_layer.layer_flags(xr::CompositionLayerFlags::BLEND_TEXTURE_SOURCE_ALPHA);
                e(
                    "xrEndFrame",
                    self.stream.end(
                        time,
                        xr::EnvironmentBlendMode::OPAQUE,
                        &[under, &eyes_layer],
                    ),
                )
            }
            _ => e(
                "xrEndFrame",
                self.stream
                    .end(time, xr::EnvironmentBlendMode::OPAQUE, &[&eyes_layer]),
            ),
        }
    }

    /// Whether the runtime offers `XR_FB_passthrough` (the system may still
    /// refuse it: [`Headset::start_passthrough`] says).
    pub fn passthrough_offered(&self) -> bool {
        self.instance.exts().fb_passthrough.is_some()
    }

    /// Starts the headset's cameras as a layer that [`Headset::end_frame`]
    /// puts under the eyes while [`Headset::set_passthrough`] has it on (off
    /// to begin with). The app's manifest needs the
    /// `com.oculus.feature.PASSTHROUGH` feature. Calling it again does
    /// nothing.
    pub fn start_passthrough(&mut self) -> Result<(), String> {
        if self.passthrough.is_some() {
            return Ok(());
        }
        if !self.passthrough_offered() {
            return Err("the runtime doesn't offer XR_FB_passthrough".into());
        }
        // Running from creation: the openxr crate's `Passthrough::start`
        // pauses (0.22), so it is never called.
        let feature = e(
            "xrCreatePassthroughFB",
            self.session
                .create_passthrough(xr::PassthroughFlagsFB::IS_RUNNING_AT_CREATION),
        )?;
        let layer = e(
            "xrCreatePassthroughLayerFB",
            self.session.create_passthrough_layer(
                &feature,
                xr::PassthroughFlagsFB::EMPTY,
                xr::PassthroughLayerPurposeFB::RECONSTRUCTION,
            ),
        )?;
        self.passthrough = Some((feature, layer));
        self.passthrough_on = false;
        Ok(())
    }

    /// Shows the passthrough layer under the eyes, or not (its cameras
    /// paused). Nothing until [`Headset::start_passthrough`] succeeded.
    pub fn set_passthrough(&mut self, on: bool) -> Result<(), String> {
        let Some((_, layer)) = &self.passthrough else {
            return Ok(());
        };
        if on != self.passthrough_on {
            if on {
                e("xrPassthroughLayerResumeFB", layer.resume())?;
            } else {
                e("xrPassthroughLayerPauseFB", layer.pause())?;
            }
            self.passthrough_on = on;
        }
        Ok(())
    }

    /// Whether the passthrough layer is shown now.
    pub fn passthrough_on(&self) -> bool {
        self.passthrough_on
    }

    /// `space` in `base` at `time`, as the runtime wrote it: the binding's
    /// own `locate` blanks whatever the flags do not vouch for, and a
    /// hand needs to see that ([`Located::held`]).
    fn locate_raw(
        &self,
        space: &xr::Space,
        base: &xr::Space,
        time: xr::Time,
    ) -> xr::Result<Located> {
        // Zeroed, so that a position the runtime did not write reads as none.
        let mut l = xr::sys::SpaceLocation {
            ty: xr::sys::SpaceLocation::TYPE,
            next: std::ptr::null_mut(),
            location_flags: xr::SpaceLocationFlags::EMPTY,
            pose: xr::Posef::IDENTITY,
        };
        // SAFETY: both spaces are this session's and alive, and `l` is a
        // whole XrSpaceLocation for the call to write.
        let r = unsafe {
            (self.instance.fp().locate_space)(space.as_raw(), base.as_raw(), time, &mut l)
        };
        if r.into_raw() < 0 {
            return Err(r);
        }
        Ok(Located {
            flags: l.location_flags,
            pose: l.pose,
        })
    }

    /// The controllers now, their hands located in `space` at `time`.
    /// Everything reads as at rest while the app is not focused.
    ///
    /// A hand has a pose when the runtime gives its orientation and a
    /// position: one it vouches for, or failing that one it wrote
    /// without the flag. SteamVR does the latter for every controller
    /// whose driver says it drifts in yaw (flags 5 of 15, the position
    /// the driver's own all the same), and a hand at the runtime's best
    /// guess is better than none.
    pub fn touch(&self, time: xr::Time, space: Space) -> Touch {
        let space = self.space(space);
        let c = &self.controls;
        let s = &self.session;
        if !self.focused || s.sync_actions(&[xr::ActiveActionSet::new(&c.set)]).is_err() {
            return Touch::default();
        }
        let none = xr::Path::NULL;
        let f = |x: &xr::Action<f32>| x.state(s, none).map_or(0.0, |v| v.current_state);
        let hands = [0, 1].map(|i| Hand {
            stick: c.stick[i].state(s, none).map_or(Vec2::ZERO, |v| {
                Vec2::new(v.current_state.x, v.current_state.y)
            }),
            trigger: f(&c.trigger[i]),
            squeeze: f(&c.squeeze[i]),
            pose: self
                .locate_raw(&c.grip[i], space, time)
                .ok()
                .and_then(|l| l.held()),
        });
        let buttons = c
            .buttons
            .iter()
            .filter(|(_, a)| a.state(s, none).is_ok_and(|v| v.current_state))
            .fold(0, |bits, (b, _)| bits | b);
        Touch { hands, buttons }
    }

    /// The controllers as the runtime has them now, in a line: whether the
    /// session has the input focus, and for each hand the interaction
    /// profile the runtime chose, whether its pose is bound to anything
    /// and whether it is located in `space` at `time`. For the log of a
    /// client on a runtime it has not met; call it after
    /// [`Headset::touch`], and log it when it changes.
    pub fn input_report(&self, time: xr::Time, space: Space) -> String {
        if !self.focused {
            return "the session has no input focus".to_string();
        }
        let base = self.space(space);
        let (s, c) = (&self.session, &self.controls);
        let hand = |i: usize, name: &str| {
            let profile = self
                .instance
                .string_to_path(&format!("/user/hand/{name}"))
                .and_then(|p| s.current_interaction_profile(p))
                .and_then(|p| {
                    if p == xr::Path::NULL {
                        Ok("no profile".to_string())
                    } else {
                        self.instance.path_to_string(p)
                    }
                })
                .unwrap_or_else(|e| format!("profile: {e:?}"));
            let bound = match c.hand[i].is_active(s, xr::Path::NULL) {
                Ok(true) => "pose active".to_string(),
                Ok(false) => "pose not active".to_string(),
                Err(e) => format!("pose: {e:?}"),
            };
            let located = match self.locate_raw(&c.grip[i], base, time) {
                Ok(l) => l.place().to_string(),
                Err(e) => format!("locate: {e:?}"),
            };
            format!("{name}: {profile}, {bound}, {located}")
        };
        format!("{}; {}", hand(0, "left"), hand(1, "right"))
    }

    /// Each hand's pose as the runtime gives it at `time`, raw, in the
    /// play area's space and in the seated one: its flags (`O` and `P`
    /// for a valid orientation and position, `o` and `p` for tracked
    /// ones, `-` for each that is missing) and the position the runtime
    /// wrote, whatever the flags say. For finding out why a runtime's hands are not where
    /// they should be; [`Headset::input_report`] is the line for a log.
    pub fn hands_raw(&self, time: xr::Time) -> String {
        use xr::SpaceLocationFlags as F;
        let one = |i: usize, base: &xr::Space| match self.locate_raw(
            &self.controls.grip[i],
            base,
            time,
        ) {
            Ok(l) => {
                let bit = |f, c: char| if l.flags.contains(f) { c } else { '-' };
                let p = l.pose.position;
                format!(
                    "{}{}{}{} {:+.2} {:+.2} {:+.2}",
                    bit(F::ORIENTATION_VALID, 'O'),
                    bit(F::ORIENTATION_TRACKED, 'o'),
                    bit(F::POSITION_VALID, 'P'),
                    bit(F::POSITION_TRACKED, 'p'),
                    p.x,
                    p.y,
                    p.z
                )
            }
            Err(e) => format!("{e:?}"),
        };
        let hand = |i: usize| match &self.stage {
            Some(stage) => format!("stage {} | local {}", one(i, stage), one(i, &self.local)),
            None => format!("local {}", one(i, &self.local)),
        };
        format!("left: {}; right: {}", hand(0), hand(1))
    }

    /// A buzz in a hand ([`crate::touch::LEFT`] or `RIGHT`), 0..1 for
    /// `seconds`; an amplitude of 0 stops it.
    pub fn rumble(&self, hand: usize, amplitude: f32, seconds: f32) {
        let h = &self.controls.haptic[hand.min(1)];
        let _ = if amplitude > 0.0 {
            h.apply_feedback(
                &self.session,
                xr::Path::NULL,
                &xr::HapticVibration::new()
                    .amplitude(amplitude.min(1.0))
                    .frequency(xr::FREQUENCY_UNSPECIFIED)
                    .duration(xr::Duration::from_nanos((seconds.max(0.0) * 1e9) as i64)),
            )
        } else {
            h.stop_feedback(&self.session, xr::Path::NULL)
        };
    }
}

fn controls<G: xr::Graphics>(i: &xr::Instance, s: &xr::Session<G>) -> xr::Result<Controls> {
    let set = i.create_action_set("play", "Play", 0)?;
    macro_rules! pair {
        ($ty:ty, $name:literal, $label:literal) => {
            [
                set.create_action::<$ty>(concat!("left_", $name), concat!("Left ", $label), &[])?,
                set.create_action::<$ty>(concat!("right_", $name), concat!("Right ", $label), &[])?,
            ]
        };
    }
    let stick = pair!(xr::Vector2f, "stick", "stick");
    let trigger = pair!(f32, "trigger", "trigger");
    let squeeze = pair!(f32, "squeeze", "grip");
    let grip = pair!(xr::Posef, "hand", "hand");
    let haptic = pair!(xr::Haptic, "haptic", "rumble");
    let path = |p: &str| i.string_to_path(p);
    let mut binds = Vec::new();
    for (k, hand) in ["/user/hand/left", "/user/hand/right"].iter().enumerate() {
        let p = |s: &str| path(&format!("{hand}{s}"));
        binds.push(xr::Binding::new(&stick[k], p("/input/thumbstick")?));
        binds.push(xr::Binding::new(&trigger[k], p("/input/trigger/value")?));
        binds.push(xr::Binding::new(&squeeze[k], p("/input/squeeze/value")?));
        binds.push(xr::Binding::new(&grip[k], p("/input/grip/pose")?));
        binds.push(xr::Binding::new(&haptic[k], p("/output/haptic")?));
    }
    let mut buttons = Vec::new();
    for (bit, name, label, at) in [
        (button::A, "a", "A", "/user/hand/right/input/a/click"),
        (button::B, "b", "B", "/user/hand/right/input/b/click"),
        (button::X, "x", "X", "/user/hand/left/input/x/click"),
        (button::Y, "y", "Y", "/user/hand/left/input/y/click"),
        (
            button::MENU,
            "menu",
            "Menu",
            "/user/hand/left/input/menu/click",
        ),
        (
            button::LEFT_STICK,
            "left_stick_click",
            "Left stick click",
            "/user/hand/left/input/thumbstick/click",
        ),
        (
            button::RIGHT_STICK,
            "right_stick_click",
            "Right stick click",
            "/user/hand/right/input/thumbstick/click",
        ),
    ] {
        buttons.push((bit, set.create_action::<bool>(name, label, &[])?, path(at)?));
    }
    for (_, action, at) in &buttons {
        binds.push(xr::Binding::new(action, *at));
    }
    i.suggest_interaction_profile_bindings(
        path("/interaction_profiles/oculus/touch_controller")?,
        &binds,
    )?;
    s.attach_action_sets(&[&set])?;
    let buttons = buttons.into_iter().map(|(b, a, _)| (b, a)).collect();
    let space = |g: &xr::Action<xr::Posef>| g.create_space(s, xr::Path::NULL, xr::Posef::IDENTITY);
    let spaces = [space(&grip[0])?, space(&grip[1])?];
    Ok(Controls {
        set,
        stick,
        trigger,
        squeeze,
        buttons,
        haptic,
        hand: grip,
        grip: spaces,
    })
}

/// Two layers of sRGB, with fewer pixels shaded toward the edges the lenses
/// blur: `foveation` is the runtime's level, 0 to 3.
fn swapchain(
    hs: &Headset,
    width: u32,
    height: u32,
    foveation: i32,
) -> xr::Result<xr::Swapchain<xr::OpenGlEs>> {
    use xr::sys::{self, Handle as _};
    let exts = hs.instance.exts();
    let update = exts
        .fb_swapchain_update_state
        .filter(|_| exts.fb_foveation.is_some() && foveation > 0);
    let fov = sys::SwapchainCreateInfoFoveationFB {
        ty: sys::SwapchainCreateInfoFoveationFB::TYPE,
        next: std::ptr::null_mut(),
        flags: sys::SwapchainCreateFoveationFlagsFB::SCALED_BIN,
    };
    // What the runtime offers, for the log of a headset this was not
    // written on (the format below is asked for, not negotiated).
    if let Ok(formats) = hs.session.enumerate_swapchain_formats() {
        let list: Vec<String> = formats.iter().map(|f| format!("{f:#x}")).collect();
        note(&format!("swapchain formats: {}", list.join(" ")));
    }
    let info = sys::SwapchainCreateInfo {
        ty: sys::SwapchainCreateInfo::TYPE,
        next: if update.is_some() {
            &fov as *const _ as *const _
        } else {
            std::ptr::null()
        },
        create_flags: xr::SwapchainCreateFlags::EMPTY,
        usage_flags: xr::SwapchainUsageFlags::COLOR_ATTACHMENT | xr::SwapchainUsageFlags::SAMPLED,
        format: i64::from(glow::SRGB8_ALPHA8),
        sample_count: 1,
        width,
        height,
        face_count: 1,
        array_size: 2,
        mip_count: 1,
    };
    let check = |r: sys::Result| {
        if r.into_raw() >= 0 { Ok(()) } else { Err(r) }
    };
    let mut raw = sys::Swapchain::NULL;
    // SAFETY: the session is alive and the structures are whole; the handle
    // is the new object's only owner.
    let chain = unsafe {
        check((hs.instance.fp().create_swapchain)(
            hs.session.as_raw(),
            &info,
            &mut raw,
        ))?;
        xr::Swapchain::from_raw(hs.session.clone(), raw)
    };
    if let Some(f) = update {
        // A runtime that lists the extension and then refuses the profile
        // (one that foveates only for another graphics API) costs the
        // blur, not the session.
        let set = hs
            .session
            .create_foveation_profile(Some(xr::FoveationLevelProfile {
                level: xr::FoveationLevelFB::from_raw(foveation),
                vertical_offset: 0.0,
                // As much of it as the GPU's load asks for.
                dynamic: xr::FoveationDynamicFB::LEVEL_ENABLED,
            }))
            .and_then(|profile| {
                let state = sys::SwapchainStateFoveationFB {
                    ty: sys::SwapchainStateFoveationFB::TYPE,
                    next: std::ptr::null_mut(),
                    flags: sys::SwapchainStateFoveationFlagsFB::EMPTY,
                    profile: profile.as_raw(),
                };
                // SAFETY: as above.
                check(unsafe { (f.update_swapchain)(raw, &state as *const _ as *const _) })
            });
        if let Err(e) = set {
            note(&format!("no foveation: {e:?}"));
        }
    }
    Ok(chain)
}

/// How the eyes are drawn, from the cheapest on a Quest to what any GLES 3
/// driver can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Draw {
    /// Both eyes at once (multiview), multisampled within the GPU's tiles
    /// (`GL_OVR_multiview_multisampled_render_to_texture`): a Quest.
    MultiviewMsaa,
    /// Both eyes at once (`GL_OVR_multiview`), with no multisampling.
    Multiview,
    /// Each eye on its own into its layer, with no multisampling: a
    /// [`crate::gl::header`] of one view, drawn twice.
    EachEye,
}

impl Draw {
    /// From its name in a test run's settings: `msaa`, `multiview`, `each`.
    pub fn named(name: &str) -> Option<Draw> {
        match name {
            "msaa" => Some(Draw::MultiviewMsaa),
            "multiview" => Some(Draw::Multiview),
            "each" => Some(Draw::EachEye),
            _ => None,
        }
    }

    /// How many views its shaders draw at once.
    pub fn views(self) -> u32 {
        if self == Draw::EachEye { 1 } else { 2 }
    }
}

/// The eyes' images: a two-layer swapchain, and for each image a
/// framebuffer for both eyes at once (multiview, its multisampling
/// resolved within the GPU's tiles where the driver can), or one for each
/// eye. Draw both eyes at once with a [`crate::gl::header`] of two views,
/// or each with one ([`Eyes::draw`]).
pub struct Eyes {
    pub swapchain: xr::Swapchain<xr::OpenGlEs>,
    pub w: i32,
    pub h: i32,
    /// Each image's framebuffer: both eyes, or (drawing each eye) the
    /// left's.
    pub fbos: Vec<glow::Framebuffer>,
    /// How they are drawn.
    pub draw: Draw,
    /// Drawing each eye: each image's right-eye framebuffer.
    right: Vec<glow::Framebuffer>,
    /// Each image's texture, the runtime's: two layers.
    images: Vec<u32>,
    /// The depth the framebuffers draw with, made here: a layered texture
    /// for each image, or the one buffer both eyes share in turn.
    depth_textures: Vec<glow::Texture>,
    depth_buffer: Option<glow::Renderbuffer>,
    /// The image acquired.
    current: usize,
}

impl Eyes {
    /// `scale` on the runtime's recommended size, `samples` of MSAA (4 is
    /// usual), `foveation` 0 to 3. Both eyes at once: multisampled where
    /// the driver can, else not.
    ///
    /// # Safety
    /// The headset's GL context is current.
    pub unsafe fn new(
        hs: &Headset,
        gl: &glow::Context,
        scale: f32,
        samples: i32,
        foveation: i32,
    ) -> Result<Eyes, String> {
        unsafe {
            Self::drawn(
                hs,
                gl,
                scale,
                samples,
                foveation,
                &[Draw::MultiviewMsaa, Draw::Multiview],
            )
        }
    }

    /// As [`Eyes::new`], drawn the first way of `ways` the driver can: a
    /// client that can draw each eye on its own ([`Draw::EachEye`]) runs
    /// on a driver with no multiview (Valve's Steam Frame may have none).
    ///
    /// # Safety
    /// The headset's GL context is current.
    pub unsafe fn drawn(
        hs: &Headset,
        gl: &glow::Context,
        scale: f32,
        samples: i32,
        foveation: i32,
        ways: &[Draw],
    ) -> Result<Eyes, String> {
        use glow::HasContext as _;
        let system = e(
            "xrGetSystem",
            hs.instance.system(xr::FormFactor::HEAD_MOUNTED_DISPLAY),
        )?;
        let views = e(
            "the eyes' sizes",
            hs.instance.enumerate_view_configuration_views(
                system,
                xr::ViewConfigurationType::PRIMARY_STEREO,
            ),
        )?;
        let v = views.first().ok_or("the headset has no eyes")?;
        let size = |x: u32| ((x as f32 * scale) as u32).next_multiple_of(4);
        let (w, h) = (
            size(v.recommended_image_rect_width),
            size(v.recommended_image_rect_height),
        );
        type Multiview = extern "system" fn(u32, u32, u32, i32, i32, i32, i32);
        type Plain = extern "system" fn(u32, u32, u32, i32, i32, i32);
        let has = gl.supported_extensions();
        let ext = |name: &str, f: &str| {
            if has.contains(name) { hs.proc(f) } else { None }
        };
        let msaa = ext(
            "GL_OVR_multiview_multisampled_render_to_texture",
            "glFramebufferTextureMultisampleMultiviewOVR",
        );
        let plain = ext("GL_OVR_multiview", "glFramebufferTextureMultiviewOVR")
            .or_else(|| ext("GL_OVR_multiview2", "glFramebufferTextureMultiviewOVR"));
        let draw = ways
            .iter()
            .copied()
            .find(|d| match d {
                Draw::MultiviewMsaa => msaa.is_some(),
                Draw::Multiview => plain.is_some(),
                Draw::EachEye => true,
            })
            .ok_or_else(|| format!("the driver can draw the eyes none of these ways: {ways:?}"))?;
        note(&format!("the eyes are drawn {draw:?}"));
        let swapchain = e("xrCreateSwapchain", swapchain(hs, w, h, foveation))?;
        let images = e("the swapchain's images", swapchain.enumerate_images())?;
        let (wi, hi) = (w as i32, h as i32);
        let mut fbos = Vec::new();
        let mut right = Vec::new();
        let mut depth_textures = Vec::new();
        // Drawing each eye, one depth buffer serves both, one after the
        // other.
        let shared_depth = if draw == Draw::EachEye {
            unsafe {
                let rb = gl.create_renderbuffer()?;
                gl.bind_renderbuffer(glow::RENDERBUFFER, Some(rb));
                gl.renderbuffer_storage(glow::RENDERBUFFER, glow::DEPTH_COMPONENT24, wi, hi);
                Some(rb)
            }
        } else {
            None
        };
        for &img in &images {
            unsafe {
                let tex = std::num::NonZeroU32::new(img).ok_or("a null swapchain image")?;
                gl.bind_texture(glow::TEXTURE_2D_ARRAY, Some(glow::NativeTexture(tex)));
                for (k, v) in [
                    (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                    (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                    (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                    (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
                ] {
                    gl.tex_parameter_i32(glow::TEXTURE_2D_ARRAY, k, v as i32);
                }
                let complete = |gl: &glow::Context| {
                    let s = gl.check_framebuffer_status(glow::DRAW_FRAMEBUFFER);
                    if s == glow::FRAMEBUFFER_COMPLETE {
                        Ok(())
                    } else {
                        Err(format!(
                            "the eyes' framebuffer is incomplete ({draw:?}): 0x{s:x}"
                        ))
                    }
                };
                if let Some(depth) = shared_depth {
                    for eye in 0..2 {
                        let fbo = gl.create_framebuffer()?;
                        gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(fbo));
                        gl.framebuffer_texture_layer(
                            glow::DRAW_FRAMEBUFFER,
                            glow::COLOR_ATTACHMENT0,
                            Some(glow::NativeTexture(tex)),
                            0,
                            eye,
                        );
                        gl.framebuffer_renderbuffer(
                            glow::DRAW_FRAMEBUFFER,
                            glow::DEPTH_ATTACHMENT,
                            glow::RENDERBUFFER,
                            Some(depth),
                        );
                        complete(gl)?;
                        if eye == 0 {
                            fbos.push(fbo);
                        } else {
                            right.push(fbo);
                        }
                    }
                    continue;
                }
                let depth = gl.create_texture()?;
                depth_textures.push(depth);
                gl.bind_texture(glow::TEXTURE_2D_ARRAY, Some(depth));
                gl.tex_storage_3d(
                    glow::TEXTURE_2D_ARRAY,
                    1,
                    glow::DEPTH_COMPONENT24,
                    wi,
                    hi,
                    2,
                );
                let fbo = gl.create_framebuffer()?;
                gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(fbo));
                for (at, t) in [
                    (glow::COLOR_ATTACHMENT0, img),
                    (glow::DEPTH_ATTACHMENT, depth.0.get()),
                ] {
                    match (draw, msaa, plain) {
                        (Draw::MultiviewMsaa, Some(f), _) => {
                            // SAFETY: the extension's signature.
                            let f: Multiview = std::mem::transmute(f);
                            f(glow::DRAW_FRAMEBUFFER, at, t, 0, samples, 0, 2);
                        }
                        (_, _, Some(f)) => {
                            // SAFETY: the extension's signature.
                            let f: Plain = std::mem::transmute(f);
                            f(glow::DRAW_FRAMEBUFFER, at, t, 0, 0, 2);
                        }
                        _ => return Err("no multiview to draw with".into()),
                    }
                }
                complete(gl)?;
                fbos.push(fbo);
            }
        }
        Ok(Eyes {
            swapchain,
            w: wi,
            h: hi,
            fbos,
            draw,
            right,
            images,
            depth_textures,
            depth_buffer: shared_depth,
            current: 0,
        })
    }

    /// What is in the acquired image for eye `i` (0 the left), as the
    /// compositor will get it: RGBA, sRGB, the top row first. For a test
    /// run's picture; call it after drawing and before [`Eyes::release`].
    ///
    /// # Safety
    /// The headset's GL context is current.
    pub unsafe fn read(&self, gl: &glow::Context, i: usize) -> Result<Vec<u8>, String> {
        use glow::HasContext as _;
        let tex = self
            .images
            .get(self.current)
            .and_then(|&t| std::num::NonZeroU32::new(t))
            .ok_or("no image to read")?;
        let (w, h) = (self.w, self.h);
        let mut px = vec![0u8; (w * h * 4) as usize];
        // SAFETY: the texture is the runtime's image, this context's.
        unsafe {
            let f = gl.create_framebuffer()?;
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(f));
            gl.framebuffer_texture_layer(
                glow::READ_FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                Some(glow::NativeTexture(tex)),
                0,
                i.min(1) as i32,
            );
            gl.read_pixels(
                0,
                0,
                w,
                h,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut px)),
            );
            let err = gl.get_error();
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, None);
            gl.delete_framebuffer(f);
            if err != glow::NO_ERROR {
                return Err(format!("GL error 0x{err:x}"));
            }
        }
        let row = (w * 4) as usize;
        Ok(px.chunks(row).rev().flatten().copied().collect())
    }

    /// Deletes the framebuffers and the depth made for them, leaving the
    /// swapchain: call it before the eyes are dropped where the program
    /// goes on to end by itself (Linux). A driver may not survive its
    /// context's end with multisampled multiview framebuffers still on a
    /// runtime's images (NVIDIA's EGL, 580: a crash in `eglDestroyContext`).
    /// Nothing may be drawn to the eyes afterwards.
    ///
    /// # Safety
    /// The headset's GL context is current.
    pub unsafe fn delete(&mut self, gl: &glow::Context) {
        use glow::HasContext as _;
        // SAFETY: the names are this context's, made in `drawn`.
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            for f in self.fbos.drain(..).chain(self.right.drain(..)) {
                gl.delete_framebuffer(f);
            }
            for t in self.depth_textures.drain(..) {
                gl.delete_texture(t);
            }
            if let Some(b) = self.depth_buffer.take() {
                gl.delete_renderbuffer(b);
            }
            gl.finish();
        }
    }

    /// The next image's framebuffer, once the compositor is done with it
    /// (drawing each eye, the left eye's: [`Eyes::eye`] has the right's).
    pub fn acquire(&mut self) -> Result<glow::Framebuffer, String> {
        let k = e("xrAcquireSwapchainImage", self.swapchain.acquire_image())?;
        e(
            "xrWaitSwapchainImage",
            self.swapchain.wait_image(xr::Duration::INFINITE),
        )?;
        self.current = k as usize;
        Ok(self.fbos[self.current])
    }

    /// Drawing each eye: the acquired image's framebuffer for eye `i` (0
    /// the left). Drawing both at once: its one framebuffer.
    pub fn eye(&self, i: usize) -> glow::Framebuffer {
        match self.right.get(self.current) {
            Some(&r) if i == 1 => r,
            _ => self.fbos[self.current],
        }
    }

    /// Hands the image drawn back to the compositor.
    pub fn release(&mut self) -> Result<(), String> {
        e("xrReleaseSwapchainImage", self.swapchain.release_image())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use xr::SpaceLocationFlags as F;

    fn located(flags: F, at: [f32; 3]) -> Located {
        let mut pose = xr::Posef::IDENTITY;
        pose.position = xr::Vector3f {
            x: at[0],
            y: at[1],
            z: at[2],
        };
        Located { flags, pose }
    }

    #[test]
    fn a_hand_the_runtime_vouches_for_is_held() {
        let l = located(F::ORIENTATION_VALID | F::POSITION_VALID, [0.2, 1.1, -0.4]);
        assert_eq!(
            l.held().map(|p| p.position),
            Some(Vec3::new(0.2, 1.1, -0.4))
        );
        assert_eq!(l.place(), "located");
    }

    /// SteamVR for a controller whose driver says it drifts in yaw: flags
    /// 5, and the driver's position in the answer.
    #[test]
    fn a_position_written_without_its_flag_still_holds_a_hand() {
        let l = located(
            F::ORIENTATION_VALID | F::ORIENTATION_TRACKED,
            [0.2, 1.1, -0.4],
        );
        assert_eq!(
            l.held().map(|p| p.position),
            Some(Vec3::new(0.2, 1.1, -0.4))
        );
        assert_eq!(l.place(), "located (the position not vouched for)");
    }

    #[test]
    fn no_position_written_is_no_hand() {
        let l = located(F::ORIENTATION_VALID | F::ORIENTATION_TRACKED, [0.0; 3]);
        assert_eq!(l.held(), None);
        assert_eq!(l.place(), "turned but not placed");
        let l = located(F::ORIENTATION_VALID, [f32::NAN, 1.0, 0.0]);
        assert_eq!(l.held(), None);
    }

    #[test]
    fn a_place_without_a_turn_is_no_hand() {
        let l = located(F::POSITION_VALID, [0.2, 1.1, -0.4]);
        assert_eq!(l.held(), None);
        assert_eq!(l.place(), "placed but not turned");
        assert_eq!(located(F::EMPTY, [0.0; 3]).place(), "not located");
    }
}
