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
/// What Deck 6's yard holds (the line gun).
pub const YARD_PROPS: usize = 3;

/// Deck 7's inside: its middle, and half its width (x) and length (z).
/// Seen only once its program has ended: a bare room of grid, bigger
/// than a room need be ("real estate is free").
pub const DECK_CENTER: Vec2 = Vec2::new(-1.5, 1.0);
pub const DECK_HALF: Vec2 = Vec2::new(5.0, 5.5);
pub const DECK_HEIGHT: f32 = 3.6;
/// How thick its walls are.
pub const WALL: f32 = 0.15;
/// The arch in the east wall: from z to z, and how high.
pub const ARCH_Z: (f32, f32) = (0.4, 1.6);
pub const ARCH_TOP: f32 = 2.2;
/// The threshold: the middle of the east wall. East of it is outside.
pub const THRESHOLD_X: f32 = DECK_CENTER.x + DECK_HALF.x + 0.5 * WALL;
/// The middle of the room's floor: where whoever was in the program
/// stands when it ends, wherever they had walked to in it.
pub const ROOM_MIDDLE: Vec3 = Vec3::new(DECK_CENTER.x, 0.0, DECK_CENTER.y);

// ---------------------------------------------------------------------
// Deck 7's program: the range. A place far bigger than the room, held
// a kilometre south of everything else, out of sight of it: stepping
// through the arch moves the player there (`Game` shifts them by
// [`PROGRAM`]), and when the program ends it puts them back in the
// room's middle. Every position below is in the world, south by
// [`PROGRAM`]; their x and y are as if the room had no walls.
// ---------------------------------------------------------------------

const PZ: f32 = 1000.0;
/// Where the program is held: a point in the room is this far from the
/// same point in the program.
pub const PROGRAM: Vec3 = Vec3::new(0.0, 0.0, PZ);

/// The gate: the arch as it stands in the program, a frame in the open
/// with a door of its own that shuts behind the player.
pub const GATE_X: f32 = THRESHOLD_X;
/// Where a trainee arrives, facing west, and where the lesson begins:
/// the bench, facing north (yaw 0).
pub const ARRIVAL: Vec3 = Vec3::new(GATE_X - 0.6, 0.0, 1.0 + PZ);
pub const START: Vec3 = Vec3::new(0.0, 0.0, 2.2 + PZ);
/// Where the guide's projection first stands.
pub const GUIDE_SPOT: Vec3 = Vec3::new(-2.3, 0.0, -0.6 + PZ);

/// The bench beside the start, and its top.
pub const BENCH: Vec3 = Vec3::new(1.0, 0.44, 2.35 + PZ);
pub const BENCH_HALF: Vec3 = Vec3::new(0.25, 0.44, 0.45);
pub const BENCH_TOP: f32 = 0.88;

/// The three balloons of the first lesson: near, then far.
pub const BALLOONS: [Vec3; 3] = [
    Vec3::new(-0.8, 1.5, -0.6 + PZ),
    Vec3::new(0.9, 1.7, -1.8 + PZ),
    Vec3::new(0.0, 1.95, -3.0 + PZ),
];

/// The range's ground: corner to corner (x, z). Rock rims it; nothing
/// beyond is walked on.
pub const RANGE: (Vec2, Vec2) = (Vec2::new(-80.0, -120.0 + PZ), Vec2::new(30.0, 30.0 + PZ));

/// The trail's stops: where the player is sent to stand for each part
/// of the range, and the way they face there (positive right from -Z).
/// The meadow where balloons drift across on the wind.
pub const DRIFT_SPOT: Vec3 = Vec3::new(-5.0, 0.0, -16.0 + PZ);
pub const DRIFT_YAW: f32 = 0.0;
/// The drifting balloons cross from west to east this far north of the
/// meadow's stop, between these heights, at this speed (m/s).
pub const DRIFT_Z: f32 = -29.0 + PZ;
pub const DRIFT_X: (f32, f32) = (-24.0, 14.0);
pub const DRIFT_Y: (f32, f32) = (2.4, 5.0);
pub const DRIFT_SPEED: f32 = 1.3;
/// How many drift at once, and how many are wanted.
pub const DRIFTERS: usize = 4;
pub const DRIFT_WANTED: usize = 3;

/// The ledge: a rock with a supply case on top, out of reach, and the
/// stop below it.
pub const LEDGE_SPOT: Vec3 = Vec3::new(-15.0, 0.0, -34.0 + PZ);
pub const LEDGE_YAW: f32 = -0.45;
pub const LEDGE: Vec3 = Vec3::new(-20.0, 2.0, -44.0 + PZ);
pub const LEDGE_HALF: Vec3 = Vec3::new(3.0, 2.0, 2.4);
pub const CASE_HALF: f32 = 0.3;
/// Where the case stands on it: near the edge facing the stop.
pub const CASE_SPOT: Vec3 = Vec3::new(
    LEDGE.x + 1.6,
    LEDGE.y + LEDGE_HALF.y + CASE_HALF + 0.002,
    LEDGE.z + LEDGE_HALF.z - 0.7,
);

/// The paper birds that fly out of the case: they circle this point at
/// this radius, between these heights.
pub const BIRDS_AROUND: Vec3 = Vec3::new(-14.0, 0.0, -44.0 + PZ);
pub const BIRDS_RADIUS: f32 = 7.0;
pub const BIRDS_Y: (f32, f32) = (4.0, 7.0);
pub const BIRDS: usize = 5;
pub const BIRDS_WANTED: usize = 3;

/// The bell on the ridge, the last target: the stop it is shot from, the
/// rock it stands on, and the bell (hung in a frame on top).
pub const BELL_SPOT: Vec3 = Vec3::new(-10.0, 0.0, -54.0 + PZ);
pub const BELL_YAW: f32 = -0.59;
pub const BELL_ROCK: Vec3 = Vec3::new(-26.0, 4.5, -78.0 + PZ);
pub const BELL_ROCK_HALF: Vec3 = Vec3::new(1.6, 4.5, 1.6);
pub const BELL: Vec3 = Vec3::new(-26.0, 10.1, -78.0 + PZ);
pub const BELL_HALF: Vec3 = Vec3::new(0.5, 0.6, 0.5);

/// Whether `p` is in the program's world (anywhere south of the land).
pub fn in_program(p: Vec3) -> bool {
    p.z > RANGE.0.y - 50.0
}

// ---------------------------------------------------------------------
// Deck 5: the tentacle deck, held a kilometre north of everything as
// Deck 7's program is held south: the day-two pick stands the player in
// it (`Beat::Tentacles`). Its walls are the deck's; its program dresses
// them as an ore bay on an asteroid (`hd_quest::mine_bay`, H47).
// ---------------------------------------------------------------------

const NZ: f32 = -1000.0;
/// Where Deck 5 is held: a point in Deck 7's room is this far from the
/// same point in Deck 5's, which is built the same.
pub const DECK5: Vec3 = Vec3::new(0.0, 0.0, NZ);
/// Where a trainee stands in it, and the way they face (west, into the
/// room, the shut door behind).
pub const DECK5_SPOT: Vec3 = Vec3::new(ROOM_MIDDLE.x + 1.5, 0.0, ROOM_MIDDLE.z + NZ);
pub const DECK5_YAW: f32 = -FRAC_PI_2;

/// Whether `p` is in Deck 5.
pub fn in_deck5(p: Vec3) -> bool {
    p.z < NZ + 50.0
}

