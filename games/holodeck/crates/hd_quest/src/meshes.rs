//! What this game draws beyond the playground's props and hands: the
//! level with its jungle, the deck's grid of light, the threshold, the
//! water, the guide's projection; and Level 1's: the pavilion's glass,
//! the shuttle and its hatch, the crowd, the clerk and the cook, the
//! desk's sheet, the watch and its arrow, the cafeteria's signs, and the
//! range Deck 7's program is, with its bell and its paper birds.
//!
//! The level's fixed pieces are three meshes: [`statics`] (the world),
//! [`deck_shell`] (Deck 7's room) and [`range`] (the program, a
//! kilometre south of it all: `level::PROGRAM`).

use glam::{Mat4, Quat, Vec2, Vec3};
use hd_sim::ClerkView;
use hd_sim::level::Food;
use hd_sim::level::{self, *};
use hd_sim::people::{Person, PersonKind};
use vp_quest::mesh::{Look, Mesh, Vertex, pieces_mesh};
use vp_quest::text::build_text_mesh;
use vp_sim::room::{Piece, Surface};

const LEAF: [[u8; 3]; 3] = [[44, 96, 52], [58, 118, 60], [36, 82, 58]];
const BARK: [u8; 3] = [92, 68, 46];
const FERN: [u8; 3] = [66, 128, 64];
const ROCK: [u8; 3] = [104, 106, 100];
const GRASS: [u8; 3] = [74, 112, 62];
const BED: [u8; 3] = [58, 62, 52];
/// The bank across the meadow from the concourse, where the river is
/// first seen close: the trees about it have boughs.
const BANK: Vec2 = Vec2::new(16.8, 2.5);
/// The hut's lantern.
const LAMP: [u8; 3] = [255, 190, 96];
/// The deck's light: its grid, its threshold, its guide.
pub const DECK_LIGHT: [u8; 3] = [90, 225, 235];

/// A number in 0..1 from two whole numbers: the same jungle every run.
fn hash(x: i32, z: i32, k: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1)
        ^ (z as u32).wrapping_mul(0x85EB_CA6B)
        ^ k.wrapping_mul(0xC2B2_AE35);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h & 0xFFFF) as f32 / 65535.0
}

fn at(m: Mesh, p: Vec3) -> Mesh {
    m.transformed(Mat4::from_translation(p))
}

fn shaped(m: Mesh, scale: Vec3, p: Vec3) -> Mesh {
    m.transformed(Mat4::from_translation(p) * Mat4::from_scale(scale))
}

/// `m` as leaves and branches that sway (`Look::Leaf`): how far each
/// vertex goes at a full gust, m, is `weight` of where it is.
fn swaying(mut m: Mesh, weight: impl Fn(Vec3) -> f32) -> Mesh {
    for v in &mut m.vertices {
        let n = Vec3::from(v.normal).normalize_or(Vec3::Y);
        let k = weight(Vec3::from(v.pos)).clamp(0.0, 3.0);
        v.normal = (n * (1.0 + k)).to_array();
        v.color[3] = Look::Leaf as u8;
    }
    m
}

/// A limb from `a` to `b`, `r` thick at `a` and a third of that at `b`.
fn limb(a: Vec3, b: Vec3, r: f32) -> Mesh {
    let along = b - a;
    let turn = Quat::from_rotation_arc(Vec3::Y, along.normalize_or(Vec3::Y));
    let mut m = Mesh::tube(1.0, 0.0, 1.0, 5);
    for v in &mut m.vertices {
        let taper = r * (1.0 - 0.67 * v.pos[1]);
        v.pos = [
            v.pos[0] * taper,
            v.pos[1] * along.length(),
            v.pos[2] * taper,
        ];
    }
    m.transformed(Mat4::from_rotation_translation(turn, a))
        .painted(BARK, Look::Wood)
}

/// A tree standing at `base`, `height` tall, its crown `crown` across:
/// a trunk, and (`limbs` of them) boughs that each carry their own leaves
/// and sway in their own time. A far tree has none: a trunk and a crown.
fn tree(base: Vec3, height: f32, crown: f32, k: usize, limbs: usize) -> Mesh {
    let mut m = Mesh::default();
    let trunk = 0.07 + 0.035 * height;
    let top = base + Vec3::Y * height * 0.86;
    m.append(&at(
        Mesh::tube(trunk, -0.3, height * 0.55, 6).painted(BARK, Look::Wood),
        base,
    ));
    let mut green = Mesh::default();
    green.append(&limb(base + Vec3::Y * height * 0.5, top, trunk));
    let leaf = LEAF[k % 3];
    green.append(&shaped(
        Mesh::sphere(1.0, if limbs > 1 { 4 } else { 3 }, 6).painted(leaf, Look::Plain),
        Vec3::new(crown * 0.8, crown * 0.55, crown * 0.8),
        base + Vec3::Y * height,
    ));
    for i in 0..limbs.max(1) {
        let turn = k as f32 * 2.4 + i as f32 * (std::f32::consts::TAU / limbs.max(1) as f32);
        let out = Quat::from_rotation_y(turn) * Vec3::X;
        let from = base + Vec3::Y * height * (0.5 + 0.09 * i as f32);
        let reach = crown * (0.75 + 0.25 * hash(k as i32, i as i32, 11));
        let tip = from + out * reach + Vec3::Y * (0.14 + 0.1 * i as f32) * height;
        if limbs > 0 {
            green.append(&limb(from, tip, trunk * 0.5));
        }
        let size = crown * (0.52 + 0.14 * hash(k as i32, i as i32, 12));
        green.append(&shaped(
            Mesh::sphere(1.0, 3, 5).painted(LEAF[(k + 1 + i) % 3], Look::Plain),
            Vec3::new(size, size * 0.6, size),
            tip + Vec3::Y * size * 0.2,
        ));
    }
    // Stiff at the trunk, loose at the tips and the top.
    let axis = base;
    m.append(&swaying(green, |p| {
        let up = ((p.y - axis.y) / height - 0.45).max(0.0);
        let out = Vec2::new(p.x - axis.x, p.z - axis.z).length() / crown.max(0.1);
        0.9 * up * up + 0.22 * up * out
    }));
    m
}

/// Weather wrapped round the eye (`Look::Rain`, `Look::Mote`): `count`
/// particles scattered through the shader's box, each a thin quad `w` wide
/// and `h` tall (a mote is two, crossed).
fn weather(count: i32, w: f32, h: f32, color: [u8; 3], look: Look, seed: u32) -> Mesh {
    let quarters: &[f32] = if look == Look::Rain {
        &[0.0]
    } else {
        &[0.0, std::f32::consts::FRAC_PI_2]
    };
    let mut m = Mesh::default();
    for i in 0..count {
        let c = Vec3::new(
            16.0 * hash(i, 0, seed),
            10.0 * hash(i, 1, seed),
            16.0 * hash(i, 2, seed),
        );
        let turn = hash(i, 3, seed) * std::f32::consts::PI;
        for &quarter in quarters {
            let side = Quat::from_rotation_y(turn + quarter) * Vec3::X * (0.5 * w);
            let up = Vec3::Y * (0.5 * h);
            let base = m.vertices.len() as u32;
            for off in [-side - up, side - up, side + up, -side + up] {
                m.vertices.push(vp_quest::mesh::Vertex {
                    pos: c.to_array(),
                    normal: off.to_array(),
                    color: [color[0], color[1], color[2], look as u8],
                });
            }
            m.indices
                .extend([0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2].map(|k| base + k));
        }
    }
    m
}

/// Motes adrift in the air: pollen outdoors in fair weather, the deck's
/// own sparks inside it (the stage colours them).
pub fn motes() -> Mesh {
    weather(110, 0.035, 0.035, [255, 255, 255], Look::Mote, 22)
}

/// Whether a tree may stand at (`x`, `z`): not on the deck, the concourse,
/// the open ground between them and the river, the water or the hollow;
/// not in the pavilion or the decks beside it, on the pad or the path, or
/// under the shuttle's way down to the pad.
fn wooded(x: f32, z: f32) -> bool {
    let within = |lo: Vec2, hi: Vec2, pad: f32| {
        x > lo.x - pad && x < hi.x + pad && z > lo.y - pad && z < hi.y + pad
    };
    let deck = within(DECK_CENTER - DECK_HALF, DECK_CENTER + DECK_HALF, 1.6);
    let concourse = within(CONCOURSE.0, CONCOURSE.1, 1.4);
    // The meadow from the concourse to the bank, and the cut's country.
    let meadow = x > 9.0 && x < RIVER_X.0 + 0.2 && z > -5.0 && z < 16.5;
    let river = x > RIVER_X.0 - 1.2 && x < RIVER_X.1 + 1.0;
    let pavilion =
        within(ATRIUM.0 - Vec2::X * OTHER_DECK_DEPTH, ATRIUM.1, 2.6) || within(CAFE.0, CAFE.1, 2.6);
    let pad = within(LANDING.0, LANDING.1, 3.2) || within(PATH.0, PATH.1, 2.6);
    // Nothing grows on the hill below the rim, on the overlook or its
    // path, or between the pad and the rim, where the valley is seen
    // from.
    let rim = x < RIM_X + 1.5
        || within(OVERLOOK.0, OVERLOOK.1, 2.6)
        || within(OVERLOOK_PATH.0, OVERLOOK_PATH.1, 2.2)
        || (x < LANDING.0.x && z < ATRIUM.0.y - 1.0 && z > LANDING.0.y - 14.0);
    // The glide slope comes in from the north over the pad's middle.
    let approach = z < LANDING.1.y && (x - CABIN.x).abs() < 10.0;
    !(deck || concourse || meadow || river || pavilion || pad || approach || rim)
}

/// What a fixed piece is to the eye: Deck 7's own room (its floor, walls
/// and ceiling: an empty room, the program being a kilometre away), or
/// the rest of the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Of {
    World,
    Shell,
}

fn deck_part(p: &Piece) -> Of {
    let (c, h) = (DECK_CENTER, DECK_HALF);
    let out = WALL + 0.01;
    let about = (p.center.x - c.x).abs() <= h.x + out
        && (p.center.z - c.y).abs() <= h.y + out
        && p.center.y < DECK_HEIGHT + 0.2
        && p.half.x <= h.x + out
        && p.half.z <= h.y + out;
    if about { Of::Shell } else { Of::World }
}

/// The level's plain pieces (not glass, not the shuttle) that are `of`.
fn plain(of: Of) -> Vec<Piece> {
    level::parts()
        .into_iter()
        .filter(|(p, part)| matches!(part, Part::Plain | Part::DeckDoor(_)) && deck_part(p) == of)
        .map(|(p, _)| p)
        .collect()
}

fn slab(lo: Vec3, hi: Vec3, color: [u8; 3], look: Look) -> Mesh {
    at(Mesh::cuboid(0.5 * (hi - lo)), 0.5 * (lo + hi)).painted(color, look)
}

/// The steel the pavilion's glass is held in.
const MULLION: [u8; 3] = [70, 78, 84];
const PRINT: [u8; 3] = [96, 100, 112];

/// The bars the glass panes are held in: a post every couple of metres
/// along each, and a rail across every two and a half up.
fn mullions() -> Mesh {
    let mut m = Mesh::default();
    let (bar, proud) = (0.035, 0.03);
    for (p, part) in level::parts() {
        if part != Part::Glass {
            continue;
        }
        let (lo, hi) = (p.center - p.half, p.center + p.half);
        // Its long way across, and its thin way through.
        let along_x = p.half.x > p.half.z;
        let (a0, a1) = if along_x { (lo.x, hi.x) } else { (lo.z, hi.z) };
        let mut post = |a: f32, y0: f32, y1: f32| {
            let (x0, x1, z0, z1) = if along_x {
                (a - bar, a + bar, lo.z - proud, hi.z + proud)
            } else {
                (lo.x - proud, hi.x + proud, a - bar, a + bar)
            };
            m.append(&slab(
                Vec3::new(x0, y0, z0),
                Vec3::new(x1, y1, z1),
                MULLION,
                Look::Metal,
            ));
        };
        let n = ((a1 - a0) / 2.0).round().max(1.0) as i32;
        for k in 0..=n {
            post(a0 + (a1 - a0) * k as f32 / n as f32, lo.y, hi.y);
        }
        let rows = ((hi.y - lo.y) / 2.5).round().max(1.0) as i32;
        for k in 0..=rows {
            let y = lo.y + (hi.y - lo.y) * k as f32 / rows as f32;
            let (x0, x1, z0, z1) = if along_x {
                (lo.x, hi.x, lo.z - proud, hi.z + proud)
            } else {
                (lo.x - proud, hi.x + proud, lo.z, hi.z)
            };
            m.append(&slab(
                Vec3::new(x0, (y - bar).max(0.0), z0),
                Vec3::new(x1, y + bar, z1),
                MULLION,
                Look::Metal,
            ));
        }
    }
    m
}

/// A flat mark on the sheet: `half` wide and tall about `uv`, a hair off
/// the paper.
fn printed(uv: Vec2, half: Vec2, color: [u8; 3]) -> Mesh {
    let b = SHEET;
    let frame = Mat4::from_cols(
        b.right.extend(0.0),
        b.up().extend(0.0),
        b.normal.extend(0.0),
        b.at(uv, 0.0006).extend(1.0),
    );
    Mesh::cuboid(Vec3::new(half.x, half.y, 0.0003))
        .transformed(frame)
        .painted(color, Look::Plain)
}

/// What is printed on the sign-in sheet: a heading, a few lines nobody
/// reads, and the box the X goes in.
fn sheet_print() -> Mesh {
    let mut m = Mesh::default();
    let h = Vec2::from(SHEET.half);
    m.append(&printed(
        Vec2::new(-0.045, h.y - 0.014),
        Vec2::new(0.085, 0.005),
        [52, 58, 76],
    ));
    for (k, wide) in [0.12, 0.10].into_iter().enumerate() {
        m.append(&printed(
            Vec2::new(wide - 0.5 * 0.27, h.y - 0.032 - 0.011 * k as f32),
            Vec2::new(wide, 0.0016),
            PRINT,
        ));
    }
    // The box: four sides.
    let (mid, half, line) = (SHEET_BOX.0, SHEET_BOX.1, 0.0012);
    for side in [-1.0f32, 1.0] {
        m.append(&printed(
            mid + Vec2::X * side * half.x,
            Vec2::new(line, half.y + line),
            [36, 40, 52],
        ));
        m.append(&printed(
            mid + Vec2::Y * side * half.y,
            Vec2::new(half.x + line, line),
            [36, 40, 52],
        ));
    }
    m
}

