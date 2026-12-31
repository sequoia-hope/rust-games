//! Web glue: the page (`web/index.html`) picks WebGPU or WebGL2, loads this
//! module and calls [`run`]. The client publishes its state on the page's
//! status global (`window.__rover`) each frame: the loader's contract
//! (`state`, `frames`, `ready`), the latest observation (`obs`, JSON) and
//! what the frame drew (`drawn`, JSON: the frame's number and the time the
//! game gave it, how many frames were timed by the display's clock and how
//! many not, where Rover was drawn, the camera's eye and the way it looks),
//! which `tools/motion.mjs` records to see how evenly things move.

use bevy::prelude::*;
use pk_shell::{Inbox, bridge};
use wasm_bindgen::prelude::*;

use crate::Launch;
use crate::drive::Driver;

#[wasm_bindgen]
pub fn run() {
    bridge::install("__rover", &[]);
    let search = web_sys::window()
        .and_then(|w| w.location().search().ok())
        .unwrap_or_default();
    let q = pk_shell::params::Params::from_query(&search);
    let mut launch = Launch::default();
    for key in ["mode", "spawn", "camera", "drive", "eye", "door", "pan"] {
        if let Some(v) = q.get(key)
            && let Err(e) = launch.apply(key, v)
        {
            web_sys::console::warn_1(&e.into());
        }
    }
    let mut app = crate::app(launch);
    app.add_systems(Last, (publish, take_screenshot));
    app.run();
}

/// The page's user-gesture hook (nothing needs one yet: no sound).
#[wasm_bindgen]
pub fn gesture(_kind: &str) {}

static SCREENSHOT: Inbox<String> = Inbox::new();

/// Saves the next frame as a download named `name` (a test hook);
/// sets the global's `shot` to the name when done.
#[wasm_bindgen]
pub fn screenshot(name: String) {
    SCREENSHOT.put(name);
}

fn take_screenshot(mut commands: Commands) {
    use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
    let Some(name) = SCREENSHOT.take() else {
        return;
    };
    let done = name.clone();
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(name))
        .observe(move |_: On<ScreenshotCaptured>| {
            bridge::set("shot", done.as_str());
        });
}

fn publish(
    d: Res<Driver>,
    time: Res<Time>,
    camera: Query<&Transform, With<crate::camera::MainCamera>>,
    clock: Option<Res<pk_shell::clock::DisplayClock>>,
    mut frames: Local<u64>,
) {
    *frames += 1;
    if let Ok(eye) = camera.single() {
        let (a, b, t) = d.between();
        let at = Vec3::from(a.chassis.position).lerp(Vec3::from(b.chassis.position), t);
        let turn = Quat::from_array(a.chassis.rotation)
            .slerp(Quat::from_array(b.chassis.rotation), t)
            * Vec3::NEG_Z;
        let look = eye.forward();
        // How many frames took their time from the display, how many not.
        let (by_display, not) = clock.map_or((0, 0), |c| (c.display, c.fallback));
        let drawn = format!(
            "{{\"f\":{},\"dt\":{},\"clock\":[{},{}],\"rover\":[{},{},{},{}],\"eye\":[{},{},{}],\"look\":[{},{},{}]}}",
            *frames,
            time.delta_secs_f64(),
            by_display,
            not,
            at.x,
            at.y,
            at.z,
            turn.x.atan2(-turn.z),
            eye.translation.x,
            eye.translation.y,
            eye.translation.z,
            look.x,
            look.y,
            look.z
        );
        bridge::set("drawn", drawn.as_str());
    }
    bridge::set("frames", *frames as f64);
    bridge::set("backend", pk_shell::backend());
    if *frames > 2 {
        bridge::set("state", "running");
        bridge::set("ready", true);
    }
    let o = &d.obs;
    let obs = format!(
        "{{\"t\":{},\"speed\":{},\"pos\":[{},{},{}],\"mode\":\"{}\"}}",
        o.time,
        o.forward_speed(),
        o.position[0],
        o.position[1],
        o.position[2],
        d.sim.mode().name()
    );
    bridge::set("obs", obs.as_str());
}
