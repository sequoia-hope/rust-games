//! The world as data: the landing pad and its shuttle, the path, the
//! pavilion's atrium, Deck 7 (a training holodeck), the concourse outside
//! its arch, and the river bank beyond, in the playground simulation's own
//! vocabulary (`vp_sim::room`), so the hands, the pen, the bow and the rope
//! arrow meet exactly what is drawn.
//!
//! ```text
//!                 -Z (north, upstream)
//!        +-----------+                 |        |
//!        |    pad    |                 |        |
//!        | [shuttle] |                 |        |
//!        +---+   +---+                 |        |
//!            |pa |                     | river  |
//!            |th |                     |        |
//!   +--------+===+----------+ glass    |        |
//!   | Deck 5 :              |          |        |
//!   +--------:  atrium      | glass    |        |
//!   | Deck 6 :   [desk]     |          |        |
//!   +--------+---+          +          |        |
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

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Quat, Vec2, Vec3};
use vp_sim::Pose;
use vp_sim::model::Model;
use vp_sim::room::{Board, Level, Piece, PropKind, PropSpawn, Surface};

/// The station numbers of the level's props (`PropSpawn::station`): what
/// the deck made, what the world outside holds, and what belongs to the
/// pavilion (the pen, the watch, the deck's door, the shuttle's hatch).
pub const DECK: usize = 0;
pub const WILD: usize = 1;
pub const PAVILION: usize = 2;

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

/// What a fixed piece is, to whoever draws it: the simulation meets every
/// one of them alike (glass is a wall to a hand, an arrow and a teleport
/// arc).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Drawn as its surface and colour say.
    Plain,
    /// A pane of the pavilion's glass: drawn see-through.
    Glass,
    /// The shuttle's hull: drawn moved by `Game::descent` while it comes
    /// down.
    Shuttle,
    /// A window of the shuttle's: see-through, and moved with the hull.
    ShuttleGlass,
    /// The shut door of another deck (its number), for later levels.
    DeckDoor(u8),
}

/// Every fixed piece of the level and what it is: the complete collision
/// set, tagged for drawing. Deck 7's own door and the shuttle's hatch are
/// not here: they move, so they are props ([`Props::door`],
/// [`Props::hatch`]).
pub fn parts() -> Vec<(Piece, Part)> {
    let mut old = Vec::new();
    deck(&mut old);
    concourse(&mut old);
    land(&mut old);
    hut(&mut old);
    let mut out: Vec<(Piece, Part)> = old.into_iter().map(|p| (p, Part::Plain)).collect();
    north(&mut out);
    shuttle(&mut out);
    atrium(&mut out);
    out
}

/// Every fixed piece of the level: what the simulation is built from.
pub fn pieces() -> Vec<Piece> {
    parts().into_iter().map(|(p, _)| p).collect()
}

