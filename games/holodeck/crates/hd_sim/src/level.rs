//! The first level as data: Deck 7 (a training holodeck), the pavilion's
//! concourse outside its arch, and the river bank beyond, in the
//! playground simulation's own vocabulary (`vp_sim::room`), so the hands,
//! the bow and the rope arrow meet exactly what is drawn.
//!
//! ```text
//!                 -Z (north, upstream)
//!   +-----------+            :  bank   | river  |  far bank
//!   |  balloons |            :         |        |  (jungle, no
//!   | gantry    |  concourse :         |  log → |   landing)
//!   |  Deck 7   |  (roofed)  :   you → M mouth  |
//!   |   start  arch →        :      cut|        |
//!   +-----------+            :   +-----+ levee  |
//!                            :   | hollow, hut  |
//!                 +Z (south, downstream)        +X (east)
//! ```
//!
//! Metres, +Y up. The deck's floor is y = 0; the ground outside is 3 cm
//! lower. The river is shallow: a log rests on its bed, half out of the
//! water. Nothing but the floors (`Surface::Floor`) takes a teleport, so
//! the river, the cut and the hollow are crossed by nothing but a rope.

use std::f32::consts::FRAC_PI_2;

use glam::{Quat, Vec2, Vec3};
use vp_sim::model::Model;
use vp_sim::room::{Level, Piece, PropKind, PropSpawn, Surface};

/// The station numbers of the level's props (`PropSpawn::station`): what
/// the deck made, and what the world outside holds.
pub const DECK: usize = 0;
pub const WILD: usize = 1;

/// Deck 7's inside: its middle, and half its width (x) and length (z).
pub const DECK_CENTER: Vec2 = Vec2::new(0.0, -0.5);
pub const DECK_HALF: Vec2 = Vec2::new(3.5, 4.0);
pub const DECK_HEIGHT: f32 = 3.4;
/// How thick its walls are.
pub const WALL: f32 = 0.15;
/// Where a trainee arrives, facing -Z (yaw 0).
pub const START: Vec3 = Vec3::new(0.0, 0.0, 2.2);
/// The arch in the east wall: from z to z, and how high.
pub const ARCH_Z: (f32, f32) = (0.4, 1.6);
pub const ARCH_TOP: f32 = 2.2;
/// The threshold: the middle of the east wall. East of it is outside.
pub const THRESHOLD_X: f32 = DECK_HALF.x + 0.5 * WALL;
/// Where a copy is put back together: just inside the arch, facing out.
pub const CHECKPOINT: Vec3 = Vec3::new(2.4, 0.0, 1.0);
pub const CHECKPOINT_YAW: f32 = FRAC_PI_2;
/// Where the guide's projection stands, and where it can't go.
pub const GUIDE_SPOT: Vec3 = Vec3::new(-2.3, 0.0, -0.6);

/// The bench beside the start, and its top.
pub const BENCH: Vec3 = Vec3::new(1.0, 0.44, 2.35);
pub const BENCH_HALF: Vec3 = Vec3::new(0.25, 0.44, 0.45);
pub const BENCH_TOP: f32 = 0.88;

/// The three balloons of the first lesson: near, then far.
pub const BALLOONS: [Vec3; 3] = [
    Vec3::new(-0.8, 1.5, -0.6),
    Vec3::new(0.9, 1.7, -1.8),
    Vec3::new(0.0, 1.95, -3.0),
];

/// The gantry the supply case stands on, out of reach, and the pad it is
/// hauled to.
pub const GANTRY: Vec3 = Vec3::new(-2.6, 2.2, -3.6);
pub const GANTRY_HALF: Vec3 = Vec3::new(0.75, 0.04, 0.75);
pub const CASE_HALF: f32 = 0.3;
/// Where on the gantry it stands: at the corner nearest the room, where
/// the gantry's own edge hides none of it.
pub const CASE_ON_GANTRY: Vec3 = Vec3::new(0.42, 0.0, 0.42);
pub const PAD: Vec3 = Vec3::new(-0.6, 0.0, 0.9);
pub const PAD_RADIUS: f32 = 1.1;

/// The stand by the arch that the sample canister appears on.
pub const STAND: Vec3 = Vec3::new(2.7, 0.45, 2.7);
pub const STAND_HALF: Vec3 = Vec3::new(0.16, 0.45, 0.16);

