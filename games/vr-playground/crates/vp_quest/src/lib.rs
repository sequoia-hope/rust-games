//! The VR Interaction Playground in the headset: `vp_sim`'s room of
//! stations, drawn in both eyes at once by a small GLES renderer on a
//! standalone Quest through `pk_xr`, with the headset's cameras under the
//! picture where it is clear (passthrough).
//!
//! `play` maps the controllers to the simulation's hands and moves the
//! player between stations; `scene` says what a frame draws;
//! `playground-quest-shot` draws the same frames on a Linux desktop.

pub mod char_mesh;
pub mod hud;
pub mod mesh;
pub mod panels;
pub mod play;
pub mod scene;
pub mod text;

#[cfg(not(target_arch = "wasm32"))]
pub mod draw;
#[cfg(not(target_arch = "wasm32"))]
pub mod env_mesh;
#[cfg(not(target_arch = "wasm32"))]
pub mod render;
#[cfg(target_os = "linux")]
pub mod render_vk;

#[cfg(all(target_os = "android", feature = "app"))]
mod app;
