//! Web glue: the page (`web/index.html`) picks WebGPU or WebGL2, loads
//! this module and calls [`run`]. Status goes out on `window.__sb` each
//! frame; [`gesture`] is called inside the page's input handlers, where
//! the browser lets sound start; [`screenshot`] saves the next frame as a
//! download (a test hook: headless Chrome does not composite a WebGPU
//! canvas into its own screenshots).

use crate::options::Options;
use crate::quality::{Device, Governor, Quality};
use crate::status::Status;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use js_sys::{Object, Reflect};
use std::sync::Mutex;
use wasm_bindgen::prelude::*;

static SCREENSHOT: Mutex<Option<String>> = Mutex::new(None);

#[wasm_bindgen]
pub fn run() {
    let window = web_sys::window().expect("a window");
    let search = window.location().search().unwrap_or_default();
    let mut o = Options::from_query(&search);
    let choice = o.quality.unwrap_or_else(crate::quality::saved);
    o.quality = Some(choice);
    let device = device();
    let quality = Quality::for_device(choice, &device);
    // Before there is a window: winit then makes the canvas at this ratio.
    if let Some(pr) = page_number("pageDpr").and_then(|page| quality.pixel_ratio(page as f32)) {
        set_page_dpr(pr);
    }
    crate::audio::set_output(crate::quality::sound(o.latency, o.rate, &device));
    let mut app = App::new();
    app.insert_resource(quality).insert_resource(device);
    crate::window(&mut app, &o);
    crate::game(&mut app, o);
    app.add_systems(First, pixel_ratio.after(crate::quality::govern))
        .add_systems(Last, (publish, take_screenshot));
    app.run();
}

/// What the page found out about the device (`__sb.device`: the page
/// asks before the wasm is even downloaded, for its own report).
fn device() -> Device {
    let get = |o: &JsValue, k: &str| Reflect::get(o, &JsValue::from_str(k)).ok();
    let Some(d) = web_sys::window()
        .and_then(|w| get(&w, "__sb"))
        .and_then(|sb| get(&sb, "device"))
        .filter(|d| d.is_object())
    else {
        return Device::default();
    };
    let num = |k: &str| get(&d, k).and_then(|v| v.as_f64()).unwrap_or(0.0);
    Device {
        android: get(&d, "android").is_some_and(|v| v.is_truthy()),
        cores: num("cores") as u32,
        memory: num("memory") as f32,
        renderer: get(&d, "renderer")
            .and_then(|v| v.as_string())
            .unwrap_or_default(),
    }
}

/// A number the page keeps on `__sb`.
fn page_number(key: &str) -> Option<f64> {
    let sb = Reflect::get(web_sys::window()?.as_ref(), &JsValue::from_str("__sb")).ok()?;
    Reflect::get(&sb, &JsValue::from_str(key)).ok()?.as_f64()
}

/// `__sb.setDpr(pr)`: the page makes `window.devicePixelRatio` read `pr`
/// (`index.html`), which is where winit takes the canvas's size in pixels
/// and every pointer's position from.
fn set_page_dpr(pr: f32) {
    let call = || {
        let sb = Reflect::get(web_sys::window()?.as_ref(), &JsValue::from_str("__sb")).ok()?;
        let f = Reflect::get(&sb, &JsValue::from_str("setDpr")).ok()?;
        f.dyn_ref::<js_sys::Function>()?
            .call1(&sb, &JsValue::from_f64(pr as f64))
            .ok()
    };
    call();
}

/// The canvas's CSS box at `pr` pixels per CSS pixel, or `None` before the
/// page has laid it out.
fn canvas_pixels(pr: f32) -> Option<(u32, u32)> {
    let canvas = web_sys::window()?.document()?.get_element_by_id("game")?;
    let (w, h) = (canvas.client_width(), canvas.client_height());
    (w > 0 && h > 0).then(|| {
        (
            (w as f32 * pr).round().max(1.0) as u32,
            (h as f32 * pr).round().max(1.0) as u32,
        )
    })
}