/// The box printed on the sheet for the X: its middle and half its size,
/// on the sheet (right and up from its middle, m).
pub const SHEET_BOX: (Vec2, Vec2) = (Vec2::new(0.0, -0.014), Vec2::new(0.105, 0.078));

/// The level's fixed pieces and its dressing, as one mesh: the land beyond
/// what is walked on, the jungle, rocks on the banks, the signs; all but
/// Deck 7's own shell and furniture ([`deck_shell`], [`deck_furniture`]),
/// the glass ([`glass`]) and the shuttle ([`shuttle`]).
pub fn statics() -> Mesh {
    // The level's pieces as the playground draws them, but for the grass:
    // a floor to the simulation (somewhere to land), turf to the eye, not
    // a floor's metre lines.
    let (turf, built): (Vec<_>, Vec<_>) =
        plain(Of::World).into_iter().partition(|p| p.color == GRASS);
    let mut m = pieces_mesh(&built, &[]);
    for p in &turf {
        m.append(
            &Mesh::cuboid(p.half)
                .transformed(Mat4::from_rotation_translation(p.turn, p.center))
                .painted(p.color, Look::Wall),
        );
    }
    m.append(&mullions());
    m.append(&sheet_print());
    m.append(&cafe_signs());
    // The glass doors' frame, and a mat before them.
    let (dx0, dx1) = DOORS_X;
    let north = ATRIUM.0.y;
    for x in [dx0, dx1] {
        m.append(&slab(
            Vec3::new(x - 0.06, 0.0, north - GLASS_THICK - 0.04),
            Vec3::new(x + 0.06, DOORS_TOP, north + 0.04),
            MULLION,
            Look::Metal,
        ));
    }
    m.append(&slab(
        Vec3::new(dx0 - 0.06, DOORS_TOP - 0.06, north - GLASS_THICK - 0.04),
        Vec3::new(dx1 + 0.06, DOORS_TOP + 0.08, north + 0.04),
        MULLION,
        Look::Metal,
    ));
    let over = build_text_mesh("INTAKE", 0.16, 3.0, [226, 232, 236]);
    m.append(&over.transformed(Mat4::from_rotation_translation(
        Quat::from_rotation_y(std::f32::consts::PI),
        Vec3::new(
            0.5 * (dx0 + dx1),
            DOORS_TOP + 0.32,
            north - GLASS_THICK - 0.05,
        ),
    )));
    // The other decks' doors: their numbers, and a lamp over each.
    for (number, z) in OTHER_DECKS {
        let x = ATRIUM.0.x + 2.0 * DECK_DOOR_HALF.x + 0.006;
        let turn = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let digit = build_text_mesh(&number.to_string(), 0.34, 2.0, [150, 160, 176]);
        m.append(&digit.transformed(Mat4::from_rotation_translation(turn, Vec3::new(x, 1.45, z))));
        let name = build_text_mesh(&format!("DECK {number}"), 0.16, 3.0, [150, 160, 176]);
        m.append(&name.transformed(Mat4::from_rotation_translation(
            turn,
            Vec3::new(ATRIUM.0.x + 0.012, 2.0 * DECK_DOOR_HALF.y + 0.42, z),
        )));
        m.append(&slab(
            Vec3::new(ATRIUM.0.x, 2.0 * DECK_DOOR_HALF.y + 0.04, z - 0.5),
            Vec3::new(ATRIUM.0.x + 0.03, 2.0 * DECK_DOOR_HALF.y + 0.08, z + 0.5),
            [190, 70, 60],
            Look::Glow,
        ));
    }
    // The way to Deck 7, for whoever turns from the desk with a watch on:
    // a board hung over the atrium's open side onto the covered walk
    // (the deck's name is over its arch already). Blind players followed
    // the watch's arrow to a glass wall and to Deck 6 before they found
    // the walk (DECISIONS H33).
    let (c0, c1) = CONCOURSE;
    let south = ATRIUM.1.y;
    let mid = 0.5 * (c0.x + c1.x);
    m.append(&slab(
        Vec3::new(mid - 1.1, ROOF_Y - 0.62, south - 0.05),
        Vec3::new(mid + 1.1, ROOF_Y - 0.14, south),
        [36, 42, 54],
        Look::Metal,
    ));
    let way = build_text_mesh("DECK 7", 0.2, 3.0, DECK_LIGHT);
    m.append(&way.transformed(Mat4::from_rotation_translation(
        Quat::from_rotation_y(std::f32::consts::PI),
        Vec3::new(mid, ROOF_Y - 0.38, south - 0.056),
    )));
    // The desk's sign, to the doors.
    let desk = build_text_mesh("SIGN IN", 0.11, 2.0, [238, 232, 214]);
    m.append(&desk.transformed(Mat4::from_rotation_translation(
        Quat::from_rotation_y(std::f32::consts::PI),
        Vec3::new(DESK.x, 0.5 * DESK_TOP, DESK.z - DESK_HALF.z - 0.006),
    )));
    // The hut's light is on: a lantern under the eave over the porch,
    // seen from the arch and the bank.
    let lamp = Vec3::new(HUT.x + level::HUT_HALF.x + 0.2, HUT.y + 1.62, HUT.z - 0.55);
    m.append(&slab(
        lamp - Vec3::new(0.07, 0.11, 0.07),
        lamp + Vec3::new(0.07, 0.11, 0.07),
        LAMP,
        Look::Glow,
    ));
    m.append(&slab(
        lamp + Vec3::new(-0.012, 0.11, -0.012),
        lamp + Vec3::new(0.012, 0.3, 0.012),
        [40, 36, 30],
        Look::Plain,
    ));
    // The land goes on past what the simulation holds (`level::LAND`): to
    // the south and the west, with the river running on through it.
    // Far enough that the haze has it before it ends, from forty metres
    // up in the shuttle as from the ground.
    let (g0, g1) = GROUND;
    let (l0, l1) = LAND;
    let far = 420.0;
    let y = GROUND_Y - 0.01;
    for (lo, hi) in [
        (Vec2::new(RIM_X, g1.y), Vec2::new(RIVER_X.0, far)),
        (Vec2::new(RIM_X, -far), Vec2::new(RIVER_X.0, l0.y)),
    ] {
        m.append(&slab(
            Vec3::new(lo.x, y - 0.5, lo.y),
            Vec3::new(hi.x, y, hi.y),
            GRASS,
            Look::Plain,
        ));
    }
    for (lo, hi) in [
        (Vec2::new(RIVER_X.1, g1.y), Vec2::new(far, far)),
        (Vec2::new(l1.x, l0.y), Vec2::new(far, g1.y)),
        (Vec2::new(RIVER_X.1, -far), Vec2::new(far, l0.y)),
    ] {
        m.append(&slab(
            Vec3::new(lo.x, y - 0.5, lo.y),
            Vec3::new(hi.x, FAR_BANK_Y, hi.y),
            [38, 74, 44],
            Look::Plain,
        ));
    }
    for (z0, z1) in [(g1.y, far), (-far, l0.y)] {
        m.append(&slab(
            Vec3::new(RIVER_X.0, BED_Y - 0.2, z0),
            Vec3::new(RIVER_X.1, BED_Y, z1),
            BED,
            Look::Plain,
        ));
    }

    // The jungle: a tree to a cell where one may stand, thicker away from
    // the paths.
    let step = 4.4;
    let mut k = 0usize;
    for cx in -6..=11 {
        for cz in -13..=8 {
            let (jx, jz) = (hash(cx, cz, 1), hash(cx, cz, 2));
            let x = (cx as f32 + 0.15 + 0.7 * jx) * step;
            let z = (cz as f32 + 0.15 + 0.7 * jz) * step;
            if !wooded(x, z) {
                continue;
            }
            let near = x > g0.x && x < RIVER_X.0 && z > g0.y && z < g1.y;
            if hash(cx, cz, 3) > if near { 0.55 } else { 0.92 } {
                continue;
            }
            let ground = if x > RIVER_X.1 { FAR_BANK_Y } else { GROUND_Y };
            let height = 4.5 + 4.5 * hash(cx, cz, 4);
            let crown = 1.5 + 1.3 * hash(cx, cz, 5);
            // Boughs on the trees you stand among; a crown on the rest.
            let limbs = if near || (x - BANK.x).abs() < 13.0 && (z - BANK.y).abs() < 12.0 {
                3
            } else {
                1
            };
            m.append(&tree(Vec3::new(x, ground, z), height, crown, k, limbs));
            k += 1;
        }
    }
    // A wall of it far off, so the land has an end that is not the sky:
    // round the deck and the river, and round the pad to the north (the
    // shuttle comes in over it, forty metres up).
    for i in 0..34 {
        let a = i as f32 / 34.0 * std::f32::consts::TAU;
        let r = 1.0 + 0.1 * hash(i, 0, 6);
        let c = Vec3::new(10.0 + 58.0 * r * a.cos(), 0.0, -18.0 + 76.0 * r * a.sin());
        // Not to the west: there the land falls away, and is seen.
        if c.x < RIM_X + 10.0 {
            continue;
        }
        m.append(&shaped(
            Mesh::sphere(1.0, 3, 6).painted(LEAF[i as usize % 3], Look::Plain),
            Vec3::new(9.0, 9.0 + 5.0 * hash(i, 1, 6), 9.0),
            c + Vec3::Y * 2.0,
        ));
    }
    // Ferns in the grass, away from the concourse and the water.
    for i in 0..60 {
        let x = -5.0 + 23.0 * hash(i, 2, 7);
        let z = -11.0 + 26.0 * hash(i, 3, 7);
        let in_cut = x > 10.5 && z > 4.8;
        let built = x < 11.0 && z > -6.5 && z < 7.5;
        let pavilion = x < ATRIUM.1.x + 0.6 && z < ATRIUM.1.y + 0.6;
        if in_cut || built || pavilion || x > RIVER_X.0 - 0.3 {
            continue;
        }
        let s = 0.10 + 0.12 * hash(i, 4, 7);
        let fern = shaped(
            Mesh::sphere(1.0, 3, 6).painted(FERN, Look::Plain),
            Vec3::new(s * 1.6, s, s * 1.6),
            Vec3::new(x, GROUND_Y + s * 0.4, z),
        );
        m.append(&swaying(fern, |p| 0.5 * (p.y - GROUND_Y).max(0.0)));
    }
    // Reeds at the water's edge, both banks: they show the wind first.
    for i in 0..46 {
        let far = i % 2 == 1;
        let z = -11.0 + 27.0 * hash(i, 12, 9);
        if !far && z > BANK.y - 2.0 && z < CUT_A.1.y + 0.6 {
            continue;
        }
        let (x, y) = if far {
            (RIVER_X.1 + 0.15 + 0.5 * hash(i, 13, 9), FAR_BANK_Y)
        } else {
            (RIVER_X.0 - 0.15 - 0.45 * hash(i, 13, 9), GROUND_Y)
        };
        let h = 0.7 + 0.6 * hash(i, 14, 9);
        let lean = Vec3::new(0.2 * hash(i, 15, 9) - 0.1, 0.0, 0.2 * hash(i, 16, 9) - 0.1);
        let foot = Vec3::new(x, y - 0.05, z);
        let mut reed = limb(foot, foot + Vec3::Y * h + lean, 0.022);
        reed = reed.painted([96, 132, 70], Look::Plain);
        m.append(&swaying(reed, |p| {
            let up = (p.y - y) / h;
            0.45 * up * up
        }));
    }
    // Rocks along both banks and in the shallows.
    for i in 0..22 {
        let side = i % 3;
        let z = -11.0 + 27.0 * hash(i, 5, 8);
        // Not where the hauling is done, nor in the cut's mouth.
        if side == 0 && z > BANK.y - 2.5 && z < CUT_A.1.y + 0.6 {
            continue;
        }
        let (x, y) = match side {
            0 => (RIVER_X.0 - 0.5 - 0.5 * hash(i, 6, 8), GROUND_Y),
            1 => (RIVER_X.1 + 0.2 + 0.8 * hash(i, 6, 8), FAR_BANK_Y),
            _ => (RIVER_X.1 - 0.3 - 1.2 * hash(i, 6, 8), BED_Y),
        };
        let s = 0.16 + 0.22 * hash(i, 7, 8);
        let turn = Quat::from_euler(
            glam::EulerRot::YXZ,
            6.0 * hash(i, 8, 8),
            0.5 * hash(i, 9, 8),
            0.4 * hash(i, 10, 8),
        );
        m.append(
            &Mesh::cuboid(Vec3::new(s * 1.3, s * 0.8, s))
                .transformed(Mat4::from_rotation_translation(
                    turn,
                    Vec3::new(x, y + s * 0.4, z),
                ))
                .painted(ROCK, Look::Wall),
        );
    }

    // The stair to the gallery: a nosing across the ramp at every step,
    // posts under its rail, and a board at its foot.
    let (a0, a1) = ATRIUM;
    let (foot, head) = (
        Vec3::new(STAIR_FOOT_X, 0.0, a1.y - STAIR_WIDE),
        Vec3::new(a0.x, GALLERY_Y, a1.y - STAIR_WIDE),
    );
    let steps = 22;
    for k in 0..=steps {
        let at = foot.lerp(head, k as f32 / steps as f32);
        m.append(&slab(
            at + Vec3::new(-0.03, 0.0, 0.0),
            at + Vec3::new(0.03, 0.012, STAIR_WIDE),
            [96, 96, 92],
            Look::Plain,
        ));
        if k % 4 == 0 {
            m.append(&slab(
                at + Vec3::new(-0.02, 0.0, -0.02),
                at + Vec3::new(0.02, BALUSTRADE, 0.02),
                MULLION,
                Look::Metal,
            ));
        }
    }
    let up = build_text_mesh("GALLERY", 0.14, 0.0, [226, 232, 236]);
    m.append(&up.transformed(Mat4::from_rotation_translation(
        Quat::from_rotation_y(std::f32::consts::PI),
        Vec3::new(STAIR_FOOT_X + 0.9, 2.1, a1.y - 0.012),
    )));
    let view = build_text_mesh("THE WORKS", 0.12, 0.0, [226, 232, 236]);
    m.append(&view.transformed(Mat4::from_rotation_translation(
        Quat::from_rotation_y(std::f32::consts::PI),
        Vec3::new(0.5 * (GALLERY_X + a0.x), GALLERY_Y + 2.3, a1.y - 0.012),
    )));
    // West of the rim: the hill, and the Works down it.
    m.append(&crate::works::works());
    // The overlook's board, on its rail.
    let (o0, o1) = OVERLOOK;
    let board = build_text_mesh("THE WORKS  -  LEVELS B1 TO B5", 0.07, 0.0, [226, 232, 236]);
    m.append(&board.transformed(Mat4::from_rotation_translation(
        Quat::from_rotation_y(std::f32::consts::FRAC_PI_2) * Quat::from_rotation_x(-0.6),
        Vec3::new(o0.x + 0.12, RAIL_TOP + 0.03, 0.5 * (o0.y + o1.y)),
    )));
    // The deck's signs: over the arch outside, and on the wall the player
    // first faces.
    let arch_z = 0.5 * (ARCH_Z.0 + ARCH_Z.1);
    let sign = build_text_mesh("DECK 7", 0.22, 3.0, DECK_LIGHT);
    m.append(&sign.transformed(Mat4::from_rotation_translation(
        Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        Vec3::new(THRESHOLD_X + 0.5 * WALL + 0.01, ARCH_TOP + 0.5, arch_z),
    )));
    m
}

