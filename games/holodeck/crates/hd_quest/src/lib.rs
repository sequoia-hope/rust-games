//! Holodeck in the headset: `hd_sim`'s deck and river, drawn in both eyes
//! on a standalone Quest through `pk_xr`, with the VR Interaction
//! Playground's renderer, meshes, hands and sounds (`vp_quest`, `vp_audio`).
//!
//! `play` maps the controllers to the game and moves the player (teleport,
//! snap turn, the checkpoint); `hud` is the panels (subtitle, wrist, menu,
//! the form); `meshes` and `stage` are what this game draws beyond the
//! playground's props and hands. `holodeck-quest-shot` draws the same
//! frames on a Linux desktop.

pub mod body;
pub mod hud;
pub mod meshes;
pub mod mine_bay;
pub mod play;
pub mod sight;
pub mod sound;
pub mod works;
pub mod yard;

#[cfg(not(target_arch = "wasm32"))]
pub mod stage;

#[cfg(any(target_os = "android", target_os = "linux"))]
mod app;
#[cfg(target_os = "linux")]
pub use app::linux_main;
