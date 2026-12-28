//! The Works: what the Institute is below its pavilion. West of the rim
//! (`level::RIM_X`) the land falls away to a valley, and the Institute
//! goes down it: five levels stepped into the hill, each a terrace on the
//! roof of the one below, with tunnel mouths into the hill at the bottom;
//! and on the valley's floor the yards: hangars, tanks, a landing field,
//! a rail line, two stacks tall enough to be seen from the pad.
//!
//! All of it is seen and none of it is reached (the simulation holds only
//! a slab for the hillside, `level::Part::Hill`): from the shuttle on its
//! way down, from the overlook at the rim, from the pavilion's gallery.

use glam::{Mat4, Quat, Vec3};
use hd_sim::level::{LIFT, LIFT_HALF, RIM_LIP, RIM_X, SLOPE_RUN, VALLEY_Y, hill_y};
use vp_quest::mesh::{Look, Mesh, Vertex};
use vp_quest::text::build_text_mesh;

/// How far the land is drawn, m.
const FAR: f32 = 420.0;
/// The levels built down the hill: how many, how far out from the rim the
/// first one's face is and each next one's beyond it, how far below the
/// rim the first one's roof is and each next one's below that, m.
pub const TIERS: usize = 5;
const TIER_OUT: f32 = 12.0;
const TIER_STEP: f32 = 13.0;
const TIER_ROOF: f32 = -1.0;
const TIER_DROP: f32 = 9.0;
/// From and to along the rim (z): two wings, with the lift's cutting
/// between them.
const WINGS: [(f32, f32); 2] = [(-78.0, -30.0), (-23.0, 44.0)];
const TIER_Z: (f32, f32) = (WINGS[0].0, WINGS[1].1);

const CONCRETE: [u8; 3] = [156, 154, 148];
const ROOF: [u8; 3] = [176, 174, 166];
const FIN: [u8; 3] = [112, 114, 116];
const WINDOW: [u8; 3] = [120, 168, 186];
const LIT: [u8; 3] = [214, 226, 220];
const DARK: [u8; 3] = [30, 33, 41];
const STEEL: [u8; 3] = [150, 156, 164];
const WARM: [u8; 3] = [255, 214, 140];
const BEACON: [u8; 3] = [255, 70, 50];

/// The face of level `i` (x) and its roof (y).
pub fn tier(i: usize) -> (f32, f32) {
    (
        RIM_X - TIER_OUT - TIER_STEP * i as f32,
        TIER_ROOF - TIER_DROP * i as f32,
    )
}

