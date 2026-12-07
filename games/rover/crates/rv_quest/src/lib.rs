//! Rover in the headset: the same simulation as the desktop and the
//! training environment (`rv_sim`), drawn by a small GLES renderer in both
//! eyes at once, on a standalone Quest through `pk_xr`.
//!
//! Stand beside Rover on the test pad and drive it like the real robot with
//! its remote, or ride on its mast (`play`). `rover-quest-shot` draws the
//! same frames on a Linux desktop, headless, to look at without a headset.

pub mod mesh;
pub mod play;
pub mod scene;

#[cfg(not(target_arch = "wasm32"))]
pub mod draw;
#[cfg(not(target_arch = "wasm32"))]
pub mod render;

#[cfg(target_os = "android")]
mod app;