/// The concourse outside the arch: a roofed concrete floor.
pub const CONCOURSE: (Vec2, Vec2) = (Vec2::new(3.65, -5.5), Vec2::new(10.35, 6.5));
pub const ROOF_Y: f32 = 3.3;

/// The ground outside: its top, and the whole of it (x, z).
pub const GROUND_Y: f32 = -0.03;
pub const GROUND: (Vec2, Vec2) = (Vec2::new(-6.05, -12.0), Vec2::new(18.05, 16.0));
/// The river: from the near bank's edge to the far bank's, and its bed's
/// top. The water stands [`WATER_Y`] high.
pub const RIVER_X: (f32, f32) = (18.05, 26.05);
pub const BED_Y: f32 = -0.55;
pub const WATER_Y: f32 = -0.35;
/// The far bank's top: a step up out of the water, under the jungle.
pub const FAR_BANK_Y: f32 = 0.25;

/// The old cut: a channel from the river's near bank west, then south
/// into the hollow. Its first reach (x from, to; z from, to), then its
/// second.
pub const CUT_A: (Vec2, Vec2) = (Vec2::new(15.0, 5.3), Vec2::new(18.05, 6.7));
pub const CUT_B: (Vec2, Vec2) = (Vec2::new(15.0, 6.7), Vec2::new(16.4, 10.0));
/// The hollow the cut drains into, its floor, and the hut's floor in it:
/// the water in the hollow rises from the one to the other.
pub const HOLLOW: (Vec2, Vec2) = (Vec2::new(11.0, 10.0), Vec2::new(16.4, 15.5));
pub const HOLLOW_Y: f32 = -1.8;
pub const HUT: Vec3 = Vec3::new(13.5, -0.9, 12.8);
pub const HUT_HALF: Vec2 = Vec2::new(1.5, 1.4);
/// How far the porch runs out from the hut's open east side, clear of
/// the roof, so that whoever stands on it is seen from the bank.
pub const PORCH: f32 = 1.0;
/// Where the surveyor stands: out on the porch.
pub const SURVEYOR: Vec3 = Vec3::new(HUT.x + HUT_HALF.x + 0.65, HUT.y, HUT.z + 0.3);

/// The log: half its thickness and half its length, where it is stranded
/// (across the water, lying along the river), and how it lies.
pub const LOG_HALF: Vec3 = Vec3::new(0.3, 0.3, 1.5);
pub const LOG_START: Vec3 = Vec3::new(24.9, BED_Y + LOG_HALF.y + 0.002, 3.6);
pub const LOG_YAW: f32 = 0.18;
/// The cut's mouth, and the log lodged across it: against the bank,
/// along the river.
pub const MOUTH: Vec3 = Vec3::new(
    RIVER_X.0 + LOG_HALF.x + 0.02,
    BED_Y + LOG_HALF.y,
    0.5 * (CUT_A.0.y + CUT_A.1.y),
);
/// How near the mouth the log comes for the water to take it in, m (flat).
pub const MOUTH_REACH: f32 = 2.2;
/// The river's current, m/s downstream (+Z), and how near the mouth the
/// water starts to draw toward it (flat), m.
pub const CURRENT: f32 = 0.45;
pub const DRAW_REACH: f32 = 3.6;
/// The old boom downstream: a line of posts across the river that stops
/// what floats down it, at this z.
pub const BOOM_Z: f32 = 10.6;
/// A good place to haul from: the bank just north of the mouth.
pub const HAUL_SPOT: Vec3 = Vec3::new(17.0, GROUND_Y, 4.6);

const SLATE: [u8; 3] = [38, 42, 52];
const HULL: [u8; 3] = [30, 33, 41];
const CONCRETE: [u8; 3] = [126, 124, 118];
const TIMBER: [u8; 3] = [122, 84, 52];
const DARK_TIMBER: [u8; 3] = [84, 58, 38];
const STEEL: [u8; 3] = [118, 124, 132];
const GRASS: [u8; 3] = [74, 112, 62];
const BED: [u8; 3] = [58, 62, 52];
const JUNGLE: [u8; 3] = [38, 74, 44];
const BARK: [u8; 3] = [96, 70, 46];