/// Where level `i`'s roof ends against the hill (x): the face of the
/// level above it, or for the first the rim's lip.
fn tier_back(i: usize) -> f32 {
    if i == 0 {
        RIM_X - RIM_LIP
    } else {
        tier(i - 1).0
    }
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How high the land is west of the rim at (x, z): the hill's own line
/// (`level::hill_y`), cut back under the levels where they stand, rolling
/// a little away from them, and rising again far off as the valley's
/// other side.
pub fn land_y(x: f32, z: f32) -> f32 {
    let d = RIM_X - x;
    let mut y = hill_y(x);
    if z > TIER_Z.0 && z < TIER_Z.1 {
        // Under a level's roof the hill is cut away: never above the
        // roof of the level this far out.
        let i = (((d - TIER_OUT) / TIER_STEP).floor() + 1.0).clamp(0.0, TIERS as f32 - 1.0);
        if d >= RIM_LIP {
            y = y.min(tier(i as usize).1 - 0.3);
        }
    }
    // Away from the built part, and past the yards, it rolls.
    let wild = smooth(((z - 10.0).abs() - 90.0) / 50.0).max(smooth((d - 200.0) / 50.0));
    let roll = (0.031 * z).sin() * (0.017 * x).cos() + 0.5 * (0.07 * z + 1.3).sin();
    y += 3.0 * wild * roll * smooth(d / 30.0);
    // The far side.
    let far = smooth((d - 190.0) / 230.0);
    y + 110.0 * far * far
}

/// The land west of the rim: one sheet, finer near the rim and the
/// levels, grass that goes to rock where it is steep.
pub fn hillside() -> Mesh {
    let mut ds = vec![0.0, 2.0];
    for i in 0..=TIERS {
        ds.push(TIER_OUT + TIER_STEP * (i as f32 - 1.0));
    }
    ds.extend([
        SLOPE_RUN, 112.0, 140.0, 170.0, 206.0, 250.0, 300.0, 356.0, FAR,
    ]);
    let mut zs = vec![
        -FAR, -320.0, -240.0, -180.0, -140.0, -110.0, -85.0, -62.0, -42.0,
    ];
    zs.retain(|&z| z < TIER_Z.0 - 4.0);
    zs.extend([
        TIER_Z.0 - 0.05,
        TIER_Z.0 + 0.05,
        -54.0,
        WINGS[0].1,
        WINGS[1].0,
    ]);
    zs.extend([-6.0, 10.0, 26.0, TIER_Z.1 - 0.05, TIER_Z.1 + 0.05]);
    zs.extend([62.0, 85.0, 115.0, 150.0]);
    zs.extend([200.0, 270.0, 340.0, FAR]);
    let at = |d: f32, z: f32| Vec3::new(RIM_X - d, land_y(RIM_X - d, z) - 0.01, z);
    let mut m = Mesh::default();
    for &d in &ds {
        for &z in &zs {
            let p = at(d, z);
            // The slope here, by a metre either way.
            let dx = at(d + 1.0, z).y - at((d - 1.0).max(0.0), z).y;
            let dz = at(d, z + 1.0).y - at(d, z - 1.0).y;
            let n = Vec3::new(-dx / (1.0 + d.min(1.0)), 1.0, -dz / 2.0).normalize();
            let steep = 1.0 - n.y;
            let k = 0.9 + 0.2 * ((0.37 * p.x).sin() * (0.29 * z).cos());
            let grass = Vec3::new(74.0, 112.0, 62.0) * k;
            let rock = Vec3::new(128.0, 122.0, 112.0);
            let c = grass.lerp(rock, smooth((steep - 0.12) / 0.2));
            m.vertices.push(Vertex {
                pos: p.to_array(),
                normal: n.to_array(),
                color: [c.x as u8, c.y as u8, c.z as u8, Look::Plain as u8],
            });
        }
    }
    let row = zs.len() as u32;
    for a in 0..ds.len() as u32 - 1 {
        for b in 0..row - 1 {
            let (p, q) = (a * row + b, (a + 1) * row + b);
            m.indices.extend([p, p + 1, q + 1, p, q + 1, q]);
        }
    }
    m
}

fn slab(lo: Vec3, hi: Vec3, color: [u8; 3], look: Look) -> Mesh {
    Mesh::cuboid(0.5 * (hi - lo))
        .transformed(Mat4::from_translation(0.5 * (lo + hi)))
        .painted(color, look)
}

/// A box from `a` to `b` (its middle line), `wide` across and `tall`.
fn beam(a: Vec3, b: Vec3, wide: f32, tall: f32, color: [u8; 3], look: Look) -> Mesh {
    let along = b - a;
    let turn = Quat::from_rotation_arc(Vec3::X, along.normalize_or(Vec3::X));
    Mesh::cuboid(Vec3::new(0.5 * along.length(), 0.5 * tall, 0.5 * wide))
        .transformed(Mat4::from_rotation_translation(turn, 0.5 * (a + b)))
        .painted(color, look)
}

/// Words on a wall that faces west, read from the valley and the air.
fn facing_west(text: &str, tall: f32, at: Vec3, color: [u8; 3]) -> Mesh {
    build_text_mesh(text, tall, 0.0, color).transformed(Mat4::from_rotation_translation(
        Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2),
        at,
    ))
}

