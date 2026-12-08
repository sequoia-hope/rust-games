//! World areas, portal anchors, and deterministic terrain height samplers for
//! the playground's outdoor minigame zones.
//!
//! Each minigame lives in its own area well outside the hub room (120 m away,
//! at least 60 m clear of the hub and of every other area) so lighting,
//! terrain, props and audio stay cleanly separated:
//!
//! - [`AreaId::Hub`]: the room-scale playground around `(0, 0, 0)` and its
//!   portal alcove at [`PORTAL_SPOT`].
//! - [`AreaId::BeaconRidge`]: the alpine archery valley centered on
//!   [`BOW_ORIGIN`], with a flat watchtower deck, a carved valley creek, a flat
//!   mid-ridge clearing, and rising mountain walls around them.
//! - [`AreaId::RelayDepot`]: the twilight workshop courtyard centered on
//!   [`GUN_ORIGIN`], surrounded by rolling hills.

use std::sync::OnceLock;

use glam::{Vec2, Vec3};
use pk_math::{Noise2D, fbm, ridged, smoothstep};

/// Which zone of the world a position belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AreaId {
    Hub,
    BeaconRidge,
    RelayDepot,
}

impl AreaId {
    /// Human-readable display name for UI panels and logs.
    pub const fn name(self) -> &'static str {
        match self {
            AreaId::Hub => "Playground Hub",
            AreaId::BeaconRidge => "Beacon Ridge",
            AreaId::RelayDepot => "Relay Depot",
        }
    }

    /// World-space origin of this area.
    pub const fn origin(self) -> Vec3 {
        match self {
            AreaId::Hub => Vec3::ZERO,
            AreaId::BeaconRidge => BOW_ORIGIN,
            AreaId::RelayDepot => GUN_ORIGIN,
        }
    }
}

/// Radius around [`BOW_ORIGIN`] and [`GUN_ORIGIN`] considered inside that area, m.
pub const AREA_RADIUS: f32 = 60.0;

/// World origin of the Beacon Ridge (bow minigame) area: 120 m east of the hub.
pub const BOW_ORIGIN: Vec3 = Vec3::new(120.0, 0.0, 0.0);

/// World origin of the Relay Depot (gun minigame) area: 120 m west of the hub.
pub const GUN_ORIGIN: Vec3 = Vec3::new(-120.0, 0.0, 0.0);

/// Station 12 (0-indexed): the hub's portal alcove.
pub const PORTAL_STATION: usize = 11;
/// Station 13 (0-indexed): Beacon Ridge watchtower start.
pub const BOW_STATION: usize = 12;
/// Station 14 (0-indexed): Relay Depot workshop start.
pub const GUN_STATION: usize = 13;

/// Where the player stands at the hub portal alcove (facing -Z, yaw = 0.0),
/// tucked out of view of hub stations 1..11.
pub const PORTAL_SPOT: Vec3 = Vec3::new(-5.5, 0.0, -6.5);

/// Beacon Ridge start spot on the watchtower deck (`y` is always `0.0`).
pub const BOW_START_SPOT: Vec3 = Vec3::new(120.0, 0.0, 0.0);

/// Relay Depot start spot on the courtyard floor (`y` is always `0.0`).
pub const GUN_START_SPOT: Vec3 = Vec3::new(-120.0, 0.0, 0.0);

/// Where Maren (the ridge keeper) stands on the Beacon Ridge watchtower deck.
pub const MAREN_POS: Vec3 = Vec3::new(BOW_ORIGIN.x - 1.8, 0.0, BOW_ORIGIN.z - 2.6);

/// Where Tinker-7 (the maintenance robot) stands at the Relay Depot workshop.
pub const TINKER7_POS: Vec3 = Vec3::new(GUN_ORIGIN.x + 1.8, 0.0, GUN_ORIGIN.z - 2.6);

/// Center of the flat mid-ridge clearing in Beacon Ridge (local to [`BOW_ORIGIN`]).
pub const MID_RIDGE_LOCAL: Vec2 = Vec2::new(0.0, -18.0);

/// A portal archway and its activation button in the hub alcove.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Portal {
    pub name: &'static str,
    pub arch: Vec3,
    pub button: Vec3,
    pub target_station: usize,
    pub color: [u8; 3],
}

