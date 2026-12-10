//! Playground Kit's headset shell: what a game needs to draw itself in a
//! standalone Android headset (an Oculus/Meta Quest) with its own small GLES
//! renderer, and to look at the same frames on a desktop without one.
//!
//! - [`view`]: eyes, poses and the lens's asymmetric frustum (every target).
//! - [`touch`]: the Touch controllers' state as plain data, so a game's
//!   mapping from controllers to its inputs is testable anywhere.
//! - [`dev`]: `key=value` settings files (a test run's options on a headset).
//! - [`gl`]: the GLSL header for one view or two (multiview) and a program
//!   compiler (not on wasm).
//! - [`headless`]: a surfaceless GLES context and an offscreen target with
//!   a PNG writer, for pictures of the headset's renderer (Linux).
//! - `headset` (Android): the OpenXR runtime with no loader library, the
//!   EGL context, the session and its frame loop, the eyes' multiview
//!   swapchain at 4× MSAA, the controllers and their rumble; `android`:
//!   logcat.
//!
//! It is lifted from Midnight Playground's Quest 1 client (`mp_quest`,
//! DECISIONS D1258) and made game-free: the game brings its renderer, its
//! `android_main` and its manifest; `apk.sh` beside this crate packages it.

pub mod dev;
#[cfg(not(target_arch = "wasm32"))]
pub mod gl;
#[cfg(target_os = "linux")]
pub mod headless;
pub mod touch;
pub mod view;

#[cfg(target_os = "android")]
pub mod android;
#[cfg(target_os = "android")]
pub mod headset;
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
mod manifest;
#[cfg(target_os = "android")]
mod runtime;

/// The OpenXR bindings this crate speaks, for what a game does beyond it.
#[cfg(target_os = "android")]
pub use openxr;

/// The GLES bindings the contexts here are made for.
#[cfg(not(target_arch = "wasm32"))]
pub use glow;