/// The levels down the hill.
fn tiers(m: &mut Mesh) {
    for (w, i) in (0..WINGS.len()).flat_map(|w| (0..TIERS).map(move |i| (w, i))) {
        let (z0, z1) = WINGS[w];
        let (x, roof) = tier(i);
        let back = tier_back(i);
        let foot = (roof - TIER_DROP - 2.0).max(VALLEY_Y - 0.5);
        // The body, under its roof; the roof a little paler, a parapet
        // along its edge.
        m.append(&slab(
            Vec3::new(x, foot, z0),
            Vec3::new(back + 0.5, roof - 0.25, z1),
            CONCRETE,
            Look::Wall,
        ));
        m.append(&slab(
            Vec3::new(x - 0.4, roof - 0.25, z0 - 0.3),
            Vec3::new(back + 0.5, roof, z1 + 0.3),
            ROOF,
            Look::Plain,
        ));
        m.append(&slab(
            Vec3::new(x - 0.4, roof, z0 - 0.3),
            Vec3::new(x - 0.25, roof + 1.0, z1 + 0.3),
            STEEL,
            Look::Metal,
        ));
        // Two rows of glass along its face, the upper one lit; fins
        // between the bays.
        for (k, (a, b)) in [(1.3, 3.5), (5.0, 7.2)].into_iter().enumerate() {
            m.append(&slab(
                Vec3::new(x - 0.06, roof - b, z0 + 1.0),
                Vec3::new(x, roof - a, z1 - 1.0),
                if k == 0 { LIT } else { WINDOW },
                if k == 0 { Look::Glow } else { Look::Metal },
            ));
        }
        let bays = ((z1 - z0) / 8.5).round() as usize;
        for k in 0..=bays {
            let z = z0 + 1.0 + (z1 - z0 - 2.0) * k as f32 / bays as f32;
            m.append(&slab(
                Vec3::new(x - 0.5, roof - 8.2, z - 0.3),
                Vec3::new(x, roof - 0.25, z + 0.3),
                FIN,
                Look::Wall,
            ));
        }
        // Its end on the lift's cutting, which the overlook sees: a row
        // of glass.
        let (end, out) = if w == 0 { (z1, 0.06) } else { (z0, -0.06) };
        m.append(&slab(
            Vec3::new(x + 1.5, roof - 3.5, end.min(end + out)),
            Vec3::new(back - 0.5, roof - 1.3, end.max(end + out)),
            WINDOW,
            Look::Metal,
        ));
        // Its name, on its face beside the cutting.
        if w == 1 {
            m.append(&facing_west(
                &format!("B{}", i + 1),
                2.4,
                Vec3::new(x - 0.56, roof - 6.0, z0 + 5.2),
                [232, 234, 228],
            ));
        }
        // On its roof: decks, as the pavilion has, each with its lamp,
        // and a skylight between them.
        let deep = back - x;
        for k in 0..((z1 - z0 - 10.0) / 16.0) as usize + 1 {
            let z = z0 + 7.0 + 16.0 * k as f32 + 2.0 * (i % 2) as f32;
            // The first roof, under the overlook, keeps low: nothing on
            // it stands in the way of the view down.
            if i == 0 || (i + k) % 3 == 2 {
                m.append(&slab(
                    Vec3::new(x + 2.5, roof, z - 3.0),
                    Vec3::new(x + deep.min(8.0), roof + 0.5, z + 3.0),
                    LIT,
                    Look::Glow,
                ));
                continue;
            }
            m.append(&slab(
                Vec3::new(x + 2.0, roof, z - 5.0),
                Vec3::new(x + deep.min(10.5) - 0.5, roof + 3.6, z + 5.0),
                DARK,
                Look::Wall,
            ));
            m.append(&slab(
                Vec3::new(x + 1.94, roof + 2.4, z - 0.5),
                Vec3::new(x + 2.0, roof + 2.5, z + 0.5),
                if (i + k) % 2 == 0 {
                    BEACON
                } else {
                    [90, 225, 235]
                },
                Look::Glow,
            ));
        }
    }
    // The tunnels into the hill, at the foot of the lowest level: dark
    // mouths, a lit lintel over each, a road out of each.
    let (x, _) = tier(TIERS - 1);
    for z in [-12.0, 10.0, 32.0] {
        m.append(&slab(
            Vec3::new(x - 0.62, VALLEY_Y, z - 4.0),
            Vec3::new(x - 0.5, VALLEY_Y + 5.6, z + 4.0),
            [12, 14, 18],
            Look::Plain,
        ));
        m.append(&slab(
            Vec3::new(x - 0.7, VALLEY_Y + 5.6, z - 4.4),
            Vec3::new(x - 0.5, VALLEY_Y + 6.1, z + 4.4),
            WARM,
            Look::Glow,
        ));
        m.append(&slab(
            Vec3::new(x - 40.0, VALLEY_Y - 0.2, z - 3.0),
            Vec3::new(x - 0.5, VALLEY_Y + 0.12, z + 3.0),
            [84, 86, 88],
            Look::Plain,
        ));
    }
}

