//! Beacon Ridge bow story minigame (Task M1).
//!
//! Storm clouds are gathering over the alpine pass. Maren the ridge keeper
//! needs three signal beacons lit across the watchtower, mid-ridge clearing,
//! and summit so an incoming supply glider can land safely.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Quat, Vec3};

use crate::area::{AreaId, BOW_ORIGIN, BOW_STATION, MID_RIDGE_LOCAL};
use crate::minigame::{CharacterId, DialogueLine, MinigameEvent, MinigameId, MinigameState};
use crate::model::{self, Model};
use crate::room::{
    BENCH_TOP, BOW_BUTTON_RESET, BOW_BUTTON_START, BUTTON_BASE, ButtonSpawn, Piece, PropKind,
    PropSpawn, Surface,
};
use crate::{Event, Pose, Sim};

// --- Layout constants (world coordinates around `BOW_ORIGIN = (120, 0, 0)`) ---

const OX: f32 = BOW_ORIGIN.x;
const OZ: f32 = BOW_ORIGIN.z;

/// Top surface of the watchtower bow bench, m.
pub const BOW_BENCH_TOP: f32 = BENCH_TOP;
/// Top surface of the watchtower button rail, m.
pub const BUTTON_RAIL_TOP: f32 = 0.90;
/// Top surface of the watchtower brazier stone pedestal, m.
pub const BRAZIER_PEDESTAL_TOP: f32 = 0.84;
/// Top surface of the mid-ridge unreachable supply shelf, m.
pub const LEDGE_SHELF_TOP: f32 = 1.40;
/// Top surface of the summit deck, m.
pub const SUMMIT_Y: f32 = 2.0;

/// World position of the Start button base top.
pub const START_BUTTON_AT: Vec3 =
    Vec3::new(OX - 0.6, BUTTON_RAIL_TOP + 2.0 * BUTTON_BASE.y, OZ - 1.2);
/// World position of the Reset button base top.
pub const RESET_BUTTON_AT: Vec3 = Vec3::new(OX, BUTTON_RAIL_TOP + 2.0 * BUTTON_BASE.y, OZ - 1.2);

/// Center of the watchtower brazier fire source (active from start).
pub const BRAZIER_FIRE_POS: Vec3 = Vec3::new(OX - 0.9, BRAZIER_PEDESTAL_TOP + 0.48, OZ - 0.55);
/// Radius of the watchtower brazier fire source, m.
pub const BRAZIER_FIRE_RADIUS: f32 = 0.35;

/// Watchtower mounted pitch torch pose position.
pub const BRAZIER_TORCH_POS: Vec3 =
    Vec3::new(OX - 0.9, BRAZIER_PEDESTAL_TOP + 0.26 + 0.002, OZ - 0.55);

/// Watchtower damper lever pivot position.
pub const WATCHTOWER_LEVER_AT: Vec3 = Vec3::new(OX + 0.75, 1.10, OZ - 1.53);

/// Watchtower supply cabinet center X and front Z.
const CABINET_X: f32 = OX + 1.60;
const CABINET_BACK_Z: f32 = OZ - 1.90;
const CABINET_FRONT_Z: f32 = OZ - 1.40;
const CABINET_TOP: f32 = 0.95;

/// Closed center of the watchtower cabinet drawer.
pub const WATCHTOWER_DRAWER_AT: Vec3 = Vec3::new(
    CABINET_X,
    0.72,
    CABINET_FRONT_Z + 0.02 - 2.0 * model::DRAWER_FRONT.z - model::DRAWER_HALF.z,
);

/// Flat (`x = 0.0`) center of the chasm drawbridge.
/// Flat it spans `-5.5..-8.8` to the mid-ridge; it is hinged at the
/// mid-ridge edge (`z = -8.8`) and starts raised there.
pub const DRAWBRIDGE_ZERO_AT: Vec3 = Vec3::new(OX, 0.0, OZ - 5.5 - model::DRAWBRIDGE_HALF.z);

/// Top of the rock pillar the mid-ridge beacon stands on, m: out of reach,
/// so it has to be shot.
pub const BEACON_PILLAR_TOP: f32 = 3.0;

/// Positions of the three signal beacons: watchtower spur, mid-ridge (up on
/// its rock pillar), summit.
pub const BEACON_POSITIONS: [Vec3; 3] = [
    Vec3::new(OX - 3.2, 0.55, OZ - 4.4),
    Vec3::new(OX - 3.6, BEACON_PILLAR_TOP + 0.55, OZ - 15.5),
    Vec3::new(OX, SUMMIT_Y + 0.55, OZ - 31.5),
];

/// Always-lit fire pits to light arrows at: one where the drawbridge lands on
/// the mid-ridge, one where the lift line lands on the summit.
pub const MID_FIRE_POS: Vec3 = Vec3::new(OX + 1.5, FIRE_PIT_TOP + 0.22, OZ - 11.2);
pub const SUMMIT_FIRE_POS: Vec3 = Vec3::new(OX - 1.4, SUMMIT_Y + FIRE_PIT_TOP + 0.22, OZ - 27.6);
/// Top of the fire pits' stone pedestals above their floor, m.
const FIRE_PIT_TOP: f32 = 0.84;