/// A level box from its low corner to its high one.
fn slab(lo: Vec3, hi: Vec3, surface: Surface, color: [u8; 3]) -> Piece {
    Piece {
        center: 0.5 * (lo + hi),
        half: 0.5 * (hi - lo),
        surface,
        color,
        turn: Quat::IDENTITY,
    }
}

/// A box about `center`.
fn block(center: Vec3, half: Vec3, surface: Surface, color: [u8; 3]) -> Piece {
    Piece {
        center,
        half,
        surface,
        color,
        turn: Quat::IDENTITY,
    }
}

/// Deck 7: floor, ceiling, four walls (the east one with its arch), the
/// bench, the gantry, the stand.
fn deck(out: &mut Vec<Piece>) {
    let (c, h) = (DECK_CENTER, DECK_HALF);
    let (x0, x1, z0, z1) = (c.x - h.x, c.x + h.x, c.y - h.y, c.y + h.y);
    let top = DECK_HEIGHT;
    out.push(slab(
        Vec3::new(x0, -0.1, z0),
        Vec3::new(x1, 0.0, z1),
        Surface::Floor,
        SLATE,
    ));
    out.push(slab(
        Vec3::new(x0 - WALL, top, z0 - WALL),
        Vec3::new(x1 + WALL, top + 0.1, z1 + WALL),
        Surface::Wall,
        HULL,
    ));
    let wall = |lo: Vec3, hi: Vec3| slab(lo, hi, Surface::Wall, HULL);
    // North, south, west.
    out.push(wall(
        Vec3::new(x0 - WALL, -0.1, z0 - WALL),
        Vec3::new(x1 + WALL, top, z0),
    ));
    out.push(wall(
        Vec3::new(x0 - WALL, -0.1, z1),
        Vec3::new(x1 + WALL, top, z1 + WALL),
    ));
    out.push(wall(Vec3::new(x0 - WALL, -0.1, z0), Vec3::new(x0, top, z1)));
    // East, around the arch.
    out.push(wall(
        Vec3::new(x1, -0.1, z0),
        Vec3::new(x1 + WALL, top, ARCH_Z.0),
    ));
    out.push(wall(
        Vec3::new(x1, -0.1, ARCH_Z.1),
        Vec3::new(x1 + WALL, top, z1),
    ));
    out.push(wall(
        Vec3::new(x1, ARCH_TOP, ARCH_Z.0),
        Vec3::new(x1 + WALL, top, ARCH_Z.1),
    ));
    // The arch's sill, level with the deck's floor.
    out.push(slab(
        Vec3::new(x1, -0.1, ARCH_Z.0),
        Vec3::new(x1 + WALL, 0.0, ARCH_Z.1),
        Surface::Floor,
        STEEL,
    ));
    out.push(block(BENCH, BENCH_HALF, Surface::Wood, TIMBER));
    out.push(block(GANTRY, GANTRY_HALF, Surface::Metal, STEEL));
    // The gantry's bracket to the corner's walls.
    out.push(slab(
        Vec3::new(x0, GANTRY.y - 0.5, GANTRY.z - 0.05),
        Vec3::new(x0 + 0.08, GANTRY.y - GANTRY_HALF.y, GANTRY.z + 0.05),
        Surface::Metal,
        STEEL,
    ));
    out.push(block(STAND, STAND_HALF, Surface::Metal, STEEL));
}

/// The concourse: its floor, its posts and its roof.
fn concourse(out: &mut Vec<Piece>) {
    let (lo, hi) = CONCOURSE;
    out.push(slab(
        Vec3::new(lo.x, -0.1, lo.y),
        Vec3::new(hi.x, 0.0, hi.y),
        Surface::Floor,
        CONCRETE,
    ));
    // Timber posts along its open east edge and at the far corners.
    let post = 0.09;
    for z in [lo.y + 0.3, -1.6, 2.4, hi.y - 0.3] {
        for x in [hi.x - 0.3, lo.x + 2.2] {
            if x < hi.x - 1.0 && z > lo.y + 1.0 && z < hi.y - 1.0 {
                continue;
            }
            out.push(slab(
                Vec3::new(x - post, 0.0, z - post),
                Vec3::new(x + post, ROOF_Y, z + post),
                Surface::Wood,
                DARK_TIMBER,
            ));
        }
    }
    out.push(slab(
        Vec3::new(lo.x, ROOF_Y, lo.y - 0.4),
        Vec3::new(hi.x + 0.6, ROOF_Y + 0.14, hi.y + 0.4),
        Surface::Wall,
        CONCRETE,
    ));
}

