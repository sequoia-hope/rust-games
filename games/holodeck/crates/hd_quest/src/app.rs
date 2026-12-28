//! The app in the headset: the frame loop, the controllers to the game, the
//! game to both eyes; and the two systems it runs on, Android's activity
//! (a Quest, a Steam Frame's Android apps) and a plain Linux program
//! ([`linux_main`]: a desktop's OpenXR runtime, SteamOS in a headset).

use std::time::{Duration, Instant};

use glam::{Vec3, Vec4};
use glow::HasContext as _;
use hd_sim::Beat;
use pk_xr::dev::Settings;
use pk_xr::headset::{AppInfo, Draw, Eyes, Headset, Space};
use pk_xr::openxr as xr;
use pk_xr::touch::{LEFT, RIGHT, Touch};
use pk_xr::view::{Eye, Pose};
use vp_quest::play::{controls, to_sim, to_xr};
use vp_quest::render::{Frame, Item, Light, MeshStore, Renderer};
#[cfg(target_os = "linux")]
use vp_quest::render_vk::VkRenderer;
use vp_sim::Tuning;

use crate::play::Play;
use crate::stage::{self, Stage};

#[cfg(target_os = "android")]
fn log(s: &str) {
    pk_xr::android::log(c"Holodeck", s);
}

#[cfg(not(target_os = "android"))]
fn log(s: &str) {
    eprintln!("Holodeck: {s}");
}

/// Where the eyes are taken to be above the floor when the runtime has no
/// play area (its seated space starts at the head).
const SEATED_EYES: f32 = 1.6;

/// Makes the headset, its session up.
type MakeHeadset<'a> = Box<dyn FnOnce(AppInfo) -> Result<(Headset, glow::Context), String> + 'a>;
/// Reads a file the app carries, by its path among them.
type ReadAsset = Box<dyn Fn(&str) -> Option<Vec<u8>> + Send>;

/// What the loop needs of the system it runs on.
struct Host<'a> {
    /// The options of a test run (README): beat=<name>, stats=1, scale=,
    /// msaa=, ffr=, eyes=msaa|multiview|each (the way the eyes are drawn,
    /// if the driver can: the others a headset other than a Quest may
    /// need), frames=<n> (stop after that many were shown; on Linux with
    /// shot=<file.png>, the last one's two eyes as a picture), on Linux
    /// gfx=vulkan|gles (what the eyes are drawn with: Vulkan where the
    /// runtime has it, if nothing is said), and any of vp_sim's tuning
    /// numbers. On Android also
    /// xr_loader=meta|khronos|system (the way to the runtime tried first).
    dev: Settings,
    /// The headset, its session made.
    headset: MakeHeadset<'a>,
    /// A file the app carries (`audio/`), by its path there.
    read: ReadAsset,
    /// Waits up to this long for the system's events; true once the app
    /// should end.
    quit: Box<dyn FnMut(Duration) -> bool + 'a>,
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: android_activity::AndroidApp) {
    use android_activity::{MainEvent, PollEvent};
    use pk_xr::headset::{Activity, Loader};
    std::panic::set_hook(Box::new(|p| log(&format!("{p}"))));
    let activity = Activity {
        vm: app.vm_as_ptr().cast(),
        activity: app.activity_as_ptr().cast(),
    };
    // SAFETY: the VM is the process's own. The runtime calls Java from this
    // thread.
    let vm = unsafe { jni::JavaVM::from_raw(activity.vm.cast()) };
    let mut env = match vm.as_ref().map(|vm| vm.attach_current_thread_permanently()) {
        Ok(Ok(env)) => env,
        Ok(Err(e)) => return log(&format!("JNI: {e}")),
        Err(e) => return log(&format!("JNI: {e}")),
    };
    // `dev.txt` beside the app's external files.
    let dev = app
        .external_data_path()
        .map(|p| Settings::read(&p.join("dev.txt")))
        .unwrap_or_default();
    let first = dev.get("xr_loader").and_then(Loader::named);
    // The recorded lines are among the APK's assets.
    let assets = app.asset_manager();
    let host = Host {
        dev,
        headset: Box::new(move |info| {
            if let Some(l) = first {
                pk_xr::headset::prefer_loader(l);
            }
            // SAFETY: this thread is attached and keeps the context.
            let made = unsafe { Headset::new(activity, info) };
            log(&format!(
                "OpenXR runtime by {}",
                pk_xr::headset::runtime_found().unwrap_or("?")
            ));
            made
        }),
        read: Box::new(move |rel| {
            let name = std::ffi::CString::new(rel).ok()?;
            let mut asset = assets.open(&name)?;
            asset.buffer().ok().map(<[u8]>::to_vec)
        }),
        quit: Box::new(|wait| {
            let mut quit = false;
            app.poll_events(Some(wait), |ev| {
                if let PollEvent::Main(MainEvent::Destroy) = ev {
                    quit = true;
                }
            });
            quit
        }),
    };
    if let Err(e) = run(host) {
        log(&format!("stopped: {e}"));
    }
    // Whatever ended the loop, the activity goes, so that Android doesn't
    // start it again half made; the next start is a new process.
    // SAFETY: the activity's own reference, which lives as long as the app.
    let a = unsafe { jni::objects::JObject::from_raw(activity.activity.cast()) };
    let _ = env.call_method(&a, "finishAndRemoveTask", "()V", &[]);
    std::thread::sleep(Duration::from_millis(200));
    std::process::exit(0);
}

