//! Web glue: the page (`web/index.html`) picks WebGPU or WebGL2, loads this
//! module and calls [`run`]. The client publishes its state on the page's
//! status global (`window.__rover`) each frame: the loader's contract
//! (`state`, `frames`, `ready`) and the latest observation (`obs`, JSON).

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
    for key in ["mode", "spawn", "camera", "drive", "eye", "door"] {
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

fn publish(d: Res<Driver>, mut frames: Local<u64>) {
    *frames += 1;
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