/// The pavilion's glass panes and the shuttle's windows (`Part::Glass`,
/// `Part::ShuttleGlass`): a subset of [`pieces`], to be drawn see-through
/// instead of as walls.
pub fn glass() -> Vec<Piece> {
    parts()
        .into_iter()
        .filter(|(_, part)| matches!(part, Part::Glass | Part::ShuttleGlass))
        .map(|(p, _)| p)
        .collect()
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
    /// The pen on the sign-in desk: a marker with dark ink.
    pub pen: usize,
    /// The watch: out of sight until the clerk puts it on the desk, and
    /// again once it is on a wrist (`Game::watch`).
    pub watch: usize,
    /// Deck 7's door: a slab the game moves in the arch
    /// ([`door_pose`], `Game::door`).
    pub door: usize,
    /// The shuttle's hatch: a slab the game swings up ([`hatch_pose`],
    /// `Game::hatch`).
    pub hatch: usize,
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
    // Level 1's, after everything the first chapter had, so that its
    // numbers are as they were.
    let pen = put(
        PropKind::Marker,
        PEN_SPOT,
        Quat::IDENTITY,
        false,
        PAVILION,
        [28, 32, 58],
    );
    let watch = put(
        PropKind::Block(WATCH_HALF),
        WATCH_SPOT,
        Quat::IDENTITY,
        true,
        PAVILION,
        [52, 58, 70],
    );
    let open = door_pose(1.0);
    let door = put(
        PropKind::Block(DOOR_HALF),
        open.position,
        open.rotation,
        false,
        PAVILION,
        [58, 66, 82],
    );
    let shut = hatch_pose(0.0);
    let hatch = put(
        PropKind::Block(HATCH_HALF),
        shut.position,
        shut.rotation,
        false,
        PAVILION,
        SHUTTLE_HULL,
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
            pen,
            watch,
            door,
            hatch,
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
            board: Some(SHEET),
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

// ---------------------------------------------------------------------
// Level 1, arrival: the landing pad and its shuttle, the path, the
// atrium with its sign-in desk. All of it is north of the deck (smaller
// z), on ground the first chapter never used.
// ---------------------------------------------------------------------

/// The whole of the land the simulation holds, from corner to corner
/// (x, z): ground, river and far bank reach this far, so that nothing ends
/// in view from the pad or the path. The client fogs the distance; from
/// the shuttle on its way down the edges are 50 m and more off.
pub const LAND: (Vec2, Vec2) = (Vec2::new(-60.0, -150.0), Vec2::new(80.0, 16.0));

/// The landing pad north of the pavilion (x, z), its top level with the
/// path's and the atrium's floor (y = 0).
pub const LANDING: (Vec2, Vec2) = (Vec2::new(-2.0, -40.0), Vec2::new(10.0, -28.0));
/// The path from the pad to the pavilion's glass doors.
pub const PATH: (Vec2, Vec2) = (Vec2::new(2.5, -28.0), Vec2::new(5.5, -21.5));

/// The shuttle where it lands: the middle of its cabin's floor (a step
/// above the pad), half the cabin's inside (x, z), its inside height, and
/// how thick its hull is.
pub const CABIN: Vec3 = Vec3::new(4.0, 0.25, -34.0);
pub const CABIN_HALF: Vec2 = Vec2::new(1.2, 2.0);
pub const CABIN_HEIGHT: f32 = 2.3;
pub const SHUTTLE_WALL: f32 = 0.1;
/// Where the new arrival stands in the cabin, and faces: the hatch (south,
/// the way the shuttle flies in).
pub const CABIN_START: Vec3 = Vec3::new(CABIN.x, CABIN.y, CABIN.z - 0.2);
pub const CABIN_YAW: f32 = PI;
/// The hatch's opening in the south wall: half its width, and its height
/// over the cabin's floor.
pub const HATCH_HALF_WIDTH: f32 = 0.6;
pub const HATCH_HEIGHT: f32 = 2.1;
/// The hatch itself, a slab that fills the opening ([`hatch_pose`]): half
/// its width, height and thickness. It has a window: in the slab's own
/// frame, its middle (x, y) and half its width and height.
pub const HATCH_HALF: Vec3 = Vec3::new(0.59, 1.04, 0.04);
pub const HATCH_WINDOW: (Vec2, Vec2) = (Vec2::new(0.0, 0.3), Vec2::new(0.36, 0.42));
/// How far the hatch swings up about its top edge, radians: just past
/// level, a canopy over the ramp.
pub const HATCH_SWING: f32 = 1.66;
/// The ramp from the hatch down to the pad: how far it runs south and
/// half its width. Its slope is under 12 degrees.
pub const RAMP_RUN: f32 = 1.2;
pub const RAMP_HALF_WIDTH: f32 = 0.7;
/// The windows in the cabin's two sides: from and to above its floor, and
/// half their length about the cabin's middle.
pub const SHUTTLE_WINDOW_Y: (f32, f32) = (0.85, 1.85);
pub const SHUTTLE_WINDOW_HALF: f32 = 1.4;

/// The descent: where the cabin starts from its landed place (up, and
/// back along its approach from the north), and how long it takes to come
/// down, s.
pub const DESCENT_FROM: Vec3 = Vec3::new(0.0, 40.0, -60.0);
pub const DESCENT_SECS: f32 = 16.0;

/// The cabin's offset from its landed place `t` seconds into the descent:
/// a straight line down the glide slope with no turn in it, slowing all
/// the way to the pad (the last metre takes two and a half seconds), and
/// zero from [`DESCENT_SECS`] on. It is still moving, a little, until it
/// is down: a cabin that hung a hand's breadth over the pad for four
/// seconds before the bump read to every blind player as landed and
/// locked.
pub fn descent(t: f32) -> Vec3 {
    let left = (1.0 - t / DESCENT_SECS).clamp(0.0, 1.0);
    DESCENT_FROM * left * left
}

/// The hatch at `open` (0 shut, 1 open): hinged along its top edge, it
/// swings out south and up.
pub fn hatch_pose(open: f32) -> Pose {
    let hinge = Vec3::new(
        CABIN.x,
        CABIN.y + HATCH_HEIGHT,
        CABIN.z + CABIN_HALF.y + 0.5 * SHUTTLE_WALL,
    );
    let turn = Quat::from_rotation_x(-open.clamp(0.0, 1.0) * HATCH_SWING);
    Pose::new(
        hinge + turn * Vec3::new(0.0, -HATCH_HALF.y - 0.01, 0.0),
        turn,
    )
}

/// The atrium (x, z) and how high its roof is. Glass on the north (with
/// the doors) and the east, and above the other decks on the west; its
/// south side is open onto the concourse from x = 3.65 to 10.35.
pub const ATRIUM: (Vec2, Vec2) = (Vec2::new(-4.0, -21.5), Vec2::new(12.0, -5.5));
pub const ATRIUM_HEIGHT: f32 = 7.5;
/// How thick a pane is.
pub const GLASS_THICK: f32 = 0.12;
/// The glass doors in the north wall, standing open: from x to x, and how
/// high.
pub const DOORS_X: (f32, f32) = (2.5, 5.5);
pub const DOORS_TOP: f32 = 2.6;

/// The two other decks off the atrium's west wall (5 and 6), for later
/// levels: their number, and where along z their shut doors are. Their
/// hulls are this high and this deep (west of the wall).
pub const OTHER_DECKS: [(u8, f32); 2] = [(5, -17.5), (6, -9.5)];
pub const OTHER_DECK_HEIGHT: f32 = 3.6;
pub const OTHER_DECK_DEPTH: f32 = 7.3;
/// Half a deck door: thickness (x), height, width (z). Deck 7's own is a
/// little thicker.
pub const DECK_DOOR_HALF: Vec3 = Vec3::new(0.03, 1.1, 0.6);

/// The sign-in desk: where it stands (the middle of its foot), and half
/// its width, height and depth. The clerk stands behind it (south),
/// facing the doors (north, yaw 0); the arrival stands at [`SIGN_SPOT`]
/// before it, facing south.
pub const DESK: Vec3 = Vec3::new(4.0, 0.0, -12.0);
pub const DESK_HALF: Vec3 = Vec3::new(1.2, 0.42, 0.3);
pub const DESK_TOP: f32 = 2.0 * DESK_HALF.y;
pub const CLERK: Vec3 = Vec3::new(4.0, 0.0, -11.2);
pub const CLERK_YAW: f32 = 0.0;
pub const SIGN_SPOT: Vec3 = Vec3::new(4.0, 0.0, -12.65);
pub const SIGN_YAW: f32 = PI;

/// The sheet to sign: 30 x 22 cm on a board tipped 30 degrees toward
/// whoever stands at [`SIGN_SPOT`], like a lectern, its middle 92 cm off
/// the floor: the palm of a writing hand is then about a metre up, below
/// a short person's chest and above where a tall one's hand hangs. Seen from there, `right` is the signer's right (-X) and up
/// the sheet is away from them and up. `Sim::strokes` are in its plane.
pub const SHEET: Board = Board {
    center: Vec3::new(DESK.x, 0.92, -12.18),
    half: [0.15, 0.11],
    normal: Vec3::new(0.0, 0.866_025_4, -0.5),
    right: Vec3::NEG_X,
};
/// The sheet's tilt from level, radians.
pub const SHEET_TILT: f32 = PI / 6.0;
/// Where the pen lies (to the signer's right of the sheet) and where the
/// watch is put (to their left), on the desk.
pub const PEN_SPOT: Vec3 = Vec3::new(DESK.x - 0.27, DESK_TOP + 0.011, -12.17);
pub const WATCH_SPOT: Vec3 = Vec3::new(DESK.x + 0.27, DESK_TOP + WATCH_HALF.y + 0.002, -12.17);
/// Half the watch: a small slab with a rectangular face (its top, +Y; its
/// strap runs along X).
pub const WATCH_HALF: Vec3 = Vec3::new(0.024, 0.009, 0.019);
/// The back of the wrist, in a hand's frame (+Y the back of the hand, +Z
/// toward the elbow): where the watch is worn, and where it is pressed
/// to be put on. The same point `vp_quest`'s wrist panel is built on.
pub const WRIST: Vec3 = Vec3::new(0.0, 0.03, 0.10);

/// Half of Deck 7's door: thickness (x), height, width (z). It fills the
/// arch, and slides north into the wall to open.
pub const DOOR_HALF: Vec3 = Vec3::new(0.035, 1.1, 0.6);
const DOOR_SLIDE: f32 = 1.22;

/// Deck 7's door at `open` (0 shut, in the arch; 1 open, slid into the
/// wall beside it).
pub fn door_pose(open: f32) -> Pose {
    Pose::at(Vec3::new(
        THRESHOLD_X,
        DOOR_HALF.y,
        0.5 * (ARCH_Z.0 + ARCH_Z.1) - DOOR_SLIDE * open.clamp(0.0, 1.0),
    ))
}

const PANE: [u8; 3] = [168, 206, 216];
const STONE: [u8; 3] = [172, 168, 158];
const PAVING: [u8; 3] = [146, 142, 134];
const PAD_GREY: [u8; 3] = [104, 106, 108];
const PLASTER: [u8; 3] = [206, 200, 188];
const SHUTTLE_HULL: [u8; 3] = [198, 202, 208];
const PAPER: [u8; 3] = [238, 236, 228];
const DOOR_BLUE: [u8; 3] = [58, 66, 82];

/// The land north of the first chapter's, the pad and the path.
fn north(out: &mut Vec<(Piece, Part)>) {
    let (l0, l1) = LAND;
    let (g0, g1) = GROUND;
    let deep = HOLLOW_Y - 0.2;
    let mut plain = |lo: Vec3, hi: Vec3, surface: Surface, color: [u8; 3]| {
        out.push((slab(lo, hi, surface, color), Part::Plain));
    };
    // The ground north of the old ground, and west of it.
    plain(
        Vec3::new(l0.x, deep, l0.y),
        Vec3::new(g1.x, GROUND_Y, g0.y),
        Surface::Floor,
        GRASS,
    );
    plain(
        Vec3::new(l0.x, deep, g0.y),
        Vec3::new(g0.x, GROUND_Y, g1.y),
        Surface::Floor,
        GRASS,
    );
    // The river on up, and the far bank on up and out east: no landing.
    plain(
        Vec3::new(RIVER_X.0, BED_Y - 0.2, l0.y),
        Vec3::new(RIVER_X.1, BED_Y, g0.y),
        Surface::Wall,
        BED,
    );
    plain(
        Vec3::new(RIVER_X.1, BED_Y - 0.2, l0.y),
        Vec3::new(l1.x, FAR_BANK_Y, g0.y),
        Surface::Wall,
        JUNGLE,
    );
    plain(
        Vec3::new(RIVER_X.1 + 9.0, BED_Y - 0.2, g0.y),
        Vec3::new(l1.x, FAR_BANK_Y, g1.y),
        Surface::Wall,
        JUNGLE,
    );
    for ((lo, hi), color) in [(LANDING, PAD_GREY), (PATH, PAVING)] {
        plain(
            Vec3::new(lo.x, -0.1, lo.y),
            Vec3::new(hi.x, 0.0, hi.y),
            Surface::Floor,
            color,
        );
    }
}

/// The shuttle on the pad: a cabin with a window in each side, a hatch's
/// opening in its south end and a ramp down from it.
fn shuttle(out: &mut Vec<(Piece, Part)>) {
    let (c, h, w) = (CABIN, CABIN_HALF, SHUTTLE_WALL);
    let top = c.y + CABIN_HEIGHT;
    let (x0, x1, z0, z1) = (c.x - h.x, c.x + h.x, c.z - h.y, c.z + h.y);
    let mut hull = |lo: Vec3, hi: Vec3, surface: Surface| {
        out.push((slab(lo, hi, surface, SHUTTLE_HULL), Part::Shuttle));
    };
    // Floor, roof, the north end.
    hull(
        Vec3::new(x0 - w, 0.0, z0 - w),
        Vec3::new(x1 + w, c.y, z1 + w),
        Surface::Floor,
    );
    hull(
        Vec3::new(x0 - w, top, z0 - w),
        Vec3::new(x1 + w, top + w, z1 + w),
        Surface::Metal,
    );
    hull(
        Vec3::new(x0 - w, c.y, z0 - w),
        Vec3::new(x1 + w, top, z0),
        Surface::Metal,
    );
    // The south end, about the hatch.
    let (hx, hy) = (HATCH_HALF_WIDTH, c.y + HATCH_HEIGHT);
    hull(
        Vec3::new(x0 - w, c.y, z1),
        Vec3::new(c.x - hx, top, z1 + w),
        Surface::Metal,
    );
    hull(
        Vec3::new(c.x + hx, c.y, z1),
        Vec3::new(x1 + w, top, z1 + w),
        Surface::Metal,
    );
    hull(
        Vec3::new(c.x - hx, hy, z1),
        Vec3::new(c.x + hx, top, z1 + w),
        Surface::Metal,
    );
    // The sides, about their windows.
    let (wy0, wy1) = (c.y + SHUTTLE_WINDOW_Y.0, c.y + SHUTTLE_WINDOW_Y.1);
    let (wz0, wz1) = (c.z - SHUTTLE_WINDOW_HALF, c.z + SHUTTLE_WINDOW_HALF);
    let mut panes = Vec::new();
    for (a, b) in [(x0 - w, x0), (x1, x1 + w)] {
        hull(Vec3::new(a, c.y, z0), Vec3::new(b, wy0, z1), Surface::Metal);
        hull(Vec3::new(a, wy1, z0), Vec3::new(b, top, z1), Surface::Metal);
        hull(
            Vec3::new(a, wy0, z0),
            Vec3::new(b, wy1, wz0),
            Surface::Metal,
        );
        hull(
            Vec3::new(a, wy0, wz1),
            Vec3::new(b, wy1, z1),
            Surface::Metal,
        );
        panes.push(slab(
            Vec3::new(a + 0.03, wy0, wz0),
            Vec3::new(b - 0.03, wy1, wz1),
            Surface::Wall,
            PANE,
        ));
    }
    out.extend(panes.into_iter().map(|p| (p, Part::ShuttleGlass)));
    // The ramp: a floor, tilted down to the pad.
    let (rise, run) = (c.y, RAMP_RUN);
    let turn = Quat::from_rotation_x((rise / run).atan());
    let thick = 0.03;
    let mid = Vec3::new(c.x, 0.5 * rise, z1 + w + 0.5 * run);
    out.push((
        Piece {
            center: mid - turn * Vec3::Y * thick,
            half: Vec3::new(RAMP_HALF_WIDTH, thick, 0.5 * rise.hypot(run)),
            surface: Surface::Floor,
            color: SHUTTLE_HULL,
            turn,
        },
        Part::Shuttle,
    ));
}

/// The atrium: its floor and roof, glass to the north and east, the two
/// other decks along its west side, the wall it shares with Deck 7, and
/// the sign-in desk.
fn atrium(out: &mut Vec<(Piece, Part)>) {
    let (a0, a1) = ATRIUM;
    let (top, g) = (ATRIUM_HEIGHT, GLASS_THICK);
    let mut put = |lo: Vec3, hi: Vec3, surface: Surface, color: [u8; 3], part: Part| {
        out.push((slab(lo, hi, surface, color), part));
    };
    put(
        Vec3::new(a0.x, -0.1, a0.y),
        Vec3::new(a1.x, 0.0, a1.y),
        Surface::Floor,
        STONE,
        Part::Plain,
    );
    put(
        Vec3::new(a0.x - g, top, a0.y - g),
        Vec3::new(a1.x + g, top + 0.2, a1.y + g),
        Surface::Wall,
        CONCRETE,
        Part::Plain,
    );
    // North: a pane either side of the doors and one over them.
    for (x0, x1, y0) in [
        (a0.x, DOORS_X.0, 0.0),
        (DOORS_X.1, a1.x, 0.0),
        (DOORS_X.0, DOORS_X.1, DOORS_TOP),
    ] {
        put(
            Vec3::new(x0, y0, a0.y - g),
            Vec3::new(x1, top, a0.y),
            Surface::Wall,
            PANE,
            Part::Glass,
        );
    }
    // East: glass, floor to roof.
    put(
        Vec3::new(a1.x, 0.0, a0.y - g),
        Vec3::new(a1.x + g, top, a1.y + g),
        Surface::Wall,
        PANE,
        Part::Glass,
    );
    // West: the hulls of Decks 5 and 6, a shut door in each, and glass
    // above them.
    let mid = 0.5 * (a0.y + a1.y);
    for (k, (number, door_z)) in OTHER_DECKS.into_iter().enumerate() {
        let (z0, z1) = if k == 0 {
            (a0.y - g, mid - 0.05)
        } else {
            (mid + 0.05, a1.y)
        };
        put(
            Vec3::new(a0.x - OTHER_DECK_DEPTH, -0.1, z0),
            Vec3::new(a0.x, OTHER_DECK_HEIGHT, z1),
            Surface::Wall,
            HULL,
            Part::Plain,
        );
        let h = DECK_DOOR_HALF;
        put(
            Vec3::new(a0.x, 0.0, door_z - h.z),
            Vec3::new(a0.x + 2.0 * h.x, 2.0 * h.y, door_z + h.z),
            Surface::Metal,
            DOOR_BLUE,
            Part::DeckDoor(number),
        );
    }
    put(
        Vec3::new(a0.x - g, OTHER_DECK_HEIGHT, a0.y - g),
        Vec3::new(a0.x, top, a1.y),
        Surface::Wall,
        PANE,
        Part::Glass,
    );
    // South: the wall shared with Deck 7 (as thick as the gap between
    // them), a stub east of the concourse, and glass over the opening
    // above the concourse's roof.
    let (c0, c1) = CONCOURSE;
    put(
        Vec3::new(a0.x - g, -0.1, a1.y),
        Vec3::new(c0.x, top, DECK_CENTER.y - DECK_HALF.y - WALL),
        Surface::Wall,
        PLASTER,
        Part::Plain,
    );
    put(
        Vec3::new(c1.x, 0.0, a1.y),
        Vec3::new(a1.x + g, top, a1.y + g),
        Surface::Wall,
        PLASTER,
        Part::Plain,
    );
    put(
        Vec3::new(c0.x, ROOF_Y + 0.14, a1.y),
        Vec3::new(c1.x, top, a1.y + g),
        Surface::Wall,
        PANE,
        Part::Glass,
    );
    // The desk, and on its near edge the board the sheet lies on, tipped
    // toward the signer, on a block.
    out.push((
        block(
            DESK + Vec3::Y * DESK_HALF.y,
            DESK_HALF,
            Surface::Wood,
            TIMBER,
        ),
        Part::Plain,
    ));
    let thick = 0.006;
    out.push((
        Piece {
            center: SHEET.center - SHEET.normal * thick,
            half: Vec3::new(SHEET.half[0] + 0.02, thick, SHEET.half[1] + 0.02),
            surface: Surface::Board,
            color: PAPER,
            turn: Quat::from_rotation_x(-SHEET_TILT),
        },
        Part::Plain,
    ));
    out.push((
        slab(
            Vec3::new(SHEET.center.x - 0.16, DESK_TOP, SHEET.center.z + 0.05),
            Vec3::new(SHEET.center.x + 0.16, SHEET.center.y, DESK.z),
            Surface::Wood,
            DARK_TIMBER,
        ),
        Part::Plain,
    ));
}

/// Whether `p` is inside the atrium.
pub fn in_atrium(p: Vec3) -> bool {
    let (a0, a1) = ATRIUM;
    p.x > a0.x && p.x < a1.x && p.z > a0.y && p.z < a1.y && p.y > -0.5 && p.y < ATRIUM_HEIGHT
}

/// Whether `p` is inside the shuttle (its cabin and the thickness of its
/// hull) where it stands on the pad.
pub fn in_cabin(p: Vec3) -> bool {
    let (c, h, w) = (CABIN, CABIN_HALF, SHUTTLE_WALL);
    (p.x - c.x).abs() < h.x + w
        && (p.z - c.z).abs() < h.y + w
        && p.y > 0.0
        && p.y < c.y + CABIN_HEIGHT + w
}

/// How high the floor or the ground is at (x, z), for whoever walks
/// there: the paved floors are at 0, the grass a little lower.
pub fn floor_y(x: f32, z: f32) -> f32 {
    let within = |(lo, hi): (Vec2, Vec2)| x >= lo.x && x <= hi.x && z >= lo.y && z <= hi.y;
    let deck = (
        DECK_CENTER - DECK_HALF - Vec2::splat(WALL),
        DECK_CENTER + DECK_HALF + Vec2::splat(WALL),
    );
    let cabin = (
        Vec2::new(CABIN.x, CABIN.z) - CABIN_HALF,
        Vec2::new(CABIN.x, CABIN.z) + CABIN_HALF,
    );
    if within(cabin) {
        CABIN.y
    } else if within(LANDING) || within(PATH) || within(ATRIUM) || within(CONCOURSE) || within(deck)
    {
        0.0
    } else {
        GROUND_Y
    }
}

/// What stands in the way of a walk, seen from above: the footprint
/// (x, z, corner to corner) of every piece that is not a floor and stands
/// between knee and shoulder, and the river. Doors and the hatch are not
/// in it (they open).
pub fn walls() -> Vec<(Vec2, Vec2)> {
    let mut out = Vec::new();
    for p in pieces() {
        if p.surface == Surface::Floor {
            continue;
        }
        let (mut lo, mut hi) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
        for k in 0..8 {
            let s = Vec3::new(
                if k & 1 == 0 { -1.0 } else { 1.0 },
                if k & 2 == 0 { -1.0 } else { 1.0 },
                if k & 4 == 0 { -1.0 } else { 1.0 },
            );
            let corner = p.center + p.turn * (p.half * s);
            lo = lo.min(corner);
            hi = hi.max(corner);
        }
        if hi.y > 0.5 && lo.y < 1.5 {
            out.push((Vec2::new(lo.x, lo.z), Vec2::new(hi.x, hi.z)));
        }
    }
    out.push((
        Vec2::new(RIVER_X.0, LAND.0.y),
        Vec2::new(RIVER_X.1, LAND.1.y),
    ));
    out
}

/// Whether someone at `a` can walk straight to `b` (x, z) past `walls`,
/// keeping `margin` clear of them. A wall `a` is already nearer than that
/// to (someone standing at a desk) only stops a walk that goes into it.
pub fn line_of_walk(walls: &[(Vec2, Vec2)], a: Vec2, b: Vec2, margin: f32) -> bool {
    let d = b - a;
    walls.iter().all(|&(lo, hi)| {
        let inside = |m: f32| a.x > lo.x - m && a.x < hi.x + m && a.y > lo.y - m && a.y < hi.y + m;
        let m = if inside(margin) { 0.0 } else { margin };
        if inside(0.0) {
            return true;
        }
        // The slab test: the stretch of the segment inside the box.
        let (mut t0, mut t1) = (0.0f32, 1.0f32);
        for (p, v, l, h) in [
            (a.x, d.x, lo.x - m, hi.x + m),
            (a.y, d.y, lo.y - m, hi.y + m),
        ] {
            if v.abs() < 1e-9 {
                if p <= l || p >= h {
                    return true;
                }
            } else {
                let (u0, u1) = ((l - p) / v, (h - p) / v);
                t0 = t0.max(u0.min(u1));
                t1 = t1.min(u0.max(u1));
            }
        }
        t0 >= t1
    })
}