/// The two minigame portals in the hub alcove: left leads to Beacon Ridge
/// (`BOW_STATION`), right leads to Relay Depot (`GUN_STATION`).
pub const PORTALS: [Portal; 2] = [
    Portal {
        name: "Beacon Ridge",
        arch: Vec3::new(PORTAL_SPOT.x - 1.5, 0.0, PORTAL_SPOT.z - 2.4),
        button: Vec3::new(PORTAL_SPOT.x - 0.65, 0.90, PORTAL_SPOT.z - 0.75),
        target_station: BOW_STATION,
        color: [245, 165, 62],
    },
    Portal {
        name: "Relay Depot",
        arch: Vec3::new(PORTAL_SPOT.x + 1.5, 0.0, PORTAL_SPOT.z - 2.4),
        button: Vec3::new(PORTAL_SPOT.x + 0.65, 0.90, PORTAL_SPOT.z - 0.75),
        target_station: GUN_STATION,
        color: [72, 200, 235],
    },
];

/// How far behind each minigame's start spot its exit door stands, m
/// (the start faces -Z, so behind is +Z).
pub const EXIT_BEHIND: f32 = 2.4;

/// How near the head comes to a portal's arch to go through it, m
/// (horizontally).
pub const PORTAL_REACH: f32 = 0.72;

/// The exit doors, one behind each minigame's start spot: walk through one
/// to go back to the hub's portal alcove (`PORTAL_STATION`).
pub const EXIT_PORTALS: [Portal; 2] = [
    Portal {
        name: "Back to the hub",
        arch: Vec3::new(BOW_START_SPOT.x, 0.0, BOW_START_SPOT.z + EXIT_BEHIND),
        button: Vec3::new(BOW_START_SPOT.x, 0.0, BOW_START_SPOT.z + EXIT_BEHIND),
        target_station: PORTAL_STATION,
        color: [150, 235, 170],
    },
    Portal {
        name: "Back to the hub",
        arch: Vec3::new(GUN_START_SPOT.x, 0.0, GUN_START_SPOT.z + EXIT_BEHIND),
        button: Vec3::new(GUN_START_SPOT.x, 0.0, GUN_START_SPOT.z + EXIT_BEHIND),
        target_station: PORTAL_STATION,
        color: [150, 235, 170],
    },
];

/// The portal whose arch the head at `head` is walking through, if any:
/// the hub's two in the hub, the exit door in a minigame area.
pub fn portal_at(head: Vec3) -> Option<Portal> {
    let near = |p: &Portal| Vec2::new(head.x - p.arch.x, head.z - p.arch.z).length() < PORTAL_REACH;
    match area_of(head) {
        AreaId::Hub => PORTALS.into_iter().find(near),
        _ => EXIT_PORTALS.into_iter().find(near),
    }
}

/// Classifies a world position into its [`AreaId`].
///
/// Returns [`AreaId::BeaconRidge`] within 60 m (horizontal) of [`BOW_ORIGIN`],
/// [`AreaId::RelayDepot`] within 60 m (horizontal) of [`GUN_ORIGIN`], and
/// [`AreaId::Hub`] everywhere else.
pub fn area_of(pos: Vec3) -> AreaId {
    let d_bow = Vec2::new(pos.x - BOW_ORIGIN.x, pos.z - BOW_ORIGIN.z).length();
    if d_bow <= AREA_RADIUS {
        return AreaId::BeaconRidge;
    }
    let d_gun = Vec2::new(pos.x - GUN_ORIGIN.x, pos.z - GUN_ORIGIN.z).length();
    if d_gun <= AREA_RADIUS {
        return AreaId::RelayDepot;
    }
    AreaId::Hub
}

struct TerrainNoise {
    ridge_macro: Noise2D,
    ridge_detail: Noise2D,
    depot_hills: Noise2D,
    depot_detail: Noise2D,
}

fn terrain_noise() -> &'static TerrainNoise {
    static NOISE: OnceLock<TerrainNoise> = OnceLock::new();
    NOISE.get_or_init(|| TerrainNoise {
        ridge_macro: Noise2D::new(0xB3AC_041D),
        ridge_detail: Noise2D::new(0xA1B2_C3D4),
        depot_hills: Noise2D::new(0xD390_711E),
        depot_detail: Noise2D::new(0x55AA_7788),
    })
}