/// The ground about the cut and the hollow, the river's bed, the far bank,
/// the cut's and the hollow's floors.
fn land(out: &mut Vec<Piece>) {
    let (g0, g1) = GROUND;
    let (top, under) = (GROUND_Y, BED_Y - 0.2);
    // The ground goes down as far as the hollow does: its sides are the
    // hollow's walls, with no way to see under the land.
    let deep = HOLLOW_Y - 0.2;
    let mut ground = |x0: f32, x1: f32, z0: f32, z1: f32| {
        out.push(slab(
            Vec3::new(x0, deep, z0),
            Vec3::new(x1, top, z1),
            Surface::Floor,
            GRASS,
        ));
    };
    let (ca0, ca1) = CUT_A;
    let (cb0, cb1) = CUT_B;
    let (h0, h1) = HOLLOW;
    // North of the cut; west of its first reach; west of its second, and
    // the levee east of it; west of the hollow, and the levee; the south.
    ground(g0.x, g1.x, g0.y, ca0.y);
    ground(g0.x, ca0.x, ca0.y, ca1.y);
    ground(g0.x, cb0.x, cb0.y, cb1.y);
    ground(cb1.x, g1.x, cb0.y, cb1.y);
    ground(g0.x, h0.x, h0.y, h1.y);
    ground(h1.x, g1.x, h0.y, h1.y);
    ground(g0.x, g1.x, h1.y, g1.y);
    let bed = |x0: f32, x1: f32, z0: f32, z1: f32, y: f32| {
        slab(
            Vec3::new(x0, y - 0.2, z0),
            Vec3::new(x1, y, z1),
            Surface::Wall,
            BED,
        )
    };
    out.push(bed(RIVER_X.0, RIVER_X.1, g0.y, g1.y, BED_Y));
    out.push(bed(ca0.x, ca1.x, ca0.y, ca1.y, BED_Y));
    out.push(bed(cb0.x, cb1.x, cb0.y, cb1.y, BED_Y));
    out.push(bed(h0.x, h1.x, h0.y, h1.y, HOLLOW_Y));
    // The hollow's sides, down from the cut's floor to its own.
    out.push(slab(
        Vec3::new(h0.x, HOLLOW_Y, h0.y - 0.2),
        Vec3::new(h1.x, BED_Y - 0.2, h0.y),
        Surface::Wall,
        BED,
    ));
    // The old boom: posts across the river, nearer together than a log
    // is long.
    let mut x = RIVER_X.0 + 0.9;
    while x < RIVER_X.1 {
        out.push(slab(
            Vec3::new(x - 0.09, BED_Y, BOOM_Z - 0.09),
            Vec3::new(x + 0.09, WATER_Y + 0.55, BOOM_Z + 0.09),
            Surface::Wood,
            DARK_TIMBER,
        ));
        x += 1.3;
    }
    // The far bank: no landing there.
    out.push(slab(
        Vec3::new(RIVER_X.1, under, g0.y),
        Vec3::new(RIVER_X.1 + 9.0, FAR_BANK_Y, g1.y),
        Surface::Wall,
        JUNGLE,
    ));
}