/// Holodeck as a Linux program, in the headset of the system's OpenXR
/// runtime (`XR_RUNTIME_JSON`, else the active one). `args` are a test
/// run's options as `key=value` (the same as `dev.txt` on Android, which is
/// read here too, from the folder the program is started in; an argument
/// wins), and `assets=<dir>`: the folder that holds what the APK carries as
/// assets (`audio/`'s content), by default `audio` beside the program, else
/// in the folder it is started in. The process's exit code.
#[cfg(target_os = "linux")]
pub fn linux_main(args: impl Iterator<Item = String>) -> i32 {
    let mut dev = Settings::read(std::path::Path::new("dev.txt"));
    for a in args {
        match a.split_once('=') {
            Some((k, v)) => {
                dev.0.insert(k.trim().to_string(), v.trim().to_string());
            }
            None => {
                eprintln!("holodeck [key=value ...] [assets=<dir>]: \"{a}\" is not key=value");
                return 2;
            }
        }
    }
    let assets = dev.0.remove("assets").map_or_else(
        || {
            let beside = std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.join("audio")));
            match beside {
                Some(d) if d.is_dir() => d,
                _ => "audio".into(),
            }
        },
        std::path::PathBuf::from,
    );
    if !assets.is_dir() {
        log(&format!(
            "no recorded lines: {} is not a folder (assets=<dir>)",
            assets.display()
        ));
    }
    let host = Host {
        dev,
        headset: Box::new(Headset::new),
        read: Box::new(move |rel| std::fs::read(assets.join(rel)).ok()),
        // No window, so no events of the system's: the runtime says when
        // the session ends.
        quit: Box::new(|wait| {
            std::thread::sleep(wait);
            false
        }),
    };
    match run(host) {
        Ok(()) => 0,
        Err(e) => {
            log(&format!("stopped: {e}"));
            1
        }
    }
}

/// What the game has from the controllers and what it makes of it, in a
/// line that changes only when something a player would notice does: each
/// hand's stick, trigger and grip (to a half) and whether it has a pose,
/// the buttons held, a teleport being aimed, and where the rig stands (to
/// 10 cm) and faces (to 5 degrees). The `hands` setting logs it at each change: with controllers
/// that a bench simulates, it is the proof that they reach the game.
fn input_line(touch: &Touch, play: &Play) -> String {
    let half = |v: f32| (v * 2.0).round() / 2.0;
    let hand = |i: usize, name: &str| {
        let h = &touch.hands[i];
        format!(
            "{name} stick {:+.1} {:+.1} trigger {:.1} grip {:.1} {}",
            half(h.stick.x),
            half(h.stick.y),
            half(h.trigger),
            half(h.squeeze),
            if h.pose.is_some() { "held" } else { "no pose" }
        )
    };
    let aim = match &play.aim {
        Some(a) if a.arc.landing.is_some_and(|l| l.ok()) => ", aiming at a good spot",
        Some(_) => ", aiming at nowhere good",
        None => "",
    };
    let at = play.rig.position;
    let facing = (play.rig.rotation * Vec3::NEG_Z).with_y(0.0);
    format!(
        "{}; {}; buttons {:#x}{aim}; rig at {:+.1} {:+.1} {:+.1} facing {:.0} deg",
        hand(LEFT, "left"),
        hand(RIGHT, "right"),
        touch.buttons,
        (at.x * 10.0).round() / 10.0,
        (at.y * 10.0).round() / 10.0,
        (at.z * 10.0).round() / 10.0,
        (facing.x.atan2(-facing.z).to_degrees() / 5.0).round() * 5.0
    )
}