/// Deck 5's pieces: Deck 7's room moved north, its arch shut by a door.
fn deck5(out: &mut Vec<Piece>) {
    let mut room = Vec::new();
    deck(&mut room);
    for mut p in room {
        p.center += DECK5;
        out.push(p);
    }
    let x1 = DECK_CENTER.x + DECK_HALF.x;
    out.push(slab(
        Vec3::new(x1, 0.0, ARCH_Z.0) + DECK5,
        Vec3::new(x1 + WALL, ARCH_TOP, ARCH_Z.1) + DECK5,
        Surface::Wall,
        STEEL,
    ));
}

/// Deck 5's floor and walls, for what is kept out of them (the
/// tentacles), as boxes.
pub fn deck5_blocks() -> Vec<(Vec3, Vec3)> {
    let mut out = Vec::new();
    deck5(&mut out);
    out.into_iter().map(|p| (p.center, p.half)).collect()
}

// ---------------------------------------------------------------------
// Deck 6: the climbing deck, held a kilometre east of everything as the
// others are held north and south (`Beat::Climb`). Its program is the
// Yard: a walled yard open to the sky with three steps of rock in it,
// each higher than the last. The first is climbed by its holds; the
// other two are reached with the line gun (the playground's harpoon),
// whose hook holds in the orange plate on each.
// ---------------------------------------------------------------------

const EX: f32 = 1000.0;
/// Where Deck 6's program is held.
pub const DECK6: Vec3 = Vec3::new(EX, 0.0, 0.0);
/// Where a trainee stands in it, facing the first step (north).
pub const YARD_SPOT: Vec3 = Vec3::new(EX, 0.0, -1.6);
pub const YARD_YAW: f32 = 0.0;
/// The yard's ground (x, z), and how high its walls are.
pub const YARD: (Vec2, Vec2) = (Vec2::new(EX - 9.0, -17.0), Vec2::new(EX + 9.0, 6.0));
pub const YARD_WALL: f32 = 13.0;
/// The three steps: each from x to x, the z of its south face and of its
/// north, and the height of its top. Each stands against the next.
pub const STEPS: [(f32, f32, f32); 3] =
    [(-4.0, -7.5, 4.6), (-7.5, -11.5, 9.6), (-11.5, -17.0, 15.0)];
pub const STEP_X: (f32, f32) = (EX - 3.5, EX + 3.5);
/// A hold on the first step's face: half its size. A hand closes on one
/// from [`HOLD_REACH`] away.
pub const HOLD_HALF: Vec3 = Vec3::new(0.09, 0.035, 0.05);
pub const HOLD_REACH: f32 = 0.14;
/// How many holds there are up the first step's face.
pub const HOLDS: usize = 9;
/// The band painted across that face: far enough up to be told to let
/// go from.
pub const BAND_Y: f32 = 2.9;

/// Hold `k` of the first step's face, from the lowest: its middle. They
/// zigzag up, a reach apart.
pub fn hold(k: usize) -> Vec3 {
    let side = if k.is_multiple_of(2) { -0.22 } else { 0.22 };
    Vec3::new(EX + side, 1.0 + 0.42 * k as f32, STEPS[0].0 + HOLD_HALF.z)
}

/// Everything a hand can close on to climb: the holds, and the lip of
/// each step's top (a rail along its south edge), as boxes (middle and
/// half size).
pub fn grips() -> Vec<(Vec3, Vec3)> {
    let mut out: Vec<(Vec3, Vec3)> = (0..HOLDS).map(|k| (hold(k), HOLD_HALF)).collect();
    for (face, _, top) in STEPS {
        out.push((
            Vec3::new(0.5 * (STEP_X.0 + STEP_X.1), top - 0.04, face - 0.02),
            Vec3::new(0.5 * (STEP_X.1 - STEP_X.0), 0.06, 0.1),
        ));
    }
    out
}

/// The line gun's stand on the first step, and where the gun lies on it.
pub const GUN_STAND: Vec3 = Vec3::new(EX + 1.6, STEPS[0].2, -5.2);
pub const GUN_STAND_HALF: Vec3 = Vec3::new(0.3, 0.45, 0.4);

/// The pennant on the summit: the foot of its pole, and how tall the
/// pole is. A hand on the pole says the climber has seen enough.
pub const PENNANT: Vec3 = Vec3::new(EX - 0.9, STEPS[2].2, STEPS[2].0 - 2.6);
pub const PENNANT_POLE: f32 = 4.2;

/// The plates the line gun's hook holds in: one high on each step's
/// face (the first step's is off to the side of its holds: the way back
/// up for whoever has the gun and falls), and where each lands whoever
/// it pulls up (on that step's top).
pub fn yard_anchors() -> [vp_sim::room::Anchor; 3] {
    let plate = |step: usize, x: f32| {
        let (face, _, top) = STEPS[step];
        vp_sim::room::Anchor {
            plate: Vec3::new(EX + x, top - 0.75, face + 0.04),
            normal: Vec3::Z,
            stand: Vec3::new(EX + x, top, face - 0.9),
        }
    };
    [plate(0, 2.2), plate(1, -0.9), plate(2, 0.9)]
}

/// Where the line gun lies on its stand.
pub fn gun_spot() -> Vec3 {
    GUN_STAND
        + Vec3::new(
            0.0,
            2.0 * GUN_STAND_HALF.y + Model::Harpoon.rest_height() + 0.002,
            0.14,
        )
}

/// Which step's top is over (x, z).
pub fn step_at(x: f32, z: f32) -> Option<usize> {
    (x > STEP_X.0 && x < STEP_X.1)
        .then(|| {
            STEPS
                .iter()
                .position(|&(face, back, _)| z <= face && z > back)
        })
        .flatten()
}

/// How high the yard's floor is at (x, z): a step's top, or the ground.
pub fn yard_floor(x: f32, z: f32) -> f32 {
    let (lo, hi) = YARD;
    if x < lo.x || x > hi.x || z < lo.y || z > hi.y {
        // Out over the rim: the land the yard is cut into.
        return YARD_WALL;
    }
    step_at(x, z).map_or(0.0, |k| STEPS[k].2)
}

/// The top of the last step: where the climb ends.
pub fn on_summit(p: Vec3) -> bool {
    let (face, back, top) = STEPS[2];
    p.x > STEP_X.0 && p.x < STEP_X.1 && p.z < face && p.z > back && p.y > top - 0.3
}

/// Whether `p` is in Deck 6's yard.
pub fn in_deck6(p: Vec3) -> bool {
    p.x > EX - 50.0
}

/// The three steps' rock: sandstone, paler the higher it is.
const YARD_ROCK: [[u8; 3]; 3] = [[172, 132, 96], [186, 148, 110], [198, 164, 126]];
/// The yard's cut walls: grey, darker than the rock stood in it.
const YARD_CUT: [u8; 3] = [98, 102, 106];

