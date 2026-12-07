//! Padlocks on hasps and breakable props that shatter into capped debris.
//! Implemented in Phase 2 (`gun-mech`).

use super::*;

/// Maximum live ephemeral debris props at one time.
pub const MAX_DEBRIS: usize = 40;

#[derive(Clone, Debug, Default)]
pub(super) struct DestructState {}

impl Sim {
    pub(super) fn step_destruct(&mut self, _dt: f32) {}

    pub(super) fn on_shot_destruct(
        &mut self,
        _from: Vec3,
        _dir: Vec3,
        _struck: Option<usize>,
        _at: Vec3,
    ) {
    }

    pub(super) fn on_arrow_hit_destruct(&mut self, _struck: Option<usize>, _at: Vec3, _v: Vec3) {}

    pub(super) fn reset_destruct(&mut self, _station: usize) {}

    pub fn live_debris_count(&self) -> usize {
        let _ = &self.destruct;
        0
    }

    pub(super) fn is_debris(&self, _i: usize) -> bool {
        false
    }
}