/// Draws the canvas at the quality's pixels per CSS pixel.
///
/// The page already caps the ratio by making `window.devicePixelRatio`
/// read less than the screen's (1.5 on a phone), and winit, which sizes
/// the canvas and scales every touch and click by that number, is none the
/// wiser. A lower tier is the same trick with a lower number: the page's
/// number is set ([`set_page_dpr`]; [`run`] does it before there is a
/// window, so a tier picked at the start is simply the ratio the game
/// starts at), and on a step down in the middle of a run, which winit
/// would not notice until the next resize, the window is told too: its
/// scale factor and its size in pixels, the canvas's CSS box at the new
/// ratio. Pointers stay right throughout, since winit's own ratio is the
/// one drawn at. (Bevy's scale factor *override* would not do: it divides
/// the same pixels into other logical ones, and leaves winit's touch
/// positions scaled by the old ratio; Midnight Playground's D1195.)
///
/// At High, which is everything that is not an Android phone unless its
/// player asks for less, nothing here runs: `Quality::pixel_ratio` is
/// `None`, and the canvas is the page's and winit's as it always was. The
/// one exception is High come back to: the menu's QUALITY row turned up
/// from a lower tier, whose ratio the page still has (`__sb.dpr` under
/// `__sb.pageDpr`), is the same step the other way, to the page's own.
fn pixel_ratio(quality: Res<Quality>, mut windows: Query<&mut Window, With<PrimaryWindow>>) {
    let Some(page) = page_number("pageDpr").map(|p| p as f32) else {
        return;
    };
    let pr = match quality.pixel_ratio(page) {
        Some(pr) => pr,
        None if page_number("dpr").is_some_and(|now| (now as f32) < page - 1e-3) => page,
        None => return,
    };
    let Ok(mut w) = windows.single_mut() else {
        return;
    };
    let r = &w.bypass_change_detection().resolution;
    let want = canvas_pixels(pr);
    let sized = want.is_none_or(|s| s == (r.physical_width(), r.physical_height()));
    if sized && (r.scale_factor() - pr).abs() <= 1e-3 {
        return;
    }
    set_page_dpr(pr);
    w.resolution.set_scale_factor(pr);
    if let Some((cw, ch)) = want {
        w.resolution.set_physical_resolution(cw, ch);
    }
}

#[cfg(sb_webgl2)]
const BACKEND: &str = "webgl2";
#[cfg(not(sb_webgl2))]
const BACKEND: &str = "webgpu";

#[wasm_bindgen]
pub fn backend() -> String {
    BACKEND.into()
}

/// Called by the page inside a user gesture.
#[wasm_bindgen]
pub fn gesture() {
    crate::audio::gesture();
}

/// The sound's state, as JSON (`window.__sb.audio()`: a test hook, and
/// what the page's `?stats=1` readout and its reports show of the sound).
#[wasm_bindgen]
pub fn audio_status() -> String {
    crate::audio::status()
}

#[wasm_bindgen]
pub fn screenshot(name: String) {
    *SCREENSHOT.lock().unwrap_or_else(|e| e.into_inner()) = Some(name);
}

fn take_screenshot(mut commands: Commands) {
    use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
    let Some(name) = SCREENSHOT.lock().unwrap_or_else(|e| e.into_inner()).take() else {
        return;
    };
    let done = name.clone();
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(name))
        .observe(move |_: On<ScreenshotCaptured>| {
            if let Some(w) = web_sys::window()
                && let Ok(sb) = Reflect::get(&w, &JsValue::from_str("__sb"))
                && let Some(sb) = sb.dyn_ref::<Object>()
            {
                set(sb, "shot", done.as_str());
            }
        });
}

fn set(o: &Object, k: &str, v: impl Into<JsValue>) {
    let _ = Reflect::set(o, &JsValue::from_str(k), &v.into());
}

/// Tells the page's log (`__sb.report`, to `logs/client.jsonl`) the
/// quality the game starts at and each step down, with the frame time
/// that asked for it: what a real phone was given, and whether it held.
fn report_quality(sb: &Object, q: &Quality, frame_ms: f32) {
    let Ok(report) = Reflect::get(sb, &JsValue::from_str("report")) else {
        return;
    };
    let Some(report) = report.dyn_ref::<js_sys::Function>() else {
        return;
    };
    let extra = Object::new();
    set(&extra, "quality", q.tier.key());
    set(&extra, "scale", q.scale);
    set(&extra, "picked", q.adaptive);
    set(&extra, "frameMs", frame_ms);
    let _ = report.call2(sb, &JsValue::from_str("quality"), &extra);
}

fn publish(
    st: Res<Status>,
    quality: Res<Quality>,
    governor: Res<Governor>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut reported: Local<Option<Quality>>,
) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Ok(sb) = Reflect::get(&window, &JsValue::from_str("__sb")) else {
        return;
    };
    let Some(sb) = sb.dyn_ref::<Object>() else {
        return;
    };
    set(sb, "frames", st.frames as f64);
    set(sb, "backend", BACKEND);
    set(sb, "quality", quality.tier.key());
    set(sb, "frameMs", governor.frame_ms);
    if let Ok(w) = windows.single() {
        set(sb, "ratio", w.resolution.scale_factor());
    }
    if *reported != Some(*quality) {
        report_quality(sb, &quality, governor.frame_ms);
        *reported = Some(*quality);
    }
    set(sb, "screen", st.screen);
    set(sb, "state", st.state);
    set(sb, "course", st.course);
    set(sb, "mode", st.mode);
    set(sb, "time", st.time);
    set(sb, "s", st.s);
    set(sb, "speed", st.speed);
    set(sb, "phase", st.phase);
    set(sb, "score", st.score);
    set(sb, "tricks", st.tricks as f64);
    set(sb, "crashes", st.crashes);
    set(sb, "place", st.place as f64);
    set(
        sb,
        "finish",
        st.finish
            .map_or(JsValue::NULL, |f| JsValue::from_f64(f as f64)),
    );
    set(sb, "lastTrick", st.last_trick.as_str());
}