/// The head: the middle of the eyes, looking the way they look.
fn head_of(eyes: &[Eye]) -> Pose {
    match eyes {
        [l, r, ..] => Pose::new(
            0.5 * (l.pose.position + r.pose.position),
            l.pose.orientation.slerp(r.pose.orientation, 0.5),
        ),
        [one] => one.pose,
        [] => Pose::new(Vec3::Y * SEATED_EYES, glam::Quat::IDENTITY),
    }
}

/// What a frame shows, whichever way it is drawn.
struct Scene<'a> {
    stage: &'a Stage,
    items: &'a [Item],
    blobs: &'a [Vec4],
    light: &'a Light,
    blink: f32,
    time: f32,
}

impl<'a> Scene<'a> {
    fn frame(&self, eyes: &'a [Eye]) -> Frame<'a> {
        Frame {
            eyes,
            items: self.items,
            light: self.light,
            fade: 0.0,
            blink: self.blink,
            passthrough: false,
            time: self.time,
            blobs: self.blobs,
        }
    }
}

/// The eyes' images and what draws into them: OpenGL ES, or Vulkan.
trait Screen {
    /// The graphics the headset's session is on.
    type G: xr::Graphics;
    /// Where the meshes are kept.
    fn meshes(&mut self) -> &mut dyn MeshStore;
    /// Takes the next image and draws `scene` into it, as `eyes` (the
    /// left, the right) see it.
    fn draw<'a>(&mut self, eyes: &'a [Eye], scene: &Scene<'a>) -> Result<(), String>;
    /// The image just drawn: its width and height, and each eye's pixels
    /// as the runtime gets them (RGBA, the top row first).
    #[cfg(target_os = "linux")]
    fn read(&mut self) -> Result<(u32, u32, [Vec<u8>; 2]), String>;
    /// Gives the image to the runtime and ends the frame with it.
    fn show(
        &mut self,
        hs: &mut Headset<Self::G>,
        time: xr::Time,
        space: Space,
        views: &[xr::View],
    ) -> Result<(), String>;
    /// Before the program ends by itself.
    fn close(&mut self) {}
}

/// The eyes on OpenGL ES: a Quest's own way, and a desktop's.
struct GlScreen {
    r: Renderer,
    eyes: Eyes,
}

impl GlScreen {
    fn new(hs: &Headset, gl: glow::Context, dev: &Settings) -> Result<GlScreen, String> {
        // SAFETY: a query on the current context.
        log(&unsafe { gl.get_parameter_string(glow::RENDERER) });
        // Which of the two-eye extensions the driver has: the first thing to
        // know on a headset this has not run on.
        let mut multiview: Vec<&str> = gl
            .supported_extensions()
            .iter()
            .filter(|e| e.contains("multiview"))
            .map(String::as_str)
            .collect();
        multiview.sort_unstable();
        log(&format!("multiview: {}", multiview.join(" ")));
        // Both eyes at once where the driver can; else each on its own.
        let all = [Draw::MultiviewMsaa, Draw::Multiview, Draw::EachEye];
        let ways: Vec<Draw> = match dev.get("eyes").and_then(Draw::named) {
            Some(first) => std::iter::once(first)
                .chain(all.into_iter().filter(|d| *d != first))
                .collect(),
            None => all.to_vec(),
        };
        // SAFETY: the context is current.
        let eyes = unsafe {
            Eyes::drawn(
                hs,
                &gl,
                dev.num("scale", 1.0),
                dev.num("msaa", 4),
                dev.num("ffr", 2),
                &ways,
            )?
        };
        log(&format!(
            "{} × {} an eye, drawn {:?}",
            eyes.w, eyes.h, eyes.draw
        ));
        // SAFETY: the context is current and stays so.
        let r = unsafe { Renderer::new(gl, eyes.draw.views())? };
        Ok(GlScreen { r, eyes })
    }
}

impl Screen for GlScreen {
    type G = xr::OpenGlEs;

    fn meshes(&mut self) -> &mut dyn MeshStore {
        &mut self.r
    }