/// Where Maren waits on each part of the ridge: off to the right of the way
/// on, so no target sits behind her.
pub const MAREN_PERCHES: [Vec3; 3] = [
    crate::area::MAREN_POS,
    Vec3::new(OX + 3.2, 0.0, OZ - 13.5),
    Vec3::new(OX + 2.2, SUMMIT_Y, OZ - 28.6),
];

/// Dry kindling bundles placed within fire-spread radius (< 1.0 m) of each beacon.
pub const KINDLING_POSITIONS: [Vec3; 3] = [
    Vec3::new(OX - 2.45, model::KINDLING_HALF.y + 0.002, OZ - 4.2),
    Vec3::new(OX - 0.65, model::KINDLING_HALF.y + 0.002, OZ - 18.85),
    Vec3::new(
        OX + 0.70,
        SUMMIT_Y + model::KINDLING_HALF.y + 0.002,
        OZ - 31.2,
    ),
];

/// Flammable timber barricade on the mid-ridge (within spread radius of Kindling 1).
pub const BARRICADE_POS: Vec3 = Vec3::new(OX - 1.35, model::BARRICADE_HALF.y + 0.002, OZ - 18.4);

/// Distant unreachable supply shelf center (top at `LEDGE_SHELF_TOP`) and its pullable torch.
pub const LEDGE_SHELF_POS: Vec3 = Vec3::new(OX + 5.0, LEDGE_SHELF_TOP, OZ + MID_RIDGE_LOCAL.y);
pub const LEDGE_TORCH_POS: Vec3 = Vec3::new(
    LEDGE_SHELF_POS.x,
    LEDGE_SHELF_TOP + 0.26 + 0.002,
    LEDGE_SHELF_POS.z,
);

/// Mid-ridge and summit rope posts and zipline endpoints.
pub const MID_ROPE_POST_POS: Vec3 = Vec3::new(OX, model::ROPE_POST_HALF.y, OZ - 20.4);
pub const SUMMIT_ROPE_POST_POS: Vec3 = Vec3::new(OX, SUMMIT_Y + model::ROPE_POST_HALF.y, OZ - 26.0);
pub const ZIPLINE_START_POST: Vec3 = Vec3::new(OX, 1.15, OZ - 20.4);
pub const ZIPLINE_END_POST: Vec3 = Vec3::new(OX, SUMMIT_Y + 1.15, OZ - 26.0);

/// Palette matching alpine timber, mountain slate, and ironwork.
const DECK_WOOD: [u8; 3] = [132, 102, 74];
const MID_GROUND: [u8; 3] = [118, 128, 102];
const SUMMIT_STONE: [u8; 3] = [136, 140, 148];
const CHASM_ROCK: [u8; 3] = [74, 80, 90];
const OAK: [u8; 3] = [168, 122, 78];
const DARK_OAK: [u8; 3] = [108, 78, 52];
const STEEL: [u8; 3] = [92, 98, 108];
const ROPE_HOLD_COLOR: [u8; 3] = [210, 155, 75];

const SCORE_BEACON: u32 = 200;
const SCORE_DRAWBRIDGE: u32 = 150;
const SCORE_ZIPLINE: u32 = 150;
const SCORE_BONUS: u32 = 100;

const fn box_piece(center: [f32; 3], half: [f32; 3], surface: Surface, color: [u8; 3]) -> Piece {
    Piece {
        center: Vec3::from_array(center),
        half: Vec3::from_array(half),
        surface,
        color,
        turn: Quat::IDENTITY,
    }
}