/// The yard's pieces: its ground and walls, the three steps, the holds
/// up the first, the gun's stand, the plates.
fn yard(out: &mut Vec<Piece>) {
    let (lo, hi) = YARD;
    out.push(slab(
        Vec3::new(lo.x, -0.4, lo.y),
        Vec3::new(hi.x, 0.0, hi.y),
        Surface::Floor,
        CONCRETE,
    ));
    for (a, b) in [
        (
            Vec2::new(lo.x - 1.0, lo.y - 1.0),
            Vec2::new(hi.x + 1.0, lo.y),
        ),
        (
            Vec2::new(lo.x - 1.0, hi.y),
            Vec2::new(hi.x + 1.0, hi.y + 1.0),
        ),
        (Vec2::new(lo.x - 1.0, lo.y), Vec2::new(lo.x, hi.y)),
        (Vec2::new(hi.x, lo.y), Vec2::new(hi.x + 1.0, hi.y)),
    ] {
        out.push(slab(
            Vec3::new(a.x, -0.4, a.y),
            Vec3::new(b.x, YARD_WALL, b.y),
            Surface::Wall,
            YARD_CUT,
        ));
    }
    for (k, (face, back, top)) in STEPS.into_iter().enumerate() {
        out.push(slab(
            Vec3::new(STEP_X.0, 0.0, back),
            Vec3::new(STEP_X.1, top - 0.1, face),
            Surface::Wall,
            YARD_ROCK[k],
        ));
        out.push(slab(
            Vec3::new(STEP_X.0, top - 0.1, back),
            Vec3::new(STEP_X.1, top, face),
            Surface::Floor,
            STONE,
        ));
    }
    for k in 0..HOLDS {
        out.push(block(hold(k), HOLD_HALF, Surface::Wood, [236, 190, 60]));
    }
    out.push(block(
        GUN_STAND + Vec3::Y * GUN_STAND_HALF.y,
        GUN_STAND_HALF,
        Surface::Metal,
        STEEL,
    ));
    for a in yard_anchors() {
        let h = vp_sim::room::ANCHOR_HALF;
        out.push(block(
            a.plate - a.normal * 0.02,
            Vec3::new(h, h, 0.02),
            Surface::Anchor,
            [236, 120, 40],
        ));
    }
}

/// The range's own pieces: its ground and the rock about it, the gate's
/// frame, the bench, the ledge and the bell's rock.
fn range(out: &mut Vec<Piece>) {
    let (lo, hi) = RANGE;
    out.push(slab(
        Vec3::new(lo.x, -0.4, lo.y),
        Vec3::new(hi.x, 0.0, hi.y),
        Surface::Floor,
        MEADOW,
    ));
    // The rim: rock the trail never needs, all round.
    let rim = 6.0;
    for (a, b) in [
        (
            Vec2::new(lo.x - 2.0, lo.y - 2.0),
            Vec2::new(hi.x + 2.0, lo.y),
        ),
        (
            Vec2::new(lo.x - 2.0, hi.y),
            Vec2::new(hi.x + 2.0, hi.y + 2.0),
        ),
        (Vec2::new(lo.x - 2.0, lo.y), Vec2::new(lo.x, hi.y)),
        (Vec2::new(hi.x, lo.y), Vec2::new(hi.x + 2.0, hi.y)),
    ] {
        out.push(slab(
            Vec3::new(a.x, -0.4, a.y),
            Vec3::new(b.x, rim, b.y),
            Surface::Wall,
            CRAG,
        ));
    }
    // The gate: two posts and a lintel round the arch's opening.
    let (z0, z1) = (ARCH_Z.0 + PZ, ARCH_Z.1 + PZ);
    let post = 0.16;
    for (a, b) in [(z0 - post, z0), (z1, z1 + post)] {
        out.push(slab(
            Vec3::new(GATE_X - 0.5 * WALL, 0.0, a),
            Vec3::new(GATE_X + 0.5 * WALL, ARCH_TOP + post, b),
            Surface::Wall,
            HULL,
        ));
    }
    out.push(slab(
        Vec3::new(GATE_X - 0.5 * WALL, ARCH_TOP, z0),
        Vec3::new(GATE_X + 0.5 * WALL, ARCH_TOP + post, z1),
        Surface::Wall,
        HULL,
    ));
    out.push(block(BENCH, BENCH_HALF, Surface::Wood, TIMBER));
    out.push(block(LEDGE, LEDGE_HALF, Surface::Wall, CRAG));
    out.push(block(BELL_ROCK, BELL_ROCK_HALF, Surface::Wall, CRAG));
    // The bell's frame: two posts and a beam over the rock.
    let top = BELL_ROCK.y + BELL_ROCK_HALF.y;
    for dx in [-0.85, 0.85] {
        out.push(slab(
            Vec3::new(BELL.x + dx - 0.08, top, BELL.z - 0.08),
            Vec3::new(
                BELL.x + dx + 0.08,
                BELL.y + BELL_HALF.y + 0.35,
                BELL.z + 0.08,
            ),
            Surface::Wood,
            DARK_TIMBER,
        ));
    }
    out.push(slab(
        Vec3::new(BELL.x - 1.0, BELL.y + BELL_HALF.y + 0.2, BELL.z - 0.1),
        Vec3::new(BELL.x + 1.0, BELL.y + BELL_HALF.y + 0.38, BELL.z + 0.1),
        Surface::Wood,
        DARK_TIMBER,
    ));
}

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

/// The old boom downstream: a line of posts across the river, at this
/// z. Scenery now, as the river is.
pub const BOOM_Z: f32 = 10.6;

const SLATE: [u8; 3] = [38, 42, 52];
const HULL: [u8; 3] = [30, 33, 41];
const CONCRETE: [u8; 3] = [126, 124, 118];
const TIMBER: [u8; 3] = [122, 84, 52];
const DARK_TIMBER: [u8; 3] = [84, 58, 38];
const STEEL: [u8; 3] = [118, 124, 132];
const GRASS: [u8; 3] = [74, 112, 62];
const BED: [u8; 3] = [58, 62, 52];
const JUNGLE: [u8; 3] = [38, 74, 44];
const MEADOW: [u8; 3] = [104, 146, 72];
const CRAG: [u8; 3] = [128, 122, 112];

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

/// Deck 7: floor, ceiling, four walls (the east one with its arch).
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
    /// Deck 7's program, the range: drawn only while it runs, by the
    /// client's own meshes.
    Range,
    /// Deck 5, the tentacle deck: drawn only to whoever is in it, by the
    /// client's own meshes.
    Deck5,
    /// The hillside below the rim: drawn by the client as the land it is
    /// (`hd_quest::works`), not as this slab.
    Hill,
    /// Deck 6's yard: drawn only to whoever is in it.
    Deck6,
}

/// Every fixed piece of the level and what it is: the complete collision
/// set, tagged for drawing. Deck 7's own door, the gate's and the
/// shuttle's hatch are not here: they move, so they are props
/// ([`Props::door`], [`Props::gate`], [`Props::hatch`]).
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
    cafeteria(&mut out);
    let mut program = Vec::new();
    range(&mut program);
    out.extend(program.into_iter().map(|p| (p, Part::Range)));
    let mut five = Vec::new();
    deck5(&mut five);
    out.extend(five.into_iter().map(|p| (p, Part::Deck5)));
    let mut six = Vec::new();
    yard(&mut six);
    out.extend(six.into_iter().map(|p| (p, Part::Deck6)));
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

/// Lunch: what there is, scooped up by the handful. All of it vegan,
/// which nobody mentions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Food {
    Chickpeas,
    Tofu,
    Carrots,
    Potatoes,
    Salad,
}

/// How many foods there are.
pub const FOODS: usize = 5;

impl Food {
    pub const ALL: [Food; FOODS] = [
        Food::Chickpeas,
        Food::Tofu,
        Food::Carrots,
        Food::Potatoes,
        Food::Salad,
    ];

