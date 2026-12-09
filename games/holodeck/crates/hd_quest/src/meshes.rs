//! What this game draws beyond the playground's props and hands: the
//! level with its jungle, the deck's grid of light, the threshold, the
//! water, the guide's projection, the surveyor.

use glam::{Mat4, Quat, Vec2, Vec3};
use hd_sim::level::{self, *};
use vp_quest::mesh::{Look, Mesh, pieces_mesh};
use vp_quest::text::build_text_mesh;

const LEAF: [[u8; 3]; 3] = [[44, 96, 52], [58, 118, 60], [36, 82, 58]];
const BARK: [u8; 3] = [92, 68, 46];
const FERN: [u8; 3] = [66, 128, 64];
const ROCK: [u8; 3] = [104, 106, 100];
const GRASS: [u8; 3] = [74, 112, 62];
const BED: [u8; 3] = [58, 62, 52];
/// The hut's lantern: warm against the storm's grey.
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

/// Rain, as hard as it gets (the stage draws it thinner by its opacity).
pub fn rain() -> Mesh {
    weather(420, 0.012, 0.55, [210, 225, 235], Look::Rain, 21)
}

/// Motes adrift in the air: pollen outdoors in fair weather, the deck's
/// own sparks inside it (the stage colours them).
pub fn motes() -> Mesh {
    weather(110, 0.035, 0.035, [255, 255, 255], Look::Mote, 22)
}

/// Whether a tree may stand at (`x`, `z`): not on the deck, the concourse,
/// the open ground between them and the river, the water or the hollow.
fn wooded(x: f32, z: f32) -> bool {
    let within = |lo: Vec2, hi: Vec2, pad: f32| {
        x > lo.x - pad && x < hi.x + pad && z > lo.y - pad && z < hi.y + pad
    };
    let deck = within(DECK_CENTER - DECK_HALF, DECK_CENTER + DECK_HALF, 1.6);
    let concourse = within(CONCOURSE.0, CONCOURSE.1, 1.4);
    // The meadow from the concourse to the bank, and the cut's country.
    let meadow = x > 9.0 && x < RIVER_X.0 + 0.2 && z > -5.0 && z < 16.5;
    let river = x > RIVER_X.0 - 1.2 && x < RIVER_X.1 + 1.0;
    !(deck || concourse || meadow || river)
}

