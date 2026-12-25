//! Snowboarding in the headset: the flat game's simulation (`sb_sim`)
//! ridden in first person on a standalone Quest through `pk_xr`, drawn in
//! both eyes at once by a small GLES renderer of its own (no Bevy: a
//! Quest 1 has about a hundredth of a desktop's GPU).
//!
//! The player stands on the board: leaning carves, a crouch and a spring
//! jumps, a grip grabs, and the sticks do it all for a player who sits
//! (`play`). `snowboarding-quest-shot` draws the same frames on a Linux
//! desktop, headless, and `snowboarding-quest-play` rides whole runs with a
//! scripted body (`pilot`) and says how they went and how calm the view
//! stayed: what there is to check without a headset on.

pub mod hud;
pub mod mesh;
pub mod pilot;
pub mod play;
pub mod scene;
pub mod text;
pub mod tuning;
pub mod world;

#[cfg(not(target_arch = "wasm32"))]
pub mod audio;
#[cfg(not(target_arch = "wasm32"))]
pub mod draw;
#[cfg(not(target_arch = "wasm32"))]
pub mod render;

#[cfg(target_os = "android")]
mod app;