/// The survey hut in the hollow: a floor on stilts, three walls, a roof.
fn hut(out: &mut Vec<Piece>) {
    let (c, h) = (HUT, HUT_HALF);
    out.push(slab(
        Vec3::new(c.x - h.x, c.y - 0.08, c.z - h.y),
        Vec3::new(c.x + h.x, c.y, c.z + h.y),
        Surface::Wood,
        TIMBER,
    ));
    for sx in [-1.0, 1.0] {
        for sz in [-1.0, 1.0] {
            let (x, z) = (c.x + sx * (h.x - 0.12), c.z + sz * (h.y - 0.12));
            out.push(slab(
                Vec3::new(x - 0.06, HOLLOW_Y, z - 0.06),
                Vec3::new(x + 0.06, c.y - 0.08, z + 0.06),
                Surface::Wood,
                DARK_TIMBER,
            ));
        }
    }
    // The porch: boards out past the roof on the open side, on two posts.
    let (px0, px1) = (c.x + h.x, c.x + h.x + PORCH);
    out.push(slab(
        Vec3::new(px0, c.y - 0.08, c.z - 0.9),
        Vec3::new(px1, c.y, c.z + 0.9),
        Surface::Wood,
        TIMBER,
    ));
    for sz in [-1.0, 1.0] {
        let z = c.z + sz * 0.8;
        out.push(slab(
            Vec3::new(px1 - 0.14, HOLLOW_Y, z - 0.06),
            Vec3::new(px1 - 0.02, c.y - 0.08, z + 0.06),
            Surface::Wood,
            DARK_TIMBER,
        ));
    }
    let top = c.y + 1.9;
    // West (the back), north, south; the east side is the open porch.
    out.push(slab(
        Vec3::new(c.x - h.x, c.y, c.z - h.y),
        Vec3::new(c.x - h.x + 0.06, top, c.z + h.y),
        Surface::Wood,
        TIMBER,
    ));
    for z in [c.z - h.y, c.z + h.y - 0.06] {
        out.push(slab(
            Vec3::new(c.x - h.x, c.y, z),
            Vec3::new(c.x + 0.4, top, z + 0.06),
            Surface::Wood,
            TIMBER,
        ));
    }
    out.push(Piece {
        center: Vec3::new(c.x, top + 0.22, c.z),
        half: Vec3::new(h.x + 0.35, 0.04, h.y + 0.3),
        surface: Surface::Wood,
        color: DARK_TIMBER,
        turn: Quat::from_rotation_z(-0.16),
    });
}

/// Every fixed piece of the level.
pub fn pieces() -> Vec<Piece> {
    let mut out = Vec::new();
    deck(&mut out);
    concourse(&mut out);
    land(&mut out);
    hut(&mut out);
    out
}

/// Which of the level's props is which, by its index in the simulation.
#[derive(Clone, Debug, PartialEq)]
pub struct Props {
    pub bow: usize,
    pub arrows: Vec<usize>,
    pub rope_arrows: Vec<usize>,
    pub balloons: [usize; 3],
    pub case: usize,
    pub canister: usize,
    pub log: usize,
}

/// How many arrows and rope arrows the quiver holds.
pub const ARROWS: usize = 10;
pub const ROPE_ARROWS: usize = 6;

/// The level's props where they start, and which is which. What the deck
/// makes later (the balloons, the case, the canister) starts out of sight.
pub fn props() -> (Vec<PropSpawn>, Props) {
    let mut out = Vec::new();
    let mut put = |kind: PropKind, at: Vec3, turn: Quat, stashed: bool, station, color| {
        out.push(PropSpawn {
            kind,
            at,
            yaw: 0.0,
            turn,
            stashed,
            station,
            color,
        });
        out.len() - 1
    };
    let on_bench = |m: Model| BENCH_TOP + m.rest_height() + 0.002;
    // The bow lies flat on the bench.
    let bow = put(
        PropKind::Model(Model::Bow),
        Vec3::new(BENCH.x, on_bench(Model::Bow), BENCH.z),
        Quat::from_rotation_y(FRAC_PI_2) * Quat::from_rotation_z(FRAC_PI_2),
        false,
        DECK,
        [152, 98, 54],
    );
    let arrows = (0..ARROWS)
        .map(|k| {
            put(
                PropKind::Model(Model::Arrow),
                Vec3::new(
                    BENCH.x - 0.1 + 0.02 * k as f32,
                    on_bench(Model::Arrow),
                    BENCH.z - 0.3,
                ),
                Quat::IDENTITY,
                true,
                DECK,
                [226, 232, 240],
            )
        })
        .collect();
    let rope_arrows = (0..ROPE_ARROWS)
        .map(|k| {
            put(
                PropKind::Model(Model::RopeArrow),
                Vec3::new(
                    BENCH.x - 0.1 + 0.03 * k as f32,
                    on_bench(Model::RopeArrow),
                    BENCH.z + 0.3,
                ),
                Quat::IDENTITY,
                true,
                DECK,
                [218, 178, 92],
            )
        })
        .collect();
    let colors = [[236, 92, 72], [250, 196, 64], [96, 176, 240]];
    let balloons = [0, 1, 2].map(|k| {
        put(
            PropKind::Model(Model::Balloon),
            BALLOONS[k],
            Quat::IDENTITY,
            true,
            DECK,
            colors[k],
        )
    });
    let case = put(
        PropKind::Block(Vec3::splat(CASE_HALF)),
        GANTRY + CASE_ON_GANTRY + Vec3::Y * (GANTRY_HALF.y + CASE_HALF + 0.002),
        Quat::IDENTITY,
        true,
        DECK,
        [222, 150, 60],
    );
    let canister = put(
        PropKind::Can,
        STAND + Vec3::Y * (STAND_HALF.y + PropKind::Can.rest_height() + 0.002),
        Quat::IDENTITY,
        true,
        DECK,
        [120, 220, 210],
    );
    let log = put(
        PropKind::Block(LOG_HALF),
        LOG_START,
        Quat::from_rotation_y(LOG_YAW),
        false,
        WILD,
        BARK,
    );
    (
        out,
        Props {
            bow,
            arrows,
            rope_arrows,
            balloons,
            case,
            canister,
            log,
        },
    )
}