    fn draw<'a>(&mut self, placed: &'a [Eye], scene: &Scene<'a>) -> Result<(), String> {
        let (r, eyes) = (&mut self.r, &mut self.eyes);
        eyes.acquire()?;
        // Both eyes at once, or each in turn with its own view.
        let each = eyes.draw == Draw::EachEye;
        for k in 0..(if each { 2 } else { 1 }) {
            let fbo = eyes.eye(k);
            // SAFETY: the context is current; the framebuffer is this image's.
            unsafe {
                r.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
                r.gl.viewport(0, 0, eyes.w, eyes.h);
            }
            let seen = if each {
                &placed[k.min(placed.len() - 1)..][..1]
            } else {
                placed
            };
            let portal = scene.stage.portal(seen, eyes.w, eyes.h);
            r.draw_portal(&scene.frame(seen), portal.as_ref());
            // SAFETY: as above. The depth never leaves the GPU's tiles.
            unsafe {
                r.gl.invalidate_framebuffer(glow::FRAMEBUFFER, &[glow::DEPTH_ATTACHMENT]);
            }
        }
        // SAFETY: as above.
        unsafe { r.gl.flush() };
        Ok(())
    }

    #[cfg(target_os = "linux")]
    fn read(&mut self) -> Result<(u32, u32, [Vec<u8>; 2]), String> {
        let (gl, eyes) = (&self.r.gl, &self.eyes);
        // SAFETY: the context is current; the image is still ours.
        let both = unsafe { [eyes.read(gl, 0)?, eyes.read(gl, 1)?] };
        Ok((eyes.w as u32, eyes.h as u32, both))
    }

    fn show(
        &mut self,
        hs: &mut Headset,
        time: xr::Time,
        space: Space,
        views: &[xr::View],
    ) -> Result<(), String> {
        self.eyes.release()?;
        hs.end_frame(time, space, Some((&self.eyes, views)))
    }

    fn close(&mut self) {
        // SAFETY: the context is current; nothing is drawn after this.
        unsafe { self.eyes.delete(&self.r.gl) };
    }
}

/// The eyes on Vulkan: what SteamVR takes of a native program on a
/// Quest 1 (the kit's DECISIONS, D14 and D15).
#[cfg(target_os = "linux")]
struct VkScreen {
    /// Before the eyes: its pipelines are made for their pass.
    r: VkRenderer,
    eyes: pk_xr::vulkan::Eyes,
}

#[cfg(target_os = "linux")]
impl VkScreen {
    fn new(
        hs: &Headset<xr::Vulkan>,
        gpu: &std::sync::Arc<pk_xr::vulkan::Gpu>,
        dev: &Settings,
    ) -> Result<VkScreen, String> {
        log(&gpu.name);
        let mut info = pk_xr::vulkan::EyesInfo::default();
        info.scale = dev.num("scale", 1.0);
        info.samples = dev.num("msaa", 4);
        info.foveation = dev.num("ffr", 2);
        info.readable = dev.get("shot").is_some();
        let eyes = pk_xr::vulkan::Eyes::new(hs, gpu, &info)?;
        log(&format!(
            "{} × {} an eye, drawn with Vulkan",
            eyes.w, eyes.h
        ));
        let r = VkRenderer::new(&eyes)?;
        Ok(VkScreen { r, eyes })
    }
}

#[cfg(target_os = "linux")]
impl Screen for VkScreen {
    type G = xr::Vulkan;

    fn meshes(&mut self) -> &mut dyn MeshStore {
        &mut self.r
    }

    fn draw<'a>(&mut self, placed: &'a [Eye], scene: &Scene<'a>) -> Result<(), String> {
        let cmd = self.eyes.acquire()?;
        let portal = scene.stage.portal(placed, self.eyes.w, self.eyes.h);
        self.r
            .draw_portal(cmd, &self.eyes, &scene.frame(placed), portal.as_ref());
        self.eyes.submit()
    }

    fn read(&mut self) -> Result<(u32, u32, [Vec<u8>; 2]), String> {
        let both = [self.eyes.read(0)?, self.eyes.read(1)?];
        Ok((self.eyes.w as u32, self.eyes.h as u32, both))
    }

    fn show(
        &mut self,
        hs: &mut Headset<xr::Vulkan>,
        time: xr::Time,
        space: Space,
        views: &[xr::View],
    ) -> Result<(), String> {
        self.eyes.release()?;
        hs.end_frame(time, space, Some((&self.eyes, views)))
    }
}

/// What the loop is given besides the headset and its screen.
struct Setup<'a> {
    dev: Settings,
    read: ReadAsset,
    quit: Box<dyn FnMut(Duration) -> bool + 'a>,
    tuning: Tuning,
    first: Option<Beat>,
}

