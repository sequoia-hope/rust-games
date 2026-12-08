//! Relay Depot pistol & unmanned-drone story minigame (Task M2).
//!
//! Friendly maintenance robot Tinker-7's twilight workshop and courtyard have
//! been locked down by malfunctioning unmanned security drones. Players press
//! the workbench Start button, load the empty pistol, shoot padlocks off the
//! Supply Locker and Breaker Cabinet, restore depot power (lever + coolant
//! valve), clear breakable barricades and crates, use gravity gloves for
//! distant ammo, and disable three waves of rogue drones culminating in a
//! Heavy Carrier Drone with three shootable power nodes.

use std::f32::consts::FRAC_PI_2;

use glam::{Quat, Vec3};

use crate::area::{AreaId, GUN_ORIGIN, GUN_STATION};
use crate::minigame::{CharacterId, DialogueLine, MinigameId, MinigameState};
use crate::model::{self, Model};
use crate::room::{BENCH_TOP, BUTTON_BASE, ButtonSpawn, Piece, PropKind, PropSpawn, Surface};
use crate::{Event, Pose, Sim};

const OX: f32 = GUN_ORIGIN.x;
const OZ: f32 = GUN_ORIGIN.z;

/// Center of the Relay Depot workshop & courtyard floor top.
pub const FLOOR_CENTER: Vec3 = Vec3::new(OX, -0.05, OZ - 8.0);
/// Half extents of the Relay Depot floor.
pub const FLOOR_HALF: Vec3 = Vec3::new(12.0, 0.05, 12.0);

/// Raised tactical cover pad (walkable floor with top at `y = 0.4`).
pub const COVER_PAD_CENTER: Vec3 = Vec3::new(OX - 4.2, 0.2, OZ - 9.5);
pub const COVER_PAD_HALF: Vec3 = Vec3::new(2.2, 0.2, 2.2);

/// Tinker-7's workbench top surface (`y = 0.88`).
pub const WORKBENCH_CENTER: Vec3 = Vec3::new(OX, BENCH_TOP - 0.03, OZ - 1.2);
pub const WORKBENCH_HALF: Vec3 = Vec3::new(0.75, 0.03, 0.35);

/// Start and Reset push-button base-top centers on the workbench.
pub const START_BUTTON_AT: Vec3 = Vec3::new(OX - 0.4, 0.90, OZ - 1.0);
pub const RESET_BUTTON_AT: Vec3 = Vec3::new(OX + 0.2, 0.90, OZ - 1.0);

/// Supply Locker A center X and door front Z.
pub const SUPPLY_LOCKER_X: f32 = OX + 2.8;
/// Breaker Cabinet center X and door front Z.
pub const BREAKER_CABINET_X: f32 = OX - 2.8;
const LOCKER_DOOR_Z: f32 = OZ - 2.25;
const LOCKER_DOOR_Y: f32 = 1.05;
const LOCKER_SHELF_TOP: f32 = 1.035;

/// Power Lever mount inside the Breaker Cabinet.
pub const POWER_LEVER_AT: Vec3 = Vec3::new(BREAKER_CABINET_X, 1.05, OZ - 2.77);
/// Coolant Valve wheel center on the wall beside the Breaker Cabinet.
pub const COOLANT_VALVE_AT: Vec3 = Vec3::new(OX - 3.75, 1.15, OZ - 2.62);

/// Distant ammo shelf top center (for gravity-glove pull & catch).
pub const DISTANT_SHELF_TOP: Vec3 = Vec3::new(OX + 5.5, 1.1, OZ - 6.5);

/// Thresholds for the depot power objective.
pub const LEVER_ON_THRESHOLD: f32 = 0.2;
pub const VALVE_OPEN_THRESHOLD: f32 = 1.5;

const CONCRETE: [u8; 3] = [118, 122, 128];
const PAD_SLATE: [u8; 3] = [104, 114, 126];
const WALL_SLATE: [u8; 3] = [84, 90, 102];
const COVER_WALL: [u8; 3] = [96, 104, 116];
const OAK: [u8; 3] = [152, 112, 72];
const STEEL: [u8; 3] = [86, 94, 106];
const CABINET_BLUE: [u8; 3] = [66, 92, 116];
const CABINET_RUST: [u8; 3] = [132, 76, 56];

const fn piece(center: [f32; 3], half: [f32; 3], surface: Surface, color: [u8; 3]) -> Piece {
    Piece {
        center: Vec3::from_array(center),
        half: Vec3::from_array(half),
        surface,
        color,
        turn: Quat::IDENTITY,
    }
}