    /// What the cook and the day's card call it.
    pub const fn name(self) -> &'static str {
        match self {
            Food::Chickpeas => "chickpeas",
            Food::Tofu => "tofu",
            Food::Carrots => "carrots",
            Food::Potatoes => "potatoes",
            Food::Salad => "salad",
        }
    }

    /// What one bit of it is, as a prop: a chickpea, a cube of tofu, a
    /// round of carrot, half a fingerling potato (its cut face down), a
    /// leaf. A little bigger than life, to be seen in a headset.
    pub const fn bit(self) -> PropKind {
        match self {
            Food::Chickpeas => PropKind::Pebble(Vec3::new(0.011, 0.010, 0.011)),
            Food::Tofu => PropKind::Block(Vec3::splat(0.014)),
            Food::Carrots => PropKind::Rod {
                radius: 0.014,
                half: 0.005,
            },
            Food::Potatoes => PropKind::Dome(Vec3::new(0.016, 0.013, 0.032)),
            // A leaf: round-edged and a little curled.
            Food::Salad => PropKind::Dome(Vec3::new(0.03, 0.006, 0.024)),
        }
    }

    pub const fn color(self) -> [u8; 3] {
        match self {
            Food::Chickpeas => [222, 184, 108],
            Food::Tofu => [238, 226, 190],
            Food::Carrots => [236, 118, 28],
            Food::Potatoes => [212, 170, 92],
            Food::Salad => [96, 170, 70],
        }
    }

    /// Bit `n`'s colour: each a little different, as food is; a leaf now
    /// and then is red.
    pub fn shade(self, n: usize) -> [u8; 3] {
        let k = 0.86 + 0.2 * ((n as f32 * 0.618_034).fract());
        let c = match self {
            Food::Salad if n % 5 == 3 => [150, 44, 82],
            Food::Salad if n % 3 == 1 => [150, 196, 92],
            f => f.color(),
        };
        c.map(|v| (v as f32 * k).min(255.0) as u8)
    }

    pub fn index(self) -> usize {
        Food::ALL.iter().position(|&f| f == self).unwrap_or(0)
    }
}

/// How many bits of each food there are in all, and how many a pan is
/// kept filled with.
pub const BITS: usize = 36;
pub const PAN_FILL: usize = 22;

/// Where in food `f`'s pan its bit `n` goes, `up` over the heap: in a
/// heap in the middle of the pan, the later ones higher.
pub fn in_pan(f: Food, n: usize, up: f32) -> Vec3 {
    let a = 2.399 * n as f32;
    let r = ((n % 11) as f32 + 0.5) / 11.0;
    let c = pan_spot(f);
    Vec3::new(
        c.x + 0.55 * PAN_HALF.x * r.sqrt() * a.cos(),
        COUNTER_TOP + 0.02 + 0.025 * (n / 11) as f32 + up,
        c.z + 0.55 * PAN_HALF.y * r.sqrt() * a.sin(),
    )
}

/// Whether `p` is in food `f`'s pan (over its floor, under its rim and a
/// little more).
pub fn in_pan_of(f: Food, p: Vec3) -> bool {
    let c = pan_spot(f);
    (p.x - c.x).abs() < PAN_HALF.x
        && (p.z - c.z).abs() < PAN_HALF.y
        && p.y > COUNTER_TOP - 0.01
        && p.y < COUNTER_TOP + PAN_RIM + 0.03
}

/// Which of the level's props is which, by its index in the simulation.
#[derive(Clone, Debug, PartialEq)]
pub struct Props {
    pub bow: usize,
    pub arrows: Vec<usize>,
    pub rope_arrows: Vec<usize>,
    /// The first lesson's three.
    pub balloons: [usize; 3],
    /// The meadow's, on the wind.
    pub drifters: [usize; DRIFTERS],
    /// The supply case on the ledge.
    pub case: usize,
    /// The paper birds the case lets out (balloons to the simulation:
    /// one arrow pops them).
    pub birds: [usize; BIRDS],
    /// The bell on the ridge.
    pub bell: usize,
    /// The gate's door in the program: shut behind the player.
    pub gate: usize,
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
    /// The cafeteria's tray, on the rail at the counter's end.
    pub tray: usize,
    /// Each food's bits ([`Food::ALL`]'s order): some in its pan, the
    /// rest out of sight until the pan wants filling.
    pub bits: [[usize; BITS]; FOODS],
    /// Deck 6's line gun (the playground's harpoon), on its stand.
    pub gun: usize,
}

impl Props {
    /// Which food prop `i` is a bit of.
    pub fn food(&self, i: usize) -> Option<Food> {
        Food::ALL
            .into_iter()
            .find(|f| self.bits[f.index()].contains(&i))
    }

    /// Whether prop `i` is a paper bird.
    pub fn bird(&self, i: usize) -> bool {
        self.birds.contains(&i)
    }
}

/// How many arrows and rope arrows the quiver holds.
pub const ARROWS: usize = 10;
pub const ROPE_ARROWS: usize = 6;

/// The level's props where they start, and which is which. What the deck
/// makes later (the balloons, the case, the birds) starts out of sight.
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
    let drift_colors = [
        [240, 120, 160],
        [120, 210, 140],
        [250, 150, 60],
        [150, 130, 240],
    ];
    let drifters = std::array::from_fn(|k| {
        put(
            PropKind::Model(Model::Balloon),
            Vec3::new(DRIFT_X.0, DRIFT_Y.0, DRIFT_Z),
            Quat::IDENTITY,
            true,
            DECK,
            drift_colors[k % drift_colors.len()],
        )
    });
    let case = put(
        PropKind::Block(Vec3::splat(CASE_HALF)),
        CASE_SPOT,
        Quat::IDENTITY,
        true,
        DECK,
        [222, 150, 60],
    );
    let birds = std::array::from_fn(|_| {
        put(
            PropKind::Model(Model::Balloon),
            BIRDS_AROUND + Vec3::Y * BIRDS_Y.0,
            Quat::IDENTITY,
            true,
            DECK,
            [244, 242, 232],
        )
    });
    let bell = put(
        PropKind::Block(BELL_HALF),
        BELL,
        Quat::IDENTITY,
        true,
        DECK,
        [196, 152, 64],
    );
    let gate_open = gate_pose(1.0);
    let gate = put(
        PropKind::Block(DOOR_HALF),
        gate_open.position,
        gate_open.rotation,
        false,
        DECK,
        [58, 66, 82],
    );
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
    let tray = put(
        PropKind::Model(Model::Tray),
        TRAY_SPOT,
        Quat::IDENTITY,
        false,
        PAVILION,
        [92, 132, 148],
    );
    let bits = Food::ALL.map(|f| {
        std::array::from_fn(|n| {
            let tilt = if f == Food::Salad {
                Quat::from_rotation_x(0.3 * ((n % 3) as f32 - 1.0))
            } else {
                Quat::IDENTITY
            };
            put(
                f.bit(),
                in_pan(f, n, 0.0),
                Quat::from_rotation_y(2.399 * n as f32) * tilt,
                n >= PAN_FILL,
                PAVILION,
                f.shade(n),
            )
        })
    });
    let gun = put(
        PropKind::Model(Model::Harpoon),
        gun_spot(),
        Quat::IDENTITY,
        false,
        YARD_PROPS,
        [226, 120, 40],
    );
    (
        out,
        Props {
            gun,
            bow,
            arrows,
            rope_arrows,
            balloons,
            drifters,
            case,
            birds,
            bell,
            gate,
            pen,
            watch,
            door,
            hatch,
            tray,
            bits,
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
            anchors: yard_anchors().to_vec(),
        },
        ids,
    )
}

/// Whether `p` is inside Deck 7's room: within its walls and west of the
/// threshold.
pub fn in_deck(p: Vec3) -> bool {
    let (c, h) = (DECK_CENTER, DECK_HALF);
    p.x < THRESHOLD_X
        && p.x > c.x - h.x - WALL
        && (p.z - c.y).abs() < h.y + WALL
        && p.y > -0.5
        && p.y < DECK_HEIGHT + 0.2
}

/// Whether `p` has just come through the room's arch, from the
/// concourse: inside the threshold, within the arch.
pub fn through_arch(p: Vec3) -> bool {
    in_deck(p) && p.x > THRESHOLD_X - 1.0 && p.z > ARCH_Z.0 - 0.2 && p.z < ARCH_Z.1 + 0.2
}