fn run(host: Host) -> Result<(), String> {
    let Host {
        dev,
        headset,
        read,
        quit,
    } = host;
    let mut tuning = Tuning::default();
    let known = [
        "beat",
        "stats",
        "scale",
        "msaa",
        "ffr",
        "xr_loader",
        "eyes",
        "frames",
        "shot",
        "gfx",
        "hands",
    ];
    let unknown = tuning.apply(
        dev.0
            .iter()
            .filter(|(k, _)| !known.contains(&k.as_str()))
            .map(|(k, v)| (k.as_str(), v.as_str())),
    );
    if !unknown.is_empty() {
        log(&format!("dev.txt: no such setting: {}", unknown.join(", ")));
    }
    let first = match dev.get("beat") {
        Some(name) => {
            let beat = Beat::named(name);
            if beat.is_none() {
                log(&format!("dev.txt: no beat \"{name}\""));
            }
            beat
        }
        None => None,
    };
    let info = AppInfo {
        name: "Holodeck",
        version: 1,
    };
    // On Linux, Vulkan where the runtime and the GPU have it: it is what a
    // runtime with a Vulkan compositor takes without the GL driver's help.
    #[cfg(target_os = "linux")]
    if dev.get("gfx") != Some("gles") {
        match Headset::vulkan(info) {
            Ok((hs, gpu)) => {
                log(&format!("the runtime is {}", hs.runtime));
                let screen = VkScreen::new(&hs, &gpu, &dev)?;
                drop(gpu);
                let setup = Setup {
                    dev,
                    read,
                    quit,
                    tuning,
                    first,
                };
                return play_on(hs, screen, setup);
            }
            Err(e) if dev.get("gfx") == Some("vulkan") => return Err(e),
            Err(e) => log(&format!("not on Vulkan ({e}): on OpenGL ES")),
        }
    }
    let (hs, gl) = headset(info)?;
    log(&format!("the runtime is {}", hs.runtime));
    let screen = GlScreen::new(&hs, gl, &dev)?;
    let setup = Setup {
        dev,
        read,
        quit,
        tuning,
        first,
    };
    play_on(hs, screen, setup)
}

