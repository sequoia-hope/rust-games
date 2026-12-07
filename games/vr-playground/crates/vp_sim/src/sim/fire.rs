//! Flaming arrows, fire sources, spreading ignition, and burnt collapse.
//! Implemented in Phase 2 (`bow-mech`).

use super::*;

/// Visual description of an active flame for the renderer and audio loops.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlameView {
    pub pos: Vec3,
    pub radius: f32,
    pub scale: f32,
}

#[derive(Clone, Debug, Default)]
pub(super) struct FireState {}

impl Sim {
    pub(super) fn step_fire(&mut self, _dt: f32) {}

    pub(super) fn on_arrow_hit_fire(&mut self, _arrow: usize, _at: Vec3) {}

    pub(super) fn reset_fire(&mut self, _station: usize) {}

    pub fn flame_views(&self) -> Vec<FlameView> {
        Vec::new()
    }

    pub(super) fn prop_burning(&self, _i: usize) -> (bool, f32) {
        let _ = &self.fire;
        (false, 0.0)
    }
}
