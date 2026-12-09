//! The app on the headset: Android's activity, the frame loop, the
//! controllers to the game, the game to both eyes, and the headset's
//! cameras under them where the picture is clear.

use std::time::{Duration, Instant};

use android_activity::{AndroidApp, MainEvent, PollEvent};
use glam::Vec3;
use glow::HasContext as _;
use pk_xr::dev::Settings;
use pk_xr::headset::{Activity, AppInfo, Eyes, Headset, Space};
use pk_xr::touch::{LEFT, RIGHT, Touch};
use pk_xr::view::{Eye, Pose};
use vp_sim::Tuning;

use crate::draw::Scene;
use crate::env_mesh;
use crate::play::{Play, controls, to_sim};
use crate::render::{Frame, Renderer};
use crate::scene;

fn log(s: &str) {
    pk_xr::android::log(c"Playground", s);
}

/// Where the eyes are taken to be above the floor when the runtime has no
/// play area (its seated space starts at the head).
const SEATED_EYES: f32 = 1.6;

#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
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
    if let Err(e) = run(&app, activity) {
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

fn run(app: &AndroidApp, activity: Activity) -> Result<(), String> {
    // `dev.txt` beside the app's external files: options for a test run
    // (README): station=<1..5>, stats=1, passthrough=0, scale=, msaa=, ffr=,
    // and any of vp_sim's tuning numbers (catch_radius=0.2 …).
    let dev = app
        .external_data_path()
        .map(|p| Settings::read(&p.join("dev.txt")))
        .unwrap_or_default();
    let mut tuning = Tuning::default();
    let known = ["station", "stats", "passthrough", "scale", "msaa", "ffr"];
    let unknown = tuning.apply(
        dev.0
            .iter()
            .filter(|(k, _)| !known.contains(&k.as_str()))
            .map(|(k, v)| (k.as_str(), v.as_str())),
    );
    if !unknown.is_empty() {
        log(&format!("dev.txt: no such setting: {}", unknown.join(", ")));
    }
    let info = AppInfo {
        name: "VR Interaction Playground",
        version: 1,
    };
    // SAFETY: this thread is attached and keeps the context.
    let (mut hs, gl) = unsafe { Headset::new(activity, info)? };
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
    log(&format!("OpenXR extensions: {}", hs.extensions.join(" ")));
    // The cameras, if the system lets an app have them.
    let passthrough = if dev.get("passthrough") == Some("0") {
        log("passthrough: off (dev.txt)");
        false
    } else {
        match hs.start_passthrough() {
            Ok(()) => {
                log("passthrough: available");
                true
            }
            Err(e) => {
                log(&format!("passthrough: not available: {e}"));
                false
            }
        }
    };
    // SAFETY: the context is current.
    let mut eyes = unsafe {
        Eyes::new(
            &hs,
            &gl,
            dev.num("scale", 1.0),
            dev.num("msaa", 4),
            dev.num("ffr", 2),
        )?
    };
    log(&format!(
        "{} × {} an eye; {}",
        eyes.w,
        eyes.h,
        if hs.stage.is_some() {
            "standing in the play area"
        } else {
            "no play area: seated, eyes taken as 1.6 m up"
        }
    ));
    // SAFETY: the context is current and stays so.
    let mut r = unsafe { Renderer::new(gl, 2)? };
    let mut scene = Scene::new(&mut r)?;
    let mut audio = vp_audio::AudioEngine::new();
    let mut play = Play::new(tuning);
    // The characters' recorded lines, from the APK's assets (`audio/`),
    // decoded on a low-priority thread; lines babble until theirs arrive.
    play.set_clips(std::sync::Arc::clone(audio.clip_bank()));
    let assets = app.asset_manager();
    let read = move |rel: &str| -> Option<Vec<u8>> {
        let name = std::ffi::CString::new(rel).ok()?;
        let mut asset = assets.open(&name)?;
        asset.buffer().ok().map(<[u8]>::to_vec)
    };
    match vp_audio::clips::spawn_clip_loader(std::sync::Arc::clone(audio.clip_bank()), read) {
        Ok(_) => {}
        Err(e) => log(&format!("voice clips: no loader thread: {e}")),
    }
    let first = dev.num("station", 1usize).saturating_sub(1);
    hs.clocks(true);

    let mut before = Touch::default();
    let mut last: Option<i64> = None;
    let mut placed = false;
    let mut stats = Stats::default();
    let mut quit = false;
    while !quit {
        let wait = if hs.running {
            Duration::ZERO
        } else {
            Duration::from_millis(50)
        };
        app.poll_events(Some(wait), |ev| {
            if let PollEvent::Main(MainEvent::Destroy) = ev {
                quit = true;
            }
        });
        if !hs.poll()? {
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
        for h in &mut touch.hands {
            h.pose = h.pose.map(lifted);
        }
        let c = controls(&touch, &before);
        before = touch;
        if !placed {
            play.go_to(first, head);
            placed = true;
        }
        let dt = (dt as f64 * 1e-9) as f32;
        play.update(dt, &c, &touch, head);
        play.pump_audio(&mut audio);
        let light = env_mesh::light_for_sim(&play.sim);
        let buzz = play.rumble();
        for hand in [LEFT, RIGHT] {
            if buzz[hand] > 0.0 {
                hs.rumble(hand, buzz[hand], 0.04);
            }
        }
        for n in play.notices.drain(..) {
            log(&n);
        }
        let shown = passthrough && play.wants_passthrough();
        hs.set_passthrough(shown)?;
        let t1 = Instant::now();

        if !state.should_render {
            hs.end_frame(now, space, None)?;
            continue;
        }
        // The eyes as located, without the lift (it is in the poses given
        // to the game) and placed by the rig.
        let rig = crate::play::to_xr(play.rig);
        let placed_eyes = Eye::placed(rig, &located);
        let (parts, blobs) = scene::parts(
            &play.sim.prop_views(),
            &play.sim.hand_views(),
            &play.sim.button_views(),
            play.head.position,
            play.time,
        );
        scene.ink(&mut r, play.sim.strokes(), play.sim.ink_rev())?;
        scene.panels(&mut r, &play)?;
        let mut parts = parts;
        if let Some(aim) = &play.aim {
            parts.extend(scene::teleport_parts(aim));
        }
        parts.extend(scene::harpoon_parts(&play.sim));
        parts.extend(scene::minigame_parts(&play.sim, play.time));
        parts.extend(scene::hud_parts(&play));
        if let Some(smoke) = scene.smoke(&mut r, &play.sim, play.head.position, play.time)? {
            parts.push(smoke);
        }
        let items = scene.items(&parts);
        let fbo = eyes.acquire()?;
        // SAFETY: the context is current; the framebuffer is this image's.
        unsafe {
            r.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            r.gl.viewport(0, 0, eyes.w, eyes.h);
        }
        r.draw(&Frame {
            eyes: &placed_eyes,
            items: &items,
            light: &light,
            fade: play.fade(),
            blink: play.blink(),
            passthrough: shown,
            time: play.time,
            blobs: &blobs,
        });
        // SAFETY: as above. The depth never leaves the GPU's tiles.
        unsafe {
            r.gl.invalidate_framebuffer(glow::FRAMEBUFFER, &[glow::DEPTH_ATTACHMENT]);
            r.gl.flush();
        }
        eyes.release()?;
        hs.end_frame(now, space, Some((&eyes, &views)))?;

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
