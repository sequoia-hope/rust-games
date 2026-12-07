//! Beacon Ridge bow story minigame (Task M1).
//! Implemented in Phase 3 (`bow-game`).

use crate::Sim;
use crate::room::{ButtonSpawn, Piece, PropSpawn};

#[derive(Clone, Debug, Default)]
pub(crate) struct BowAreaState {}

pub fn pieces() -> Vec<Piece> {
    Vec::new()
}

pub fn props() -> Vec<PropSpawn> {
    Vec::new()
}

pub fn buttons() -> Vec<ButtonSpawn> {
    Vec::new()
}

impl Sim {
    pub(crate) fn init_bow_area(&mut self) {}

    pub(crate) fn step_bow_area(&mut self, _dt: f32) {
        let _ = (
            &self.bow_area_state,
            self.fixture_x(0),
            self.is_prop_hidden(0),
        );
    }

    pub(crate) fn reset_bow_area(&mut self) {
        if false {
            self.set_prop_locked(0, false);
            self.set_fixture_x(0, 0.0);
            self.pin_prop(0, crate::Pose::IDENTITY);
        }
    }
}