/// The yards on the valley's floor.
fn yards(m: &mut Mesh) {
    let y = VALLEY_Y;
    let edge = RIM_X - SLOPE_RUN;
    // The apron everything stands on.
    m.append(&slab(
        Vec3::new(edge - 110.0, y - 0.4, -78.0),
        Vec3::new(edge + 2.0, y + 0.08, 64.0),
        [118, 118, 112],
        Look::Plain,
    ));
    // Two hangars, their doors toward the hill, one open and lit.
    for (k, z) in [-62.0f32, 20.0].into_iter().enumerate() {
        let x = edge - 62.0;
        m.append(&slab(
            Vec3::new(x, y, z),
            Vec3::new(x + 34.0, y + 13.0, z + 40.0),
            [172, 176, 180],
            Look::Metal,
        ));
        m.append(&slab(
            Vec3::new(x - 1.0, y + 13.0, z - 1.0),
            Vec3::new(x + 35.0, y + 14.2, z + 41.0),
            [132, 138, 146],
            Look::Metal,
        ));
        m.append(&slab(
            Vec3::new(x + 34.0, y, z + 9.0),
            Vec3::new(x + 34.1, y + 9.5, z + 31.0),
            if k == 0 { WARM } else { [70, 76, 86] },
            if k == 0 { Look::Glow } else { Look::Metal },
        ));
    }
    // Tanks in a row, and the pipe that joins them.
    for k in 0..4 {
        let at = Vec3::new(edge - 86.0, y + 5.5, -68.0 + 16.0 * k as f32);
        m.append(
            &Mesh::cylinder(6.5, 11.0, 12)
                .transformed(Mat4::from_translation(at))
                .painted([226, 226, 218], Look::Metal),
        );
    }
    m.append(&slab(
        Vec3::new(edge - 78.0, y + 1.0, -70.0),
        Vec3::new(edge - 77.0, y + 2.0, -19.0),
        STEEL,
        Look::Metal,
    ));
    // The landing field: three pads, a shuttle like the one that brought
    // you standing on one of them.
    for k in 0..3 {
        let at = Vec3::new(edge - 16.0, y + 0.2, -64.0 + 18.0 * k as f32);
        m.append(
            &Mesh::cylinder(7.0, 0.3, 6)
                .transformed(Mat4::from_translation(at))
                .painted([104, 106, 108], Look::Plain),
        );
        if k == 1 {
            m.append(
                &Mesh::cylinder(2.4, 2.4, 6)
                    .transformed(Mat4::from_translation(at + Vec3::Y * 1.5))
                    .painted(WINDOW, Look::Metal),
            );
            m.append(
                &Mesh::cylinder(2.9, 0.25, 6)
                    .transformed(Mat4::from_translation(at + Vec3::Y * 2.85))
                    .painted([198, 202, 208], Look::Metal),
            );
        }
    }
    // Two stacks, tall enough to stand over the rim, a red lamp on each;
    // and a mast.
    for (x, z, top) in [
        (edge - 40.0, -6.0, 15.0f32),
        (edge - 47.0, -6.0, 11.0),
        (edge - 14.0, 58.0, 24.0),
    ] {
        let r = if top > 20.0 { 0.35 } else { 1.7 };
        m.append(&slab(
            Vec3::new(x - r, y, z - r),
            Vec3::new(x + r, top, z + r),
            if top > 20.0 { STEEL } else { [196, 190, 180] },
            Look::Wall,
        ));
        m.append(&slab(
            Vec3::new(x - r - 0.2, top, z - r - 0.2),
            Vec3::new(x + r + 0.2, top + 0.9, z + r + 0.2),
            BEACON,
            Look::Glow,
        ));
    }
    // The rail line along the valley, and a train standing on it.
    m.append(&slab(
        Vec3::new(edge - 104.0, y + 0.08, -FAR),
        Vec3::new(edge - 101.0, y + 0.3, FAR),
        [70, 66, 60],
        Look::Plain,
    ));
    for k in 0..6 {
        let z = -30.0 + 13.5 * k as f32;
        m.append(&slab(
            Vec3::new(edge - 104.0, y + 0.6, z),
            Vec3::new(edge - 101.0, y + 4.0, z + 12.5),
            if k == 0 {
                [214, 162, 36]
            } else {
                [96 + 12 * (k as u8 % 3), 104, 112]
            },
            Look::Metal,
        ));
    }
    // Stacked crates in the south yard.
    for k in 0..10 {
        let (a, b) = ((k % 5) as f32, (k / 5) as f32);
        let lo = Vec3::new(edge - 30.0 + 7.0 * a, y + 0.08, 30.0 + 4.0 * b);
        let tall = if k % 3 == 0 { 5.2 } else { 2.6 };
        m.append(&slab(
            lo,
            lo + Vec3::new(6.0, tall, 2.6),
            [[188, 84, 60], [60, 110, 150], [200, 170, 70]][k % 3],
            Look::Metal,
        ));
    }
    // Lamps on poles about the apron.
    for k in 0..10 {
        let x = edge - 8.0 - 22.0 * (k / 2) as f32;
        let z = if k % 2 == 0 { -76.0 } else { 62.0 };
        m.append(&slab(
            Vec3::new(x - 0.15, y, z - 0.15),
            Vec3::new(x + 0.15, y + 11.0, z + 0.15),
            FIN,
            Look::Metal,
        ));
        m.append(&slab(
            Vec3::new(x - 0.9, y + 11.0, z - 0.4),
            Vec3::new(x + 0.9, y + 11.3, z + 0.4),
            WARM,
            Look::Glow,
        ));
    }
}