/// Deck 7's own shell: its floor, walls and ceiling, and the word on the
/// wall the player first faces: the room the program was, when it ends.
pub fn deck_shell() -> Mesh {
    let mut m = pieces_mesh(&plain(Of::Shell), &[]);
    m.append(&arch_casing());
    let north = DECK_CENTER.y - DECK_HALF.y;
    let words = build_text_mesh("ORIENTATION", 0.16, 4.0, DECK_LIGHT);
    m.append(&words.transformed(Mat4::from_translation(Vec3::new(0.0, 2.9, north + 0.01))));
    m
}

/// Deck 7's arch, framed on the atrium side: a casing standing proud of
/// the wall round the opening, so the doorway reads as a way through a
/// thick wall and not a picture on it.
fn arch_casing() -> Mesh {
    let face = THRESHOLD_X + 0.5 * WALL;
    let (z0, z1) = ARCH_Z;
    let (proud, wide) = (0.05, 0.12);
    let mut m = Mesh::default();
    let mut post = |lo: Vec3, hi: Vec3| {
        let half = 0.5 * (hi - lo);
        m.append(&at(Mesh::cuboid(half), lo + half).painted(CASING, Look::Metal));
    };
    let x = (face, face + proud);
    post(
        Vec3::new(x.0, 0.0, z0 - wide),
        Vec3::new(x.1, ARCH_TOP + wide, z0),
    );
    post(
        Vec3::new(x.0, 0.0, z1),
        Vec3::new(x.1, ARCH_TOP + wide, z1 + wide),
    );
    post(
        Vec3::new(x.0, ARCH_TOP, z0),
        Vec3::new(x.1, ARCH_TOP + wide, z1),
    );
    m
}

/// The casing's paint.
const CASING: [u8; 3] = [150, 158, 168];

/// Deck 7's arch, its room-side face: drawn into the depth alone, it
/// hides the room behind the arch so that the program shows through it
/// (`vp_quest::render::Portal`).
pub fn arch_plug() -> Mesh {
    let x = THRESHOLD_X - 0.5 * WALL - 0.002;
    let (z0, z1) = ARCH_Z;
    at(
        Mesh::cuboid(Vec3::new(0.001, 0.5 * ARCH_TOP, 0.5 * (z1 - z0))),
        Vec3::new(x, 0.5 * ARCH_TOP, 0.5 * (z0 + z1)),
    )
}

/// Deck 7's arch's room-side face, its corners: the opening the program
/// is seen through.
pub fn arch_opening() -> [Vec3; 4] {
    let x = THRESHOLD_X - 0.5 * WALL;
    let (z0, z1) = ARCH_Z;
    [
        Vec3::new(x, 0.0, z0),
        Vec3::new(x, 0.0, z1),
        Vec3::new(x, ARCH_TOP, z1),
        Vec3::new(x, ARCH_TOP, z0),
    ]
}

/// Deck 5 as its trainee sees it: its program, an ore bay on an
/// asteroid (`mine_bay`), round the belt and its bins.
pub fn deck5_room() -> Mesh {
    let mut m = crate::mine_bay::mine_bay();
    m.append(&mine_rig());
    m
}

// ---- Deck 5's ore belt ----

/// The trainee's frame at the belt: X right (the way the belt runs), Y
/// up, -Z ahead, from where they stand.
fn at_belt() -> Mat4 {
    Mat4::from_rotation_translation(vp_sim::facing(level::DECK5_YAW), level::DECK5_SPOT)
}

/// A box of half size `half` at `center`, in the trainee's frame.
fn belt_box(center: Vec3, half: Vec3, color: [u8; 3], look: Look) -> Mesh {
    Mesh::cuboid(half)
        .transformed(at_belt() * Mat4::from_translation(center))
        .painted(color, look)
}

const RUBBER: [u8; 3] = [38, 40, 44];
const RAIL: [u8; 3] = [128, 136, 146];
const LEG: [u8; 3] = [70, 74, 82];
/// The ore bin's paint (on the trainee's right) and the slag bin's.
const BIN_PAINT: [u8; 3] = [214, 162, 36];
const SLAG_PAINT: [u8; 3] = [92, 96, 102];
const BOARD: [u8; 3] = [20, 24, 30];
/// Space between the belt's slats, m.
pub const SLAT: f32 = 0.12;

/// The belt's bed and frame, its rollers, the two bins at the trainee's
/// sides, and the board's back over the far side of the belt.
pub fn mine_rig() -> Mesh {
    use hd_sim::mine::{BELT_AHEAD, BELT_HALF, BELT_TOP, BIN_AHEAD, BIN_HALF, BIN_SIDE, BIN_TOP};
    let mut m = Mesh::default();
    let (len, wide) = (BELT_HALF.y, BELT_HALF.x);
    let mid = |up: f32, across: f32| Vec3::new(0.0, up, -(BELT_AHEAD + across));
    m.append(&belt_box(
        mid(BELT_TOP - 0.035, 0.0),
        Vec3::new(len, 0.03, wide),
        RUBBER,
        Look::Plain,
    ));
    for s in [-1.0, 1.0] {
        m.append(&belt_box(
            mid(BELT_TOP - 0.02, s * (wide + 0.02)),
            Vec3::new(len + 0.06, 0.05, 0.02),
            RAIL,
            Look::Metal,
        ));
        for x in [-0.85 * len, -0.3 * len, 0.3 * len, 0.85 * len] {
            let h = 0.5 * (BELT_TOP - 0.07);
            m.append(&belt_box(
                Vec3::new(x, h, -(BELT_AHEAD + s * (wide - 0.02))),
                Vec3::new(0.025, h, 0.025),
                LEG,
                Look::Metal,
            ));
        }
    }
    for x in [-len, len] {
        m.append(
            &Mesh::cylinder(0.05, 2.0 * wide, 16)
                .transformed(
                    at_belt()
                        * Mat4::from_translation(Vec3::new(x, BELT_TOP - 0.05, -BELT_AHEAD))
                        * Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2),
                )
                .painted(RAIL, Look::Metal),
        );
    }
    // The bins: open boxes, painted, and named on the side toward the
    // trainee: ore on the right, slag on the left.
    for s in [-1.0, 1.0] {
        let c = Vec3::new(s * BIN_SIDE, 0.0, -BIN_AHEAD);
        let (paint, name) = if s > 0.0 {
            (BIN_PAINT, "ORE")
        } else {
            (SLAG_PAINT, "SLAG")
        };
        // On the wall nearer the trainee's middle, turned to them.
        m.append(&build_text_mesh(name, 0.08, 0.36, DECK_LIGHT).transformed(
            at_belt()
                * Mat4::from_translation(
                    c + Vec3::new(-s * (BIN_HALF + 0.014), 0.6 * BIN_TOP, 0.0),
                )
                * Mat4::from_rotation_y(-s * std::f32::consts::FRAC_PI_2)
                * Mat4::from_rotation_x(-0.5),
        ));
        let h = 0.5 * BIN_TOP;
        let wall = 0.012;
        for (off, half) in [
            (Vec3::X, Vec3::new(wall, h, BIN_HALF)),
            (Vec3::Z, Vec3::new(BIN_HALF, h, wall)),
        ] {
            for k in [-1.0, 1.0] {
                m.append(&belt_box(
                    c + off * (BIN_HALF * k) + Vec3::Y * h,
                    half,
                    paint,
                    Look::Plain,
                ));
            }
        }
        m.append(&belt_box(
            c + Vec3::Y * 0.02,
            Vec3::new(BIN_HALF, 0.02, BIN_HALF),
            LEG,
            Look::Plain,
        ));
        // A steel lip round the rim.
        for (off, half) in [
            (Vec3::X, Vec3::new(0.02, 0.012, BIN_HALF + 0.02)),
            (Vec3::Z, Vec3::new(BIN_HALF + 0.02, 0.012, 0.02)),
        ] {
            for k in [-1.0, 1.0] {
                m.append(&belt_box(
                    c + off * (BIN_HALF * k) + Vec3::Y * BIN_TOP,
                    half,
                    RAIL,
                    Look::Metal,
                ));
            }
        }
    }
    // The board: a dark panel on two posts beyond the belt.
    let (board_up, board_back) = BOARD_AT;
    m.append(&belt_box(
        Vec3::new(0.0, board_up, -board_back - 0.02),
        Vec3::new(0.75, 0.2, 0.015),
        BOARD,
        Look::Plain,
    ));
    for x in [-0.7, 0.7] {
        m.append(&belt_box(
            Vec3::new(x, 0.5 * board_up, -board_back - 0.05),
            Vec3::new(0.02, 0.5 * board_up, 0.02),
            LEG,
            Look::Metal,
        ));
    }
    m
}

/// Where the board's face is, in the trainee's frame: how high, and how
/// far ahead.
pub const BOARD_AT: (f32, f32) = (1.55, 1.25);

/// The board's words, `text`, where they go on it.
pub fn board_words(text: &str) -> Mesh {
    let (up, back) = BOARD_AT;
    build_text_mesh(text, 0.07, 1.4, DECK_LIGHT)
        .transformed(at_belt() * Mat4::from_translation(Vec3::new(0.0, up, -back)))
}

/// The belt's slats, from its near end on: moved along by the belt's
/// travel (less a slat's space) as it runs.
pub fn belt_slats() -> Mesh {
    use hd_sim::mine::{BELT_AHEAD, BELT_HALF, BELT_TOP};
    let mut m = Mesh::default();
    let n = ((2.0 * BELT_HALF.y) / SLAT) as usize;
    for k in 0..n {
        let x = -BELT_HALF.y + 0.03 + k as f32 * SLAT;
        m.append(&belt_box(
            Vec3::new(x, BELT_TOP - 0.004, -BELT_AHEAD),
            Vec3::new(0.012, 0.004, BELT_HALF.x - 0.01),
            [96, 102, 112],
            Look::Plain,
        ));
    }
    m
}

/// The rocks: lumpy balls, ore gold and shining, slag dull and dark.
pub fn rocks(rocks: &[hd_sim::mine::Rock]) -> Mesh {
    let mut m = Mesh::default();
    let ball = Mesh::sphere(1.0, 6, 9);
    for r in rocks {
        if matches!(r.place, hd_sim::mine::Where::Gone) {
            continue;
        }
        let k = r.seed;
        let phase = |i: u32| ((k >> (i * 5)) & 31) as f32 * 0.2;
        let lump = |d: Vec3| {
            1.0 + 0.16 * (d.x * 3.1 + phase(0)).sin() * (d.y * 2.3 + phase(1)).cos()
                + 0.1 * (d.z * 4.7 + phase(2)).sin()
                + 0.06 * (d.x * 7.0 + d.y * 5.0 + phase(3)).cos()
        };
        let base = m.vertices.len() as u32;
        for (j, v) in ball.vertices.iter().enumerate() {
            let d = Vec3::from_array(v.pos).normalize_or(Vec3::Y);
            let pos = r.at + d * (r.radius * lump(d));
            let fleck = (j as u32).wrapping_mul(2_654_435_761).wrapping_add(k) % 7 == 0;
            let color = if r.ore {
                if fleck {
                    [255, 240, 180, Look::Metal as u8]
                } else {
                    [206, 164, 72, Look::Metal as u8]
                }
            } else if fleck {
                [104, 98, 90, Look::Plain as u8]
            } else {
                [80, 76, 72, Look::Plain as u8]
            };
            m.vertices.push(vp_quest::mesh::Vertex {
                pos: pos.to_array(),
                normal: d.to_array(),
                color,
            });
        }
        m.indices.extend(ball.indices.iter().map(|i| i + base));
    }
    m
}

/// The tentacles' skin: a deep wet red-violet, paler beneath.
const HIDE: [u8; 3] = [150, 52, 84];
const BELLY: [u8; 3] = [226, 168, 160];
/// Sides round the tentacle, and rings to a bead (between beads, on a
/// smooth curve through them).
const ROUND: usize = 12;
const RINGS: usize = 3;

/// A point on the smooth curve through `p` at `t` (0 to the beads' count
/// less one): Catmull-Rom, the ends held straight.
fn along(p: &[Vec3], t: f32) -> Vec3 {
    let n = p.len();
    let i = (t.floor() as usize).min(n - 2);
    let u = t - i as f32;
    let get = |k: isize| -> Vec3 {
        if k < 0 {
            2.0 * p[0] - p[1]
        } else if k as usize >= n {
            2.0 * p[n - 1] - p[n - 2]
        } else {
            p[k as usize]
        }
    };
    let (a, b, c, d) = (
        get(i as isize - 1),
        get(i as isize),
        get(i as isize + 1),
        get(i as isize + 2),
    );
    let (u2, u3) = (u * u, u * u * u);
    0.5 * ((2.0 * b)
        + (c - a) * u
        + (2.0 * a - 5.0 * b + 4.0 * c - d) * u2
        + (3.0 * b - a - 3.0 * c + d) * u3)
}