fn table_legs(c: Vec3, h: Vec3, out: &mut Vec<Piece>) {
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

#[derive(Clone, Debug, Default)]
pub(crate) struct BowAreaState {
    initialized: bool,
    pub(crate) bow_prop: Option<usize>,
    pub(crate) lever_prop: Option<usize>,
    pub(crate) drawer_prop: Option<usize>,
    pub(crate) drawbridge_prop: Option<usize>,
    pub(crate) beacons: [Option<usize>; 3],
    pub(crate) kindling: Vec<usize>,
    pub(crate) barricade_prop: Option<usize>,
    pub(crate) brazier_torch_prop: Option<usize>,
    pub(crate) ledge_torch_prop: Option<usize>,
    pub(crate) mid_post_prop: Option<usize>,
    pub(crate) summit_post_prop: Option<usize>,
    pub(crate) brazier_fire_idx: Option<usize>,
    /// The mid-ridge and summit fire pits.
    pit_fire_idx: [Option<usize>; 2],
    /// Which of [`MAREN_PERCHES`] Maren is at.
    perch: usize,
    pub(crate) zipline_idx: Option<usize>,
    /// Pinned stationary props and their initial poses (re-pinned on reset).
    pinned: Vec<(usize, Pose)>,
    /// Edge-detection snapshots for Start and Reset push buttons.
    last_start_on: bool,
    last_reset_on: bool,
    /// Suppresses immediate re-intro after an in-area Reset until the player leaves.
    suppress_intro: bool,
    /// Per-run milestone guards.
    beacon_scored: [bool; 3],
    drawbridge_scored: bool,
    zipline_rigged_announced: bool,
    zipline_ridden: bool,
    lever_bonus: bool,
    drawer_opened: bool,
    glove_bonus: bool,
    barricade_cleared: bool,
    /// Supply glider landing animation progress (`0.0..=1.0`) once won.
    pub(crate) glider_t: f32,
    pub(crate) won: bool,
}

/// Fixed physics pieces in Beacon Ridge.
pub fn pieces() -> Vec<Piece> {
    let mut out = vec![
        // Watchtower start deck (`y = 0.0`, `z` from `-5.5` to `4.5`).
        box_piece(
            [OX, -0.05, OZ - 0.5],
            [5.0, 0.05, 5.0],
            Surface::Floor,
            DECK_WOOD,
        ),
        // Chasm floor beneath the drawbridge (`y = -2.0`, non-walkable).
        box_piece(
            [OX, -2.05, OZ - 7.15],
            [6.0, 0.05, 1.65],
            Surface::Wall,
            CHASM_ROCK,
        ),
        // Mid-ridge clearing deck (`y = 0.0`, `z` from `-8.8` to `-20.8`).
        box_piece(
            [OX, -0.05, OZ - 14.8],
            [6.0, 0.05, 6.0],
            Surface::Floor,
            MID_GROUND,
        ),
        // Summit deck (`y = 2.0`, `z` from `-25.5` to `-34.5`) and rock cliff base.
        box_piece(
            [OX, SUMMIT_Y - 0.05, OZ - 30.0],
            [5.0, 0.05, 4.5],
            Surface::Floor,
            SUMMIT_STONE,
        ),
        box_piece(
            [OX, 0.5 * (SUMMIT_Y - 0.10), OZ - 30.0],
            [4.9, 0.5 * (SUMMIT_Y - 0.10), 4.4],
            Surface::Wall,
            CHASM_ROCK,
        ),
        // Button rail pedestal supporting Start (`119.4`) and Reset (`120.0`).
        box_piece(
            [OX - 0.3, 0.5 * BUTTON_RAIL_TOP, OZ - 1.2],
            [0.50, 0.5 * BUTTON_RAIL_TOP, 0.14],
            Surface::Wood,
            DARK_OAK,
        ),
        // Stone brazier pedestal on the watchtower front-left.
        box_piece(
            [OX - 0.9, 0.5 * BRAZIER_PEDESTAL_TOP, OZ - 0.55],
            [0.22, 0.5 * BRAZIER_PEDESTAL_TOP, 0.22],
            Surface::Wall,
            SUMMIT_STONE,
        ),
        // Timber post and metal mounting plate for the watchtower damper lever.
        box_piece(
            [WATCHTOWER_LEVER_AT.x, 0.65, WATCHTOWER_LEVER_AT.z - 0.10],
            [0.08, 0.65, 0.08],
            Surface::Wood,
            DARK_OAK,
        ),
        box_piece(
            [
                WATCHTOWER_LEVER_AT.x,
                WATCHTOWER_LEVER_AT.y,
                WATCHTOWER_LEVER_AT.z - 0.01,
            ],
            [0.06, 0.09, 0.01],
            Surface::Metal,
            STEEL,
        ),
        // Distant unreachable supply shelf on the east crag (for gravity-glove pull & catch).
        box_piece(
            [LEDGE_SHELF_POS.x, LEDGE_SHELF_TOP - 0.03, LEDGE_SHELF_POS.z],
            [0.35, 0.03, 0.50],
            Surface::Wood,
            OAK,
        ),
        box_piece(
            [
                LEDGE_SHELF_POS.x,
                0.5 * (LEDGE_SHELF_TOP - 0.06),
                LEDGE_SHELF_POS.z,
            ],
            [0.22, 0.5 * (LEDGE_SHELF_TOP - 0.06), 0.22],
            Surface::Wall,
            CHASM_ROCK,
        ),
        // Zipline launch `Surface::RopeHold` anchor cap on mid-ridge (`y = 1.12..1.32`).
        box_piece(
            [OX, 1.22, OZ - 20.4],
            [0.14, 0.10, 0.14],
            Surface::RopeHold,
            ROPE_HOLD_COLOR,
        ),
        // Zipline arrival `Surface::RopeHold` anchor cap on summit (`y = 3.12..3.32`).
        box_piece(
            [OX, SUMMIT_Y + 1.22, OZ - 26.0],
            [0.18, 0.12, 0.18],
            Surface::RopeHold,
            ROPE_HOLD_COLOR,
        ),
    ];

    // The mid-ridge beacon's rock pillar, too tall to reach up to.
    out.push(box_piece(
        [
            BEACON_POSITIONS[1].x,
            0.5 * BEACON_PILLAR_TOP,
            BEACON_POSITIONS[1].z,
        ],
        [0.45, 0.5 * BEACON_PILLAR_TOP, 0.45],
        Surface::Wall,
        CHASM_ROCK,
    ));
    // Stone pedestals of the mid-ridge and summit fire pits.
    for fire in [MID_FIRE_POS, SUMMIT_FIRE_POS] {
        let floor = fire.y - FIRE_PIT_TOP - 0.22;
        out.push(box_piece(
            [fire.x, floor + 0.5 * FIRE_PIT_TOP, fire.z],
            [0.24, 0.5 * FIRE_PIT_TOP, 0.24],
            Surface::Wall,
            SUMMIT_STONE,
        ));
    }

    // Watchtower bow & rope-arrow bench on the player's right (`y = BENCH_TOP = 0.88`).
    let bench_c = Vec3::new(OX + 0.85, BOW_BENCH_TOP - 0.03, OZ - 0.35);
    let bench_h = Vec3::new(0.28, 0.03, 0.90);
    out.push(Piece {
        center: bench_c,
        half: bench_h,
        surface: Surface::Wood,
        color: OAK,
        turn: Quat::IDENTITY,
    });
    table_legs(bench_c, bench_h, &mut out);

    // Watchtower supply drawer cabinet (`y = 0.0..0.95`).
    let depth = CABINET_FRONT_Z - CABINET_BACK_Z;
    let zc = CABINET_BACK_Z + 0.5 * depth;
    let hw = 0.30;
    for sx in [-1.0, 1.0] {
        out.push(box_piece(
            [CABINET_X + sx * (hw - 0.0125), 0.5 * CABINET_TOP, zc],
            [0.0125, 0.5 * CABINET_TOP, 0.5 * depth],
            Surface::Wood,
            DARK_OAK,
        ));
    }
    out.push(box_piece(
        [CABINET_X, CABINET_TOP - 0.0125, zc + 0.01],
        [hw, 0.0125, 0.5 * depth + 0.01],
        Surface::Wood,
        DARK_OAK,
    ));
    out.push(box_piece(
        [CABINET_X, 0.5 * CABINET_TOP, CABINET_BACK_Z + 0.0075],
        [hw - 0.025, 0.5 * CABINET_TOP, 0.0075],
        Surface::Wood,
        DARK_OAK,
    ));
    // Lower shelf under the drawer slot (`y = 0.55`).
    out.push(box_piece(
        [CABINET_X, 0.55, zc],
        [hw - 0.025, 0.01, 0.5 * depth],
        Surface::Wood,
        DARK_OAK,
    ));

    out
}

/// Props in Beacon Ridge (all assigned to `BOW_STATION`).
pub fn props() -> Vec<PropSpawn> {
    let mut out = Vec::new();
    let mut push = |kind: PropKind, at: Vec3, turn: Quat, stashed: bool, color: [u8; 3]| {
        out.push(PropSpawn {
            kind,
            at,
            yaw: 0.0,
            turn,
            stashed,
            station: BOW_STATION,
            color,
        });
    };

    // 1. Bow lying flat on the watchtower bench.
    push(
        PropKind::Model(Model::Bow),
        Vec3::new(
            OX + 0.80,
            BOW_BENCH_TOP + Model::Bow.rest_height() + 0.002,
            OZ - 0.60,
        ),
        Quat::from_rotation_y(FRAC_PI_2) * Quat::from_rotation_z(FRAC_PI_2),
        false,
        [152, 98, 54],
    );

    // 2. 8 standard arrows stashed in the quiver.
    for k in 0..8 {
        push(
            PropKind::Model(Model::Arrow),
            Vec3::new(
                OX + 0.72 + 0.02 * k as f32,
                BOW_BENCH_TOP + Model::Arrow.rest_height() + 0.002,
                OZ - 0.15,
            ),
            Quat::IDENTITY,
            true,
            [220, 68, 52],
        );
    }

    // 3. 4 rope arrows stashed in the quiver + 2 resting on the watchtower bench rack.
    for k in 0..4 {
        push(
            PropKind::Model(Model::RopeArrow),
            Vec3::new(
                OX + 0.72 + 0.03 * k as f32,
                BOW_BENCH_TOP + Model::RopeArrow.rest_height() + 0.002,
                OZ + 0.10,
            ),
            Quat::IDENTITY,
            true,
            [218, 178, 92],
        );
    }
    for x in [OX + 0.72, OX + 0.92] {
        push(
            PropKind::Model(Model::RopeArrow),
            Vec3::new(
                x,
                BOW_BENCH_TOP + Model::RopeArrow.rest_height() + 0.002,
                OZ + 0.15,
            ),
            Quat::IDENTITY,
            false,
            [218, 178, 92],
        );
    }

    // 4. Watchtower supply cabinet drawer + wooden fire-starter block resting inside it.
    push(
        PropKind::Model(Model::Drawer),
        WATCHTOWER_DRAWER_AT,
        Quat::IDENTITY,
        false,
        [176, 132, 90],
    );
    let flint_half = Vec3::splat(0.035);
    push(
        PropKind::Block(flint_half),
        Vec3::new(
            WATCHTOWER_DRAWER_AT.x,
            WATCHTOWER_DRAWER_AT.y - model::DRAWER_HALF.y + 0.016 + flint_half.y + 0.004,
            WATCHTOWER_DRAWER_AT.z,
        ),
        Quat::IDENTITY,
        false,
        [224, 152, 64],
    );

    // 5. Watchtower brazier damper lever.
    push(
        PropKind::Model(Model::Lever),
        WATCHTOWER_LEVER_AT,
        Quat::from_rotation_x(FRAC_PI_2),
        false,
        [218, 96, 48],
    );

    // 6. Chasm drawbridge (starts raised upright at `start = 1.32`, lowers flat to `0.0`).
    // Turned half round so its hinge is on the far (mid-ridge) edge: raised, it
    // stands over there leaning toward you, and pulling its rope toward you
    // brings it down across the chasm.
    push(
        PropKind::Model(Model::Drawbridge),
        DRAWBRIDGE_ZERO_AT,
        Quat::from_rotation_y(PI),
        false,
        [142, 98, 60],
    );

    // 7. Three signal beacons (watchtower spur, mid-ridge, summit).
    for pos in BEACON_POSITIONS {
        push(
            PropKind::Model(Model::Beacon),
            pos,
            Quat::IDENTITY,
            false,
            [72, 76, 84],
        );
    }

    // 8. Dry kindling bundles beside each beacon.
    for pos in KINDLING_POSITIONS {
        push(
            PropKind::Model(Model::Kindling),
            pos,
            Quat::IDENTITY,
            false,
            [156, 114, 68],
        );
    }

    // 9. Flammable wooden barricade on the mid-ridge.
    push(
        PropKind::Model(Model::Barricade),
        BARRICADE_POS,
        Quat::IDENTITY,
        false,
        [136, 98, 62],
    );

    // 10. Mounted watchtower brazier pitch torch + distant unreachable supply-shelf torch.
    push(
        PropKind::Model(Model::PitchTorch),
        BRAZIER_TORCH_POS,
        Quat::IDENTITY,
        false,
        [235, 132, 48],
    );
    push(
        PropKind::Model(Model::PitchTorch),
        LEDGE_TORCH_POS,
        Quat::IDENTITY,
        false,
        [242, 168, 62],
    );

    // 11. Zipline launch and arrival rope posts.
    push(
        PropKind::Model(Model::RopePost),
        MID_ROPE_POST_POS,
        Quat::IDENTITY,
        false,
        [124, 88, 56],
    );
    push(
        PropKind::Model(Model::RopePost),
        SUMMIT_ROPE_POST_POS,
        Quat::IDENTITY,
        false,
        [124, 88, 56],
    );

    out
}

/// Start (`BOW_BUTTON_START = 5`) and Reset (`BOW_BUTTON_RESET = 6`) buttons.
pub fn buttons() -> Vec<ButtonSpawn> {
    vec![
        ButtonSpawn {
            at: START_BUTTON_AT,
            lamp: Vec3::new(START_BUTTON_AT.x, BUTTON_RAIL_TOP + 0.18, OZ - 1.33),
            color: [70, 210, 110],
        },
        ButtonSpawn {
            at: RESET_BUTTON_AT,
            lamp: Vec3::new(RESET_BUTTON_AT.x, BUTTON_RAIL_TOP + 0.18, OZ - 1.33),
            color: [230, 96, 62],
        },
    ]
}

impl Sim {
    fn queue_maren(&mut self, lines: &[(&'static str, f32)], replace: bool) {
        let items = lines
            .iter()
            .map(|&(text, duration)| DialogueLine::new(CharacterId::Maren, text, duration));
        let was_empty = self.dialogue.is_empty();
        if replace {
            self.dialogue.replace_lines(items);
            self.events.push(Event::DialogueNext {
                speaker: CharacterId::Maren,
            });
        } else {
            self.dialogue.push_lines(items);
            if was_empty && !lines.is_empty() {
                self.events.push(Event::DialogueNext {
                    speaker: CharacterId::Maren,
                });
            }
        }
    }

    /// The watchtower brazier and both fire pits burn all game.
    fn light_bow_fires(&mut self) {
        let st = &self.bow_area_state;
        let fires: Vec<usize> = st
            .brazier_fire_idx
            .into_iter()
            .chain(st.pit_fire_idx.into_iter().flatten())
            .collect();
        for f in fires {
            self.set_fire_source_active(f, true);
        }
    }

    /// The part of the ridge the head is on: 0 watchtower, 1 mid-ridge,
    /// 2 summit.
    fn ridge_part(&self) -> usize {
        let h = self.head().position;
        if h.z < OZ - 24.0 && h.y > SUMMIT_Y + 0.8 {
            2
        } else if h.z < OZ - 7.5 {
            1
        } else {
            0
        }
    }

    /// Maren goes ahead to the part of the ridge you are on, so her words
    /// are never far away, and says what to do there.
    fn follow_with_maren(&mut self) {
        let part = self.ridge_part();
        if part == self.bow_area_state.perch {
            return;
        }
        self.bow_area_state.perch = part;
        self.characters
            .set_position(CharacterId::Maren, MAREN_PERCHES[part]);
        if self.bow_game.state == MinigameState::Playing {
            let how = self.guide(MinigameId::Bow).how;
            self.queue_maren(&[(how, 6.0)], true);
        }
    }

    /// Where the next step is done in Beacon Ridge, for the marker over it:
    /// the bow to pick up, then each objective's target.
    pub(crate) fn bow_marker(&self) -> Option<Vec3> {
        let st = &self.bow_area_state;
        if !st.initialized || self.area_of_head() != AreaId::BeaconRidge {
            return None;
        }
        let beacon = |k: usize| st.beacons[k].map(|p| self.prop_pose(p).position + Vec3::Y * 0.6);
        match self.bow_game.state {
            MinigameState::Idle | MinigameState::Intro => st
                .bow_prop
                .filter(|&b| {
                    self.holding(crate::LEFT) != Some(b) && self.holding(crate::RIGHT) != Some(b)
                })
                .map(|b| self.prop_pose(b).position + Vec3::Y * 0.1),
            MinigameState::Won => None,
            MinigameState::Playing => {
                let view = self.bow_game.view();
                match view.objectives.iter().find(|o| !o.done)?.id {
                    "beacon1" => beacon(0),
                    "drawbridge" => st.drawbridge_prop.map(|p| {
                        // The crossbar on its free end, where the rope goes.
                        let h = model::DRAWBRIDGE_HALF;
                        self.prop_pose(p).apply(Vec3::new(0.0, 0.1, -h.z + 0.14))
                    }),
                    "beacon2" => beacon(1),
                    "zipline" => Some(
                        if st.zipline_idx.is_some_and(|z| self.is_zipline_rigged(z)) {
                            ZIPLINE_START_POST
                        } else {
                            ZIPLINE_END_POST + Vec3::Y * 0.2
                        },
                    ),
                    _ => beacon(2),
                }
            }
        }
    }

    fn pin_bow_stationary_props(&mut self) {
        let pinned = self.bow_area_state.pinned.clone();
        for (p, pose) in pinned {
            self.pin_prop(p, pose);
        }
    }

    pub(crate) fn init_bow_area(&mut self) {
        if self.bow_area_state.initialized {
            self.pin_bow_stationary_props();
            self.light_bow_fires();
            return;
        }

        let mut state = BowAreaState {
            initialized: true,
            last_start_on: self.button_on(BOW_BUTTON_START),
            last_reset_on: self.button_on(BOW_BUTTON_RESET),
            ..BowAreaState::default()
        };

        for i in self.props_of(BOW_STATION) {
            let pose = self.prop_pose(i);
            let at = pose.position;
            match self.prop_kind(i) {
                PropKind::Model(Model::Bow) => state.bow_prop = Some(i),
                PropKind::Model(Model::Lever) => state.lever_prop = Some(i),
                PropKind::Model(Model::Drawer) => state.drawer_prop = Some(i),
                PropKind::Model(Model::Drawbridge) => state.drawbridge_prop = Some(i),
                PropKind::Model(Model::Barricade) => {
                    state.barricade_prop = Some(i);
                    state.pinned.push((i, pose));
                }
                PropKind::Model(Model::Kindling) => state.kindling.push(i),
                PropKind::Model(Model::Beacon) => {
                    if let Some((idx, _)) =
                        BEACON_POSITIONS
                            .iter()
                            .enumerate()
                            .min_by(|(_, a), (_, b)| {
                                a.distance_squared(at).total_cmp(&b.distance_squared(at))
                            })
                    {
                        state.beacons[idx] = Some(i);
                        state.pinned.push((i, pose));
                    }
                }
                PropKind::Model(Model::PitchTorch) => {
                    if at.distance_squared(BRAZIER_TORCH_POS)
                        <= at.distance_squared(LEDGE_TORCH_POS)
                    {
                        state.brazier_torch_prop = Some(i);
                        state.pinned.push((i, pose));
                    } else {
                        state.ledge_torch_prop = Some(i);
                    }
                }
                PropKind::Model(Model::RopePost) => {
                    if at.distance_squared(MID_ROPE_POST_POS)
                        <= at.distance_squared(SUMMIT_ROPE_POST_POS)
                    {
                        state.mid_post_prop = Some(i);
                        state.pinned.push((i, pose));
                    } else {
                        state.summit_post_prop = Some(i);
                        state.pinned.push((i, pose));
                    }
                }
                _ => {}
            }
        }

        // Register watchtower brazier fire source (active from start).
        let fire_idx = self.add_fire_source(BRAZIER_FIRE_POS, BRAZIER_FIRE_RADIUS, true);
        state.brazier_fire_idx = Some(fire_idx);
        for (k, pos) in [MID_FIRE_POS, SUMMIT_FIRE_POS].into_iter().enumerate() {
            state.pit_fire_idx[k] = Some(self.add_fire_source(pos, 0.3, true));
        }

        // Register the 3 signal beacons.
        for (idx, beacon_opt) in state.beacons.into_iter().enumerate() {
            if let Some(prop) = beacon_opt {
                self.register_flammable(prop, 1.0, Some(idx));
            }
        }

        // Register kindling bundles and flammable mid-ridge barricade.
        for &prop in &state.kindling {
            self.register_flammable(prop, 1.5, None);
        }
        if let Some(barricade) = state.barricade_prop {
            self.register_flammable(barricade, 1.5, None);
        }

        // Register mid-ridge to summit zipline span.
        let zip_idx = self.register_zipline_posts(ZIPLINE_START_POST, ZIPLINE_END_POST);
        state.zipline_idx = Some(zip_idx);

        self.bow_area_state = state;
        self.pin_bow_stationary_props();
    }

    fn start_bow_run(&mut self) {
        if self.bow_game.start().is_some() {
            self.bow_area_state.suppress_intro = false;
            self.bow_area_state.won = false;
            self.bow_area_state.glider_t = 0.0;
            self.events.push(Event::MinigameStart {
                id: MinigameId::Bow,
            });
            self.queue_maren(
                &[
                    (
                        "Light the watchtower beacon first: reach over your shoulder for an arrow, hold its tip in the brazier until it catches, then shoot the beacon.",
                        5.5,
                    ),
                    (
                        "Your wrist shows what's next whenever you look at it, and you can tap me to hear it again.",
                        4.5,
                    ),
                ],
                true,
            );
        }
    }

    /// For pictures: starts a Beacon Ridge run with its first `done`
    /// objectives done (the world is left as it is).
    pub fn stage_bow_run(&mut self, done: usize) {
        self.start_bow_run();
        let ids: Vec<&'static str> = self
            .bow_game
            .view()
            .objectives
            .iter()
            .map(|o| o.id)
            .collect();
        for id in ids.into_iter().take(done) {
            self.bow_game.complete_objective(id);
        }
    }

    pub(crate) fn step_bow_area(&mut self, dt: f32) {
        if !self.bow_area_state.initialized {
            return;
        }

        // Track leaving the area so re-entry can play Maren's greeting if Idle.
        let in_area = self.area_of_head() == AreaId::BeaconRidge;
        if !in_area {
            self.bow_area_state.suppress_intro = false;
        } else {
            self.follow_with_maren();
        }

        // 1. Arrival intro when player enters Beacon Ridge while Idle.
        if in_area
            && self.bow_game.state == MinigameState::Idle
            && !self.bow_area_state.suppress_intro
            && self.bow_game.begin_intro().is_some()
        {
            self.queue_maren(
                &[
                    (
                        "Welcome to Beacon Ridge! A mountain storm is rolling across the pass.",
                        3.8,
                    ),
                    (
                        "Help me light all three signal beacons so the supply glider can land. Pick up the bow from the bench to begin.",
                        4.6,
                    ),
                    (
                        "If you need to leave, the glowing door behind you goes back to the hub.",
                        3.8,
                    ),
                ],
                true,
            );
        }

        // 2. Start on the Start button's edge, or on picking up the bow.
        let start_on = self.button_on(BOW_BUTTON_START);
        if start_on != self.bow_area_state.last_start_on {
            self.bow_area_state.last_start_on = start_on;
            if self.bow_game.state == MinigameState::Won {
                self.reset_station(BOW_STATION);
            }
            self.start_bow_run();
        } else if matches!(
            self.bow_game.state,
            MinigameState::Idle | MinigameState::Intro
        ) && in_area
            && self.bow_area_state.bow_prop.is_some_and(|b| {
                self.holding(crate::LEFT) == Some(b) || self.holding(crate::RIGHT) == Some(b)
            })
        {
            self.start_bow_run();
        }

        // 3. Check Reset button edge (`BOW_BUTTON_RESET = 6`).
        let reset_on = self.button_on(BOW_BUTTON_RESET);
        if reset_on != self.bow_area_state.last_reset_on {
            self.bow_area_state.last_reset_on = reset_on;
            self.reset_station(BOW_STATION);
            return;
        }

        // 4. Advance supply glider landing progress once won.
        if self.bow_game.state == MinigameState::Won {
            self.bow_area_state.won = true;
            self.bow_area_state.glider_t = (self.bow_area_state.glider_t + dt * 0.15).min(1.0);
            return;
        }

        if self.bow_game.state != MinigameState::Playing {
            return;
        }

        // 5. Track objectives and bonus milestones while Playing.
        let beacon_ids = ["beacon1", "beacon2", "beacon3"];
        let beacon_lines = [
            "Watchtower beacon is burning bright! Now the drawbridge: shoot a rope arrow into the top of the raised bridge, then pull it down toward you.",
            "Mid-ridge beacon lit! Shoot a rope arrow into the summit post, then grab the lift line with both hands.",
            "Summit beacon is blazing across the ridge!",
        ];
        for idx in 0..3 {
            if !self.bow_area_state.beacon_scored[idx]
                && self.bow_area_state.beacons[idx].is_some_and(|p| self.is_prop_burning(p))
            {
                self.bow_area_state.beacon_scored[idx] = true;
                self.bow_game.complete_objective(beacon_ids[idx]);
                self.bow_game.add_score(SCORE_BEACON);
                // Keep beacon 3's victory dialogue cleanly separated below.
                if idx < 2 {
                    self.queue_maren(&[(beacon_lines[idx], 5.0)], true);
                }
            }
        }

        // Drawbridge lowered and latched flat (`x <= 0.06`).
        if !self.bow_area_state.drawbridge_scored
            && self
                .bow_area_state
                .drawbridge_prop
                .and_then(|p| self.fixture_x(p))
                .is_some_and(|x| x <= 0.06)
        {
            self.bow_area_state.drawbridge_scored = true;
            self.bow_game.complete_objective("drawbridge");
            self.bow_game.add_score(SCORE_DRAWBRIDGE);
            self.queue_maren(
                &[(
                    "Drawbridge latched! Cross over to the mid-ridge clearing and light the second beacon.",
                    4.0,
                )],
                true,
            );
        }

        // Lift line rigged announcement.
        if !self.bow_area_state.zipline_rigged_announced
            && self
                .bow_area_state
                .zipline_idx
                .is_some_and(|z| self.is_zipline_rigged(z))
        {
            self.bow_area_state.zipline_rigged_announced = true;
            self.queue_maren(
                &[(
                    "Lift line anchored! Grab it by this post with both hands and the winch hauls you up. Your bow goes on your back for the ride.",
                    5.0,
                )],
                true,
            );
        }

        // Lift line ridden (`Event::ZiplineStart`).
        if !self.bow_area_state.zipline_ridden
            && self
                .events
                .iter()
                .any(|e| matches!(e, Event::ZiplineStart { .. }))
        {
            self.bow_area_state.zipline_ridden = true;
            self.bow_game.complete_objective("zipline");
            self.bow_game.add_score(SCORE_ZIPLINE);
            self.queue_maren(&[("Up you go! I'll meet you at the summit.", 3.0)], true);
        }

        // Bonus: watchtower damper lever thrown ON.
        if !self.bow_area_state.lever_bonus
            && self
                .bow_area_state
                .lever_prop
                .and_then(|p| self.fixture_x(p))
                .is_some_and(|x| x >= 0.35)
        {
            self.bow_area_state.lever_bonus = true;
            self.bow_game.add_score(SCORE_BONUS);
            self.queue_maren(
                &[(
                    "Draft damper open! That keeps the watchtower brazier roaring against the wind.",
                    3.2,
                )],
                false,
            );
        }

        // Flavor: watchtower drawer pulled open.
        if !self.bow_area_state.drawer_opened
            && self
                .bow_area_state
                .drawer_prop
                .and_then(|p| self.fixture_x(p))
                .is_some_and(|x| x >= 0.15)
        {
            self.bow_area_state.drawer_opened = true;
            self.queue_maren(
                &[(
                    "You found my supply drawer - grab anything useful for the crossing.",
                    3.0,
                )],
                false,
            );
        }

        // Bonus: gravity-glove catch of the distant supply shelf torch (or any bow-area prop).
        if !self.bow_area_state.glove_bonus {
            let caught_bow_prop = self.events.iter().any(|e| match *e {
                Event::Catch { prop, .. } => {
                    Some(prop) == self.bow_area_state.ledge_torch_prop
                        || self.props_of(BOW_STATION).contains(&prop)
                }
                _ => false,
            });
            if caught_bow_prop {
                self.bow_area_state.glove_bonus = true;
                self.bow_game.add_score(SCORE_BONUS);
                self.queue_maren(
                    &[(
                        "Great catch with the gravity gloves! That supply torch was way out on the crag.",
                        3.2,
                    )],
                    false,
                );
            }
        }

        // Flavor: mid-ridge timber barricade burned or cleared.
        if !self.bow_area_state.barricade_cleared
            && self
                .bow_area_state
                .barricade_prop
                .is_some_and(|p| self.is_prop_hidden(p))
        {
            self.bow_area_state.barricade_cleared = true;
            self.queue_maren(
                &[(
                    "The dry brush barricade burned right away - trail's wide open.",
                    3.0,
                )],
                false,
            );
        }

        // 6. Victory when all 3 beacons are lit (or every objective is done).
        let all_beacons_lit = self.bow_area_state.beacon_scored.iter().all(|&b| b);
        if (all_beacons_lit || self.bow_game.all_objectives_done())
            && let Some(MinigameEvent::Won { score, .. }) = self.bow_game.win()
        {
            self.bow_area_state.won = true;
            self.bow_area_state.glider_t = 0.0;
            self.events.push(Event::MinigameWin {
                id: MinigameId::Bow,
                score,
            });
            self.queue_maren(
                &[
                    (
                        "All three beacons are glowing through the snow! The supply glider sees our signal and is gliding in for a safe landing.",
                        4.8,
                    ),
                    (
                        "Thank you for saving the ridge! Press Start for another run, or walk through the glowing door to leave.",
                        3.8,
                    ),
                ],
                true,
            );
        }
    }

    pub(crate) fn reset_bow_area(&mut self) {
        self.bow_game.reset();
        self.bow_area_state.beacon_scored = [false; 3];
        self.bow_area_state.drawbridge_scored = false;
        self.bow_area_state.zipline_rigged_announced = false;
        self.bow_area_state.zipline_ridden = false;
        self.bow_area_state.lever_bonus = false;
        self.bow_area_state.drawer_opened = false;
        self.bow_area_state.glove_bonus = false;
        self.bow_area_state.barricade_cleared = false;
        self.bow_area_state.glider_t = 0.0;
        self.bow_area_state.won = false;
        self.bow_area_state.suppress_intro = self.area_of_head() == AreaId::BeaconRidge;

        self.light_bow_fires();
        if let Some(drawer) = self.bow_area_state.drawer_prop {
            self.set_prop_locked(drawer, false);
        }
        if let Some(bridge) = self.bow_area_state.drawbridge_prop
            && let Some(j) = Model::Drawbridge.joint()
        {
            self.set_fixture_x(bridge, j.start);
        }
        self.pin_bow_stationary_props();

        if self.dialogue.active_speaker() == Some(CharacterId::Maren) {
            self.dialogue.clear();
        }
    }
}