/// The lift down the hill beside the levels: its house at the rim (the
/// level's own piece, dressed here), its two rails down the slope, and
/// its two cars, one up and one down.
fn lift(m: &mut Mesh) {
    let (c, h) = (LIFT, LIFT_HALF);
    // The house's door (shut) and its board, toward the pad's path.
    let east = c.x + h.x;
    m.append(&slab(
        Vec3::new(east, 0.0, c.z - 0.7),
        Vec3::new(east + 0.03, 2.2, c.z + 0.7),
        [58, 66, 82],
        Look::Metal,
    ));
    m.append(&slab(
        Vec3::new(east, 2.3, c.z - 0.6),
        Vec3::new(east + 0.03, 2.36, c.z + 0.6),
        BEACON,
        Look::Glow,
    ));
    let words = build_text_mesh("LOWER LEVELS", 0.16, 0.0, [226, 232, 236]);
    m.append(&words.transformed(Mat4::from_rotation_translation(
        Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        Vec3::new(east + 0.012, 2.66, c.z),
    )));
    let staff = build_text_mesh("STAFF ONLY", 0.09, 0.0, [226, 190, 70]);
    m.append(&staff.transformed(Mat4::from_rotation_translation(
        Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        Vec3::new(east + 0.035, 1.5, c.z),
    )));
    // The rails: straight runs from point to point down the hill's line,
    // a little over the ground, on a tie at each point.
    let line = |d: f32| {
        let x = RIM_X - d;
        Vec3::new(x, hill_y(x) + 0.7, c.z)
    };
    let stops = [0.0, 2.2, 12.0, 24.0, 38.0, 54.0, 70.0, SLOPE_RUN + 6.0];
    for pair in stops.windows(2) {
        let (a, b) = (line(pair[0]), line(pair[1]));
        for side in [-0.8, 0.8] {
            let off = Vec3::Z * side;
            m.append(&beam(a + off, b + off, 0.16, 0.2, STEEL, Look::Metal));
        }
        m.append(&slab(
            b - Vec3::new(0.2, 1.2, 1.1),
            b + Vec3::new(0.2, 0.0, 1.1),
            FIN,
            Look::Wall,
        ));
    }
    // The cars: glass boxes that ride level on the slope.
    for d in [30.0, 64.0] {
        let at = line(d) + Vec3::Y * 0.35;
        m.append(&slab(
            at - Vec3::new(2.2, 0.0, 1.3),
            at + Vec3::new(2.2, 0.5, 1.3),
            [198, 202, 208],
            Look::Metal,
        ));
        m.append(&slab(
            at + Vec3::new(-2.1, 0.5, -1.2),
            at + Vec3::new(2.1, 2.4, 1.2),
            WINDOW,
            Look::Metal,
        ));
        m.append(&slab(
            at + Vec3::new(-2.3, 2.4, -1.4),
            at + Vec3::new(2.3, 2.62, 1.4),
            [198, 202, 208],
            Look::Metal,
        ));
    }
}