/// A tentacle from its beads (forearm to tip), `up` the back of the hand
/// it grows from: a smooth tube, a row of suckers down its underside from
/// the knuckles, and a blunt round tip.
pub fn tentacle(beads: &[Vec3], radius: impl Fn(f32) -> f32, up: Vec3, held: usize) -> Mesh {
    let mut m = Mesh::default();
    let n = beads.len();
    let steps = (n - 1) * RINGS;
    // Parallel transport of the frame down the tube, so it never twists.
    let mut side = {
        let t0 = (beads[1] - beads[0]).normalize_or(Vec3::NEG_Z);
        t0.cross(up).normalize_or(Vec3::X)
    };
    let mut rings: Vec<(Vec3, Vec3, Vec3, Vec3, f32)> = Vec::with_capacity(steps + 1);
    let mut last_t = Vec3::ZERO;
    for s in 0..=steps {
        let t = s as f32 / RINGS as f32;
        let c = along(beads, t);
        let ahead = along(beads, (t + 0.05).min((n - 1) as f32));
        let behind = along(beads, (t - 0.05).max(0.0));
        let tan = (ahead - behind).normalize_or(if s == 0 { Vec3::NEG_Z } else { last_t });
        side = (side - tan * side.dot(tan)).normalize_or(tan.any_orthonormal_vector());
        let under = tan.cross(side);
        rings.push((c, tan, side, under, radius(t)));
        last_t = tan;
    }
    let color = |under_k: f32| {
        let k = under_k.clamp(0.0, 1.0);
        let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * k) as u8;
        [
            mix(HIDE[0], BELLY[0]),
            mix(HIDE[1], BELLY[1]),
            mix(HIDE[2], BELLY[2]),
            Look::Metal as u8,
        ]
    };
    for (c, _, side, under, r) in &rings {
        for k in 0..ROUND {
            let a = k as f32 / ROUND as f32 * std::f32::consts::TAU;
            let normal = *side * a.cos() + *under * a.sin();
            // Paler toward the underside (a sin near 1 is the palm's way).
            let belly = (a.sin() - 0.35) / 0.65;
            m.vertices.push(Vertex {
                pos: (*c + normal * *r).to_array(),
                normal: normal.to_array(),
                color: color(belly),
            });
        }
    }
    for s in 0..steps {
        let (a, b) = ((s * ROUND) as u32, ((s + 1) * ROUND) as u32);
        for k in 0..ROUND as u32 {
            let k1 = (k + 1) % ROUND as u32;
            m.indices
                .extend([a + k, a + k1, b + k, a + k1, b + k1, b + k]);
        }
    }
    // The blunt tip, and the forearm end: a half ball on each end ring.
    for (s, out) in [(steps, 1.0f32), (0, -1.0)] {
        let (c, tan, side, under, r) = rings[s];
        let way = tan * out;
        let cap = 4;
        let mut prev: Vec<u32> = (0..ROUND as u32).map(|k| (s * ROUND) as u32 + k).collect();
        // Wound so each triangle faces out whichever end it is on.
        let tri = |m: &mut Mesh, a: u32, b: u32, c: u32| {
            if out > 0.0 {
                m.indices.extend([a, b, c]);
            } else {
                m.indices.extend([a, c, b]);
            }
        };
        for j in 1..=cap {
            let base = m.vertices.len() as u32;
            if j == cap {
                m.vertices.push(Vertex {
                    pos: (c + way * r).to_array(),
                    normal: way.to_array(),
                    color: color(0.0),
                });
                for k in 0..ROUND {
                    tri(&mut m, prev[k], prev[(k + 1) % ROUND], base);
                }
                break;
            }
            let phi = j as f32 / cap as f32 * std::f32::consts::FRAC_PI_2;
            let mut ring = Vec::with_capacity(ROUND);
            for k in 0..ROUND {
                let a = k as f32 / ROUND as f32 * std::f32::consts::TAU;
                let normal = (side * a.cos() + under * a.sin()) * phi.cos() + way * phi.sin();
                m.vertices.push(Vertex {
                    pos: (c + normal * r).to_array(),
                    normal: normal.to_array(),
                    color: color((a.sin() - 0.35) / 0.65),
                });
                ring.push(base + k as u32);
            }
            for k in 0..ROUND {
                let k1 = (k + 1) % ROUND;
                tri(&mut m, prev[k], prev[k1], ring[k]);
                tri(&mut m, prev[k1], ring[k1], ring[k]);
            }
            prev = ring;
        }
    }
    // Suckers: two rows of little cups down the underside, from the
    // knuckles out, smaller toward the tip.
    let first = held * RINGS;
    for s in (first + 1..steps).step_by(2) {
        let (c, tan, side, under, r) = rings[s];
        for (row, lean) in [(0usize, -0.38f32), (1, 0.38)] {
            if (s / 2 + row) % 2 == 1 {
                continue;
            }
            let normal = (under * lean.cos() + side * lean.sin()).normalize();
            let size = r * 0.34;
            let at = c + normal * (r - size * 0.25);
            m.append(&sucker(at, normal, tan, size));
        }
    }
    m
}

/// A sucker: a low ring of pale flesh round a dark dimple.
fn sucker(at: Vec3, normal: Vec3, tan: Vec3, size: f32) -> Mesh {
    let mut m = Mesh::default();
    let side = normal.cross(tan).normalize_or(Vec3::X);
    let fwd = side.cross(normal);
    let base = m.vertices.len() as u32;
    let sides = 8;
    let rim = [
        BELLY[0].saturating_add(18),
        BELLY[1].saturating_add(30),
        BELLY[2].saturating_add(30),
        Look::Metal as u8,
    ];
    let pit = [110, 40, 56, Look::Plain as u8];
    m.vertices.push(Vertex {
        pos: (at + normal * size * 0.15).to_array(),
        normal: normal.to_array(),
        color: pit,
    });
    for k in 0..sides {
        let a = k as f32 / sides as f32 * std::f32::consts::TAU;
        let out = side * a.cos() + fwd * a.sin();
        // The pit's edge, then the rim's top, then where it meets the skin.
        for (reach, lift, col) in [(0.45, 0.32, pit), (0.75, 0.42, rim), (1.0, 0.0, rim)] {
            let n = (normal + out * (1.0 - lift)).normalize();
            m.vertices.push(Vertex {
                pos: (at + out * size * reach + normal * size * lift).to_array(),
                normal: n.to_array(),
                color: col,
            });
        }
    }
    let ring = |k: u32, r: u32| base + 1 + (k % sides) * 3 + r;
    for k in 0..sides {
        m.indices.extend([base, ring(k + 1, 0), ring(k, 0)]);
        for r in 0..2 {
            m.indices.extend([
                ring(k, r),
                ring(k + 1, r),
                ring(k, r + 1),
                ring(k + 1, r),
                ring(k + 1, r + 1),
                ring(k, r + 1),
            ]);
        }
    }
    m
}

/// The suit's sleeve where it ends at the elbow, round a tentacle of
/// `radius`: a padded white cuff and a steel collar at its rim, the
/// tentacle running out of it along -Y (the cuff's +Y runs up the arm).
pub fn suit_cuff(radius: f32) -> Mesh {
    let mut m = Mesh::cylinder(radius + 0.016, 0.07, 20)
        .transformed(Mat4::from_translation(Vec3::Y * 0.05))
        .painted(SUIT, Look::Plain);
    m.append(
        &Mesh::cylinder(radius + 0.021, 0.022, 20)
            .transformed(Mat4::from_translation(Vec3::Y * 0.006))
            .painted(COLLAR, Look::Metal),
    );
    m.append(
        &Mesh::cylinder(radius + 0.018, 0.008, 20)
            .transformed(Mat4::from_translation(Vec3::Y * 0.058))
            .painted(COLLAR, Look::Metal),
    );
    m
}

/// The suit: off-white fabric, and steel at its joints.
const SUIT: [u8; 3] = [222, 222, 214];
const COLLAR: [u8; 3] = [150, 158, 168];

/// The watch's strap, let out to go round a tentacle of `radius`.
pub fn tentacle_band(radius: f32) -> Mesh {
    let band = Mesh::tube(1.0, -0.012, 0.012, 18).two_sided();
    let r = radius + 0.003;
    band.transformed(
        Mat4::from_translation(Vec3::new(0.0, -WATCH_HALF.y - r + 0.004, 0.0))
            * Mat4::from_scale(Vec3::new(r, r, 1.0))
            * Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2),
    )
    .painted(STRAP, Look::Plain)
}

const PANE_TINT: [u8; 3] = [150, 196, 204];

fn panes(part: Part) -> Mesh {
    let mut m = Mesh::default();
    for (p, _) in level::parts().into_iter().filter(|(_, k)| *k == part) {
        m.append(
            &Mesh::cuboid(p.half)
                .transformed(Mat4::from_rotation_translation(p.turn, p.center))
                .painted(PANE_TINT, Look::Metal),
        );
    }
    m
}

/// The pavilion's glass: drawn see-through, after everything solid.
pub fn glass() -> Mesh {
    panes(Part::Glass)
}

/// The shuttle's side windows: see-through, and where the hull is.
pub fn shuttle_glass() -> Mesh {
    panes(Part::ShuttleGlass)
}

const HULL_DARK: [u8; 3] = [86, 94, 108];
const HAZARD: [u8; 3] = [232, 188, 60];

/// A box whose far end (+Y) is `taper` of its near end's size.
fn tapered(half: Vec3, taper: f32) -> Mesh {
    let mut m = Mesh::cuboid(half);
    for v in &mut m.vertices {
        if v.pos[1] > 0.0 {
            v.pos[0] *= taper;
            v.pos[2] *= taper;
        }
    }
    m
}

/// The shuttle where it lands: its hull and ramp (the level's pieces),
/// and what makes it a craft: a post at each of its six corners, a roof
/// that overhangs, a skirt, a lift engine on each of four corners, a
/// stripe under the glass; inside, a ring of light overhead, a rail to
/// hold at the glass, and the intercom over the hatch.
pub fn shuttle() -> Mesh {
    let hull: Vec<Piece> = level::parts()
        .into_iter()
        .filter(|(_, part)| *part == Part::Shuttle)
        .map(|(p, _)| p)
        // The floor and the roof are three crossed boxes each to the
        // simulation: drawn as one six-sided plate each, below.
        .filter(|p| p.half.z <= CABIN_HALF.y)
        .collect();
    let mut m = pieces_mesh(&hull, &[]);
    let (c, w) = (CABIN, SHUTTLE_WALL);
    let (apothem, corner) = (CABIN_HALF.y, CABIN_HALF.x);
    let top = c.y + CABIN_HEIGHT;
    let plate = (apothem + w) / (std::f32::consts::PI / 6.0).cos();
    m.append(&at(
        Mesh::cylinder(plate, c.y, 6).painted([198, 202, 208], Look::Floor),
        Vec3::new(c.x, 0.5 * c.y, c.z),
    ));
    m.append(&at(
        Mesh::cylinder(plate, w, 6).painted([198, 202, 208], Look::Metal),
        Vec3::new(c.x, top + 0.5 * w, c.z),
    ));
    let z1 = c.z + apothem;
    let paint = [198, 202, 208];
    let floor_mid = Vec3::new(c.x, 0.0, c.z);
    // A box in side `k`'s frame (across, up from the pad, out from the
    // cabin's middle).
    let on_side = |k: usize, lo: Vec3, hi: Vec3, color: [u8; 3], look: Look| {
        Mesh::cuboid(0.5 * (hi - lo))
            .transformed(Mat4::from_rotation_translation(
                cabin_side(k),
                floor_mid + cabin_side(k) * (0.5 * (lo + hi)),
            ))
            .painted(color, look)
    };
    let (wy0, wy1) = (c.y + SHUTTLE_WINDOW_Y.0, c.y + SHUTTLE_WINDOW_Y.1);
    let half = 0.5 * CABIN_SIDE;
    for k in 0..6 {
        // The post at this side's left corner, from the sill to the roof.
        let post = Quat::from_rotation_y((k as f32 + 0.5) * std::f32::consts::FRAC_PI_3);
        m.append(
            &Mesh::cuboid(Vec3::new(0.05, 0.5 * (wy1 - wy0), 0.07))
                .transformed(Mat4::from_rotation_translation(
                    post,
                    floor_mid + post * Vec3::Z * (corner + 0.04) + Vec3::Y * 0.5 * (wy0 + wy1),
                ))
                .painted(HULL_DARK, Look::Metal),
        );
        // A stripe round the sill, outside; a rail at the glass, inside.
        m.append(&on_side(
            k,
            Vec3::new(-half - 0.06, c.y + 0.16, apothem + w),
            Vec3::new(half + 0.06, c.y + 0.32, apothem + w + 0.006),
            [44, 96, 132],
            Look::Plain,
        ));
        if k != 0 {
            m.append(&on_side(
                k,
                Vec3::new(-half + 0.12, wy0 + 0.5, apothem - 0.075),
                Vec3::new(half - 0.12, wy0 + 0.53, apothem - 0.045),
                [226, 190, 70],
                Look::Metal,
            ));
            for u in [-half + 0.14, half - 0.14] {
                m.append(&on_side(
                    k,
                    Vec3::new(u - 0.012, wy0 + 0.505, apothem - 0.06),
                    Vec3::new(u + 0.012, wy0 + 0.525, apothem),
                    HULL_DARK,
                    Look::Metal,
                ));
            }
        }
    }
    // The roof's overhang and the skirt under the floor: six-sided, as
    // the cabin is.
    m.append(&at(
        Mesh::cylinder(corner + 0.42, 0.1, 6).painted(paint, Look::Metal),
        Vec3::new(c.x, top + w + 0.05, c.z),
    ));
    m.append(&at(
        Mesh::cylinder(corner + 0.2, 0.12, 6).painted(HULL_DARK, Look::Metal),
        Vec3::new(c.x, c.y - 0.1, c.z),
    ));
    // Four lift engines, on the corners that are not over the hatch's
    // way: a pod under the overhang and its glow.
    for k in [1usize, 2, 4, 5] {
        let out = Quat::from_rotation_y((k as f32 + 0.5) * std::f32::consts::FRAC_PI_3);
        let spot = floor_mid + out * Vec3::Z * (corner + 0.5) + Vec3::Y * (top + w);
        m.append(&at(
            Mesh::cylinder(0.3, 0.5, 10).painted(HULL_DARK, Look::Metal),
            spot,
        ));
        m.append(&at(
            Mesh::cylinder(0.22, 0.04, 10).painted([120, 200, 255], Look::Glow),
            spot - Vec3::Y * 0.26,
        ));
    }
    // Inside: a ring of light in the ceiling.
    m.append(&at(
        Mesh::annulus(0.9, 1.08, 0.0, true, 24).painted([255, 244, 220], Look::Glow),
        Vec3::new(c.x, top - 0.004, c.z),
    ));
    // The intercom over the hatch: a grille and a lamp that is lit.
    let hy = c.y + HATCH_HEIGHT;
    m.append(&slab(
        Vec3::new(c.x - 0.16, hy + 0.03, z1 - 0.03),
        Vec3::new(c.x + 0.16, hy + 0.15, z1),
        [40, 44, 52],
        Look::Metal,
    ));
    m.append(&slab(
        Vec3::new(c.x + 0.19, hy + 0.07, z1 - 0.02),
        Vec3::new(c.x + 0.22, hy + 0.1, z1),
        [120, 255, 160],
        Look::Glow,
    ));
    // The floor's edge at the hatch: a line to mind.
    m.append(&slab(
        Vec3::new(c.x - HATCH_HALF_WIDTH, c.y, z1 - 0.12),
        Vec3::new(c.x + HATCH_HALF_WIDTH, c.y + 0.002, z1 - 0.04),
        HAZARD,
        Look::Plain,
    ));
    m
}

