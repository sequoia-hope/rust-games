//! Unmanned flying patrol drones, carrier drone with weak points, slow
//! dodgeable/shootable stun orbs, and non-lethal wrist shield.
//! Implemented in Phase 2 (`gun-mech`).

use super::*;

/// Visual description of an unmanned drone (patrol or carrier).
#[derive(Clone, Debug, PartialEq)]
pub struct DroneView {
    pub pose: Pose,
    pub vel: Vec3,
    pub is_carrier: bool,
    pub telegraph: f32,
    pub weak_points: Vec<Vec3>,
    pub hp: u32,
}

/// Visual description of an incoming stun orb.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StunOrbView {
    pub pos: Vec3,
    pub radius: f32,
}

#[derive(Clone, Debug, Default)]
pub(super) struct DroneState {}

impl Sim {
    pub(super) fn step_drones(&mut self, _dt: f32) {}

    pub(super) fn on_shot_drones(&mut self, _from: Vec3, _dir: Vec3, _max_dist: f32) -> bool {
        false
    }

    pub(super) fn reset_drones(&mut self, _station: usize) {}

    pub fn drone_views(&self) -> Vec<DroneView> {
        let _ = &self.drones;
        Vec::new()
    }

    pub fn stun_orb_views(&self) -> Vec<StunOrbView> {
        Vec::new()
    }

    pub fn is_player_stunned(&self) -> bool {
        self.stun_timer > 0.0
    }
}