/// Pipes from the plateau down to the yards, south of the levels, held
/// just over the hill on their saddles.
fn pipes(m: &mut Mesh) {
    for (k, z) in [48.0f32, 50.2, -44.0].into_iter().enumerate() {
        let line = |d: f32| {
            let x = RIM_X - d;
            Vec3::new(x, land_y(x, z) + 0.9, z)
        };
        let stops = [1.0, 2.6, 12.0, 26.0, 42.0, 58.0, 74.0, SLOPE_RUN + 20.0];
        for pair in stops.windows(2) {
            m.append(&beam(
                line(pair[0]),
                line(pair[1]),
                0.9,
                0.9,
                [[206, 200, 188], [150, 156, 164], [188, 120, 70]][k],
                Look::Metal,
            ));
        }
    }
}

/// Everything west of the rim: the land and what is built on it.
pub fn works() -> Mesh {
    let mut m = hillside();
    tiers(&mut m);
    yards(&mut m);
    lift(&mut m);
    pipes(&mut m);
    // What the overlook stands on, out over the first level's roof.
    let (o0, o1) = hd_sim::level::OVERLOOK;
    m.append(&slab(
        Vec3::new(o0.x, tier(0).1, o0.y),
        Vec3::new(RIM_X, -0.1, o1.y),
        CONCRETE,
        Look::Wall,
    ));
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use hd_sim::level::GROUND_Y;

    #[test]
    fn the_hill_meets_the_rim_and_the_yards_are_level() {
        assert!((land_y(RIM_X, 0.0) - GROUND_Y).abs() < 1e-3);
        assert!((land_y(RIM_X, -100.0) - GROUND_Y).abs() < 1e-3);
        for z in [-76.0, -20.0, 30.0, 60.0] {
            for d in [SLOPE_RUN, SLOPE_RUN + 40.0, SLOPE_RUN + 100.0] {
                assert!((land_y(RIM_X - d, z) - VALLEY_Y).abs() < 0.05, "{d} {z}");
            }
        }
        // The valley has another side, well over the rim's height.
        assert!(land_y(RIM_X - 400.0, 0.0) > 30.0);
    }

    #[test]
    fn every_level_shows_a_face_and_its_roof_is_clear_of_the_hill() {
        for i in 0..TIERS {
            let (x, roof) = tier(i);
            let z = 0.5 * (TIER_Z.0 + TIER_Z.1);
            // The hill at the foot of its face is well below its roof.
            assert!(hill_y(x - 0.5) < roof - 5.0, "level {i}");
            // And nowhere on its roof does the land come through.
            let back = tier_back(i);
            let mut at = x;
            while at < back {
                assert!(land_y(at, z) < roof, "level {i} at {at}");
                at += 0.5;
            }
        }
        // The lowest stands on the valley's floor.
        assert!(tier(TIERS - 1).1 - TIER_DROP - 2.0 <= VALLEY_Y + 0.5);
    }

    #[test]
    fn the_works_are_light() {
        let m = works();
        assert!(m.indices.len() / 3 < 6_000, "{}", m.indices.len() / 3);
    }
}