/// The shuttle's hatch, in the slab's own frame (`level::hatch_pose`): a
/// door about its window, a bar to it, a line along its foot.
pub fn hatch() -> Mesh {
    let h = HATCH_HALF;
    let (mid, win) = HATCH_WINDOW;
    let paint = [176, 182, 192];
    let mut m = Mesh::default();
    let mut part = |lo: Vec2, hi: Vec2| {
        m.append(&slab(
            Vec3::new(lo.x, lo.y, -h.z),
            Vec3::new(hi.x, hi.y, h.z),
            paint,
            Look::Metal,
        ));
    };
    part(Vec2::new(-h.x, -h.y), Vec2::new(mid.x - win.x, h.y));
    part(Vec2::new(mid.x + win.x, -h.y), Vec2::new(h.x, h.y));
    part(
        Vec2::new(mid.x - win.x, -h.y),
        Vec2::new(mid.x + win.x, mid.y - win.y),
    );
    part(
        Vec2::new(mid.x - win.x, mid.y + win.y),
        Vec2::new(mid.x + win.x, h.y),
    );
    // Inside (the cabin's side, -Z): a bar across, and the hazard line.
    m.append(&slab(
        Vec3::new(-0.3, mid.y - win.y - 0.16, -h.z - 0.05),
        Vec3::new(0.3, mid.y - win.y - 0.12, -h.z - 0.02),
        HULL_DARK,
        Look::Metal,
    ));
    for z in [-h.z - 0.002, h.z + 0.002] {
        m.append(&slab(
            Vec3::new(-h.x, -h.y, z.min(z - 0.002 * z.signum())),
            Vec3::new(h.x, -h.y + 0.09, z.max(z - 0.002 * z.signum())),
            HAZARD,
            Look::Plain,
        ));
    }
    m
}

/// The hatch's window, in the slab's frame: see-through.
pub fn hatch_glass() -> Mesh {
    let (mid, win) = HATCH_WINDOW;
    at(
        Mesh::cuboid(Vec3::new(win.x, win.y, 0.012)),
        Vec3::new(mid.x, mid.y, 0.0),
    )
    .painted(PANE_TINT, Look::Metal)
}

/// Deck 7's door, in its own frame (`level::door_pose`): a slab with the
/// deck's number on the side the concourse sees.
pub fn door(locked: bool) -> Mesh {
    let h = DOOR_HALF;
    let mut m = Mesh::cuboid(h).painted([58, 66, 82], Look::Metal);
    // Shut to someone who has not been through intake, it says so: its
    // numeral unlit, its bars the red of the other decks' lamps, and
    // where to go first. (A blind player met a lit cyan 7 that did
    // nothing and was told nothing.)
    let (numeral, bars) = if locked {
        ([120, 128, 142], [190, 70, 60])
    } else {
        (DECK_LIGHT, DECK_LIGHT)
    };
    let face = |text: &str, cap: f32, y: f32| {
        build_text_mesh(text, cap, 2.0, numeral).transformed(Mat4::from_rotation_translation(
            Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
            Vec3::new(h.x + 0.002, y, 0.0),
        ))
    };
    m.append(&face("7", 0.42, 0.3));
    if locked {
        m.append(&face("INTAKE FIRST", 0.075, -0.18));
    }
    for y in [-h.y + 0.12, h.y - 0.12] {
        m.append(&slab(
            Vec3::new(-h.x - 0.003, y - 0.015, -h.z + 0.06),
            Vec3::new(h.x + 0.003, y + 0.015, h.z - 0.06),
            bars,
            Look::Glow,
        ));
    }
    m
}

const WATCH_CASE: [u8; 3] = [44, 48, 56];
const STRAP: [u8; 3] = [70, 58, 48];

/// The watch, in its own frame (its face up, +Y; its strap along X): a
/// small dark body, a lit rectangle of a screen, a button.
pub fn watch() -> Mesh {
    let h = WATCH_HALF;
    let mut m = Mesh::cuboid(h).painted(WATCH_CASE, Look::Metal);
    m.append(&slab(
        Vec3::new(-h.x + 0.004, h.y, -h.z + 0.004),
        Vec3::new(h.x - 0.004, h.y + 0.0012, h.z - 0.004),
        [70, 200, 215],
        Look::Glow,
    ));
    m.append(&slab(
        Vec3::new(-0.006, -0.003, -h.z - 0.004),
        Vec3::new(0.006, 0.003, -h.z),
        [200, 204, 210],
        Look::Metal,
    ));
    m
}

/// The watch's strap as it lies on the desk: a tab either side.
pub fn watch_tabs() -> Mesh {
    let h = WATCH_HALF;
    let mut m = Mesh::default();
    for side in [-1.0f32, 1.0] {
        m.append(&slab(
            Vec3::new((side * h.x).min(side * (h.x + 0.055)), -h.y, -0.012),
            Vec3::new((side * h.x).max(side * (h.x + 0.055)), -h.y + 0.004, 0.012),
            STRAP,
            Look::Plain,
        ));
    }
    m
}

/// How far across and through a wrist is, for the strap round it, m.
const WRIST_ROUND: Vec2 = Vec2::new(0.033, 0.024);

/// The strap as it is worn: a band round the wrist under the watch (the
/// forearm runs along Z).
pub fn watch_band() -> Mesh {
    let band = Mesh::tube(1.0, -0.012, 0.012, 14).two_sided();
    band.transformed(
        Mat4::from_translation(Vec3::new(0.0, -WATCH_HALF.y - WRIST_ROUND.y + 0.004, 0.0))
            * Mat4::from_scale(Vec3::new(WRIST_ROUND.x, WRIST_ROUND.y, 1.0))
            * Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2),
    )
    .painted(STRAP, Look::Plain)
}

/// The watch's arrow: a needle lying in the XZ plane, pointing -Z, on a
/// ring; lit, and seen from above and below.
pub fn needle() -> Mesh {
    let mut m = Mesh::default();
    let color = [255, 214, 110, Look::Glow as u8];
    let mut tri = |a: Vec3, b: Vec3, c: Vec3| {
        for (n, order) in [(Vec3::Y, [a, b, c]), (Vec3::NEG_Y, [a, c, b])] {
            let base = m.vertices.len() as u32;
            for p in order {
                m.vertices.push(Vertex {
                    pos: p.to_array(),
                    normal: n.to_array(),
                    color,
                });
            }
            m.indices.extend([base, base + 1, base + 2]);
        }
    };
    // The head, and a shaft with a notched tail.
    tri(
        Vec3::new(0.0, 0.0, -0.05),
        Vec3::new(-0.022, 0.0, -0.008),
        Vec3::new(0.022, 0.0, -0.008),
    );
    tri(
        Vec3::new(-0.007, 0.0, -0.008),
        Vec3::new(-0.007, 0.0, 0.042),
        Vec3::new(0.007, 0.0, 0.042),
    );
    tri(
        Vec3::new(-0.007, 0.0, -0.008),
        Vec3::new(0.007, 0.0, 0.042),
        Vec3::new(0.007, 0.0, -0.008),
    );
    let mut ring = Mesh::annulus(0.056, 0.059, -0.001, false, 28);
    ring.append(&Mesh::annulus(0.056, 0.059, -0.001, true, 28));
    m.append(&ring.painted([60, 150, 160], Look::Glow));
    m
}

/// The deck's grid of light: a line a metre on its floor, walls and
/// ceiling, clear of the arch.
pub fn grid() -> Mesh {
    let (c, h) = (DECK_CENTER, DECK_HALF);
    let (x0, x1, z0, z1) = (c.x - h.x, c.x + h.x, c.y - h.y, c.y + h.y);
    let top = DECK_HEIGHT;
    let (w, lift) = (0.008, 0.003);
    let mut m = Mesh::default();
    let mut bar = |lo: Vec3, hi: Vec3| {
        let (lo, hi) = (lo.min(hi), lo.max(hi));
        let half = (0.5 * (hi - lo)).max(Vec3::splat(w));
        m.append(&at(Mesh::cuboid(half), 0.5 * (lo + hi)));
    };
    let xs: Vec<f32> = (0..=(2.0 * h.x) as i32).map(|i| x0 + i as f32).collect();
    let zs: Vec<f32> = (0..=(2.0 * h.y) as i32).map(|i| z0 + i as f32).collect();
    let ys: Vec<f32> = (1..=top as i32).map(|i| i as f32).collect();
    for y in [lift, top - lift] {
        for &x in &xs {
            bar(Vec3::new(x, y, z0), Vec3::new(x, y, z1));
        }
        for &z in &zs {
            bar(Vec3::new(x0, y, z), Vec3::new(x1, y, z));
        }
    }
    for z in [z0 + lift, z1 - lift] {
        for &x in &xs {
            bar(Vec3::new(x, 0.0, z), Vec3::new(x, top, z));
        }
        for &y in &ys {
            bar(Vec3::new(x0, y, z), Vec3::new(x1, y, z));
        }
    }
    // West, and east round the arch.
    for &z in &zs {
        bar(Vec3::new(x0 + lift, 0.0, z), Vec3::new(x0 + lift, top, z));
        let in_arch = z > ARCH_Z.0 && z < ARCH_Z.1;
        let from = if in_arch { ARCH_TOP } else { 0.0 };
        bar(Vec3::new(x1 - lift, from, z), Vec3::new(x1 - lift, top, z));
    }
    for &y in &ys {
        bar(Vec3::new(x0 + lift, y, z0), Vec3::new(x0 + lift, y, z1));
        if y < ARCH_TOP {
            bar(
                Vec3::new(x1 - lift, y, z0),
                Vec3::new(x1 - lift, y, ARCH_Z.0),
            );
            bar(
                Vec3::new(x1 - lift, y, ARCH_Z.1),
                Vec3::new(x1 - lift, y, z1),
            );
        } else {
            bar(Vec3::new(x1 - lift, y, z0), Vec3::new(x1 - lift, y, z1));
        }
    }
    m.painted(DECK_LIGHT, Look::Glow)
}

/// The threshold: a sheet of the deck's light across the arch, seen from
/// both sides.
pub fn curtain() -> Mesh {
    // A block of light behind the doorway, 2.5 m into the room, a metre
    // and a half wider than the arch each side and as tall as the room,
    // not a sheet: a head leaning into the arch is inside the wall's
    // thickness, and looking down or along past the wall's inner face
    // it sees light, not the floor beyond (H36). From outside, the walls
    // hide all of it but the doorway.
    let half = Vec3::new(1.25, 0.5 * DECK_HEIGHT, 0.5 * (ARCH_Z.1 - ARCH_Z.0) + 1.5);
    at(
        Mesh::cuboid(half),
        Vec3::new(THRESHOLD_X - half.x, half.y, 0.5 * (ARCH_Z.0 + ARCH_Z.1)),
    )
    .painted(DECK_LIGHT, Look::Glow)
}

/// A sheet of water a metre square about the origin, its top at y = 0:
/// scaled to the water it is.
pub fn water() -> Mesh {
    at(
        Mesh::cuboid(Vec3::new(0.5, 0.01, 0.5)),
        Vec3::new(0.0, -0.01, 0.0),
    )
    .painted([52, 104, 112], Look::Metal)
}

/// The guide's projection, feet at the origin, facing -Z: a figure of the
/// deck's light on a ring of it.
pub fn guide() -> Mesh {
    let mut m = Mesh::default();
    let ball = |scale: Vec3, p: Vec3| shaped(Mesh::sphere(1.0, 6, 10), scale, p);
    // A long coat, a body, shoulders, a head, arms at the sides.
    m.append(&at(Mesh::tube(0.15, 0.1, 0.95, 10), Vec3::ZERO));
    m.append(&ball(
        Vec3::new(0.18, 0.34, 0.12),
        Vec3::new(0.0, 1.12, 0.0),
    ));
    m.append(&ball(Vec3::new(0.21, 0.07, 0.11), Vec3::new(0.0, 1.4, 0.0)));
    m.append(&ball(Vec3::splat(0.105), Vec3::new(0.0, 1.63, 0.0)));
    for side in [-1.0f32, 1.0] {
        m.append(&shaped(
            Mesh::sphere(1.0, 4, 6),
            Vec3::new(0.045, 0.3, 0.05),
            Vec3::new(side * 0.235, 1.1, 0.0),
        ));
    }
    let mut m = m.painted(DECK_LIGHT, Look::Ghost);
    m.append(&Mesh::annulus(0.26, 0.31, 0.008, false, 24).painted(DECK_LIGHT, Look::Glow));
    m
}