fn add_legs(c: Vec3, h: Vec3, out: &mut Vec<Piece>) {
    let leg = Vec3::new(0.025, 0.5 * (c.y - h.y), 0.025);
    for sx in [-1.0, 1.0] {
        for sz in [-1.0, 1.0] {
            out.push(Piece {
                center: Vec3::new(c.x + sx * (h.x - 0.04), leg.y, c.z + sz * (h.z - 0.04)),
                half: leg,
                surface: Surface::Metal,
                color: STEEL,
                turn: Quat::IDENTITY,
            });
        }
    }
}

fn add_cabinet_frame(cx: f32, color: [u8; 3], with_shelf: bool, out: &mut Vec<Piece>) {
    let zc = OZ - 2.56;
    let hz = 0.28; // spans -2.84..-2.28, leaving 0.01 m gap behind door back (-2.27)
    // Solid pedestal base from floor y = 0.0 to y = 0.60 (door bottom is 0.63).
    out.push(piece(
        [cx, 0.30, zc],
        [0.33, 0.30, hz],
        Surface::Metal,
        color,
    ));
    // Back panel.
    out.push(piece(
        [cx, LOCKER_DOOR_Y, OZ - 2.82],
        [0.33, 0.45, 0.02],
        Surface::Metal,
        color,
    ));
    // Left and right side walls (clear of door edges +/-0.28).
    for sx in [-1.0, 1.0] {
        out.push(piece(
            [cx + sx * 0.31, LOCKER_DOOR_Y, zc],
            [0.02, 0.45, hz],
            Surface::Metal,
            color,
        ));
    }
    // Top cap (bottom at 1.48, clear of door top 1.47).
    out.push(piece(
        [cx, 1.50, zc],
        [0.33, 0.02, hz],
        Surface::Metal,
        color,
    ));
    if with_shelf {
        // Interior middle shelf (top at LOCKER_SHELF_TOP = 1.035).
        out.push(piece(
            [cx, LOCKER_SHELF_TOP - 0.015, OZ - 2.58],
            [0.28, 0.015, 0.22],
            Surface::Metal,
            STEEL,
        ));
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct GunAreaState {
    pub pistol: Option<usize>,
    pub padlocks: [Option<usize>; 2],
    pub padlock_homes: [Vec3; 2],
    pub padlock_broken: [bool; 2],
    pub locker_doors: [Option<usize>; 2],
    pub power_lever: Option<usize>,
    pub coolant_valve: Option<usize>,
    pub breakables: Vec<(usize, bool)>,
    pub glass_panes: Vec<(usize, Pose)>,
    pub distant_ammo_box: Option<usize>,
    pub distant_ammo_home: Vec3,
    pub distant_ammo_collected: bool,
    pub pistol_picked_up: bool,
    pub start_button: Option<usize>,
    pub reset_button: Option<usize>,
    pub last_start_on: bool,
    pub last_reset_on: bool,
    pub active_wave: u32,
    pub was_stunned: bool,
    pub carrier_reminded: bool,
    pub suppress_intro: bool,
}

/// Fixed geometry pieces for Relay Depot.
pub fn pieces() -> Vec<Piece> {
    let mut out = vec![
        // Main workshop & courtyard floor (top at y = 0.0).
        piece(
            FLOOR_CENTER.to_array(),
            FLOOR_HALF.to_array(),
            Surface::Floor,
            CONCRETE,
        ),
        // Raised tactical cover pad (top at y = 0.4).
        piece(
            COVER_PAD_CENTER.to_array(),
            COVER_PAD_HALF.to_array(),
            Surface::Floor,
            PAD_SLATE,
        ),
        // Tinker-7's workbench top (y = 0.88).
        piece(
            WORKBENCH_CENTER.to_array(),
            WORKBENCH_HALF.to_array(),
            Surface::Wood,
            OAK,
        ),
        // Low button console strip behind the Start & Reset buttons.
        piece(
            [OX - 0.1, BENCH_TOP + 0.015, OZ - 1.13],
            [0.42, 0.015, 0.02],
            Surface::Metal,
            STEEL,
        ),
    ];
    add_legs(WORKBENCH_CENTER, WORKBENCH_HALF, &mut out);

    // Supply Locker A (right side, with interior shelf for magazines).
    add_cabinet_frame(SUPPLY_LOCKER_X, CABINET_BLUE, true, &mut out);

    // Breaker Cabinet (left side, housing the Power Lever).
    add_cabinet_frame(BREAKER_CABINET_X, CABINET_RUST, false, &mut out);
    // Lever mounting plate on the back inside wall of the Breaker Cabinet.
    out.push(piece(
        [POWER_LEVER_AT.x, POWER_LEVER_AT.y, OZ - 2.79],
        [0.07, 0.10, 0.01],
        Surface::Metal,
        STEEL,
    ));

    // Coolant Valve wall mount beside the Breaker Cabinet.
    out.push(piece(
        [COOLANT_VALVE_AT.x, 1.05, OZ - 2.80],
        [0.42, 0.85, 0.05],
        Surface::Wall,
        WALL_SLATE,
    ));
    out.push(piece(
        [COOLANT_VALVE_AT.x, COOLANT_VALVE_AT.y, OZ - 2.70],
        [0.025, 0.025, 0.05],
        Surface::Metal,
        STEEL,
    ));

    // Distant ammo shelf (for gravity-glove pull & catch).
    let shelf = Vec3::new(
        DISTANT_SHELF_TOP.x,
        DISTANT_SHELF_TOP.y - 0.02,
        DISTANT_SHELF_TOP.z,
    );
    let shelf_half = Vec3::new(0.25, 0.02, 0.55);
    out.push(piece(
        shelf.to_array(),
        shelf_half.to_array(),
        Surface::Wood,
        OAK,
    ));
    for sz in [-0.46, 0.46] {
        let post_h = 0.5 * (DISTANT_SHELF_TOP.y - 0.04);
        out.push(piece(
            [shelf.x, post_h, shelf.z + sz],
            [0.03, post_h, 0.03],
            Surface::Metal,
            STEEL,
        ));
    }

    // Courtyard tactical cover walls (waist-high, clear sightlines over top).
    out.push(piece(
        [OX - 2.2, 0.55, OZ - 6.8],
        [1.0, 0.55, 0.14],
        Surface::Wall,
        COVER_WALL,
    ));
    out.push(piece(
        [OX + 2.4, 0.55, OZ - 8.5],
        [1.0, 0.55, 0.14],
        Surface::Wall,
        COVER_WALL,
    ));
    // Front parapet along the far edge of the raised cover pad (pad center stays open).
    out.push(piece(
        [COVER_PAD_CENTER.x, 0.85, OZ - 11.55],
        [1.6, 0.45, 0.12],
        Surface::Wall,
        COVER_WALL,
    ));

    // Security booth window frame holding the two breakable glass panes.
    out.push(piece(
        [OX + 4.2, 0.45, OZ - 10.5],
        [1.08, 0.45, 0.20],
        Surface::Wall,
        WALL_SLATE,
    ));
    for x in [OX + 3.16, OX + 5.24] {
        out.push(piece(
            [x, 1.30, OZ - 10.5],
            [0.04, 0.40, 0.06],
            Surface::Metal,
            STEEL,
        ));
    }
    out.push(piece(
        [OX + 4.2, 1.30, OZ - 10.5],
        [0.03, 0.40, 0.06],
        Surface::Metal,
        STEEL,
    ));
    out.push(piece(
        [OX + 4.2, 1.74, OZ - 10.5],
        [1.08, 0.04, 0.08],
        Surface::Metal,
        STEEL,
    ));

    // Far courtyard backstop and side perimeter retaining walls.
    out.push(piece(
        [OX, 2.2, OZ - 19.8],
        [12.0, 2.2, 0.2],
        Surface::Wall,
        WALL_SLATE,
    ));
    for sx in [-1.0, 1.0] {
        out.push(piece(
            [OX + sx * 11.8, 0.7, OZ - 10.0],
            [0.2, 0.7, 9.8],
            Surface::Wall,
            WALL_SLATE,
        ));
    }

    out
}

/// Interactive props spawned in Relay Depot (`GUN_STATION`).
pub fn props() -> Vec<PropSpawn> {
    let mut out = Vec::new();
    let side = Quat::from_rotation_z(FRAC_PI_2);
    let gunmetal = [60, 64, 72];
    let mag_color = [90, 94, 102];
    let ammo_color = [72, 106, 68];
    let brass = [224, 182, 64];

    let spawn = |kind: PropKind, at: Vec3, turn: Quat, stashed: bool, color: [u8; 3]| PropSpawn {
        kind,
        at,
        yaw: 0.0,
        turn,
        stashed,
        station: GUN_STATION,
        color,
    };

    // 1. Pistol on Tinker-7's workbench (starts empty — P14).
    out.push(spawn(
        PropKind::Model(Model::Pistol),
        Vec3::new(
            OX - 0.10,
            BENCH_TOP + Model::Pistol.rest_height() + 0.002,
            OZ - 1.34,
        ),
        side,
        false,
        gunmetal,
    ));

    // 2. Magazines: 1 on bench, 2 inside Supply Locker A, 4 stashed in backpack.
    out.push(spawn(
        PropKind::Model(Model::Magazine),
        Vec3::new(
            OX + 0.45,
            BENCH_TOP + Model::Magazine.rest_height() + 0.002,
            OZ - 1.34,
        ),
        side,
        false,
        mag_color,
    ));
    for dx in [-0.12f32, 0.12] {
        out.push(spawn(
            PropKind::Model(Model::Magazine),
            Vec3::new(
                SUPPLY_LOCKER_X + dx,
                LOCKER_SHELF_TOP + Model::Magazine.rest_height() + 0.002,
                OZ - 2.55,
            ),
            side,
            false,
            mag_color,
        ));
    }
    for k in 0..4 {
        out.push(spawn(
            PropKind::Model(Model::Magazine),
            Vec3::new(
                OX + 0.55,
                BENCH_TOP + Model::Magazine.rest_height() + 0.002,
                OZ - 1.45 + 0.04 * k as f32,
            ),
            side,
            true,
            mag_color,
        ));
    }

    // 3. Two AmmoBoxes: 1 on bench, 1 on distant shelf (gravity-glove target).
    out.push(spawn(
        PropKind::Model(Model::AmmoBox),
        Vec3::new(
            OX - 0.60,
            BENCH_TOP + Model::AmmoBox.rest_height() + 0.002,
            OZ - 1.34,
        ),
        Quat::IDENTITY,
        false,
        ammo_color,
    ));
    out.push(spawn(
        PropKind::Model(Model::AmmoBox),
        Vec3::new(
            DISTANT_SHELF_TOP.x,
            DISTANT_SHELF_TOP.y + Model::AmmoBox.rest_height() + 0.002,
            DISTANT_SHELF_TOP.z,
        ),
        Quat::IDENTITY,
        false,
        ammo_color,
    ));

    // 4. Supply Locker A Door (#0) + Padlock (#0).
    out.push(spawn(
        PropKind::Model(Model::LockerDoor),
        Vec3::new(SUPPLY_LOCKER_X, LOCKER_DOOR_Y, LOCKER_DOOR_Z),
        Quat::IDENTITY,
        false,
        [84, 118, 146],
    ));
    out.push(spawn(
        PropKind::Model(Model::Padlock),
        Vec3::new(
            SUPPLY_LOCKER_X + 0.20,
            LOCKER_DOOR_Y - 0.14,
            LOCKER_DOOR_Z + 0.07,
        ),
        Quat::IDENTITY,
        false,
        brass,
    ));

    // 5. Breaker Cabinet Door (#1) + Padlock (#1).
    out.push(spawn(
        PropKind::Model(Model::LockerDoor),
        Vec3::new(BREAKER_CABINET_X, LOCKER_DOOR_Y, LOCKER_DOOR_Z),
        Quat::IDENTITY,
        false,
        [168, 92, 64],
    ));
    out.push(spawn(
        PropKind::Model(Model::Padlock),
        Vec3::new(
            BREAKER_CABINET_X + 0.20,
            LOCKER_DOOR_Y - 0.14,
            LOCKER_DOOR_Z + 0.07,
        ),
        Quat::IDENTITY,
        false,
        brass,
    ));

    // 6. Power Lever (inside Breaker Cabinet) + Coolant Valve (beside cabinet).
    out.push(spawn(
        PropKind::Model(Model::Lever),
        POWER_LEVER_AT,
        Quat::from_rotation_x(FRAC_PI_2),
        false,
        [225, 64, 52],
    ));
    out.push(spawn(
        PropKind::Model(Model::Valve),
        COOLANT_VALVE_AT,
        Quat::IDENTITY,
        false,
        [56, 175, 220],
    ));

    // 7. Breakables: 2 Barricades, 3 Crates, 2 GlassPanes, 3 Bottles, 2 Cans.
    let barricade_y = model::BARRICADE_HALF.y + 0.002;
    for at in [
        Vec3::new(OX, barricade_y, OZ - 5.2),
        Vec3::new(OX + 1.8, barricade_y, OZ - 12.0),
    ] {
        out.push(spawn(
            PropKind::Model(Model::Barricade),
            at,
            Quat::IDENTITY,
            false,
            [144, 100, 62],
        ));
    }

    let crate_y = model::CRATE_HALF.y + 0.002;
    for at in [
        Vec3::new(OX - 1.6, crate_y, OZ - 5.5),
        Vec3::new(OX + 1.2, crate_y, OZ - 6.2),
        Vec3::new(OX - 0.2, crate_y, OZ - 10.8),
    ] {
        out.push(spawn(
            PropKind::Model(Model::Crate),
            at,
            Quat::IDENTITY,
            false,
            [168, 122, 74],
        ));
    }

    for x in [OX + 3.68, OX + 4.72] {
        out.push(spawn(
            PropKind::Model(Model::GlassPane),
            Vec3::new(x, 1.30, OZ - 10.5),
            Quat::IDENTITY,
            false,
            [160, 215, 240],
        ));
    }

    // 3 Bottles perched on Cover Wall 2 (top y = 1.10, z = OZ - 8.5).
    let bottle_y = 1.10 + PropKind::Bottle.rest_height() + 0.002;
    for (dx, color) in [
        (-0.5, [64, 148, 86]),
        (0.0, [132, 92, 52]),
        (0.5, [64, 148, 86]),
    ] {
        out.push(spawn(
            PropKind::Bottle,
            Vec3::new(OX + 2.4 + dx, bottle_y, OZ - 8.5),
            Quat::IDENTITY,
            false,
            color,
        ));
    }

    // 2 Cans perched on Cover Wall 1 (top y = 1.10, z = OZ - 6.8).
    let can_y = 1.10 + PropKind::Can.rest_height() + 0.002;
    for (dx, color) in [(-0.4, [210, 56, 56]), (0.4, [52, 132, 216])] {
        out.push(spawn(
            PropKind::Can,
            Vec3::new(OX - 2.2 + dx, can_y, OZ - 6.8),
            Quat::IDENTITY,
            false,
            color,
        ));
    }

    out
}

/// Start and Reset buttons on Tinker-7's workbench (`GUN_BUTTON_START = 7`, `GUN_BUTTON_RESET = 8`).
pub fn buttons() -> Vec<ButtonSpawn> {
    vec![
        ButtonSpawn {
            at: START_BUTTON_AT,
            lamp: Vec3::new(START_BUTTON_AT.x, BENCH_TOP + 0.035, OZ - 1.13),
            color: [64, 210, 110],
        },
        ButtonSpawn {
            at: RESET_BUTTON_AT,
            lamp: Vec3::new(RESET_BUTTON_AT.x, BENCH_TOP + 0.035, OZ - 1.13),
            color: [235, 140, 48],
        },
    ]
}

impl Sim {
    pub(crate) fn init_gun_area(&mut self) {
        let mut state = GunAreaState::default();
        let mut padlock_slot = 0usize;
        let mut door_slot = 0usize;
        let mut ammo_boxes = Vec::new();

        for i in self.props_of(GUN_STATION) {
            match self.prop_kind(i) {
                PropKind::Model(Model::Pistol) => {
                    if state.pistol.is_none() {
                        state.pistol = Some(i);
                    }
                }
                PropKind::Model(Model::LockerDoor) => {
                    if door_slot < 2 {
                        state.locker_doors[door_slot] = Some(i);
                        door_slot += 1;
                    }
                }
                PropKind::Model(Model::Padlock) => {
                    if padlock_slot < 2 {
                        state.padlocks[padlock_slot] = Some(i);
                        state.padlock_homes[padlock_slot] = self.prop_pose(i).position;
                        padlock_slot += 1;
                    }
                }
                PropKind::Model(Model::Lever) => {
                    state.power_lever = Some(i);
                }
                PropKind::Model(Model::Valve) => {
                    state.coolant_valve = Some(i);
                }
                PropKind::Model(Model::AmmoBox) => {
                    ammo_boxes.push(i);
                }
                PropKind::Model(Model::Barricade) => {
                    state.breakables.push((i, false));
                    self.register_breakable(i, 3);
                }
                PropKind::Model(Model::Crate) => {
                    state.breakables.push((i, false));
                    self.register_breakable(i, 2);
                }
                PropKind::Model(Model::GlassPane) => {
                    let pose = self.prop_pose(i);
                    state.breakables.push((i, false));
                    state.glass_panes.push((i, pose));
                    self.register_breakable(i, 1);
                    self.pin_prop(i, pose);
                }
                PropKind::Bottle | PropKind::Can => {
                    state.breakables.push((i, false));
                    self.register_breakable(i, 1);
                }
                _ => {}
            }
        }

        // Distant ammo box is the one perched on DISTANT_SHELF_TOP.
        state.distant_ammo_box = ammo_boxes.into_iter().max_by(|&a, &b| {
            let da = (self.prop_pose(a).position - DISTANT_SHELF_TOP).length();
            let db = (self.prop_pose(b).position - DISTANT_SHELF_TOP).length();
            db.total_cmp(&da)
        });
        if let Some(ammo) = state.distant_ammo_box {
            state.distant_ammo_home = self.prop_pose(ammo).position;
        }

        for k in 0..2 {
            if let (Some(padlock), Some(door)) = (state.padlocks[k], state.locker_doors[k]) {
                self.register_padlock(padlock, door);
            }
        }

        let start_base = START_BUTTON_AT - Vec3::Y * BUTTON_BASE.y;
        let reset_base = RESET_BUTTON_AT - Vec3::Y * BUTTON_BASE.y;
        for (idx, bv) in self.button_views().into_iter().enumerate() {
            if (bv.base - start_base).length() < 0.05 {
                state.start_button = Some(idx);
                state.last_start_on = bv.on;
            } else if (bv.base - reset_base).length() < 0.05 {
                state.reset_button = Some(idx);
                state.last_reset_on = bv.on;
            }
        }

        self.gun_area_state = state;
    }

    fn start_gun_run(&mut self) {
        if self.gun_game.start().is_some() {
            self.gun_area_state.suppress_intro = false;
            self.clear_drones();
            self.gun_game.wave = 1;
            self.gun_area_state.active_wave = 1;
            self.gun_area_state.carrier_reminded = false;
            self.gun_area_state.was_stunned = false;
            self.events.push(Event::MinigameStart {
                id: MinigameId::Gun,
            });
            self.spawn_gun_wave(1);
            self.say_tinker7([
                DialogueLine::new(
                    CharacterId::Tinker7,
                    "Drones inbound! The pistol starts empty: reach over your shoulder for a magazine, push it up into the grip, then pull the slide back with your other hand.",
                    6.5,
                ),
                DialogueLine::new(
                    CharacterId::Tinker7,
                    "Then shoot the padlocks off both cabinets. Look at your wrist for what's next, or tap me to hear it again.",
                    5.0,
                ),
            ]);
        }
    }

    pub(crate) fn step_gun_area(&mut self, _dt: f32) {
        // 1. Check Reset button press first.
        if let Some(reset_btn) = self.gun_area_state.reset_button {
            let reset_on = self.button_on(reset_btn);
            if reset_on != self.gun_area_state.last_reset_on {
                self.gun_area_state.last_reset_on = reset_on;
                self.reset_station(GUN_STATION);
                return;
            }
        }

        if self.area_of_head() != AreaId::RelayDepot {
            self.gun_area_state.suppress_intro = false;
        }

        // 2. Auto-enter Intro when the player arrives at Relay Depot.
        if !self.gun_area_state.suppress_intro
            && self.area_of_head() == AreaId::RelayDepot
            && self.gun_game.state == MinigameState::Idle
            && self.gun_game.begin_intro().is_some()
        {
            self.say_tinker7([
                DialogueLine::new(
                    CharacterId::Tinker7,
                    "Welcome to Relay Depot! I am Tinker-7, depot maintenance unit.",
                    4.0,
                ),
                DialogueLine::new(
                    CharacterId::Tinker7,
                    "Malfunctioning drones have locked down our gear. Pick up the pistol from the workbench to begin.",
                    5.0,
                ),
                DialogueLine::new(
                    CharacterId::Tinker7,
                    "To leave, walk through the glowing door behind you.",
                    3.5,
                ),
            ]);
        }

        // 3. Start on the Start button's edge, or on picking up the pistol.
        if let Some(start_btn) = self.gun_area_state.start_button {
            let start_on = self.button_on(start_btn);
            if start_on != self.gun_area_state.last_start_on {
                self.gun_area_state.last_start_on = start_on;
                if self.gun_game.state == MinigameState::Won {
                    self.reset_station(GUN_STATION);
                    self.gun_area_state.last_start_on = start_on;
                }
                self.start_gun_run();
            }
        }
        if matches!(
            self.gun_game.state,
            MinigameState::Idle | MinigameState::Intro
        ) && self.area_of_head() == AreaId::RelayDepot
            && self.gun_area_state.pistol.is_some_and(|g| {
                self.holding(crate::LEFT) == Some(g) || self.holding(crate::RIGHT) == Some(g)
            })
        {
            self.start_gun_run();
        }

        if self.gun_game.state != MinigameState::Playing {
            return;
        }

        // 4. Encourage player if wrist shield overloaded into stun recovery.
        let stunned = self.is_player_stunned();
        if stunned && !self.gun_area_state.was_stunned {
            self.gun_area_state.was_stunned = true;
            self.say_tinker7([DialogueLine::new(
                CharacterId::Tinker7,
                "Shield overloaded - rebooting wave!",
                3.5,
            )]);
        } else if !stunned {
            self.gun_area_state.was_stunned = false;
        }

        // 4b. Track pistol pickup, shattered breakables, and distant ammo retrieval for bonus points.
        if !self.gun_area_state.pistol_picked_up
            && let Some(gun) = self.gun_area_state.pistol
            && (self.holding(crate::LEFT) == Some(gun) || self.holding(crate::RIGHT) == Some(gun))
        {
            self.gun_area_state.pistol_picked_up = true;
        }
        let mut newly_shattered = 0u32;
        for idx in 0..self.gun_area_state.breakables.len() {
            let (prop, done) = self.gun_area_state.breakables[idx];
            if !done && self.is_prop_hidden(prop) {
                self.gun_area_state.breakables[idx].1 = true;
                newly_shattered += 1;
            }
        }
        if newly_shattered > 0 {
            self.gun_game.add_score(newly_shattered * 25);
        }
        if !self.gun_area_state.distant_ammo_collected
            && let Some(ammo) = self.gun_area_state.distant_ammo_box
        {
            let taken = self.holding(crate::LEFT) == Some(ammo)
                || self.holding(crate::RIGHT) == Some(ammo)
                || self.is_prop_hidden(ammo)
                || (self.prop_pose(ammo).position - self.gun_area_state.distant_ammo_home).length()
                    > 1.0;
            if taken {
                self.gun_area_state.distant_ammo_collected = true;
                self.gun_game.add_score(50);
            }
        }

        // 5. Track padlock breaks / locker door openings -> "lockers" objective.
        for k in 0..2 {
            if self.gun_area_state.padlock_broken[k] {
                continue;
            }
            let broken_by_event = self.gun_area_state.padlocks[k].is_some_and(|p| {
                self.events
                    .iter()
                    .any(|e| matches!(*e, Event::PadlockBreak { padlock, .. } if padlock == p))
            });
            let moved_off_hasp = self.gun_area_state.padlocks[k].is_some_and(|p| {
                (self.prop_pose(p).position - self.gun_area_state.padlock_homes[k]).length() > 0.04
            });
            let door_opened = self.gun_area_state.locker_doors[k]
                .and_then(|d| self.fixture_x(d))
                .is_some_and(|x| x > 0.15);
            if broken_by_event || moved_off_hasp || door_opened {
                self.gun_area_state.padlock_broken[k] = true;
            }
        }
        if self.gun_area_state.padlock_broken[0]
            && self.gun_area_state.padlock_broken[1]
            && self.gun_game.complete_objective("lockers").is_some()
        {
            self.gun_game.add_score(150);
            self.say_tinker7([DialogueLine::new(
                CharacterId::Tinker7,
                "Both cabinets unlocked! Grab the spare magazines, flip the Breaker lever up, and spin the Coolant valve!",
                5.0,
            )]);
        }

        // 6. Track Breaker Lever (x > 0.2) + Coolant Valve (x > 1.5) -> "power" objective.
        let lever_on = self
            .gun_area_state
            .power_lever
            .and_then(|l| self.fixture_x(l))
            .is_some_and(|x| x > LEVER_ON_THRESHOLD);
        let valve_open = self
            .gun_area_state
            .coolant_valve
            .and_then(|v| self.fixture_x(v))
            .is_some_and(|x| x > VALVE_OPEN_THRESHOLD);
        if lever_on && valve_open && self.gun_game.complete_objective("power").is_some() {
            self.gun_game.add_score(200);
            self.say_tinker7([DialogueLine::new(
                CharacterId::Tinker7,
                "Depot relay power restored! Keep disabling those malfunctioning drones!",
                4.5,
            )]);
        }

        // 7. Wave progression: Wave 1 -> Wave 2 -> Wave 3 (Carrier + escorts) -> Win.
        if !stunned && self.active_drone_count() == 0 {
            match self.gun_area_state.active_wave {
                1 => {
                    self.gun_game.add_score(200);
                    self.gun_area_state.active_wave = 2;
                    self.gun_game.wave = 2;
                    self.spawn_gun_wave(2);
                    self.say_tinker7([DialogueLine::new(
                        CharacterId::Tinker7,
                        "Wave one cleared! Three faster patrol drones entering the courtyard - watch their charge glow!",
                        4.5,
                    )]);
                }
                2 => {
                    self.gun_game.add_score(300);
                    self.gun_game.complete_objective("waves");
                    self.gun_area_state.active_wave = 3;
                    self.gun_game.wave = 3;
                    self.spawn_gun_wave(3);
                    self.say_tinker7([DialogueLine::new(
                        CharacterId::Tinker7,
                        "Patrol waves cleared! The Heavy Carrier Drone is moving in - shoot all three glowing weak points!",
                        5.5,
                    )]);
                }
                3 => {
                    if self.gun_game.complete_objective("carrier").is_some() {
                        self.gun_game.add_score(500);
                    }
                    if !self.gun_game.all_objectives_done() && !self.gun_area_state.carrier_reminded
                    {
                        self.gun_area_state.carrier_reminded = true;
                        self.say_tinker7([DialogueLine::new(
                            CharacterId::Tinker7,
                            "Carrier Drone disabled! Finish unlocking the cabinets and restoring depot power to complete repairs!",
                            5.0,
                        )]);
                    }
                }
                _ => {}
            }
        }

        // 8. Victory once all four Relay Depot objectives are complete.
        if self.gun_game.all_objectives_done() && self.gun_game.win().is_some() {
            let score = self.gun_game.score;
            self.events.push(Event::MinigameWin {
                id: MinigameId::Gun,
                score,
            });
            self.say_tinker7([
                DialogueLine::new(
                    CharacterId::Tinker7,
                    "All drones offline and relay power is steady! You saved the whole depot!",
                    4.5,
                ),
                DialogueLine::new(
                    CharacterId::Tinker7,
                    "Press Start for another run, or walk through the glowing door to head back to the hub.",
                    4.5,
                ),
            ]);
        }
    }

    pub(crate) fn reset_gun_area(&mut self) {
        self.gun_game.reset();
        if self.dialogue.active_speaker() == Some(CharacterId::Tinker7) {
            self.dialogue.clear();
        }
        self.gun_area_state.active_wave = 0;
        self.gun_area_state.padlock_broken = [false; 2];
        self.gun_area_state.was_stunned = false;
        self.gun_area_state.carrier_reminded = false;
        self.gun_area_state.suppress_intro = true;
        self.gun_area_state.distant_ammo_collected = false;
        self.gun_area_state.pistol_picked_up = false;
        for (_, done) in &mut self.gun_area_state.breakables {
            *done = false;
        }
        if let Some(b) = self.gun_area_state.start_button {
            self.gun_area_state.last_start_on = self.button_on(b);
        }
        if let Some(b) = self.gun_area_state.reset_button {
            self.gun_area_state.last_reset_on = self.button_on(b);
        }
        let panes = self.gun_area_state.glass_panes.clone();
        for (prop, pose) in panes {
            self.pin_prop(prop, pose);
        }
    }

    fn spawn_gun_wave(&mut self, wave: u32) {
        self.clear_drones();
        match wave {
            1 => {
                // Wave 1: 2 unmanned patrol drones sweeping the mid-courtyard.
                self.spawn_patrol_drone(
                    &[
                        Vec3::new(OX - 2.5, 2.3, OZ - 9.5),
                        Vec3::new(OX + 1.5, 2.5, OZ - 10.0),
                    ],
                    4.5,
                );
                self.spawn_patrol_drone(
                    &[
                        Vec3::new(OX + 2.5, 2.2, OZ - 12.5),
                        Vec3::new(OX - 1.5, 2.4, OZ - 12.0),
                    ],
                    4.5,
                );
            }
            2 => {
                // Wave 2: 3 unmanned patrol drones across the courtyard lanes.
                self.spawn_patrol_drone(
                    &[
                        Vec3::new(OX - 3.8, 2.4, OZ - 10.5),
                        Vec3::new(OX - 1.0, 2.7, OZ - 13.5),
                    ],
                    4.0,
                );
                self.spawn_patrol_drone(
                    &[
                        Vec3::new(OX + 0.5, 2.8, OZ - 14.5),
                        Vec3::new(OX + 3.5, 2.4, OZ - 11.5),
                    ],
                    4.0,
                );
                self.spawn_patrol_drone(
                    &[
                        Vec3::new(OX + 3.8, 2.3, OZ - 9.5),
                        Vec3::new(OX, 2.6, OZ - 9.0),
                    ],
                    4.0,
                );
            }
            3 => {
                // Wave 3: 1 Heavy Carrier Drone (3 weak points) + 2 escort patrol drones.
                self.spawn_carrier_drone(
                    &[
                        Vec3::new(OX, 3.1, OZ - 13.8),
                        Vec3::new(OX + 1.8, 3.3, OZ - 14.5),
                        Vec3::new(OX - 1.8, 3.3, OZ - 14.5),
                    ],
                    5.0,
                );
                self.spawn_patrol_drone(
                    &[
                        Vec3::new(OX - 3.2, 2.4, OZ - 11.5),
                        Vec3::new(OX - 1.5, 2.2, OZ - 13.0),
                    ],
                    4.5,
                );
                self.spawn_patrol_drone(
                    &[
                        Vec3::new(OX + 3.2, 2.4, OZ - 11.5),
                        Vec3::new(OX + 1.5, 2.2, OZ - 13.0),
                    ],
                    4.5,
                );
            }
            _ => {}
        }
    }

    fn say_tinker7(&mut self, lines: impl IntoIterator<Item = DialogueLine>) {
        self.dialogue.replace_lines(lines);
        if self.dialogue.active_speaker() == Some(CharacterId::Tinker7) {
            self.events.push(Event::DialogueNext {
                speaker: CharacterId::Tinker7,
            });
        }
    }
}