/// Whether `p` is under the concourse's roof.
pub fn under_roof(p: Vec3) -> bool {
    let (lo, hi) = CONCOURSE;
    p.y < ROOF_Y && p.x > lo.x && p.x < hi.x + 0.6 && p.z > lo.y - 0.4 && p.z < hi.y + 0.4
}

/// The gate's door in the program at `open` (0 shut, 1 open): as Deck
/// 7's own door, held where the program is.
pub fn gate_pose(open: f32) -> Pose {
    let d = door_pose(open);
    Pose::new(d.position + PROGRAM, d.rotation)
}

// ---------------------------------------------------------------------
// Level 1, arrival: the landing pad and its shuttle, the path, the
// atrium with its sign-in desk. All of it is north of the deck (smaller
// z), on ground the first chapter never used.
// ---------------------------------------------------------------------

/// The whole of the land the simulation holds, from corner to corner
/// (x, z): ground, river and far bank reach this far, so that nothing ends
/// in view from the pad or the path. The client fogs the distance; from
/// the shuttle on its way down the edges are 50 m and more off. West of
/// [`RIM_X`] it is the hillside, which nobody stands on.
pub const LAND: (Vec2, Vec2) = (Vec2::new(-104.0, -150.0), Vec2::new(80.0, 16.0));

/// The rim: the pavilion stands on a shelf above a valley, and west of
/// this line the ground falls away to the Works, the levels of the
/// Institute that are built down the hill and into it, and the yards on
/// the valley's floor ([`VALLEY_Y`], reached [`SLOPE_RUN`] m out).
pub const RIM_X: f32 = -16.0;
pub const VALLEY_Y: f32 = -48.0;
pub const SLOPE_RUN: f32 = 88.0;
/// How far back from the rim the ground stays level, m.
pub const RIM_LIP: f32 = 2.0;

/// How high the land is at `x`, the same all along the rim: level on the
/// shelf, then over the lip a slope that is steepest at the top (some 45
/// degrees: from the rim one looks down it) and eases onto the valley's
/// floor.
pub fn hill_y(x: f32) -> f32 {
    let t = ((RIM_X - RIM_LIP - x) / (SLOPE_RUN - RIM_LIP)).clamp(0.0, 1.0);
    GROUND_Y + (VALLEY_Y - GROUND_Y) * (1.0 - (1.0 - t).powf(1.7))
}

/// The overlook: a paved deck west of the pad that runs out from the rim
/// over the roof of the first level below, to its edge (from the rim
/// itself a hill this steep hides all that is on it), with a glass rail
/// on the valley's side and at its ends, and the path to it from the
/// pad. Nothing asks anyone to go there.
pub const OVERLOOK_OUT: f32 = 12.4;
pub const OVERLOOK: (Vec2, Vec2) = (
    Vec2::new(RIM_X - OVERLOOK_OUT, -39.0),
    Vec2::new(-11.5, -29.0),
);
pub const OVERLOOK_PATH: (Vec2, Vec2) = (Vec2::new(-11.5, -35.2), Vec2::new(-2.0, -32.8));
/// The lift house at the rim, south of the overlook: the top of the lift
/// down the hill to the lower levels (its middle on the ground, and half
/// its size). Shut: staff only.
pub const LIFT: Vec3 = Vec3::new(RIM_X + 1.6, 0.0, -26.6);
pub const LIFT_HALF: Vec3 = Vec3::new(1.6, 1.6, 1.4);
/// How high its rail is, and how thick.
pub const RAIL_TOP: f32 = 1.1;
pub const RAIL_THICK: f32 = 0.06;
/// Where to stand at the rail to look down, and the way to face (west).
pub const OVERLOOK_SPOT: Vec3 = Vec3::new(RIM_X - OVERLOOK_OUT + 0.8, 0.0, -34.0);
pub const OVERLOOK_YAW: f32 = -FRAC_PI_2;

/// The landing pad north of the pavilion (x, z), its top level with the
/// path's and the atrium's floor (y = 0).
pub const LANDING: (Vec2, Vec2) = (Vec2::new(-2.0, -40.0), Vec2::new(10.0, -28.0));
/// The path from the pad to the pavilion's glass doors.
pub const PATH: (Vec2, Vec2) = (Vec2::new(2.5, -28.0), Vec2::new(5.5, -21.5));

/// The shuttle where it lands: the middle of its cabin's floor (a step
/// above the pad). The cabin is six-sided, glass from the knee up on
/// every side, flat to the north and to the south (the hatch): half its
/// inside is [`CABIN_HALF`] (x: out to its east and west corners; z: to
/// its flat ends), with its inside height and how thick its hull is.
pub const CABIN: Vec3 = Vec3::new(4.0, 0.25, -34.0);
pub const CABIN_HALF: Vec2 = Vec2::new(2.309_401, 2.0);
pub const CABIN_HEIGHT: f32 = 2.6;
pub const SHUTTLE_WALL: f32 = 0.1;
/// How long each of its six sides is, inside.
pub const CABIN_SIDE: f32 = CABIN_HALF.x;
/// Where the new arrival stands in the cabin, and faces: the hatch (south,
/// the way the shuttle flies in).
pub const CABIN_START: Vec3 = Vec3::new(CABIN.x, CABIN.y, CABIN.z - 0.2);
pub const CABIN_YAW: f32 = PI;
/// The hatch's opening in the south side: half its width, and its height
/// over the cabin's floor.
pub const HATCH_HALF_WIDTH: f32 = 0.6;
pub const HATCH_HEIGHT: f32 = 2.1;
/// The hatch itself, a slab that fills the opening ([`hatch_pose`]): half
/// its width, height and thickness. Most of it is window: in the slab's
/// own frame, the window's middle (x, y) and half its width and height.
pub const HATCH_HALF: Vec3 = Vec3::new(0.59, 1.04, 0.04);
pub const HATCH_WINDOW: (Vec2, Vec2) = (Vec2::new(0.0, 0.14), Vec2::new(0.45, 0.74));
/// How far the hatch swings up about its top edge, radians: just past
/// level, a canopy over the ramp.
pub const HATCH_SWING: f32 = 1.66;
/// The ramp from the hatch down to the pad: how far it runs south and
/// half its width. Its slope is under 12 degrees.
pub const RAMP_RUN: f32 = 1.2;
pub const RAMP_HALF_WIDTH: f32 = 0.7;
/// The glass in each of the cabin's sides: from and to above its floor.
/// Below it is a sill to the knee, above it a rail's depth of hull.
pub const SHUTTLE_WINDOW_Y: (f32, f32) = (0.42, 2.25);

/// The way side `k` of the cabin faces, outward: 0 is the south side
/// (the hatch), then round by the east (1 south-east, 2 north-east, 3
/// north, 4 north-west, 5 south-west).
pub fn cabin_side(k: usize) -> Quat {
    Quat::from_rotation_y(k as f32 * PI / 3.0)
}

/// The middle of the glass in side `k` of the cabin (the south side's is
/// the hatch's own window).
pub fn cabin_window(k: usize) -> Vec3 {
    Vec3::new(
        CABIN.x,
        CABIN.y + 0.5 * (SHUTTLE_WINDOW_Y.0 + SHUTTLE_WINDOW_Y.1),
        CABIN.z,
    ) + cabin_side(k) * Vec3::Z * CABIN_HALF.y
}

/// Whether (x, z) is within the cabin's six sides, `grown` m out from
/// their inside faces.
pub fn in_cabin_plan(x: f32, z: f32, grown: f32) -> bool {
    let d = Vec3::new(x - CABIN.x, 0.0, z - CABIN.z);
    (0..6).all(|k| d.dot(cabin_side(k) * Vec3::Z) < CABIN_HALF.y + grown)
}