/// What is left where the deck makes or unmakes a thing: a ball of its
/// light, a metre across.
pub fn shimmer() -> Mesh {
    Mesh::sphere(0.5, 6, 10).painted(DECK_LIGHT, Look::Glow)
}

// ---------------------------------------------------------------------
// The crowd.
// ---------------------------------------------------------------------

/// A box under `model`, `half` its size, its far end (+Y) `taper` of its
/// near end's: flat-shaded, straight into `m`.
fn boxed(m: &mut Mesh, model: Mat4, half: Vec3, taper: f32, color: [u8; 3]) {
    let color = [color[0], color[1], color[2], Look::Plain as u8];
    for (n, u, v) in [
        (Vec3::X, Vec3::NEG_Z, Vec3::Y),
        (Vec3::NEG_X, Vec3::Z, Vec3::Y),
        (Vec3::Y, Vec3::X, Vec3::NEG_Z),
        (Vec3::NEG_Y, Vec3::X, Vec3::Z),
        (Vec3::Z, Vec3::X, Vec3::Y),
        (Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y),
    ] {
        let corner = |su: f32, sv: f32| {
            let s = n + u * su + v * sv;
            let k = if s.y > 0.0 { taper } else { 1.0 };
            model.transform_point3(Vec3::new(s.x * half.x * k, s.y * half.y, s.z * half.z * k))
        };
        let c = [
            corner(-1.0, -1.0),
            corner(1.0, -1.0),
            corner(1.0, 1.0),
            corner(-1.0, 1.0),
        ];
        let normal = (c[1] - c[0])
            .cross(c[3] - c[0])
            .normalize_or(Vec3::Y)
            .to_array();
        let base = m.vertices.len() as u32;
        for p in c {
            m.vertices.push(Vertex {
                pos: p.to_array(),
                normal,
                color,
            });
        }
        m.indices.extend([0, 1, 2, 0, 2, 3].map(|k| base + k));
    }
}

/// A head: a ball of few faces under `model`.
fn ball(m: &mut Mesh, unit: &Mesh, model: Mat4, color: [u8; 3]) {
    let base = m.vertices.len() as u32;
    for v in &unit.vertices {
        m.vertices.push(Vertex {
            pos: model.transform_point3(Vec3::from(v.pos)).to_array(),
            normal: model
                .transform_vector3(Vec3::from(v.normal))
                .normalize_or(Vec3::Y)
                .to_array(),
            color: [color[0], color[1], color[2], Look::Plain as u8],
        });
    }
    m.indices.extend(unit.indices.iter().map(|k| base + k));
}

/// What someone wears and how they are built: a top, legs, skin, hair,
/// how tall and how broad (of 1), and what else.
#[derive(Clone, Copy)]
struct Wear {
    top: [u8; 3],
    legs: [u8; 3],
    skin: [u8; 3],
    hair: [u8; 3],
    tall: f32,
    broad: f32,
    extra: Extra,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Extra {
    None,
    /// A long coat (the Institute's white ones, mostly).
    Coat,
    Skirt,
    Bag,
    Cap,
}

const SKIN: [[u8; 3]; 5] = [
    [236, 198, 168],
    [198, 150, 118],
    [150, 104, 78],
    [104, 72, 56],
    [222, 178, 140],
];
const HAIR: [[u8; 3]; 5] = [
    [40, 32, 28],
    [92, 62, 40],
    [168, 132, 78],
    [70, 70, 76],
    [140, 60, 40],
];
const TOPS: [[u8; 3]; 12] = [
    [58, 104, 150],
    [176, 70, 60],
    [236, 236, 230],
    [222, 170, 60],
    [70, 130, 96],
    [120, 84, 140],
    [40, 52, 72],
    [240, 240, 236],
    [206, 110, 70],
    [86, 150, 160],
    [150, 156, 166],
    [196, 96, 130],
];
const LEGS: [[u8; 3]; 4] = [[44, 50, 66], [84, 78, 70], [36, 38, 42], [110, 100, 82]];

/// One of the dozen looks the crowd has (`Person::look`); the clerk is a
/// thirteenth (`CLERK_LOOK`): the desk's dark jacket and cap.
fn wear(look: u8) -> Wear {
    // The cook: kitchen whites, a cap.
    if look == COOK_LOOK {
        return Wear {
            top: [240, 240, 234],
            legs: [44, 44, 48],
            skin: SKIN[2],
            hair: HAIR[1],
            tall: 1.02,
            broad: 1.1,
            extra: Extra::Cap,
        };
    }
    if look == GUIDE_LOOK {
        return Wear {
            top: [62, 104, 70],
            legs: [110, 100, 82],
            skin: SKIN[3],
            hair: HAIR[3],
            tall: 0.98,
            broad: 0.96,
            extra: Extra::None,
        };
    }
    if look == CLERK_LOOK {
        return Wear {
            top: [34, 72, 86],
            legs: [36, 38, 42],
            skin: SKIN[1],
            hair: HAIR[0],
            tall: 1.0,
            broad: 1.0,
            extra: Extra::Cap,
        };
    }
    let k = look as usize % 12;
    Wear {
        top: TOPS[k],
        legs: LEGS[(k * 7 + 1) % 4],
        skin: SKIN[(k * 3 + 2) % 5],
        hair: HAIR[(k * 2 + 1) % 5],
        tall: [0.95, 1.0, 1.06, 0.98, 1.03, 0.92][k % 6],
        broad: [0.94, 1.0, 1.12, 0.9][(k * 5 + 1) % 4],
        extra: match k {
            2 | 7 => Extra::Coat,
            5 | 11 => Extra::Skirt,
            0 | 4 | 9 => Extra::Bag,
            _ => Extra::None,
        },
    }
}

/// The look the clerk has, and the cook.
pub const CLERK_LOOK: u8 = 12;
pub const COOK_LOOK: u8 = 13;
/// Tamsin as the range has her (H34): a warden's green jacket.
pub const GUIDE_LOOK: u8 = 14;

/// How someone holds themselves this frame: the legs' swing (`stride`,
/// 0 to 1; `None` standing), each arm's angle forward from hanging
/// (radians; `None`: swung with the walk, or hanging), a sway of the
/// body, and whether the arm waves.
#[derive(Clone, Copy, Default)]
struct Stance {
    stride: Option<f32>,
    arms: [Option<f32>; 2],
    sway: f32,
    wave: f32,
}

/// Adds a figure to `m`: feet at `at`, facing `yaw`.
fn figure(m: &mut Mesh, unit: &Mesh, at: Vec3, yaw: f32, w: Wear, s: Stance) {
    let (t, b) = (w.tall, w.broad);
    let hip = 0.88 * t;
    let (swing, bob) = match s.stride {
        Some(p) => {
            let a = p * std::f32::consts::TAU;
            (Some(a), 0.018 * (2.0 * a).cos())
        }
        None => (None, 0.0),
    };
    let root = Mat4::from_translation(at + Vec3::Y * bob)
        * Mat4::from_rotation_y(-yaw)
        * Mat4::from_rotation_z(s.sway);
    let lean = if swing.is_some() { 0.06 } else { 0.0 };
    // Legs: a thigh, a shin that bends as the foot comes forward, a foot.
    for (k, side) in [(0, -1.0f32), (1, 1.0)] {
        let (thigh, knee) = match swing {
            Some(a) => {
                let a = a + k as f32 * std::f32::consts::PI;
                (0.48 * a.sin(), 0.85 * a.cos().max(0.0))
            }
            None => (0.0, 0.0),
        };
        let len = 0.43 * t;
        let joint = root
            * Mat4::from_translation(Vec3::new(side * 0.095 * b, hip, 0.0))
            * Mat4::from_rotation_x(thigh);
        boxed(
            m,
            joint * Mat4::from_translation(Vec3::Y * -0.5 * len),
            Vec3::new(0.075 * b, 0.5 * len, 0.08 * b),
            1.15,
            w.legs,
        );
        let shin = joint * Mat4::from_translation(Vec3::Y * -len) * Mat4::from_rotation_x(-knee);
        boxed(
            m,
            shin * Mat4::from_translation(Vec3::Y * -0.5 * len),
            Vec3::new(0.06 * b, 0.5 * len, 0.065 * b),
            1.15,
            w.legs,
        );
        boxed(
            m,
            shin * Mat4::from_translation(Vec3::new(0.0, -len + 0.03, -0.055)),
            Vec3::new(0.05 * b, 0.035, 0.125),
            1.0,
            [38, 36, 36],
        );
    }
    // Hips and a body that is wider at the shoulders.
    let body = root * Mat4::from_translation(Vec3::Y * hip) * Mat4::from_rotation_x(lean);
    boxed(
        m,
        body * Mat4::from_translation(Vec3::Y * 0.04),
        Vec3::new(0.17 * b, 0.1, 0.105 * b),
        1.0,
        w.legs,
    );
    let chest = 0.27 * t;
    boxed(
        m,
        body * Mat4::from_translation(Vec3::Y * (0.12 + chest)),
        Vec3::new(0.165 * b, chest, 0.1 * b),
        1.2,
        w.top,
    );
    match w.extra {
        // A coat or a skirt: from the waist to the knee, wider below.
        Extra::Coat | Extra::Skirt => {
            let long = if w.extra == Extra::Coat { 0.27 } else { 0.21 };
            boxed(
                m,
                body * Mat4::from_translation(Vec3::Y * (0.14 - long)),
                Vec3::new(0.21 * b, long, 0.14 * b),
                0.82,
                if w.extra == Extra::Coat {
                    w.top
                } else {
                    w.legs
                },
            );
        }
        Extra::Bag => boxed(
            m,
            body * Mat4::from_translation(Vec3::new(0.2 * b, 0.02, 0.02)),
            Vec3::new(0.05, 0.12, 0.15),
            1.0,
            [96, 70, 44],
        ),
        Extra::None | Extra::Cap => {}
    }
    // Arms from the shoulders: swung against the legs, or held where the
    // stance has them.
    let shoulder = 0.12 + 2.0 * chest - 0.05;
    for (k, side) in [(0, -1.0f32), (1, 1.0)] {
        let angle = s.arms[k].unwrap_or_else(|| match swing {
            Some(a) => -0.4 * (a + k as f32 * std::f32::consts::PI).sin(),
            None => 0.04,
        });
        let waving = if s.arms[k].is_some() { s.wave } else { 0.0 };
        let len = 0.56 * t;
        let joint = body
            * Mat4::from_translation(Vec3::new(side * (0.2 * b + 0.045), shoulder, 0.0))
            * Mat4::from_rotation_z(side * (0.07 + waving))
            * Mat4::from_rotation_x(angle);
        boxed(
            m,
            joint * Mat4::from_translation(Vec3::Y * -0.5 * len),
            Vec3::new(0.045 * b, 0.5 * len, 0.05 * b),
            1.2,
            w.top,
        );
        boxed(
            m,
            joint * Mat4::from_translation(Vec3::Y * -(len + 0.04)),
            Vec3::new(0.04, 0.05, 0.045),
            1.0,
            w.skin,
        );
    }
    // A neck, a head, hair on it.
    let neck = body * Mat4::from_translation(Vec3::Y * (0.12 + 2.0 * chest));
    boxed(
        m,
        neck * Mat4::from_translation(Vec3::Y * 0.03),
        Vec3::new(0.04, 0.05, 0.045),
        1.0,
        w.skin,
    );
    let head = neck * Mat4::from_translation(Vec3::Y * 0.16) * Mat4::from_rotation_x(-lean);
    ball(
        m,
        unit,
        head * Mat4::from_scale(Vec3::new(0.092, 0.112, 0.1)),
        w.skin,
    );
    // Eyes: which way they face, from across the atrium.
    for side in [-1.0f32, 1.0] {
        boxed(
            m,
            head * Mat4::from_translation(Vec3::new(side * 0.036, 0.012, -0.088)),
            Vec3::new(0.011, 0.012, 0.008),
            1.0,
            [30, 28, 30],
        );
    }
    let (hair, color) = if w.extra == Extra::Cap {
        (Vec3::new(0.1, 0.035, 0.11), w.top)
    } else {
        (Vec3::new(0.097, 0.05, 0.104), w.hair)
    };
    boxed(
        m,
        head * Mat4::from_translation(Vec3::new(0.0, 0.085, 0.012)),
        hair,
        0.8,
        color,
    );
    if w.extra == Extra::Cap {
        // Its peak.
        boxed(
            m,
            head * Mat4::from_translation(Vec3::new(0.0, 0.06, -0.12)),
            Vec3::new(0.085, 0.008, 0.045),
            1.0,
            color,
        );
    } else {
        // Down the back of the head.
        boxed(
            m,
            head * Mat4::from_translation(Vec3::new(0.0, 0.0, 0.075)),
            Vec3::new(0.09, 0.09, 0.035),
            0.9,
            color,
        );
    }
}

/// How far off the crowd is still drawn, m.
const PEOPLE_FAR: f32 = 70.0;

/// The crowd and the staff (the clerk, the cook: each with their look)
/// this frame, as one mesh: each a figure of a dozen boxes and a head,
/// posed by where they are in their stride. Rebuilt every frame and drawn
/// in one call (`stage`; DECISIONS H27).
pub fn people(people: &[Person], staff: &[(ClerkView, u8)], time: f32, eye: Vec3) -> Mesh {
    let unit = Mesh::sphere(1.0, 3, 6);
    let mut m = Mesh::default();
    for (k, p) in people.iter().enumerate() {
        if (p.at - eye).length() > PEOPLE_FAR {
            continue;
        }
        let phase = k as f32 * 1.7;
        let stance = match p.kind {
            PersonKind::Walking => Stance {
                stride: Some(p.stride),
                ..Stance::default()
            },
            // Stopped for someone: a shift of the weight, no more.
            PersonKind::Waiting => Stance {
                sway: 0.015 * (time * 1.1 + phase).sin(),
                ..Stance::default()
            },
            // One of a pair: a sway, and a hand that talks, in turns.
            PersonKind::Talking => {
                let turn = ((time * 0.35 + phase).sin() > 0.0) == (k % 2 == 0);
                let hand = 0.75 + 0.3 * (time * 3.1 + phase).sin();
                Stance {
                    sway: 0.03 * (time * 0.9 + phase).sin(),
                    arms: [None, turn.then_some(hand)],
                    ..Stance::default()
                }
            }
        };
        figure(&mut m, &unit, p.at, p.yaw, wear(p.look), stance);
    }
    for &(c, look) in staff {
        if (c.at - eye).length() > PEOPLE_FAR {
            continue;
        }
        let mut stance = Stance {
            sway: 0.012 * (time * 0.8).sin(),
            ..Stance::default()
        };
        if c.hailing {
            // An arm up, waving the new arrival over.
            stance.arms[1] = Some(2.75);
            stance.wave = 0.22 + 0.2 * (time * 7.0).sin();
        } else if c.offering {
            // A hand out toward the watch on the desk (at their right).
            stance.arms[1] = Some(0.95 + 0.04 * (time * 2.0).sin());
        } else if c.speaking {
            stance.arms[1] = Some(0.55 + 0.2 * (time * 3.3).sin());
        }
        figure(&mut m, &unit, c.at, c.yaw, wear(look), stance);
    }
    m
}

// ---------------------------------------------------------------------
// The place Deck 7 shows while its program runs.
// ---------------------------------------------------------------------

/// How far outside the range's flat ground (`level::RANGE`) a point is,
/// m (0 inside it).
fn outside_range(x: f32, z: f32) -> f32 {
    let (lo, hi) = RANGE;
    let dx = (lo.x - x).max(x - hi.x).max(0.0);
    let dz = (lo.y - z).max(z - hi.y).max(0.0);
    dx.hypot(dz)
}

/// The range's land: level wherever the program's floor is (the
/// simulation's ground there is flat), rising steeply at its edge over
/// the rim of rock that holds a teleport in, to hills, and low to the
/// north, where the trail goes.
fn range_height(x: f32, z: f32) -> f32 {
    let d = outside_range(x, z);
    if d <= 0.0 {
        return 0.0;
    }
    let north = if z < RANGE.0.y { 0.55 } else { 1.0 };
    let cell = |k: f32| hash((x / k).floor() as i32, (z / k).floor() as i32, 31) - 0.5;
    let bank = 7.5 * (d / 4.0).min(1.0).powf(0.7);
    let hills = 46.0 * north * ((d - 6.0) / 160.0).clamp(0.0, 1.0).powf(1.2);
    let rough = (d / 20.0).min(1.0) * (2.4 * cell(17.0) + 0.8 * cell(6.0));
    bank + hills * (1.0 + 0.5 * cell(53.0)) + rough
}

const STRAW: [u8; 3] = [196, 176, 104];
const MEADOW: [[u8; 3]; 3] = [[96, 142, 70], [112, 152, 76], [84, 130, 66]];

/// An archery butt at `at` (its foot), facing south to the shooter: a
/// straw round on three legs, its rings painted.
fn butt(at: Vec3, size: f32) -> Mesh {
    let mut m = Mesh::default();
    let up = Vec3::Y * (0.9 * size + 0.35);
    let face = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2 - 0.12);
    m.append(
        &Mesh::cylinder(0.62 * size, 0.16, 12)
            .transformed(Mat4::from_rotation_translation(face, at + up))
            .painted(STRAW, Look::Wall),
    );
    for (k, (r, color)) in [
        (0.56, [238, 238, 232]),
        (0.44, [40, 40, 44]),
        (0.32, [64, 128, 196]),
        (0.2, [200, 62, 52]),
        (0.09, [240, 200, 70]),
    ]
    .into_iter()
    .enumerate()
    {
        m.append(
            &Mesh::disc(r * size, 0.082 + 0.002 * k as f32, false, 12)
                .transformed(Mat4::from_rotation_translation(face, at + up))
                .painted(color, Look::Plain),
        );
    }
    for (dx, dz) in [(-0.45, 0.25), (0.45, 0.25), (0.0, -0.55)] {
        m.append(&limb(
            at + Vec3::new(dx * size, -0.1, dz * size),
            at + up - Vec3::Y * 0.1,
            0.035,
        ));
    }
    m
}

