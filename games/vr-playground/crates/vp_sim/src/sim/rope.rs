//! Rope arrows, hand-over-hand rope pulling, drawbridge lowering, and ziplines.
//! Implemented in Phase 2 (`bow-mech`).

use super::*;

/// Visual description of a live rope or zipline curve.
#[derive(Clone, Debug, PartialEq)]
pub struct RopeView {
    pub points: Vec<Vec3>,
    pub taut: bool,
    pub tail: Option<Vec3>,
    pub is_zipline: bool,
}

#[derive(Clone, Debug, Default)]
pub(super) struct RopeState {}

impl Sim {
    pub(super) fn step_rope(&mut self, _dt: f32) {}

    pub(super) fn on_arrow_loose_rope(&mut self, _arrow: usize, _bow: usize) {}

    pub(super) fn on_arrow_hit_rope(
        &mut self,
        _arrow: usize,
        _collider: ColliderHandle,
        _struck: Option<usize>,
        _at: Vec3,
    ) {
    }

    pub(super) fn reset_rope(&mut self, _station: usize) {}

    pub fn rope_views(&self) -> Vec<RopeView> {
        let _ = &self.rope;
        Vec::new()
    }
}