/// Deterministic height sampler for the Beacon Ridge alpine valley.
///
/// Takes world `(x, z)`, converts into coordinates local to [`BOW_ORIGIN`],
/// holds a flat `y = 0.0` floor across both the watchtower start deck and the
/// mid-ridge clearing, carves a shallow valley creek between them, and sculpts
/// rising alpine mountain walls and ridges around the perimeter.
pub fn ridge_terrain_y(x: f32, z: f32) -> f32 {
    let lx = (x - BOW_ORIGIN.x) as f64;
    let lz = (z - BOW_ORIGIN.z) as f64;
    let n = terrain_noise();

    // Flat pad 1: watchtower start floor around local (0, 0).
    let d_start = (lx * lx + lz * lz).sqrt();
    let start_mask = smoothstep(5.5, 9.5, d_start);

    // Flat pad 2: mid-ridge clearing around MID_RIDGE_LOCAL (0, -18).
    let mx = (lx - MID_RIDGE_LOCAL.x as f64) / 6.5;
    let mz = (lz - MID_RIDGE_LOCAL.y as f64) / 5.5;
    let d_mid = (mx * mx + mz * mz).sqrt();
    let mid_mask = smoothstep(1.0, 1.85, d_mid);

    let flat_mask = start_mask * mid_mask;
    if flat_mask <= 0.0 {
        return 0.0;
    }

    // Winding valley creek carved across the gap between watchtower and mid-ridge (around lz = -9).
    let creek_center = -9.0 + 1.4 * fbm(&n.ridge_detail, lx * 0.08, 0.25, 2);
    let creek_dist = (lz - creek_center).abs();
    let creek_x_fade = 1.0 - smoothstep(10.0, 22.0, lx.abs());
    let creek_cut = -1.8 * (1.0 - smoothstep(0.6, 3.2, creek_dist)) * creek_x_fade;

    // Rising alpine mountain walls/ridges framing the sides, back, and far summit.
    let side_wall = smoothstep(9.0, 34.0, lx.abs());
    let back_wall = smoothstep(6.5, 28.0, lz);
    let far_wall = smoothstep(24.0, 50.0, -lz);
    let bowl = (side_wall + back_wall + far_wall).min(1.35);

    let crags = ridged(&n.ridge_macro, lx * 0.032, lz * 0.032, 4);
    let undulation = fbm(&n.ridge_detail, lx * 0.055, lz * 0.055, 3);
    let mountain_h = bowl * (4.0 + 18.0 * crags + 3.0 * undulation);

    // Subtle meadow rolling outside the flat pads and creek.
    let gentle_roll = 0.65 * undulation * (1.0 - smoothstep(0.0, 0.5, bowl));

    let height = (mountain_h + gentle_roll + creek_cut) * flat_mask;
    height as f32
}

