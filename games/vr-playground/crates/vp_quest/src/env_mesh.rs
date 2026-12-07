//! Procedural outdoor environments, terrain, foliage, firelight vertex tint,
//! and per-area lighting/fog presets (Task E1).
//! Implemented in Phase 3 (`env-client`).

use vp_sim::area::AreaId;

use crate::mesh::Mesh;
use crate::render::Light;

pub fn light_for_area(_area: AreaId) -> Light {
    Light::default()
}

pub fn bow_env_mesh() -> Mesh {
    Mesh::default()
}

pub fn gun_env_mesh() -> Mesh {
    Mesh::default()
}
