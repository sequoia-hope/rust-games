//! Relay Depot pistol & drone story minigame (Task M2).
//! Implemented in Phase 3 (`gun-game`).

use crate::Sim;
use crate::room::{ButtonSpawn, Piece, PropSpawn};

#[derive(Clone, Debug, Default)]
pub(crate) struct GunAreaState {}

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
    pub(crate) fn init_gun_area(&mut self) {}

    pub(crate) fn step_gun_area(&mut self, _dt: f32) {
        let _ = &self.gun_area_state;
    }

    pub(crate) fn reset_gun_area(&mut self) {}
}