/// The descent: where the cabin starts from its landed place (up, and
/// back along its approach from the north), and how long it takes to come
/// down, s.
pub const DESCENT_FROM: Vec3 = Vec3::new(0.0, 40.0, -60.0);
pub const DESCENT_SECS: f32 = 24.0;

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

/// The pavilion's second level: a gallery along the atrium's west side,
/// on the roofs of Decks 5 and 6, glass to the west (the valley and the
/// Works below), with a balcony out over the atrium as far as
/// [`BALCONY_X`] and a stair up to it along the atrium's south wall.
/// Its floor's height, and its west edge.
pub const GALLERY_Y: f32 = 3.8;
pub const GALLERY_X: f32 = ATRIUM.0.x - OTHER_DECK_DEPTH;
pub const BALCONY_X: f32 = -1.6;
/// The stair: how wide it is (out from the south wall), and where its
/// foot is (x). It rises west, to the gallery at the atrium's west wall,
/// at under 28 degrees: a teleport arc lands on it.
pub const STAIR_WIDE: f32 = 1.6;
pub const STAIR_FOOT_X: f32 = 3.4;
/// How high the gallery's and the stair's rails are.
pub const BALUSTRADE: f32 = 1.1;
/// Where to stand on the gallery to look out over the valley, and the
/// way to face (west).
pub const GALLERY_SPOT: Vec3 = Vec3::new(GALLERY_X + 0.9, GALLERY_Y, -13.5);
pub const GALLERY_YAW: f32 = -FRAC_PI_2;

/// Whether `p` is on the gallery or its balcony.
pub fn on_gallery(p: Vec3) -> bool {
    let (a0, a1) = ATRIUM;
    p.y > GALLERY_Y - 0.5
        && p.y < ATRIUM_HEIGHT
        && p.x > GALLERY_X
        && p.x < BALCONY_X
        && p.z > a0.y
        && p.z < a1.y
}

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
    // The ground north of the old ground, and west of it, as far as the
    // rim.
    plain(
        Vec3::new(RIM_X, deep, l0.y),
        Vec3::new(g1.x, GROUND_Y, g0.y),
        Surface::Floor,
        GRASS,
    );
    plain(
        Vec3::new(RIM_X, deep, g0.y),
        Vec3::new(g0.x, GROUND_Y, g1.y),
        Surface::Floor,
        GRASS,
    );
    // The hillside below the rim: tilted slabs along its line from the
    // rim's lip to the valley's floor, and the floor on out, for whatever
    // is thrown or shot over. No landing.
    let mid_z = 0.5 * (l0.y + g1.y);
    let wide = 0.5 * (g1.y - l0.y);
    let outs = [
        0.0,
        RIM_LIP,
        12.0,
        26.0,
        44.0,
        64.0,
        SLOPE_RUN,
        SLOPE_RUN + 80.0,
    ];
    for pair in outs.windows(2) {
        let at = |d: f32| Vec3::new(RIM_X - d, hill_y(RIM_X - d), mid_z);
        let (top, foot) = (at(pair[0]), at(pair[1]));
        let down = foot - top;
        let turn = Quat::from_rotation_z((down.y / down.x).atan());
        out.push((
            Piece {
                center: 0.5 * (top + foot) - turn * Vec3::Y * 0.5,
                half: Vec3::new(0.5 * down.length(), 0.5, wide),
                surface: Surface::Wall,
                color: GRASS,
                turn,
            },
            Part::Hill,
        ));
    }
    let mut plain = |lo: Vec3, hi: Vec3, surface: Surface, color: [u8; 3]| {
        out.push((slab(lo, hi, surface, color), Part::Plain));
    };
    // The overlook at the rim, its path from the pad, and its rail: along
    // the valley's side and across both ends.
    for (lo, hi) in [OVERLOOK, OVERLOOK_PATH] {
        plain(
            Vec3::new(lo.x, -0.1, lo.y),
            Vec3::new(hi.x, 0.0, hi.y),
            Surface::Floor,
            PAVING,
        );
    }
    plain(
        LIFT - Vec3::new(LIFT_HALF.x, 0.1, LIFT_HALF.z),
        LIFT + Vec3::new(LIFT_HALF.x, 2.0 * LIFT_HALF.y, LIFT_HALF.z),
        Surface::Wall,
        PLASTER,
    );
    plain(
        LIFT + Vec3::new(-LIFT_HALF.x - 0.3, 2.0 * LIFT_HALF.y, -LIFT_HALF.z - 0.3),
        LIFT + Vec3::new(
            LIFT_HALF.x + 0.5,
            2.0 * LIFT_HALF.y + 0.15,
            LIFT_HALF.z + 0.3,
        ),
        Surface::Wall,
        CONCRETE,
    );
    let (o0, o1) = OVERLOOK;
    let t = RAIL_THICK;
    let mut panes = Vec::new();
    for (lo, hi) in [
        (Vec2::new(o0.x, o0.y), Vec2::new(o0.x + t, o1.y)),
        (Vec2::new(o0.x, o0.y), Vec2::new(RIM_X, o0.y + t)),
        (Vec2::new(o0.x, o1.y - t), Vec2::new(RIM_X, o1.y)),
    ] {
        plain(
            Vec3::new(lo.x, RAIL_TOP - 0.07, lo.y),
            Vec3::new(hi.x, RAIL_TOP, hi.y),
            Surface::Metal,
            STEEL,
        );
        // Glass under the rail: nothing rolls off, and nobody's arc
        // goes under it.
        panes.push(slab(
            Vec3::new(lo.x + 0.02, 0.0, lo.y + 0.02),
            Vec3::new(hi.x - 0.02, RAIL_TOP - 0.07, hi.y - 0.02),
            Surface::Wall,
            PANE,
        ));
    }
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
    out.extend(panes.into_iter().map(|p| (p, Part::Glass)));
}

