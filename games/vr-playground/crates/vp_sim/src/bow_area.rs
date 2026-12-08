//! Beacon Ridge bow story minigame (Task M1).
//!
//! A storm is closing over the pass. A supply glider carrying medicine for
//! the valley village circles blind in the cloud: it can only land on the
//! landing field, far below the mid-ridge cliff, if the beacons are lit
//! before the storm closes. Maren has kept them for thirty years; tonight
//! her knee won't climb, so the player lights them: the watchtower beacon,
//! the drawbridge, the beacon on the mid-ridge's rock pillar, a rope line
//! down across the gorge, and the two landing beacons beside the strip.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Quat, Vec3};

use crate::area::{
    AreaId, BOW_ORIGIN, BOW_STATION, CLIFF_EDGE_LOCAL_Z, FIELD_HALF, FIELD_LOCAL, FIELD_Y,
    MID_RIDGE_LOCAL,
};
use crate::lines::{self, Line};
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

/// Where the landing strip starts and ends on the field (local z), and its
/// half width: the glider touches down at its start and rolls along it.
pub const STRIP_START_Z: f32 = OZ - 37.5;
pub const STRIP_END_Z: f32 = OZ - 47.0;
pub const STRIP_HALF_WIDTH: f32 = 1.4;

/// Positions of the four signal beacons: watchtower spur, mid-ridge (up on
/// its rock pillar), and the two landing beacons flanking the head of the
/// strip on the field.
pub const BEACON_POSITIONS: [Vec3; 4] = [
    Vec3::new(OX - 3.2, 0.55, OZ - 4.4),
    Vec3::new(OX - 3.6, BEACON_PILLAR_TOP + 0.55, OZ - 15.5),
    Vec3::new(OX - 3.8, FIELD_Y + 0.55, OZ - 39.5),
    Vec3::new(OX + 3.8, FIELD_Y + 0.55, OZ - 39.5),
];
/// Which of [`BEACON_POSITIONS`] are the landing beacons.
pub const LANDING_BEACONS: [usize; 2] = [2, 3];

/// Always-lit fire pits to light arrows at: one where the drawbridge lands on
/// the mid-ridge, one by where the line lands on the field.
pub const MID_FIRE_POS: Vec3 = Vec3::new(OX + 1.5, FIRE_PIT_TOP + 0.22, OZ - 11.2);
pub const FIELD_FIRE_POS: Vec3 = Vec3::new(OX - 1.6, FIELD_Y + FIRE_PIT_TOP + 0.22, OZ - 35.6);
/// Top of the fire pits' stone pedestals above their floor, m.
const FIRE_PIT_TOP: f32 = 0.84;

/// Where Maren waits on each part of the ridge: off to the side of the way
/// on, so no target sits behind her.
pub const MAREN_PERCHES: [Vec3; 3] = [
    crate::area::MAREN_POS,
    Vec3::new(OX + 3.2, 0.0, OZ - 13.5),
    Vec3::new(OX - 4.6, FIELD_Y, OZ - 35.4),
];

