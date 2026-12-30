//! The app on the headset: Android's activity, the frame loop, the
//! controllers to the game and the game to both eyes.

use std::time::{Duration, Instant};

use android_activity::{AndroidApp, MainEvent, PollEvent};
use glam::Vec3;
use glow::HasContext as _;
use pk_xr::dev::Settings;
use pk_xr::headset::{Activity, AppInfo, Eyes, Headset, Space};
use pk_xr::touch::{LEFT, RIGHT, Touch};
use pk_xr::view::{Eye, Pose};
use rv_sim::{Config, SteerMode, spot_named};

use crate::draw::Scene;
use crate::play::{Play, Stance, controls};
use crate::render::{Frame, Light, Renderer};

fn log(s: &str) {
    pk_xr::android::log(c"Rover", s);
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
    // (README): stance=ride, spawn=<name>, mode=<steering>, stats=1,
    // scale=, msaa=, ffr=.
    let dev = app
        .external_data_path()
        .map(|p| Settings::read(&p.join("dev.txt")))
        .unwrap_or_default();
    let info = AppInfo {
        name: "Rover",
        version: 1,
    };
    // SAFETY: this thread is attached and keeps the context.
    let (mut hs, gl) = unsafe { Headset::new(activity, info)? };
    // SAFETY: a query on the current context.
    log(&unsafe { gl.get_parameter_string(glow::RENDERER) });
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
    let mut play = Play::new(Config::default());
    if let Some(m) = dev.get("mode").and_then(SteerMode::parse) {
        play.sim.set_mode(m);
    }
    if let Some(i) = dev.get("spawn").and_then(spot_named) {
        play.go_to(i);
    }
    let scene = Scene::new(&mut r, &play)?;
    let want_ride = dev.get("stance").and_then(Stance::parse) == Some(Stance::Ride);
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
        let space = Space::Stage;
        let (views, mut located) = hs.locate(now, space)?;
        for e in &mut located {
            e.pose.position += lift;
        }
        let head = head_of(&located);
        let touch = hs.touch(now, space);
        let mut c = controls(&touch, &before);
        before = touch;
        if !placed {
            // The first frame with a head: stand beside Rover, or ride it.
            play.come(head);
            c.switch_stance |= want_ride;
            placed = true;
        }
        let dt = (dt as f64 * 1e-9) as f32;
        play.update(dt, &c, head);
        let rig = play.rig(dt).then(Pose::new(lift, glam::Quat::IDENTITY));
        if play.rumble > 0.0 {
            for hand in [LEFT, RIGHT] {
                hs.rumble(hand, play.rumble, 0.06);
            }
        }
        if let Some(n) = play.notice.take() {
            log(&n);
        }
        let t1 = Instant::now();

        if !state.should_render {
            hs.end_frame(now, space, None)?;
            continue;
        }
        // The eyes as located, without the lift: it is in the rig.
        let placed_eyes = Eye::placed(
            rig,
            &located
                .iter()
                .map(|e| Eye {
                    pose: Pose::new(e.pose.position - lift, e.pose.orientation),
                    fov: e.fov,
                })
                .collect::<Vec<_>>(),
        );
        // The pad's open sky, or the forest's fog.
        let light = Light::of(play.sim.level());
        let (items, shadow) = scene.frame(&play);
        let fbo = eyes.acquire()?;
        // SAFETY: the context is current; the framebuffer is this image's.
        unsafe {
            r.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            r.gl.viewport(0, 0, eyes.w, eyes.h);
        }
        r.draw(&Frame {
            eyes: &placed_eyes,
            items: &items,
            door: play.sim.door(),
            shadow: Some(shadow),
            light: &light,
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