/// Deterministic height sampler for the Relay Depot twilight valley.
///
/// Takes world `(x, z)`, converts into coordinates local to [`GUN_ORIGIN`],
/// keeps the central depot courtyard flat at `y = 0.0`, and raises rolling
/// twilight hills around the perimeter.
pub fn depot_terrain_y(x: f32, z: f32) -> f32 {
    let lx = (x - GUN_ORIGIN.x) as f64;
    let lz = (z - GUN_ORIGIN.z) as f64;
    let n = terrain_noise();

    // Flat rectangular-ish courtyard covering the player start (0, 0),
    // Tinker-7's workshop, and the combat lanes out to lz = -22.
    let cx = lx.abs() / 13.5;
    let cz = (lz + 8.0).abs() / 14.5;
    let courtyard_d = cx.max(cz);
    let outside_courtyard = smoothstep(1.0, 1.55, courtyard_d);
    if outside_courtyard <= 0.0 {
        return 0.0;
    }

    // Surrounding twilight hills rising smoothly from the courtyard perimeter.
    let rim = smoothstep(14.0, 46.0, (lx * lx + (lz + 8.0) * (lz + 8.0)).sqrt());
    let hills = 0.5 + 0.5 * fbm(&n.depot_hills, lx * 0.035, lz * 0.035, 4);
    let rocky_crest = ridged(&n.depot_detail, lx * 0.045, lz * 0.045, 3);

    let height = outside_courtyard * (1.2 + rim * (9.5 * hills + 5.5 * rocky_crest));
    height as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn f3_areas_far_from_hub() {
        let hub = Vec3::ZERO;
        assert!(
            BOW_ORIGIN.distance(hub) >= 60.0,
            "BOW_ORIGIN must be >= 60 m from hub"
        );
        assert!(
            GUN_ORIGIN.distance(hub) >= 60.0,
            "GUN_ORIGIN must be >= 60 m from hub"
        );
        assert!(
            BOW_ORIGIN.distance(GUN_ORIGIN) >= 60.0,
            "BOW_ORIGIN and GUN_ORIGIN must be >= 60 m from each other"
        );

        assert_eq!(area_of(hub), AreaId::Hub);
        assert_eq!(area_of(PORTAL_SPOT), AreaId::Hub);
        assert_eq!(area_of(BOW_ORIGIN), AreaId::BeaconRidge);
        assert_eq!(area_of(BOW_START_SPOT), AreaId::BeaconRidge);
        assert_eq!(
            area_of(BOW_ORIGIN + Vec3::new(30.0, 5.0, -25.0)),
            AreaId::BeaconRidge
        );
        assert_eq!(area_of(GUN_ORIGIN), AreaId::RelayDepot);
        assert_eq!(area_of(GUN_START_SPOT), AreaId::RelayDepot);
        assert_eq!(
            area_of(GUN_ORIGIN + Vec3::new(-20.0, 2.0, 15.0)),
            AreaId::RelayDepot
        );
        // Just outside each area's 60 m radius falls back to Hub.
        assert_eq!(area_of(BOW_ORIGIN + Vec3::new(61.0, 0.0, 0.0)), AreaId::Hub);
        assert_eq!(
            area_of(GUN_ORIGIN + Vec3::new(-61.0, 0.0, 0.0)),
            AreaId::Hub
        );

        // Start spots must sit on y = 0.0.
        assert_eq!(BOW_START_SPOT.y, 0.0);
        assert_eq!(GUN_START_SPOT.y, 0.0);
        assert_eq!(PORTAL_SPOT.y, 0.0);

        // Portals target the right stations.
        assert_eq!(PORTALS[0].target_station, BOW_STATION);
        assert_eq!(PORTALS[1].target_station, GUN_STATION);
        assert!(
            PORTALS[0].arch.x < PORTALS[1].arch.x,
            "left portal is Beacon Ridge, right portal is Relay Depot"
        );
    }

    #[test]
    fn f3_terrain_samplers_flat_pads_and_sculpted_surroundings() {
        // Watchtower start floor and Maren's position are flat 0.0.
        assert_eq!(ridge_terrain_y(BOW_START_SPOT.x, BOW_START_SPOT.z), 0.0);
        assert_eq!(ridge_terrain_y(MAREN_POS.x, MAREN_POS.z), 0.0);

        // Mid-ridge floor is flat 0.0.
        assert_eq!(
            ridge_terrain_y(
                BOW_ORIGIN.x + MID_RIDGE_LOCAL.x,
                BOW_ORIGIN.z + MID_RIDGE_LOCAL.y
            ),
            0.0
        );

        // Valley creek dips below 0.0 between watchtower and mid-ridge.
        let creek_y = ridge_terrain_y(BOW_ORIGIN.x, BOW_ORIGIN.z - 9.0);
        assert!(
            creek_y < -0.2,
            "expected carved valley creek below 0.0, got {creek_y}"
        );

        // Surrounding alpine walls rise well above 0.0.
        let east_wall = ridge_terrain_y(BOW_ORIGIN.x + 32.0, BOW_ORIGIN.z - 12.0);
        let far_ridge = ridge_terrain_y(BOW_ORIGIN.x, BOW_ORIGIN.z - 45.0);
        assert!(
            east_wall > 3.0,
            "expected rising alpine wall to the east, got {east_wall}"
        );
        assert!(
            far_ridge > 3.0,
            "expected rising alpine ridge ahead, got {far_ridge}"
        );

        // Depot courtyard is flat 0.0; surrounding twilight hills rise outside it.
        assert_eq!(depot_terrain_y(GUN_START_SPOT.x, GUN_START_SPOT.z), 0.0);
        assert_eq!(depot_terrain_y(TINKER7_POS.x, TINKER7_POS.z), 0.0);
        assert_eq!(depot_terrain_y(GUN_ORIGIN.x, GUN_ORIGIN.z - 12.0), 0.0);
        let hill_y = depot_terrain_y(GUN_ORIGIN.x - 36.0, GUN_ORIGIN.z - 25.0);
        assert!(
            hill_y > 2.5,
            "expected surrounding twilight hills above 2.5 m, got {hill_y}"
        );

        // Samplers are deterministic across repeated queries.
        assert_eq!(
            ridge_terrain_y(BOW_ORIGIN.x + 17.3, BOW_ORIGIN.z - 28.9),
            ridge_terrain_y(BOW_ORIGIN.x + 17.3, BOW_ORIGIN.z - 28.9)
        );
        assert_eq!(
            depot_terrain_y(GUN_ORIGIN.x - 24.5, GUN_ORIGIN.z + 19.2),
            depot_terrain_y(GUN_ORIGIN.x - 24.5, GUN_ORIGIN.z + 19.2)
        );
    }
}