/// The level's fixed pieces and its dressing, as one mesh: the land beyond
/// what is walked on, the jungle, rocks on the banks, the deck's signs.
pub fn statics() -> Mesh {
    // The level's pieces as the playground draws them, but for the grass:
    // a floor to the simulation (somewhere to land), turf to the eye, not
    // a floor's metre lines.
    let (turf, built): (Vec<_>, Vec<_>) =
        level::pieces().into_iter().partition(|p| p.color == GRASS);
    let mut m = pieces_mesh(&built, &[]);
    for p in &turf {
        m.append(
            &Mesh::cuboid(p.half)
                .transformed(Mat4::from_rotation_translation(p.turn, p.center))
                .painted(p.color, Look::Wall),
        );
    }
    let slab = |lo: Vec3, hi: Vec3, color: [u8; 3], look: Look| {
        at(Mesh::cuboid(0.5 * (hi - lo)), 0.5 * (lo + hi)).painted(color, look)
    };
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
    // The land goes on: round the walked ground, with the river running
    // through it north and south.
    let (g0, g1) = GROUND;
    let far = 90.0;
    let east = RIVER_X.1 + 9.0;
    let y = GROUND_Y - 0.01;
    for (lo, hi) in [
        (Vec2::new(-far, -far), Vec2::new(g0.x, far)),
        (Vec2::new(g0.x, -far), Vec2::new(RIVER_X.0, g0.y)),
        (Vec2::new(g0.x, g1.y), Vec2::new(RIVER_X.0, far)),
    ] {
        m.append(&slab(
            Vec3::new(lo.x, y - 0.5, lo.y),
            Vec3::new(hi.x, y, hi.y),
            GRASS,
            Look::Plain,
        ));
    }
    for (lo, hi) in [
        (Vec2::new(RIVER_X.1, -far), Vec2::new(far, g0.y)),
        (Vec2::new(RIVER_X.1, g1.y), Vec2::new(far, far)),
        (Vec2::new(east, g0.y), Vec2::new(far, g1.y)),
    ] {
        m.append(&slab(
            Vec3::new(lo.x, y - 0.5, lo.y),
            Vec3::new(hi.x, FAR_BANK_Y, hi.y),
            [38, 74, 44],
            Look::Plain,
        ));
    }
    for (z0, z1) in [(-far, g0.y), (g1.y, far)] {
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
        for cz in -8..=8 {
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
            let limbs = if near || (x - HAUL_SPOT.x).abs() < 13.0 && (z - HAUL_SPOT.z).abs() < 12.0
            {
                3
            } else {
                1
            };
            m.append(&tree(Vec3::new(x, ground, z), height, crown, k, limbs));
            k += 1;
        }
    }
    // A wall of it far off, so the land has an end that is not the sky.
    for i in 0..28 {
        let a = i as f32 / 28.0 * std::f32::consts::TAU;
        let r = 58.0 + 6.0 * hash(i, 0, 6);
        let c = Vec3::new(10.0 + r * a.cos(), 0.0, 2.0 + r * a.sin());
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
        if in_cut || built || x > RIVER_X.0 - 0.3 {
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
        if !far && z > HAUL_SPOT.z - 2.0 && z < CUT_A.1.y + 0.6 {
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
        if side == 0 && z > HAUL_SPOT.z - 2.5 && z < CUT_A.1.y + 0.6 {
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

    // The deck's signs: over the arch outside, and on the wall the player
    // first faces.
    let arch_z = 0.5 * (ARCH_Z.0 + ARCH_Z.1);
    let sign = build_text_mesh("DECK 7", 0.22, 3.0, DECK_LIGHT);
    m.append(&sign.transformed(Mat4::from_rotation_translation(
        Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        Vec3::new(THRESHOLD_X + 0.5 * WALL + 0.01, ARCH_TOP + 0.5, arch_z),
    )));
    let north = DECK_CENTER.y - DECK_HALF.y;
    let words = build_text_mesh("ORIENTATION", 0.16, 4.0, DECK_LIGHT);
    m.append(&words.transformed(Mat4::from_translation(Vec3::new(0.0, 2.9, north + 0.01))));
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
    let half = Vec3::new(0.004, 0.5 * ARCH_TOP, 0.5 * (ARCH_Z.1 - ARCH_Z.0));
    at(
        Mesh::cuboid(half),
        Vec3::new(THRESHOLD_X, half.y, 0.5 * (ARCH_Z.0 + ARCH_Z.1)),
    )
    .painted(DECK_LIGHT, Look::Glow)
}

/// The pad the case is hauled onto: a ring of light on the floor.
pub fn pad() -> Mesh {
    Mesh::annulus(PAD_RADIUS - 0.07, PAD_RADIUS, 0.006, false, 40)
        .transformed(Mat4::from_translation(PAD))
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

/// The surveyor on the hut's porch, feet at the origin, facing -Z: khaki,
/// a wide hat.
pub fn surveyor() -> Mesh {
    let mut m = Mesh::default();
    let khaki = [168, 150, 104];
    m.append(&at(Mesh::cylinder(0.11, 0.8, 8), Vec3::Y * 0.4).painted([70, 78, 60], Look::Plain));
    m.append(
        &shaped(
            Mesh::sphere(1.0, 5, 8),
            Vec3::new(0.19, 0.3, 0.13),
            Vec3::Y * 1.08,
        )
        .painted(khaki, Look::Plain),
    );
    m.append(&at(Mesh::sphere(0.1, 5, 8), Vec3::Y * 1.5).painted([196, 150, 118], Look::Plain));
    m.append(&at(Mesh::cylinder(0.2, 0.02, 12), Vec3::Y * 1.58).painted(khaki, Look::Plain));
    m.append(&at(Mesh::cylinder(0.1, 0.09, 10), Vec3::Y * 1.63).painted(khaki, Look::Plain));
    for side in [-1.0f32, 1.0] {
        m.append(
            &at(
                Mesh::cuboid(Vec3::new(0.04, 0.22, 0.04)),
                Vec3::new(side * 0.23, 1.08, 0.0),
            )
            .painted(khaki, Look::Plain),
        );
    }
    m
}

/// What is left where the deck makes or unmakes a thing: a ball of its
/// light, a metre across.
pub fn shimmer() -> Mesh {
    Mesh::sphere(0.5, 6, 10).painted(DECK_LIGHT, Look::Glow)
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
            triangles(&s) < 30_000,
            "the statics are {} triangles",
            triangles(&s)
        );
        assert!(triangles(&s) > 5_000, "and there is a jungle");
        assert!(triangles(&grid()) < 2_500);
        assert!(triangles(&guide()) < 1_200);
    }

    #[test]
    fn no_tree_stands_where_the_player_walks_or_the_log_floats() {
        assert!(!wooded(START.x, START.z));
        assert!(!wooded(HAUL_SPOT.x, HAUL_SPOT.z));
        assert!(!wooded(LOG_START.x, LOG_START.z));
        assert!(!wooded(HUT.x, HUT.z));
        assert!(!wooded(MOUTH.x, MOUTH.z));
        // Halfway from the arch to the bank.
        assert!(!wooded(13.0, 2.0));
        // Behind the deck, and over the river, there is.
        assert!(wooded(-5.0, -10.0));
        assert!(wooded(30.0, 0.0));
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