/// A pole at `at` with a pennant that takes the wind.
fn pennant(at: Vec3, tall: f32, color: [u8; 3]) -> Mesh {
    let mut m = at_y(Mesh::tube(0.025, 0.0, tall, 5), at).painted([226, 226, 220], Look::Plain);
    let mut flag = Mesh::default();
    let c = [color[0], color[1], color[2], Look::Plain as u8];
    let top = at + Vec3::Y * tall;
    for (n, order) in [(Vec3::Z, [0, 1, 2]), (Vec3::NEG_Z, [0, 2, 1])] {
        let corners = [top, top - Vec3::Y * 0.42, top + Vec3::new(1.15, -0.21, 0.0)];
        let base = flag.vertices.len() as u32;
        for k in order {
            flag.vertices.push(Vertex {
                pos: corners[k].to_array(),
                normal: n.to_array(),
                color: c,
            });
        }
        flag.indices.extend([base, base + 1, base + 2]);
    }
    m.append(&swaying(flag, |p| 1.4 * (p.x - at.x).max(0.0)));
    m
}

fn at_y(m: Mesh, p: Vec3) -> Mesh {
    at(m, p)
}

/// The stops of the trail through the range, start to end.
fn trail() -> [Vec3; 4] {
    [START, DRIFT_SPOT, LEDGE_SPOT, BELL_SPOT]
}

/// How far `p` is from the trail (in plan), m.
fn off_trail(x: f32, z: f32) -> f32 {
    let p = Vec2::new(x, z);
    trail()
        .windows(2)
        .map(|w| {
            let (a, b) = (Vec2::new(w[0].x, w[0].z), Vec2::new(w[1].x, w[1].z));
            let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
            (p - (a + (b - a) * t)).length()
        })
        .fold(f32::MAX, f32::min)
}

/// Deck 7's program: open country, the range. A meadow as wide as a
/// valley, a mown trail across it from the gate to the meadow's stop,
/// the rock and the ridge, a pennant at each stop; the gate's frame
/// standing alone in the grass behind; hills all round (they hide the
/// rim of rock that ends it), trees, far peaks. Drawn only while the
/// player is in it, about `level::PROGRAM`.
pub fn range() -> Mesh {
    let mut m = Mesh::default();
    let (lo, hi) = RANGE;
    // The land: a grid, fine at the range's edge and coarse far off;
    // flat (and on the simulation's ground) within it.
    let mut xs: Vec<f32> = [-320.0, -210.0, -150.0, -115.0, -97.0, -88.0, -83.0]
        .map(|d| lo.x + 80.0 + d)
        .to_vec();
    let mut x = lo.x;
    while x < hi.x {
        xs.push(x);
        x += 10.0;
    }
    xs.extend([0.0, 3.0, 8.0, 17.0, 35.0, 65.0, 120.0, 230.0].map(|d| hi.x + d));
    let mut zs: Vec<f32> = [-320.0, -210.0, -150.0, -115.0, -97.0, -88.0, -83.0]
        .map(|d| lo.y + 80.0 + d)
        .to_vec();
    let mut z = lo.y;
    while z < hi.y {
        zs.push(z);
        z += 10.0;
    }
    zs.extend([0.0, 3.0, 8.0, 17.0, 35.0, 65.0, 120.0, 230.0].map(|d| hi.y + d));
    let land = Look::Wall as u8;
    let mid = 0.5 * (lo + hi);
    for (i, w) in xs.windows(2).enumerate() {
        for (j, v) in zs.windows(2).enumerate() {
            let p = |x: f32, z: f32| Vec3::new(x, range_height(x, z), z);
            let quad = [p(w[0], v[0]), p(w[1], v[0]), p(w[1], v[1]), p(w[0], v[1])];
            for tri in [[0usize, 2, 1], [0, 3, 2]] {
                let [a, b, c] = tri.map(|k| quad[k]);
                let n = (b - a).cross(c - a).normalize_or(Vec3::Y);
                let (n, order) = if n.y < 0.0 {
                    (-n, [a, c, b])
                } else {
                    (n, [a, b, c])
                };
                let centre = (a + b + c) / 3.0;
                let d = outside_range(centre.x, centre.z);
                let tone = MEADOW[(hash(i as i32, j as i32, 33) * 2.99) as usize];
                // Dry grass up the banks; rock showing where it is
                // steep; blue with distance.
                let dry = (d / 30.0).clamp(0.0, 0.45);
                let rocky = ((0.75 - n.y) / 0.3).clamp(0.0, 0.6);
                let far = (Vec2::new(centre.x, centre.z) - mid).length();
                let haze = ((far - 120.0) / 220.0).clamp(0.0, 0.7);
                let mix = |k: usize| {
                    let c = tone[k] as f32 * (1.0 - dry) + STRAW[k] as f32 * dry;
                    let c = c * (1.0 - rocky) + ROCK[k] as f32 * rocky;
                    (c * (1.0 - haze) + [150.0, 172.0, 190.0][k] * haze) as u8
                };
                let color = [mix(0), mix(1), mix(2), land];
                let base = m.vertices.len() as u32;
                for q in order {
                    m.vertices.push(Vertex {
                        pos: q.to_array(),
                        normal: n.to_array(),
                        color,
                    });
                }
                m.indices.extend([base, base + 1, base + 2]);
            }
        }
    }
    // The trail: a mown strip, stop to stop, a little lighter.
    let stops = trail();
    for w in stops.windows(2) {
        let (a, b) = (w[0], w[1]);
        let along = (b - a).normalize();
        let side = Vec3::new(-along.z, 0.0, along.x) * 0.8;
        let (a, b) = (a - along * 0.8, b + along * 0.8);
        let base = m.vertices.len() as u32;
        for q in [a - side, b - side, b + side, a + side] {
            m.vertices.push(Vertex {
                pos: (q + Vec3::Y * 0.012).to_array(),
                normal: Vec3::Y.to_array(),
                color: [150, 168, 96, Look::Wall as u8],
            });
        }
        m.indices.extend([0, 2, 1, 0, 3, 2].map(|k| base + k));
    }
    // A pennant beside each stop, to make for across the grass.
    for (k, at) in stops.iter().enumerate().skip(1) {
        let color = [[212, 70, 56], [240, 200, 70], [96, 176, 240]][(k - 1) % 3];
        m.append(&pennant(*at + Vec3::new(1.3, 0.0, -0.6), 2.8, color));
    }
    // The program's own fixed pieces, but its ground and its rim (the
    // land above is those): the gate's frame, the bench, the ledge's
    // rock, the bell's rock and frame.
    let pieces: Vec<Piece> = level::parts()
        .into_iter()
        .filter(|(p, part)| {
            *part == Part::Range
                && p.surface != Surface::Floor
                && p.half.x < 20.0
                && p.half.z < 20.0
        })
        .map(|(p, _)| p)
        .collect();
    m.append(&pieces_mesh(&pieces, &[]));
    // Old butts off to the sides of the meadow, from some other day's
    // shooting; nothing of today's.
    for (x, z, size) in [(-14.0, -6.0, 1.0), (13.0, -9.0, 1.2), (-34.0, -20.0, 1.5)] {
        m.append(&butt(Vec3::new(x, 0.0, z + PROGRAM.z), size));
    }
    // A marquee off to the east: something built, at a middle distance.
    let tent = Vec3::new(19.0, 0.0, -14.0 + PROGRAM.z);
    m.append(&slab(
        tent + Vec3::new(-2.6, -0.4, -1.8),
        tent + Vec3::new(2.6, 2.1, 1.8),
        [236, 230, 214],
        Look::Wall,
    ));
    m.append(
        &tapered(Vec3::new(3.0, 0.8, 2.2), 0.12)
            .transformed(Mat4::from_translation(tent + Vec3::Y * 2.9))
            .painted([196, 78, 62], Look::Wall),
    );
    // Trees: copses along the edges of the meadow and up the banks, none
    // on the trail or where the arrows fly.
    let mut k = 0usize;
    for i in 0..60 {
        let x = lo.x - 30.0 + (hi.x - lo.x + 60.0) * hash(i, 0, 35);
        let z = lo.y - 30.0 + (hi.y - lo.y + 60.0) * hash(i, 1, 35);
        let d = outside_range(x, z);
        let edge = (x - lo.x).min(hi.x - x).min(z - lo.y).min(hi.y - z);
        // Inside, only near the edge; outside, up the bank's foot.
        if !(d > 3.0 || edge < 9.0) || d > 30.0 || off_trail(x, z) < 12.0 {
            continue;
        }
        let shot = (x - START.x).abs() < 35.0 && z < START.z && z > DRIFT_Z - 10.0;
        let birds = (Vec2::new(x, z) - Vec2::new(BIRDS_AROUND.x, BIRDS_AROUND.z)).length()
            < BIRDS_RADIUS + 6.0;
        let tented = (x - tent.x).abs() < 5.5 && (z - tent.z).abs() < 4.5;
        if shot || birds || tented {
            continue;
        }
        let ground = Vec3::new(x, range_height(x, z), z);
        m.append(&tree(
            ground,
            5.0 + 4.5 * hash(i, 2, 35),
            1.7 + 1.3 * hash(i, 3, 35),
            k,
            1,
        ));
        k += 1;
    }
    // Far peaks, pale, all round but to the north-west, where the ridge
    // is against the sky.
    let c = Vec3::new(mid.x, 0.0, mid.y);
    for i in 0..10 {
        let a = (0.05 + 0.75 * i as f32 / 9.0) * std::f32::consts::TAU;
        let r = 330.0 + 40.0 * hash(i, 4, 35);
        let tall = 50.0 + 40.0 * hash(i, 5, 35);
        let at = c + Vec3::new(r * a.cos(), 0.5 * tall - 2.0, r * a.sin());
        m.append(
            &tapered(Vec3::new(60.0, 0.5 * tall, 60.0), 0.06)
                .transformed(Mat4::from_translation(at))
                .painted([138, 158, 182], Look::Plain),
        );
    }
    m
}