/// Dry kindling bundles placed within fire-spread radius (< 1.0 m) of a
/// beacon: the watchtower's, the barricade's on the mid-ridge, and the left
/// landing beacon's (well away from the right one, so one burning never
/// lights the other).
pub const KINDLING_POSITIONS: [Vec3; 3] = [
    Vec3::new(OX - 2.45, model::KINDLING_HALF.y + 0.002, OZ - 4.2),
    Vec3::new(OX - 0.65, model::KINDLING_HALF.y + 0.002, OZ - 18.85),
    Vec3::new(
        OX - 4.6,
        FIELD_Y + model::KINDLING_HALF.y + 0.002,
        OZ - 39.9,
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

/// The rope posts at the mid-ridge's cliff edge and on the landing field
/// below, and the line's ends: it runs down, from the cliff to the field.
pub const MID_ROPE_POST_POS: Vec3 = Vec3::new(OX, model::ROPE_POST_HALF.y, OZ - 20.2);
pub const FIELD_ROPE_POST_POS: Vec3 = Vec3::new(OX, FIELD_Y + model::ROPE_POST_HALF.y, OZ - 34.4);
pub const ZIPLINE_START_POST: Vec3 = Vec3::new(OX, 1.15, OZ - 20.2);
pub const ZIPLINE_END_POST: Vec3 = Vec3::new(OX, FIELD_Y + 1.15, OZ - 34.4);

/// Where the supply glider circles while it waits, and how high and wide.
pub const GLIDER_CIRCLE: Vec3 = Vec3::new(OX, FIELD_Y + 26.0, OZ - 38.0);
const GLIDER_RADIUS: f32 = 16.0;
const GLIDER_RATE: f32 = 0.18;
/// How long the glider takes to come down onto the strip, and to roll to a
/// stop along it, s.
const GLIDER_APPROACH: f32 = 9.0;
const GLIDER_ROLL: f32 = 4.0;
/// How far into the storm Maren warns about it (fractions of the storm),
/// and when she points out the glider's drone, s into the run.
const STORM_WARNINGS: [f32; 3] = [0.4, 0.7, 0.9];
const GLIDER_HEARD_AT: f32 = 20.0;

/// Palette matching alpine timber, mountain slate, and ironwork.
const DECK_WOOD: [u8; 3] = [132, 102, 74];
const MID_GROUND: [u8; 3] = [118, 128, 102];
const PILLAR_STONE: [u8; 3] = [136, 140, 148];
const FIELD_GRASS: [u8; 3] = [96, 112, 84];
const STRIP_STONE: [u8; 3] = [150, 146, 136];
const CHASM_ROCK: [u8; 3] = [74, 80, 90];
const OAK: [u8; 3] = [168, 122, 78];
const DARK_OAK: [u8; 3] = [108, 78, 52];
const STEEL: [u8; 3] = [92, 98, 108];
const ROPE_HOLD_COLOR: [u8; 3] = [210, 155, 75];

const SCORE_BEACON: u32 = 200;
const SCORE_DRAWBRIDGE: u32 = 150;
const SCORE_ZIPLINE: u32 = 150;
const SCORE_BONUS: u32 = 100;
/// Seconds of storm left at the win, a point each.
const SCORE_PER_STORM_SEC: f32 = 1.0;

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
    pub(crate) beacons: [Option<usize>; 4],
    pub(crate) kindling: Vec<usize>,
    pub(crate) barricade_prop: Option<usize>,
    pub(crate) brazier_torch_prop: Option<usize>,
    pub(crate) ledge_torch_prop: Option<usize>,
    pub(crate) mid_post_prop: Option<usize>,
    pub(crate) field_post_prop: Option<usize>,
    pub(crate) brazier_fire_idx: Option<usize>,
    /// The mid-ridge and landing-field fire pits.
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
    beacon_scored: [bool; 4],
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
    /// Seconds into the storm (counts while a run is played).
    storm_t: f32,
    /// How clear the sky is after a win, 0..1 (the storm lifts a little).
    clearing: f32,
    /// The ridge's clock, s: the glider circles by it.
    clock: f32,
    /// Where the glider was when the run was won: its landing starts there.
    glider_from: Option<(Vec3, Vec3)>,
    /// The story's beats said this run.
    storm_said: [bool; 3],
    glider_heard: bool,
    landing_one_said: bool,
    landed_said: bool,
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
        // The mid-ridge's cliff face, dropping from its deck's far edge into
        // the gorge (non-walkable).
        box_piece(
            [
                OX,
                0.5 * (FIELD_Y - 4.0) - 0.05,
                OZ + CLIFF_EDGE_LOCAL_Z - 0.3,
            ],
            [6.0, 0.5 * (4.0 - FIELD_Y), 0.3],
            Surface::Wall,
            CHASM_ROCK,
        ),
        // The gorge floor between the cliff and the field (non-walkable).
        box_piece(
            [
                OX,
                FIELD_Y - 4.05,
                OZ + 0.5 * (CLIFF_EDGE_LOCAL_Z + FIELD_LOCAL.y + FIELD_HALF.y) - 0.3,
            ],
            [
                12.0,
                0.05,
                0.5 * (CLIFF_EDGE_LOCAL_Z - FIELD_LOCAL.y - FIELD_HALF.y) - 0.3,
            ],
            Surface::Wall,
            CHASM_ROCK,
        ),
        // The landing field (`y = FIELD_Y`), and its strip of flat stones.
        box_piece(
            [OX + FIELD_LOCAL.x, FIELD_Y - 0.05, OZ + FIELD_LOCAL.y],
            [FIELD_HALF.x, 0.05, FIELD_HALF.y],
            Surface::Floor,
            FIELD_GRASS,
        ),
        box_piece(
            [OX, FIELD_Y + 0.005, 0.5 * (STRIP_START_Z + STRIP_END_Z)],
            [STRIP_HALF_WIDTH, 0.01, 0.5 * (STRIP_START_Z - STRIP_END_Z)],
            Surface::Floor,
            STRIP_STONE,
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
            PILLAR_STONE,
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
        // The line's `Surface::RopeHold` anchor caps: at the cliff edge
        // (`y = 1.12..1.32`), and on the field below, where it lands.
        box_piece(
            [ZIPLINE_START_POST.x, 1.22, ZIPLINE_START_POST.z],
            [0.14, 0.10, 0.14],
            Surface::RopeHold,
            ROPE_HOLD_COLOR,
        ),
        box_piece(
            [ZIPLINE_END_POST.x, FIELD_Y + 1.22, ZIPLINE_END_POST.z],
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
    // Stone pedestals of the mid-ridge and landing-field fire pits.
    for fire in [MID_FIRE_POS, FIELD_FIRE_POS] {
        let floor = fire.y - FIRE_PIT_TOP - 0.22;
        out.push(box_piece(
            [fire.x, floor + 0.5 * FIRE_PIT_TOP, fire.z],
            [0.24, 0.5 * FIRE_PIT_TOP, 0.24],
            Surface::Wall,
            PILLAR_STONE,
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

    // 7. Four signal beacons (watchtower spur, mid-ridge pillar, and the two
    // landing beacons on the field).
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

    // 11. The line's rope posts: at the cliff edge, and on the field below.
    push(
        PropKind::Model(Model::RopePost),
        MID_ROPE_POST_POS,
        Quat::IDENTITY,
        false,
        [124, 88, 56],
    );
    push(
        PropKind::Model(Model::RopePost),
        FIELD_ROPE_POST_POS,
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
    fn queue_maren(&mut self, lines: &[&'static Line], replace: bool) {
        let items = lines.iter().map(|&l| DialogueLine::of(l));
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
    /// 2 the landing field.
    fn ridge_part(&self) -> usize {
        ridge_part_of(self.head().position)
    }

    /// Whether a teleport landing at `at` would skip a crossing Beacon
    /// Ridge's tools are for: onto the mid-ridge before the drawbridge is
    /// down, onto the field before the line is ridden.
    pub(crate) fn ridge_crossing_closed(&self, at: Vec3) -> bool {
        if crate::area::area_of(at) != AreaId::BeaconRidge || !self.bow_area_state.initialized {
            return false;
        }
        let to = ridge_part_of(at);
        if to <= self.ridge_part() {
            return false;
        }
        let st = &self.bow_area_state;
        let bridge_down = st.drawbridge_scored
            || st
                .drawbridge_prop
                .and_then(|p| self.fixture_x(p))
                .is_some_and(|x| x <= 0.06);
        match to {
            1 => !bridge_down,
            _ => !st.zipline_ridden,
        }
    }

    /// How far the storm has come, 0 (clear) to 1 (it has closed the pass),
    /// for the sky, the snow and the wind. It lifts a little after a win.
    pub fn storm(&self) -> f32 {
        let st = &self.bow_area_state;
        let secs = self.tuning.storm_secs.max(1.0);
        let base = match self.bow_game.state {
            MinigameState::Idle | MinigameState::Intro => 0.12,
            MinigameState::Playing => 0.12 + 0.88 * (st.storm_t / secs).min(1.0),
            MinigameState::Lost => 1.0,
            MinigameState::Won => 0.12 + 0.88 * (st.storm_t / secs).min(1.0),
        };
        base * (1.0 - 0.7 * st.clearing)
    }

    /// Seconds left before the storm closes the pass, while a run is played.
    pub fn storm_left(&self) -> Option<f32> {
        (self.bow_game.state == MinigameState::Playing)
            .then(|| (self.tuning.storm_secs - self.bow_area_state.storm_t).max(0.0))
    }

    /// How lit the village's lanterns down in the valley are, 0..1: they
    /// come on once the glider is down.
    pub fn village_lights(&self) -> f32 {
        let st = &self.bow_area_state;
        if self.bow_game.state != MinigameState::Won {
            return 0.0;
        }
        ((st.glider_t * (GLIDER_APPROACH + GLIDER_ROLL) - GLIDER_APPROACH) / GLIDER_ROLL)
            .clamp(0.0, 1.0)
    }

    /// Whether the landing strip's lamps are lit: once both landing beacons
    /// burn.
    pub fn strip_lit(&self) -> bool {
        LANDING_BEACONS
            .iter()
            .all(|&k| self.bow_area_state.beacon_scored[k])
    }

    /// The supply glider over Beacon Ridge: circling high over the field in
    /// the cloud, then, once the landing beacons burn, coming down onto the
    /// strip and rolling to a stop. Its nose (the mesh's -Z) points along
    /// its path.
    pub fn glider_pose(&self) -> Option<Pose> {
        let st = &self.bow_area_state;
        if !st.initialized {
            return None;
        }
        if self.bow_game.state != MinigameState::Won {
            return Some(circling_glider(st.clock));
        }
        let (from, dir) = st.glider_from.unwrap_or_else(|| {
            let p = circling_glider(st.clock);
            (p.position, p.rotation * Vec3::NEG_Z)
        });
        let total = GLIDER_APPROACH + GLIDER_ROLL;
        let t = st.glider_t * total;
        let touch = Vec3::new(OX, FIELD_Y + 0.55, STRIP_START_Z);
        let stop = Vec3::new(OX, FIELD_Y + 0.55, STRIP_END_Z + 1.0);
        if t < GLIDER_APPROACH {
            // A curve from where it was, round behind the strip and down
            // onto its head, lined up along it (-Z).
            let u = t / GLIDER_APPROACH;
            let c1 = from + dir * 18.0;
            let c2 = touch + Vec3::new(0.0, 7.0, 26.0);
            let at = |u: f32| bezier(from, c1, c2, touch, u);
            let pos = at(u);
            let ahead =
                (at((u + 0.01).min(1.0)) - at((u - 0.01).max(0.0))).normalize_or(Vec3::NEG_Z);
            Some(Pose::new(pos, look_along(ahead)))
        } else {
            let u = ((t - GLIDER_APPROACH) / GLIDER_ROLL).min(1.0);
            // Slowing to a stop: eased.
            let e = 1.0 - (1.0 - u) * (1.0 - u);
            Some(Pose::new(touch.lerp(stop, e), look_along(Vec3::NEG_Z)))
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
            let arrive = [
                &lines::MAREN_ARRIVE_WATCHTOWER,
                &lines::MAREN_ARRIVE_MID,
                &lines::MAREN_ARRIVE_FIELD,
            ][part];
            let step = self.guide(MinigameId::Bow).line;
            // Riding down, she says her piece (the ride's line) first.
            self.queue_maren(&[arrive, step], part != 2);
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
        let head = self.head().position;
        match self.bow_game.state {
            MinigameState::Idle | MinigameState::Intro => st
                .bow_prop
                .filter(|&b| {
                    self.holding(crate::LEFT) != Some(b) && self.holding(crate::RIGHT) != Some(b)
                })
                .map(|b| self.prop_pose(b).position + Vec3::Y * 0.1),
            MinigameState::Won | MinigameState::Lost => None,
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
                    // The nearer landing beacon still dark.
                    _ => LANDING_BEACONS
                        .into_iter()
                        .filter(|&k| !st.beacon_scored[k])
                        .filter_map(beacon)
                        .min_by(|a, b| {
                            a.distance_squared(head)
                                .total_cmp(&b.distance_squared(head))
                        }),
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
                        <= at.distance_squared(FIELD_ROPE_POST_POS)
                    {
                        state.mid_post_prop = Some(i);
                    } else {
                        state.field_post_prop = Some(i);
                    }
                    state.pinned.push((i, pose));
                }
                _ => {}
            }
        }

        // Register watchtower brazier fire source (active from start).
        let fire_idx = self.add_fire_source(BRAZIER_FIRE_POS, BRAZIER_FIRE_RADIUS, true);
        state.brazier_fire_idx = Some(fire_idx);
        for (k, pos) in [MID_FIRE_POS, FIELD_FIRE_POS].into_iter().enumerate() {
            state.pit_fire_idx[k] = Some(self.add_fire_source(pos, 0.3, true));
        }

        // Register the 4 signal beacons.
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

        // The line from the cliff edge down to the field: it rides one way.
        let zip_idx = self.register_one_way_zipline(ZIPLINE_START_POST, ZIPLINE_END_POST);
        state.zipline_idx = Some(zip_idx);

        self.bow_area_state = state;
        self.pin_bow_stationary_props();
    }

    fn start_bow_run(&mut self) {
        if self.bow_game.start().is_some() {
            self.clear_bow_run();
            self.bow_area_state.suppress_intro = false;
            self.events.push(Event::MinigameStart {
                id: MinigameId::Bow,
            });
            self.queue_maren(
                &[
                    &lines::MAREN_START_1,
                    &lines::MAREN_STEP_BEACON1,
                    &lines::MAREN_START_2,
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

    /// Stages the storm `fraction` (0..1) of the way in, for pictures.
    pub fn stage_bow_storm(&mut self, fraction: f32) {
        self.bow_area_state.storm_t = fraction.clamp(0.0, 1.0) * self.tuning.storm_secs;
        // Its warnings so far count as said.
        for (k, &at) in STORM_WARNINGS.iter().enumerate() {
            self.bow_area_state.storm_said[k] = fraction >= at;
        }
        self.bow_area_state.glider_heard = true;
    }

    /// Stages Beacon Ridge's first `n` beacons alight, for pictures.
    pub fn stage_bow_lit(&mut self, n: usize) {
        for k in 0..n.min(BEACON_POSITIONS.len()) {
            if let Some(p) = self.bow_area_state.beacons[k] {
                self.stage_ignite(p);
            }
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
                    &lines::MAREN_INTRO_1,
                    &lines::MAREN_INTRO_2,
                    &lines::MAREN_INTRO_3,
                    &lines::MAREN_INTRO_4,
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

        self.bow_area_state.clock += dt;

        // 4. Once won, the glider comes down and the storm lifts a little.
        if self.bow_game.state == MinigameState::Won {
            let st = &mut self.bow_area_state;
            st.won = true;
            st.glider_t = (st.glider_t + dt / (GLIDER_APPROACH + GLIDER_ROLL)).min(1.0);
            st.clearing = (st.clearing + dt / 20.0).min(1.0);
            if st.glider_t >= 1.0 && !st.landed_said {
                st.landed_said = true;
                self.queue_maren(&[&lines::MAREN_WIN_2, &lines::MAREN_STEP_WON], false);
            }
            return;
        }

        if self.bow_game.state != MinigameState::Playing {
            return;
        }

        // 5. The storm comes down the pass: Maren hears the glider early, then
        // warns as it thickens; when it closes, the glider turns back.
        self.bow_area_state.storm_t += dt;
        let frac = self.bow_area_state.storm_t / self.tuning.storm_secs.max(1.0);
        if !self.bow_area_state.glider_heard
            && self.bow_area_state.storm_t >= GLIDER_HEARD_AT.min(0.3 * self.tuning.storm_secs)
        {
            self.bow_area_state.glider_heard = true;
            self.queue_maren(&[&lines::MAREN_GLIDER_HEARD], false);
        }
        for k in 0..STORM_WARNINGS.len() {
            if !self.bow_area_state.storm_said[k] && frac >= STORM_WARNINGS[k] {
                self.bow_area_state.storm_said[k] = true;
                let warning = [
                    &lines::MAREN_STORM_1,
                    &lines::MAREN_STORM_2,
                    &lines::MAREN_STORM_3,
                ][k];
                let step = self.guide(MinigameId::Bow).line;
                self.queue_maren(&[warning, step], true);
            }
        }
        if frac >= 1.0 {
            if self.bow_game.lose().is_some() {
                self.events.push(Event::MinigameLost {
                    id: MinigameId::Bow,
                });
                self.queue_maren(
                    &[&lines::MAREN_TURNED_BACK_1, &lines::MAREN_TURNED_BACK_2],
                    true,
                );
            }
            return;
        }

        // 6. Track objectives and bonus milestones while Playing.
        for idx in 0..2 {
            let id = ["beacon1", "beacon2"][idx];
            if !self.bow_area_state.beacon_scored[idx]
                && self.bow_area_state.beacons[idx].is_some_and(|p| self.is_prop_burning(p))
            {
                self.bow_area_state.beacon_scored[idx] = true;
                self.bow_game.complete_objective(id);
                self.bow_game.add_score(SCORE_BEACON);
                if idx == 0 {
                    self.queue_maren(
                        &[&lines::MAREN_DONE_BEACON1, &lines::MAREN_STEP_DRAWBRIDGE],
                        true,
                    );
                } else {
                    let praise = self.pick_line(lines::MAREN_PRAISE);
                    self.queue_maren(
                        &[
                            praise,
                            &lines::MAREN_DONE_BEACON2,
                            &lines::MAREN_STEP_ZIPLINE,
                        ],
                        true,
                    );
                }
            }
        }
        // The landing beacons: one, then the other.
        for idx in LANDING_BEACONS {
            if !self.bow_area_state.beacon_scored[idx]
                && self.bow_area_state.beacons[idx].is_some_and(|p| self.is_prop_burning(p))
            {
                self.bow_area_state.beacon_scored[idx] = true;
                self.bow_game.add_score(SCORE_BEACON);
                if !self.strip_lit() && !self.bow_area_state.landing_one_said {
                    self.bow_area_state.landing_one_said = true;
                    self.queue_maren(&[&lines::MAREN_LANDING_ONE], true);
                }
            }
        }
        if self.strip_lit() {
            self.bow_game.complete_objective("beacon3");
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
                &[&lines::MAREN_DONE_DRAWBRIDGE, &lines::MAREN_STEP_BEACON2],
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
            self.queue_maren(&[&lines::MAREN_RIGGED], true);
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
            self.queue_maren(&[&lines::MAREN_RIDE], true);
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
            self.queue_maren(&[&lines::MAREN_DAMPER], false);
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
            self.queue_maren(&[&lines::MAREN_DRAWER], false);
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
                self.queue_maren(&[&lines::MAREN_GLOVES], false);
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
            self.queue_maren(&[&lines::MAREN_BARRICADE], false);
        }

        // 7. Victory when both landing beacons burn (and every objective is
        // done): the glider comes in.
        if self.bow_game.all_objectives_done() {
            let left = self.storm_left().unwrap_or(0.0);
            self.bow_game
                .add_score((left * SCORE_PER_STORM_SEC).round() as u32);
            if let Some(MinigameEvent::Won { score, .. }) = self.bow_game.win() {
                let p = circling_glider(self.bow_area_state.clock);
                let st = &mut self.bow_area_state;
                st.won = true;
                st.glider_t = 0.0;
                st.glider_from = Some((p.position, p.rotation * Vec3::NEG_Z));
                self.events.push(Event::MinigameWin {
                    id: MinigameId::Bow,
                    score,
                });
                self.queue_maren(&[&lines::MAREN_WIN_1], true);
            }
        }
    }

    /// Clears a run's progress: the storm, the glider, the story's beats.
    fn clear_bow_run(&mut self) {
        let st = &mut self.bow_area_state;
        st.beacon_scored = [false; 4];
        st.drawbridge_scored = false;
        st.zipline_rigged_announced = false;
        st.zipline_ridden = false;
        st.lever_bonus = false;
        st.drawer_opened = false;
        st.glove_bonus = false;
        st.barricade_cleared = false;
        st.glider_t = 0.0;
        st.won = false;
        st.storm_t = 0.0;
        st.clearing = 0.0;
        st.glider_from = None;
        st.storm_said = [false; 3];
        st.glider_heard = false;
        st.landing_one_said = false;
        st.landed_said = false;
    }

    pub(crate) fn reset_bow_area(&mut self) {
        self.bow_game.reset();
        self.clear_bow_run();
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

/// The part of Beacon Ridge `at` is on: 0 the watchtower side of the chasm,
/// 1 the mid-ridge, 2 the landing field below the cliff.
fn ridge_part_of(at: Vec3) -> usize {
    if at.z < OZ + CLIFF_EDGE_LOCAL_Z && at.y < FIELD_Y + 3.5 {
        2
    } else if at.z < OZ - 7.5 {
        1
    } else {
        0
    }
}

/// The glider circling high over the field at ridge time `t`, nose along
/// its path, banked into the turn.
fn circling_glider(t: f32) -> Pose {
    let ang = t * GLIDER_RATE;
    let pos = GLIDER_CIRCLE
        + Vec3::new(
            GLIDER_RADIUS * ang.cos(),
            0.8 * (t * 0.4).sin(),
            GLIDER_RADIUS * ang.sin(),
        );
    // d/dt of the circle: (-sin, cos) in x, z. `facing(yaw)` points -Z at
    // (sin yaw, -cos yaw), so yaw = ang + PI.
    let yaw = ang + PI;
    // The circle's centre is on its right: roll the right wing down.
    Pose::new(pos, crate::facing(yaw) * Quat::from_rotation_z(-0.22))
}

/// The turn that points -Z along `dir`, level (no roll).
fn look_along(dir: Vec3) -> Quat {
    let flat = Vec3::new(dir.x, 0.0, dir.z);
    let yaw = flat.x.atan2(-flat.z);
    let pitch = dir.y.atan2(flat.length().max(1e-4));
    crate::facing(yaw) * Quat::from_rotation_x(pitch)
}

fn bezier(a: Vec3, b: Vec3, c: Vec3, d: Vec3, t: f32) -> Vec3 {
    let u = 1.0 - t;
    a * (u * u * u) + b * (3.0 * u * u * t) + c * (3.0 * u * t * t) + d * (t * t * t)
}