/// The level for `vp_sim::Sim::with_level`, and which prop is which.
pub fn level() -> (Level, Props) {
    let (props, ids) = props();
    (
        Level {
            pieces: pieces(),
            props,
            buttons: Vec::new(),
        },
        ids,
    )
}

/// Whether `p` is inside Deck 7: within its walls and west of the
/// threshold.
pub fn in_deck(p: Vec3) -> bool {
    let (c, h) = (DECK_CENTER, DECK_HALF);
    p.x < THRESHOLD_X
        && p.x > c.x - h.x - WALL
        && (p.z - c.y).abs() < h.y + WALL
        && p.y > -0.5
        && p.y < DECK_HEIGHT + 0.2
}

/// Whether `p` is under the concourse's roof.
pub fn under_roof(p: Vec3) -> bool {
    let (lo, hi) = CONCOURSE;
    p.y < ROOF_Y && p.x > lo.x && p.x < hi.x + 0.6 && p.z > lo.y - 0.4 && p.z < hi.y + 0.4
}

/// Whether a thing the deck made is still the deck's at `p`: in the deck,
/// or no further through a wall than a hand at the wall can push it. Only
/// through the arch is the threshold a plane.
pub fn deck_keeps(p: Vec3) -> bool {
    const THROUGH: f32 = 0.6;
    let (c, h) = (DECK_CENTER, DECK_HALF);
    let arch = p.z > ARCH_Z.0 - 0.1 && p.z < ARCH_Z.1 + 0.1 && p.y < ARCH_TOP + 0.1;
    let east = if arch {
        THRESHOLD_X
    } else {
        THRESHOLD_X + THROUGH
    };
    p.x < east
        && p.x > c.x - h.x - WALL - THROUGH
        && (p.z - c.y).abs() < h.y + WALL + THROUGH
        && p.y > -0.5
        && p.y < DECK_HEIGHT + 0.2 + THROUGH
}

/// Whether `p` is in the river's water: between the banks, down by the
/// water's level.
pub fn in_river(p: Vec3) -> bool {
    p.x > RIVER_X.0 && p.x < RIVER_X.1 && p.y < WATER_Y + 0.5
}

/// Which way the water carries what floats at `p`, m/s: downstream, and
/// near the open mouth of the cut, into it.
pub fn current(p: Vec3) -> Vec3 {
    let down = Vec3::Z * CURRENT;
    let to = Vec3::new(MOUTH.x - p.x, 0.0, MOUTH.z - p.z);
    let d = to.length();
    if d < DRAW_REACH && d > 1e-3 {
        let pull = 1.0 - d / DRAW_REACH;
        down * (1.0 - pull) + to / d * (CURRENT + 0.5 * pull)
    } else {
        down
    }
}

/// How far `p` is from the cut's mouth, flat.
pub fn mouth_distance(p: Vec3) -> f32 {
    Vec2::new(p.x - MOUTH.x, p.z - MOUTH.z).length()
}

/// The log lodged across the mouth.
pub fn lodged() -> vp_sim::Pose {
    vp_sim::Pose::at(MOUTH)
}

/// The hollow's water level at `flood` (0 dry, 1 at the hut's floor).
pub fn hollow_water(flood: f32) -> f32 {
    HOLLOW_Y + (HUT.y - HOLLOW_Y) * flood.clamp(0.0, 1.2)
}