/// The bell on the ridge, its middle at the origin: bronze, its mouth
/// down, on a yoke.
pub fn bell() -> Mesh {
    let mut m = Mesh::default();
    let h = BELL_HALF;
    let bronze = [176, 132, 62];
    // A flared cup in bands, narrow at the crown.
    let bands = [
        (1.0, -1.0),
        (0.92, -0.75),
        (0.74, -0.35),
        (0.62, 0.1),
        (0.58, 0.55),
    ];
    for w in bands.windows(2) {
        let (r0, y0) = w[0];
        let (r1, y1) = w[1];
        let mut band = Mesh::tube(1.0, y0 * h.y, y1 * h.y, 14);
        for v in &mut band.vertices {
            let t = ((v.pos[1] / h.y) - y0) / (y1 - y0);
            let r = h.x * (r0 + (r1 - r0) * t);
            let flat = Vec2::new(v.pos[0], v.pos[2]).normalize_or_zero();
            v.pos[0] = flat.x * r;
            v.pos[2] = flat.y * r;
        }
        m.append(&band);
    }
    m.append(&Mesh::disc(0.58 * h.x, 0.55 * h.y, false, 14));
    m.append(&Mesh::annulus(0.0, h.x, -h.y, true, 14));
    let mut m = m.painted(bronze, Look::Metal);
    // The yoke, and the clapper's ball in the mouth.
    m.append(&slab(
        Vec3::new(-0.18, 0.55 * h.y, -0.06),
        Vec3::new(0.18, h.y, 0.06),
        [70, 52, 36],
        Look::Wood,
    ));
    m.append(
        &at(Mesh::sphere(0.07, 4, 6), Vec3::Y * (-0.8 * h.y)).painted([60, 54, 46], Look::Metal),
    );
    m
}

/// A paper bird's body, its middle at the origin, flying -Z: a folded
/// dart of white paper. Its wings are [`bird_wing`], beaten by the stage.
pub fn bird_body() -> Mesh {
    let mut m = Mesh::default();
    let paper = [244, 242, 232, Look::Plain as u8];
    // A keel (two faces, both ways), nose to tail, and a tail fin up.
    let tris = [
        [
            Vec3::new(0.0, 0.0, -0.22),
            Vec3::new(0.0, -0.06, 0.05),
            Vec3::new(0.0, 0.0, 0.2),
        ],
        [
            Vec3::new(0.0, 0.0, 0.12),
            Vec3::new(0.0, 0.0, 0.24),
            Vec3::new(0.0, 0.11, 0.26),
        ],
    ];
    for t in tris {
        for (n, order) in [(Vec3::X, [0, 1, 2]), (Vec3::NEG_X, [0, 2, 1])] {
            let base = m.vertices.len() as u32;
            for k in order {
                m.vertices.push(Vertex {
                    pos: t[k].to_array(),
                    normal: n.to_array(),
                    color: paper,
                });
            }
            m.indices.extend([base, base + 1, base + 2]);
        }
    }
    m
}

/// A paper bird's right wing, its root along the body at the origin,
/// reaching +X: a triangle seen from both sides (mirrored for the left).
pub fn bird_wing() -> Mesh {
    let mut m = Mesh::default();
    let paper = [232, 230, 220, Look::Plain as u8];
    let t = [
        Vec3::new(0.0, 0.0, -0.12),
        Vec3::new(0.0, 0.0, 0.14),
        Vec3::new(0.3, 0.0, 0.1),
    ];
    for (n, order) in [(Vec3::Y, [0, 1, 2]), (Vec3::NEG_Y, [0, 2, 1])] {
        let base = m.vertices.len() as u32;
        for k in order {
            m.vertices.push(Vertex {
                pos: t[k].to_array(),
                normal: n.to_array(),
                color: paper,
            });
        }
        m.indices.extend([base, base + 1, base + 2]);
    }
    m
}

/// The cafeteria's signs: its name over the doorway from the atrium, and
/// the day's board on the wall behind the counter.
fn cafe_signs() -> Mesh {
    let mut m = Mesh::default();
    let (c0, _) = CAFE;
    let door_z = 0.5 * (CAFE_DOOR_Z.0 + CAFE_DOOR_Z.1);
    let name = build_text_mesh("CAFETERIA", 0.16, 3.0, [238, 232, 214]);
    m.append(&name.transformed(Mat4::from_rotation_translation(
        Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2),
        Vec3::new(c0.x - GLASS_THICK - 0.02, CAFE_DOOR_TOP + 0.3, door_z),
    )));
    let north = CAFE.0.y + 0.005;
    let board = Vec3::new(COUNTER.x, 2.25, north);
    m.append(&slab(
        board + Vec3::new(-1.3, -0.5, 0.0),
        board + Vec3::new(1.3, 0.5, 0.02),
        [36, 40, 38],
        Look::Plain,
    ));
    let today = build_text_mesh("TODAY", 0.11, 2.0, [238, 232, 214]);
    m.append(&today.transformed(Mat4::from_translation(board + Vec3::new(0.0, 0.3, 0.03))));
    let foods: Vec<String> = Food::ALL.iter().map(|f| f.name().to_uppercase()).collect();
    let list = build_text_mesh(&foods.join("  "), 0.075, 2.4, [214, 226, 196]);
    m.append(&list.transformed(Mat4::from_translation(board + Vec3::new(0.0, -0.05, 0.03))));
    m
}

/// How near a wall a hand or the head brings its grid up, m, and how far
/// across the patch is at the wall.
const GRID_NEAR: f32 = 0.7;
const GRID_PATCH: f32 = 1.45;

/// The room's real walls, shown while the deck shows a place: for each
/// of `probes` (a hand, the head, an arrow stuck in a wall: where it is,
/// and how bright, 0 to 1), the lines of the deck's metre grid on any
/// wall or the ceiling within reach of it, clipped to a round patch that
/// is brightest in its middle. Rebuilt each frame; often empty.
pub fn wall_grid(probes: &[(Vec3, f32)]) -> Mesh {
    let (c, h) = (DECK_CENTER, DECK_HALF);
    let lo = Vec3::new(c.x - h.x, 0.0, c.y - h.y);
    let hi = Vec3::new(c.x + h.x, DECK_HEIGHT, c.y + h.y);
    let (w, lift) = (0.008, 0.004);
    let mut m = Mesh::default();
    // The walls: the axis each is across (0 x, 1 y, 2 z) and where.
    let walls = [
        (0usize, lo.x + lift),
        (0, hi.x - lift),
        (2, lo.z + lift),
        (2, hi.z - lift),
        (1, hi.y - lift),
    ];
    for &(p, bright) in probes {
        for (axis, plane) in walls {
            let d = (p[axis] - plane).abs();
            if d > GRID_NEAR {
                continue;
            }
            let near = 1.0 - d / GRID_NEAR;
            let reach = GRID_PATCH * near.sqrt();
            let level = (bright * near).clamp(0.0, 1.0);
            let color = DECK_LIGHT.map(|k| (k as f32 * level.powf(0.45)) as u8);
            // The two ways along the wall.
            let (u, v) = match axis {
                0 => (2, 1),
                1 => (0, 2),
                _ => (0, 1),
            };
            for (along, across) in [(u, v), (v, u)] {
                let first = (p[across] - reach - lo[across]).ceil() as i32;
                let last = (p[across] + reach - lo[across]).floor() as i32;
                for k in first..=last {
                    let line = lo[across] + k as f32;
                    if line < lo[across] - 1e-3 || line > hi[across] + 1e-3 {
                        continue;
                    }
                    let off = line - p[across];
                    let half = (reach * reach - off * off).max(0.0).sqrt();
                    let (a, b) = (
                        (p[along] - half).max(lo[along]),
                        (p[along] + half).min(hi[along]),
                    );
                    if b - a < 0.05 {
                        continue;
                    }
                    let mut mid = Vec3::ZERO;
                    let mut size = Vec3::splat(w);
                    mid[axis] = plane;
                    mid[across] = line;
                    mid[along] = 0.5 * (a + b);
                    size[along] = 0.5 * (b - a);
                    m.append(&at(Mesh::cuboid(size), mid).painted(color, Look::Glow));
                }
            }
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn triangles(m: &Mesh) -> usize {
        m.indices.len() / 3
    }

    #[test]
    fn the_level_is_light_enough_for_a_quest_1() {
        let s = statics();
        assert!(
            triangles(&s) < 32_000,
            "the statics are {} triangles",
            triangles(&s)
        );
        assert!(triangles(&s) > 5_000, "and there is a jungle");
        assert!(triangles(&grid()) < 2_500);
        assert!(triangles(&guide()) < 1_200);
        // Level 1's own: small beside the land. (The shuttle is glass on
        // six sides, with a post at each corner.)
        let fixed = [deck_shell(), glass(), shuttle(), shuttle_glass(), hatch()];
        let fixed: usize = fixed.iter().map(triangles).sum();
        assert!(
            fixed < 1_900,
            "{fixed} triangles of deck, glass and shuttle"
        );
        assert!(triangles(&range()) < 9_000, "{}", triangles(&range()));
        let bird = triangles(&bird_body()) + 2 * triangles(&bird_wing());
        assert!(bird < 20 && triangles(&bell()) < 300);
    }

    #[test]
    fn a_full_crowd_is_one_light_mesh() {
        let g = hd_sim::Game::new(vp_sim::Tuning::default());
        let crowd = people(g.people(), &[(g.clerk(), CLERK_LOOK)], 1.0, Vec3::ZERO);
        let each = triangles(&crowd) / (g.people().len() + 1);
        assert!(g.people().len() >= 12, "{} people", g.people().len());
        assert!((150..=290).contains(&each), "{each} triangles a person");
        assert!(triangles(&crowd) < 5_000, "{}", triangles(&crowd));
    }

    #[test]
    fn the_deck_is_an_empty_room_and_the_range_is_drawn_apart() {
        // Floor, ceiling, three whole walls, the east wall in three, the
        // arch's sill: nothing stands in it.
        let shell = plain(Of::Shell);
        assert_eq!(shell.len(), 9, "{shell:#?}");
        // Nothing of the pavilion, the land or the range is the deck's.
        let all = level::parts().len();
        let glass = level::glass().len();
        let count = |part: Part| level::parts().iter().filter(|(_, k)| *k == part).count();
        assert_eq!(
            plain(Of::World).len()
                + 9
                + glass
                + count(Part::Shuttle)
                + count(Part::Range)
                + count(Part::Deck5)
                + count(Part::Deck6)
                + count(Part::Hill),
            all
        );
    }

    #[test]
    fn the_range_is_flat_where_it_is_walked_and_hides_its_rim() {
        // Where the simulation's ground is, the drawn ground is too.
        for at in [START, DRIFT_SPOT, LEDGE_SPOT, BELL_SPOT, ARRIVAL] {
            assert_eq!(range_height(at.x, at.z), 0.0, "{at}");
        }
        // A few metres past the edge the land is over the rim's rock (six
        // metres), and far off it is hills.
        let (lo, hi) = RANGE;
        for (x, z) in [
            (lo.x - 4.0, 0.5 * (lo.y + hi.y)),
            (hi.x + 4.0, 0.5 * (lo.y + hi.y)),
            (0.0, hi.y + 4.0),
            (-20.0, lo.y - 4.0),
        ] {
            assert!(
                range_height(x, z) > 6.0,
                "({x}, {z}): {}",
                range_height(x, z)
            );
        }
        assert!(range_height(0.0, hi.y + 150.0) > 25.0);
        // The trail goes stop to stop, and no tree stands on it.
        assert!(off_trail(START.x, START.z) < 0.01);
        assert!(off_trail(BELL_SPOT.x, BELL_SPOT.z) < 0.01);
    }

    #[test]
    fn the_walls_grid_shows_only_near_what_touches_it() {
        // Mid-room: nothing.
        let mid = Vec3::new(0.0, 1.4, -0.5);
        assert!(wall_grid(&[(mid, 1.0)]).indices.is_empty());
        // A hand at the west wall: lines on that wall, about the hand.
        let west = DECK_CENTER.x - DECK_HALF.x;
        let hand = Vec3::new(west + 0.2, 1.3, 0.2);
        let patch = wall_grid(&[(hand, 1.0)]);
        assert!(!patch.indices.is_empty());
        for v in &patch.vertices {
            let p = Vec3::from(v.pos);
            assert!((p.x - west).abs() < 0.05, "on the wall: {p}");
            assert!(
                (p - hand).length() < GRID_PATCH + 0.3,
                "about the hand: {p}"
            );
        }
    }

    #[test]
    fn no_tree_stands_where_the_player_walks() {
        assert!(!wooded(ROOM_MIDDLE.x, ROOM_MIDDLE.z));
        assert!(!wooded(BANK.x - 1.5, BANK.y));
        assert!(!wooded(HUT.x, HUT.z));
        assert!(!wooded(COUNTER.x, COUNTER.z));
        // Halfway from the arch to the bank.
        assert!(!wooded(13.0, 2.0));
        // Behind the deck, and over the river, there is. (This looked
        // at (-5, -10) before the pavilion was built: Deck 6 stands
        // there now.)
        assert!(wooded(-10.0, 0.0));
        assert!(wooded(30.0, 0.0));
        // Nothing grows in the pavilion, in the decks beside it, on the
        // pad, on the path, in the shuttle or under its way down.
        assert!(!wooded(-5.0, -10.0));
        assert!(!wooded(DESK.x, DESK.z));
        assert!(!wooded(CABIN.x, CABIN.z));
        assert!(!wooded(0.5 * (PATH.0.x + PATH.1.x), -25.0));
        assert!(!wooded(LANDING.0.x - 2.0, LANDING.0.y - 2.0));
        assert!(!wooded(CABIN.x + DESCENT_FROM.x, CABIN.z + DESCENT_FROM.z));
    }

    #[test]
    fn the_grid_leaves_the_arch_clear() {
        let g = grid();
        let (z0, z1) = ARCH_Z;
        for v in &g.vertices {
            let p = Vec3::from(v.pos);
            let in_arch = p.x > DECK_HALF.x - 0.05
                && p.z > z0 + 0.05
                && p.z < z1 - 0.05
                && p.y > 0.05
                && p.y < ARCH_TOP - 0.05;
            assert!(!in_arch, "a line crosses the arch at {p}");
        }
    }
}