/// The game, on a headset and its screen, until the session ends.
fn play_on<S: Screen>(mut hs: Headset<S::G>, mut screen: S, setup: Setup) -> Result<(), String> {
    let Setup {
        dev,
        read,
        mut quit,
        tuning,
        first,
    } = setup;
    log(if hs.stage.is_some() {
        "standing in the play area"
    } else {
        "no play area: seated, eyes taken as 1.6 m up"
    });
    let mut stage = Stage::new(screen.meshes())?;
    let mut audio = vp_audio::AudioEngine::with_clip_slots(hd_sim::lines::LINES.len());
    let mut play = Play::new(tuning);
    // The recorded lines, from what the app carries (`audio/`), decoded on a
    // low-priority thread; a line babbles until its recording is in.
    play.set_clips(std::sync::Arc::clone(audio.clip_bank()));
    let script = hd_sim::lines::LINES
        .iter()
        .map(|l| (l.id.to_owned(), l.text.to_owned()))
        .collect();
    if let Err(e) = vp_audio::clips::spawn_clip_loader_for(
        std::sync::Arc::clone(audio.clip_bank()),
        script,
        read,
    ) {
        log(&format!("voice clips: no loader thread: {e}"));
    }
    hs.clocks(true);

    let mut before = Touch::default();
    let mut last: Option<i64> = None;
    let mut placed = false;
    let mut stats = Stats::default();
    // A test run's end: after this many frames were shown (0: never).
    let frames: u64 = dev.num("frames", 0);
    let mut shown = 0u64;
    let (mut tick, mut said, mut said_input) = (0u64, String::new(), String::new());
    loop {
        let wait = if hs.running {
            Duration::ZERO
        } else {
            Duration::from_millis(50)
        };
        if quit(wait) || !hs.poll()? {
            break;
        }
        if !hs.running {
            last = None;
            continue;
        }
        let state = hs.begin_frame()?;
        let t0 = Instant::now();
        let now = state.predicted_display_time;
        let period = state.predicted_display_period.as_nanos().max(1);
        let dt = last.map_or(period, |l| (now.as_nanos() - l).max(0));
        last = Some(now.as_nanos());

        // The floor's space: the play area's, or the seated one lifted to
        // where a standing head would be.
        let lift = if hs.stage.is_some() {
            Vec3::ZERO
        } else {
            Vec3::Y * SEATED_EYES
        };
        let lifted = |p: Pose| Pose::new(p.position + lift, p.orientation);
        let space = Space::Stage;
        let (views, mut located) = hs.locate(now, space)?;
        for e in &mut located {
            e.pose.position += lift;
        }
        let head = to_sim(head_of(&located));
        let mut touch = hs.touch(now, space);
        if tick % 72 == 0 {
            // What the runtime makes of the controllers, said when it
            // changes: the first thing to know when hands do nothing.
            let now_said = hs.input_report(now, space);
            if now_said != said {
                log(&format!("controllers: {now_said}"));
                said = now_said;
            }
        }
        if dev.on("hands") && tick % 36 == 0 {
            log(&format!("hands: {}", hs.hands_raw(now)));
        }
        tick += 1;
        for h in &mut touch.hands {
            h.pose = h.pose.map(lifted);
        }
        let c = controls(&touch, &before);
        before = touch;
        if !placed {
            // Wherever the player stands in their room, the story starts
            // them on its spot.
            play.skip_to(first.unwrap_or(Beat::Descent), head);
            placed = true;
        }
        // A long frame (the app coming back from the system's menu) is
        // not a long step.
        let dt = ((dt as f64 * 1e-9) as f32).min(0.1);
        play.update(dt, &c, &touch, head);
        if dev.on("hands") {
            let line = input_line(&touch, &play);
            if line != said_input {
                log(&format!("input: {line}"));
                said_input = line;
            }
        }
        play.pump_audio(&mut audio);
        let buzz = play.rumble();
        for hand in [LEFT, RIGHT] {
            if buzz[hand] > 0.0 {
                hs.rumble(hand, buzz[hand], 0.04);
            }
        }
        for n in play.notices.drain(..) {
            log(&n);
        }
        let t1 = Instant::now();

        if !state.should_render {
            hs.skip_frame(now, space)?;
            continue;
        }
        // The eyes as located, without the lift (it is in the poses given
        // to the game) and placed by the rig.
        let placed_eyes = Eye::placed(to_xr(play.rig), &located);
        let (items, blobs) = stage.frame(screen.meshes(), &play)?;
        let light = stage::light(&play);
        screen.draw(
            &placed_eyes,
            &Scene {
                stage: &stage,
                items: &items,
                blobs: &blobs,
                light: &light,
                blink: play.blink(),
                time: play.time,
            },
        )?;
        #[cfg(target_os = "linux")]
        if frames > 0
            && shown + 1 >= frames
            && let Some(path) = dev.get("shot")
        {
            // A test run's last frame as a picture: both eyes as the
            // runtime gets them, the left one first.
            let (w, h, both) = screen.read()?;
            let row = w as usize * 4;
            let side: Vec<u8> = both[0]
                .chunks(row)
                .zip(both[1].chunks(row))
                .flat_map(|(l, r)| l.iter().chain(r).copied())
                .collect();
            pk_xr::headless::save_png(std::path::Path::new(path), w * 2, h, &side)?;
            log(&format!("the last frame's eyes are in {path}"));
        }
        screen.show(&mut hs, now, space, &views)?;
        shown += 1;
        if frames > 0 && shown >= frames {
            log(&format!("{shown} frames shown: the test run ends"));
            break;
        }

        stats.frame(
            dt,
            dt as f64 > 1.5e-9 * period as f64,
            t1 - t0,
            t1.elapsed(),
        );
        if dev.on("stats") && stats.n >= 360 {
            log(&stats.line());
            stats = Stats::default();
        }
    }
    // What was made on the session goes before it does.
    screen.close();
    drop(screen);
    drop(hs);
    Ok(())
}

#[derive(Default)]
struct Stats {
    n: u32,
    late: u32,
    secs: f64,
    update: Duration,
    draw: Duration,
    worst: Duration,
}

impl Stats {
    fn frame(&mut self, dt: f32, late: bool, update: Duration, draw: Duration) {
        self.n += 1;
        self.late += u32::from(late);
        self.secs += f64::from(dt);
        self.update += update;
        self.draw += draw;
        self.worst = self.worst.max(update + draw);
    }

    fn line(&self) -> String {
        let ms = |d: Duration| d.as_secs_f64() * 1e3 / f64::from(self.n.max(1));
        format!(
            "{:.1} fps, {} of {} late; cpu: update {:.2} draw {:.2} worst {:.2} ms",
            f64::from(self.n) / self.secs.max(1e-9),
            self.late,
            self.n,
            ms(self.update),
            ms(self.draw),
            self.worst.as_secs_f64() * 1e3,
        )
    }
}
