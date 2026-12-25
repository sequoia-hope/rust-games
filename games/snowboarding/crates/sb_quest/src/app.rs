//! The app on the headset: Android's activity, the frame loop, the head
//! and the controllers to the game and the game to both eyes and the ears.

use std::time::{Duration, Instant};

use android_activity::{AndroidApp, MainEvent, PollEvent};
use glam::Vec3;
use glow::HasContext as _;
use pk_xr::dev::Settings;
use pk_xr::headset::{Activity, AppInfo, Eyes, Headset, Space};
use pk_xr::touch::{LEFT, RIGHT};
use pk_xr::view::{Eye, Pose};
use sb_sim::course::CourseId;
use sb_sim::race::{Mode, State};
use sb_sim::rider::Phase;

use crate::audio::{Ride, Sound};
use crate::draw::Scene;
use crate::pilot::{Pilot, Style};
use crate::play::{Body, Play, Screen, Setup, View};
use crate::render::Renderer;
use crate::tuning::Tuning;

fn log(s: &str) {
    pk_xr::android::log(c"Snowboarding", s);
}

/// Where the eyes are taken to be above the floor when the runtime has no
/// play area (its seated space starts at the head).
const SEATED_EYES: f32 = 1.6;

/// The options of `dev.txt` that are not numbers of the tuning.
const OPTIONS: [&str; 9] = [
    "course", "mode", "rider", "view", "demo", "stats", "scale", "msaa", "ffr",
];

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
    // (README): course=, mode=, rider=, view=, demo=body|sticks, stats=1,
    // scale=, msaa=, ffr=, and any number of the tuning by its name.
    let dev = app
        .external_data_path()
        .map(|p| Settings::read(&p.join("dev.txt")))
        .unwrap_or_default();
    let (tuning, unknown) = Tuning::with(
        dev.0
            .iter()
            .filter(|(k, _)| !OPTIONS.contains(&k.as_str()))
            .map(|(k, v)| (k.as_str(), v.as_str())),
    );
    if !unknown.is_empty() {
        log(&format!("dev.txt: not an option: {}", unknown.join(", ")));
    }
    let setup = Setup {
        course: dev
            .get("course")
            .and_then(CourseId::from_key)
            .unwrap_or(CourseId::Crystal),
        mode: dev
            .get("mode")
            .and_then(Mode::from_key)
            .unwrap_or(Mode::TimeAttack),
        character: dev.num("rider", 0),
        view: dev.get("view").and_then(View::parse).unwrap_or(View::Ride),
    };
    let info = AppInfo {
        name: "Snowboarding",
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
    let atlas = Scene::atlas();
    // SAFETY: the context is current and stays so.
    let mut r = unsafe { Renderer::new(gl, 2, &atlas)? };
    let mut play = Play::new(tuning, setup);
    let mut scene = Scene::new(&mut r, &play, atlas)?;
    let sound = Sound::new(tuning.sound, tuning.music);
    log(&format!("sound: {}", sound.status));
    // A run on a headset nobody is wearing: a scripted player rides, over
    // and over, for the frame times.
    let mut demo = dev
        .get("demo")
        .and_then(Style::parse)
        .map(|style| Pilot::new(style, 0.85, play.session.course.seed ^ 0x51));
    hs.clocks(true);

    let mut last: Option<i64> = None;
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
        let mut touch = hs.touch(now, space);
        for hand in &mut touch.hands {
            if let Some(p) = &mut hand.pose {
                p.position += lift;
            }
        }
        let dt = (dt as f64 * 1e-9) as f32;
        let mut body = Body {
            head: head_of(&located),
            touch,
        };
        if let Some(pilot) = &mut demo {
            // The pilot's hands and leans, on the head the headset has.
            pilot.home = Pose::new(
                play.stand.map_or(body.head.position, |s| s.at),
                body.head.orientation,
            );
            let scripted = pilot.body(&play, dt);
            body.touch = scripted.touch;
            body.head.position = scripted.head.position;
            if play.screen == Screen::Results {
                play.start(body.head);
            }
        }
        play.update(dt, &body);
        scene.follow(&mut r, &mut play)?;

        for cue in play.cues.drain(..) {
            sound.cue(cue);
        }
        let me = &play.session.player().rider;
        sound.ride(&Ride {
            speed: if play.session.state == State::Running {
                me.speed()
            } else {
                0.0
            },
            edge: (me.spray + me.skid).min(1.0),
            airborne: me.phase != Phase::Ground,
            riding: play.screen == Screen::Riding,
        });
        for hand in [LEFT, RIGHT] {
            if play.rumble[hand] > 0.02 {
                hs.rumble(hand, play.rumble[hand], 0.05);
            }
        }
        let t1 = Instant::now();

        if !state.should_render {
            hs.end_frame(now, space, None)?;
            continue;
        }
        // The eyes as the headset has them, whatever a demo does to the
        // body: the picture must follow the real head.
        let placed = Eye::placed(play.rig(), &located);
        let drawn = scene.frame(&play, &body, &placed);
        let fbo = eyes.acquire()?;
        // SAFETY: the context is current; the framebuffer is this image's.
        unsafe {
            r.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            r.gl.viewport(0, 0, eyes.w, eyes.h);
        }
        scene.draw(&mut r, &play, &drawn, &placed, eyes.h);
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
            r.drawn,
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
    calls: u32,
    triangles: u32,
}

impl Stats {
    fn frame(&mut self, dt: f32, late: bool, update: Duration, draw: Duration, drawn: (u32, u32)) {
        self.n += 1;
        self.late += u32::from(late);
        self.secs += f64::from(dt);
        self.update += update;
        self.draw += draw;
        self.worst = self.worst.max(update + draw);
        self.calls = self.calls.max(drawn.0);
        self.triangles = self.triangles.max(drawn.1);
    }

    fn line(&self) -> String {
        let ms = |d: Duration| d.as_secs_f64() * 1e3 / f64::from(self.n.max(1));
        format!(
            "{:.1} fps, {} of {} late; cpu: update {:.2} draw {:.2} worst {:.2} ms; at most {} draw calls, {} triangles",
            f64::from(self.n) / self.secs.max(1e-9),
            self.late,
            self.n,
            ms(self.update),
            ms(self.draw),
            self.worst.as_secs_f64() * 1e3,
            self.calls,
            self.triangles,
        )
    }
}