/// The shuttle on the pad: a six-sided cabin, glass from the knee up all
/// round, the hatch's opening in its south side and a ramp down from it.
fn shuttle(out: &mut Vec<(Piece, Part)>) {
    let (c, w) = (CABIN, SHUTTLE_WALL);
    let (apothem, side) = (CABIN_HALF.y, CABIN_SIDE);
    let top = CABIN_HEIGHT;
    // A box in side `k`'s own frame: along the side from `u0` to `u1`,
    // above the cabin's floor from `y0` to `y1`, `thick` through.
    let wall = |k: usize, u: (f32, f32), y: (f32, f32), thick: f32, surface, part| {
        let turn = cabin_side(k);
        let mid = Vec3::new(0.5 * (u.0 + u.1), 0.5 * (y.0 + y.1), apothem + 0.5 * w);
        (
            Piece {
                center: c + turn * mid,
                half: Vec3::new(0.5 * (u.1 - u.0), 0.5 * (y.1 - y.0), 0.5 * thick),
                surface,
                color: if part == Part::ShuttleGlass {
                    PANE
                } else {
                    SHUTTLE_HULL
                },
                turn,
            },
            part,
        )
    };
    // The floor and the roof: three boxes each, one across each pair of
    // opposite sides, which together are the six-sided plate.
    let out_to = apothem + w;
    for k in 0..3 {
        let turn = cabin_side(k);
        for (y0, y1, surface) in [
            (0.0, c.y, Surface::Floor),
            (c.y + top, c.y + top + w, Surface::Metal),
        ] {
            out.push((
                Piece {
                    center: Vec3::new(c.x, 0.5 * (y0 + y1), c.z),
                    half: Vec3::new(0.5 * side + 0.577 * w, 0.5 * (y1 - y0), out_to),
                    surface,
                    color: SHUTTLE_HULL,
                    turn,
                },
                Part::Shuttle,
            ));
        }
    }
    // The sides: a sill, glass, and hull over it. The south side has the
    // hatch's opening in its middle.
    let (wy0, wy1) = SHUTTLE_WINDOW_Y;
    let reach = 0.5 * side + 0.577 * w;
    let hx = HATCH_HALF_WIDTH;
    for k in 0..6 {
        let spans: &[(f32, f32)] = if k == 0 {
            &[(-reach, -hx), (hx, reach)]
        } else {
            &[(-reach, reach)]
        };
        for &u in spans {
            out.push(wall(k, u, (0.0, wy0), w, Surface::Metal, Part::Shuttle));
            out.push(wall(k, u, (wy1, top), w, Surface::Metal, Part::Shuttle));
            out.push(wall(
                k,
                u,
                (wy0, wy1),
                w - 0.06,
                Surface::Wall,
                Part::ShuttleGlass,
            ));
        }
    }
    out.push(wall(
        0,
        (-hx, hx),
        (HATCH_HEIGHT, top),
        w,
        Surface::Metal,
        Part::Shuttle,
    ));
    // The ramp: a floor, tilted down to the pad.
    let z1 = c.z + apothem;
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
        Vec3::new(GALLERY_X - g, top, a0.y - g),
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
    // East: glass, floor to roof, but for the cafeteria's doorway.
    let (d0, d1) = CAFE_DOOR_Z;
    for (z0, z1, y0) in [
        (a0.y - g, d0, 0.0),
        (d1, a1.y + g, 0.0),
        (d0, d1, CAFE_DOOR_TOP),
    ] {
        put(
            Vec3::new(a1.x, y0, z0),
            Vec3::new(a1.x + g, top, z1),
            Surface::Wall,
            PANE,
            Part::Glass,
        );
    }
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
    // The gallery on their roofs: its floor, the balcony out over the
    // atrium (short of the stair), glass to the west and the north, a
    // wall to the south.
    let (gx, gy) = (GALLERY_X, GALLERY_Y);
    let stair_z = a1.y - STAIR_WIDE;
    put(
        Vec3::new(gx, OTHER_DECK_HEIGHT, a0.y),
        Vec3::new(a0.x, gy, a1.y),
        Surface::Floor,
        STONE,
        Part::Plain,
    );
    put(
        Vec3::new(a0.x, gy - 0.25, a0.y),
        Vec3::new(BALCONY_X, gy, stair_z),
        Surface::Floor,
        STONE,
        Part::Plain,
    );
    put(
        Vec3::new(gx - g, gy, a0.y - g),
        Vec3::new(gx, top, a1.y),
        Surface::Wall,
        PANE,
        Part::Glass,
    );
    put(
        Vec3::new(gx, gy, a0.y - g),
        Vec3::new(a0.x, top, a0.y),
        Surface::Wall,
        PANE,
        Part::Glass,
    );
    put(
        Vec3::new(gx - g, OTHER_DECK_HEIGHT, a1.y),
        Vec3::new(a0.x - g, top, a1.y + g),
        Surface::Wall,
        PLASTER,
        Part::Plain,
    );
    // The balcony's glass rail, along its edge and back to the wall at
    // the head of the stair.
    put(
        Vec3::new(BALCONY_X - 0.05, gy, a0.y),
        Vec3::new(BALCONY_X, gy + BALUSTRADE, stair_z),
        Surface::Wall,
        PANE,
        Part::Glass,
    );
    put(
        Vec3::new(a0.x, gy, stair_z),
        Vec3::new(BALCONY_X, gy + BALUSTRADE, stair_z + 0.05),
        Surface::Wall,
        PANE,
        Part::Glass,
    );
    // Two benches at the west glass.
    for z in [-17.4, -9.6] {
        put(
            Vec3::new(gx + 1.5, gy, z - 0.9),
            Vec3::new(gx + 2.0, gy + 0.44, z + 0.9),
            Surface::Wood,
            TIMBER,
            Part::Plain,
        );
    }
    // The stair: to the simulation a ramp, from its foot up west to the
    // gallery, and a rail along its open side.
    let (foot, head) = (
        Vec3::new(STAIR_FOOT_X, 0.0, a1.y - 0.5 * STAIR_WIDE),
        Vec3::new(a0.x, gy, a1.y - 0.5 * STAIR_WIDE),
    );
    let rise = head - foot;
    let turn = Quat::from_rotation_z(-(rise.y / -rise.x).atan());
    let thick = 0.08;
    out.push((
        Piece {
            center: 0.5 * (foot + head) - turn * Vec3::Y * thick,
            half: Vec3::new(0.5 * rise.length(), thick, 0.5 * STAIR_WIDE),
            surface: Surface::Floor,
            color: STONE,
            turn,
        },
        Part::Plain,
    ));
    out.push((
        Piece {
            center: 0.5 * (foot + head) + Vec3::new(0.0, BALUSTRADE, -0.5 * STAIR_WIDE),
            half: Vec3::new(0.5 * rise.length(), 0.03, 0.03),
            surface: Surface::Metal,
            color: STEEL,
            turn,
        },
        Part::Plain,
    ));
    let mut put = |lo: Vec3, hi: Vec3, surface: Surface, color: [u8; 3], part: Part| {
        out.push((slab(lo, hi, surface, color), part));
    };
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

// ---------------------------------------------------------------------
// The cafeteria: a wing off the atrium's east side, glass onto the river.
// A counter along its north wall with four pans of food and a rail for
// the tray before it, the cook behind; tables by the window.
// ---------------------------------------------------------------------

/// The cafeteria (x, z) and how high its roof is. Its west side is the
/// atrium's glass, with a doorway in it.
pub const CAFE: (Vec2, Vec2) = (Vec2::new(12.12, -21.5), Vec2::new(16.95, -8.0));
pub const CAFE_HEIGHT: f32 = 3.6;
pub const CAFE_DOOR_Z: (f32, f32) = (-16.2, -13.8);
pub const CAFE_DOOR_TOP: f32 = 2.6;

/// The serving counter: its middle, half its size, its top.
pub const COUNTER: Vec3 = Vec3::new(14.7, 0.45, -19.9);
pub const COUNTER_HALF: Vec3 = Vec3::new(2.1, 0.45, 0.3);
pub const COUNTER_TOP: f32 = 0.9;
/// The rail the tray slides along, in front of the counter: corner to
/// corner.
pub const RAIL: (Vec3, Vec3) = (Vec3::new(12.6, 0.78, -19.6), Vec3::new(16.8, 0.82, -19.25));
/// The tray (the playground's, with a rim): half its size, and where it
/// waits, at the rail's west end.
pub const TRAY_HALF: Vec3 = vp_sim::model::TRAY_HALF;
pub const TRAY_SPOT: Vec3 = Vec3::new(12.95, 0.82 + vp_sim::model::TRAY_PLATE + 0.002, -19.42);
/// The pans along the counter, a food each ([`Food::ALL`]'s order):
/// their middles on the counter's top, and half their size inside.
pub const PANS_X: [f32; FOODS] = [13.12, 13.94, 14.76, 15.58, 16.4];
pub const PAN_Z: f32 = -19.92;
pub const PAN_HALF: Vec2 = Vec2::new(0.2, 0.17);
pub const PAN_RIM: f32 = 0.05;
/// The cook, behind the counter, facing the room (south).
pub const COOK: Vec3 = Vec3::new(14.7, 0.0, -20.85);
pub const COOK_YAW: f32 = PI;
/// Where to stand to fill a tray, facing the counter.
pub const SERVE_SPOT: Vec3 = Vec3::new(14.7, 0.0, -18.6);
pub const SERVE_YAW: f32 = 0.0;
/// The tables by the window: the middle of each one's foot, half its
/// size, its top; and the seat before each (a stool on its west side,
/// facing the window).
pub const TABLES: [Vec3; 2] = [Vec3::new(15.95, 0.0, -15.2), Vec3::new(15.95, 0.0, -11.2)];
pub const TABLE_HALF: Vec3 = Vec3::new(0.45, 0.37, 0.75);
pub const TABLE_TOP: f32 = 0.74;
pub const SEAT_OUT: f32 = 0.95;
pub const SEAT_YAW: f32 = FRAC_PI_2;

/// The middle of a food's pan, a little over its floor.
pub fn pan_spot(f: Food) -> Vec3 {
    Vec3::new(PANS_X[f.index()], COUNTER_TOP + 0.02, PAN_Z)
}

/// The seat at table `k`: where to stand (or sit) to eat at it.
pub fn seat(k: usize) -> Vec3 {
    let t = TABLES[k];
    Vec3::new(t.x - SEAT_OUT, 0.0, t.z)
}

/// Whether `p` is in the cafeteria.
pub fn in_cafe(p: Vec3) -> bool {
    let (lo, hi) = CAFE;
    p.x > lo.x && p.x < hi.x && p.z > lo.y && p.z < hi.y && p.y > -0.5 && p.y < CAFE_HEIGHT
}

const COUNTER_STEEL: [u8; 3] = [168, 172, 176];
const TILE: [u8; 3] = [214, 206, 188];
const TABLE_WOOD: [u8; 3] = [176, 132, 86];

/// The cafeteria: floor, roof, its north and south walls, the glass on
/// the river side, the counter and its pans and rail, the tables.
fn cafeteria(out: &mut Vec<(Piece, Part)>) {
    let (c0, c1) = CAFE;
    let (top, g) = (CAFE_HEIGHT, GLASS_THICK);
    let mut put = |lo: Vec3, hi: Vec3, surface: Surface, color: [u8; 3], part: Part| {
        out.push((slab(lo, hi, surface, color), part));
    };
    put(
        Vec3::new(c0.x, -0.1, c0.y),
        Vec3::new(c1.x, 0.0, c1.y),
        Surface::Floor,
        TILE,
        Part::Plain,
    );
    put(
        Vec3::new(c0.x, top, c0.y - g),
        Vec3::new(c1.x + g, top + 0.2, c1.y + g),
        Surface::Wall,
        CONCRETE,
        Part::Plain,
    );
    for (z0, z1) in [(c0.y - 0.15, c0.y), (c1.y, c1.y + 0.15)] {
        put(
            Vec3::new(c0.x, 0.0, z0),
            Vec3::new(c1.x + g, top, z1),
            Surface::Wall,
            PLASTER,
            Part::Plain,
        );
    }
    put(
        Vec3::new(c1.x, 0.0, c0.y),
        Vec3::new(c1.x + g, top, c1.y),
        Surface::Wall,
        PANE,
        Part::Glass,
    );
    // The counter's two ends, closed to the walls: behind it is the
    // cook's.
    put(
        Vec3::new(c0.x, 0.0, COUNTER.z - COUNTER_HALF.z),
        Vec3::new(
            COUNTER.x - COUNTER_HALF.x,
            COUNTER_TOP,
            COUNTER.z + COUNTER_HALF.z,
        ),
        Surface::Metal,
        COUNTER_STEEL,
        Part::Plain,
    );
    put(
        Vec3::new(COUNTER.x + COUNTER_HALF.x, 0.0, COUNTER.z - COUNTER_HALF.z),
        Vec3::new(c1.x, COUNTER_TOP, COUNTER.z + COUNTER_HALF.z),
        Surface::Metal,
        COUNTER_STEEL,
        Part::Plain,
    );
    put(
        COUNTER - COUNTER_HALF,
        COUNTER + COUNTER_HALF,
        Surface::Metal,
        COUNTER_STEEL,
        Part::Plain,
    );
    put(RAIL.0, RAIL.1, Surface::Metal, COUNTER_STEEL, Part::Plain);
    // The pans' rims, so that a handful stays in its pan.
    let rim = 0.008;
    for x in PANS_X {
        let (lo, hi) = (
            Vec3::new(x - PAN_HALF.x, COUNTER_TOP, PAN_Z - PAN_HALF.y),
            Vec3::new(x + PAN_HALF.x, COUNTER_TOP + PAN_RIM, PAN_Z + PAN_HALF.y),
        );
        for (a, b) in [
            (lo, Vec3::new(hi.x, hi.y, lo.z + rim)),
            (Vec3::new(lo.x, lo.y, hi.z - rim), hi),
            (lo, Vec3::new(lo.x + rim, hi.y, hi.z)),
            (Vec3::new(hi.x - rim, lo.y, lo.z), hi),
        ] {
            put(a, b, Surface::Metal, COUNTER_STEEL, Part::Plain);
        }
    }
    for t in TABLES {
        put(
            Vec3::new(t.x - TABLE_HALF.x, TABLE_TOP - 0.04, t.z - TABLE_HALF.z),
            Vec3::new(t.x + TABLE_HALF.x, TABLE_TOP, t.z + TABLE_HALF.z),
            Surface::Wood,
            TABLE_WOOD,
            Part::Plain,
        );
        put(
            Vec3::new(t.x - 0.06, 0.0, t.z - 0.06),
            Vec3::new(t.x + 0.06, TABLE_TOP - 0.04, t.z + 0.06),
            Surface::Metal,
            COUNTER_STEEL,
            Part::Plain,
        );
    }
}

/// Whether `p` is inside the atrium.
pub fn in_atrium(p: Vec3) -> bool {
    let (a0, a1) = ATRIUM;
    on_gallery(p)
        || (p.x > a0.x
            && p.x < a1.x
            && p.z > a0.y
            && p.z < a1.y
            && p.y > -0.5
            && p.y < ATRIUM_HEIGHT)
}

/// Whether `p` is inside the shuttle (its cabin and the thickness of its
/// hull) where it stands on the pad.
pub fn in_cabin(p: Vec3) -> bool {
    in_cabin_plan(p.x, p.z, SHUTTLE_WALL)
        && p.y > 0.0
        && p.y < CABIN.y + CABIN_HEIGHT + SHUTTLE_WALL
}

/// How high the floor or the ground is at (x, z), for whoever walks
/// there: the paved floors are at 0, the grass a little lower.
pub fn floor_y(x: f32, z: f32) -> f32 {
    let within = |(lo, hi): (Vec2, Vec2)| x >= lo.x && x <= hi.x && z >= lo.y && z <= hi.y;
    let deck = (
        DECK_CENTER - DECK_HALF - Vec2::splat(WALL),
        DECK_CENTER + DECK_HALF + Vec2::splat(WALL),
    );
    if x > GALLERY_X && x < ATRIUM.0.x && z > ATRIUM.0.y && z < ATRIUM.1.y {
        GALLERY_Y
    } else if in_cabin_plan(x, z, 0.0) {
        CABIN.y
    } else if within(OVERLOOK) {
        0.0
    } else if x < RIM_X {
        hill_y(x)
    } else if within(LANDING)
        || within(OVERLOOK_PATH)
        || within(PATH)
        || within(ATRIUM)
        || within(CONCOURSE)
        || within(CAFE)
        || within(deck)
        || within(YARD)
        || within(RANGE)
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
