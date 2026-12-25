//! Deck 6's program, the Yard: a quarry cut open to the sky, three steps
//! of rock against its north wall, each higher than the last. The rock
//! and the ground are the level's own pieces (`level::Part::Deck6`: what
//! is drawn is what a hand meets); this adds what tells a climber where
//! to put them: the band across the first face, the rings round the
//! plates, how high each step is, a mat at the wall's foot.

use glam::{Mat4, Vec3};
use hd_sim::level::{self, BAND_Y, DECK6, HOLDS, Part, STEP_X, STEPS, YARD, YARD_WALL};
use vp_quest::mesh::{Look, Mesh, pieces_mesh};
use vp_quest::text::build_text_mesh;

const PAINT: [u8; 3] = [236, 190, 60];
const PLATE_RING: [u8; 3] = [250, 244, 230];
const SEAM: [u8; 3] = [124, 92, 66];
const LEDGE: [u8; 3] = [222, 196, 160];
const MAT: [u8; 3] = [62, 84, 112];
const JOINT: [u8; 3] = [70, 74, 78];
const GANTRY: [u8; 3] = [226, 120, 40];
const PLATEAU: [u8; 3] = [168, 150, 104];
const PLATEAU_DARK: [u8; 3] = [146, 122, 88];
const BUTTES: [[u8; 3]; 3] = [[190, 138, 98], [176, 120, 86], [202, 156, 112]];
const LAMP: [u8; 3] = [255, 236, 190];
const STEEL: [u8; 3] = [92, 98, 104];

fn slab(lo: Vec3, hi: Vec3, color: [u8; 3], look: Look) -> Mesh {
    Mesh::cuboid(0.5 * (hi - lo))
        .transformed(Mat4::from_translation(0.5 * (lo + hi)))
        .painted(color, look)
}

/// Words on a face that looks south (+Z), their middle at `at`.
fn words(text: &str, tall: f32, at: Vec3, color: [u8; 3]) -> Mesh {
    build_text_mesh(text, tall, 0.0, color).transformed(Mat4::from_translation(at))
}

/// The Yard.
pub fn yard() -> Mesh {
    let pieces: Vec<_> = level::parts()
        .into_iter()
        .filter(|(_, part)| *part == Part::Deck6)
        .map(|(p, _)| p)
        .collect();
    let mut m = pieces_mesh(&pieces, &[]);
    let (lo, hi) = YARD;
    let proud = 0.012;
    for (k, (face, back, top)) in STEPS.into_iter().enumerate() {
        let base = if k == 0 { 0.0 } else { STEPS[k - 1].2 };
        // The rock's beds: a seam every metre and a half or so, across
        // the face and down the sides.
        let mut y = base + 1.1 + 0.3 * k as f32;
        let mut n = 0;
        while y < top - 0.5 {
            let thick = 0.03 + 0.02 * ((n + k) % 3) as f32;
            m.append(&slab(
                Vec3::new(STEP_X.0 - proud, y, back),
                Vec3::new(STEP_X.1 + proud, y + thick, face + proud),
                SEAM,
                Look::Wall,
            ));
            y += 1.3 + 0.37 * ((n * 2 + k) % 3) as f32;
            n += 1;
        }
        // The lip a hand takes: a paler edge along the top.
        m.append(&slab(
            Vec3::new(STEP_X.0, top - 0.1, face - 0.12),
            Vec3::new(STEP_X.1, top + 0.004, face + 0.02),
            LEDGE,
            Look::Wall,
        ));
        // How high it is, low on its face.
        m.append(&words(
            &format!("{top:.1} m"),
            0.22,
            Vec3::new(STEP_X.1 - 1.0, base + 0.7, face + 0.02),
            PLATE_RING,
        ));
    }
    // The band across the first face: let go from here.
    let face = STEPS[0].0;
    m.append(&slab(
        Vec3::new(STEP_X.0, BAND_Y - 0.03, face),
        Vec3::new(STEP_X.1, BAND_Y + 0.03, face + 0.008),
        PAINT,
        Look::Plain,
    ));
    // A bolt in each hold, and the mat under them.
    for k in 0..HOLDS {
        let h = level::hold(k);
        m.append(&slab(
            h + Vec3::new(-0.015, -0.015, level::HOLD_HALF.z),
            h + Vec3::new(0.015, 0.015, level::HOLD_HALF.z + 0.006),
            STEEL,
            Look::Metal,
        ));
    }
    m.append(&slab(
        Vec3::new(DECK6.x - 1.6, 0.0, face + 0.05),
        Vec3::new(DECK6.x + 1.6, 0.03, face + 1.9),
        MAT,
        Look::Plain,
    ));
    // A white ring round each plate, and a pointer under it.
    for a in level::yard_anchors() {
        let r = hd_sim::vp_sim::room::ANCHOR_HALF;
        let z = a.plate.z - 0.03;
        for (dx, dy, w, t) in [
            (0.0, r + 0.05, r + 0.1, 0.05),
            (0.0, -r - 0.05, r + 0.1, 0.05),
            (r + 0.05, 0.0, 0.05, r),
            (-r - 0.05, 0.0, 0.05, r),
        ] {
            m.append(&slab(
                Vec3::new(a.plate.x + dx - w, a.plate.y + dy - t, z),
                Vec3::new(a.plate.x + dx + w, a.plate.y + dy + t, z + 0.012),
                PLATE_RING,
                Look::Glow,
            ));
        }
    }
    // The gun's stand: a hazard edge round its top.
    let g = level::GUN_STAND;
    let gh = level::GUN_STAND_HALF;
    m.append(&slab(
        g + Vec3::new(-gh.x - 0.02, 2.0 * gh.y - 0.05, -gh.z - 0.02),
        g + Vec3::new(gh.x + 0.02, 2.0 * gh.y - 0.01, gh.z + 0.02),
        PAINT,
        Look::Plain,
    ));
    // The deck's name on the wall behind the trainee, and lamps on the
    // side walls over each step.
    let name = build_text_mesh("DECK 6  -  THE YARD", 0.5, 0.0, PLATE_RING).transformed(
        Mat4::from_translation(Vec3::new(DECK6.x, 3.2, hi.y - 0.02))
            * Mat4::from_rotation_y(std::f32::consts::PI),
    );
    m.append(&name);
    for (_, back, top) in STEPS {
        if top + 2.8 > YARD_WALL {
            continue;
        }
        for x in [lo.x + 0.03, hi.x - 0.03 - 0.1] {
            m.append(&slab(
                Vec3::new(x, top + 2.6, back + 1.0),
                Vec3::new(x + 0.1, top + 2.8, back + 2.2),
                LAMP,
                Look::Glow,
            ));
        }
    }
    // The cut walls: benches where each lift of the quarry was taken
    // down, and drill lines between them.
    let mut y = 5.5;
    while y < YARD_WALL {
        for (a, b) in [
            (
                Vec3::new(lo.x, y, lo.y),
                Vec3::new(lo.x + 0.06, y + 0.14, hi.y),
            ),
            (
                Vec3::new(hi.x - 0.06, y, lo.y),
                Vec3::new(hi.x, y + 0.14, hi.y),
            ),
            (
                Vec3::new(lo.x, y, hi.y - 0.06),
                Vec3::new(hi.x, y + 0.14, hi.y),
            ),
            (
                Vec3::new(lo.x, y, lo.y),
                Vec3::new(STEP_X.0, y + 0.14, lo.y + 0.06),
            ),
            (
                Vec3::new(STEP_X.1, y, lo.y),
                Vec3::new(hi.x, y + 0.14, lo.y + 0.06),
            ),
        ] {
            m.append(&slab(a, b, JOINT, Look::Wall));
        }
        y += 5.5;
    }
    let mut z = lo.y + 2.5;
    while z < hi.y {
        for x in [lo.x, hi.x - 0.025] {
            m.append(&slab(
                Vec3::new(x, 0.0, z),
                Vec3::new(x + 0.025, YARD_WALL, z + 0.05),
                JOINT,
                Look::Wall,
            ));
        }
        z += 2.5;
    }
    // The pennant on the summit: what the climb is for, seen from the
    // ground.
    let (_, back, top) = STEPS[2];
    let pole = Vec3::new(DECK6.x - 2.6, top, back + 1.0);
    m.append(&slab(
        pole + Vec3::new(-0.03, 0.0, -0.03),
        pole + Vec3::new(0.03, 4.2, 0.03),
        STEEL,
        Look::Metal,
    ));
    m.append(&slab(
        pole + Vec3::new(0.03, 3.3, -0.012),
        pole + Vec3::new(1.5, 4.15, 0.012),
        GANTRY,
        Look::Plain,
    ));
    // The land the yard is cut into, out to the hills: seen only from
    // the last step, over the rim.
    let far = 420.0;
    let (a, b) = (
        Vec3::new(lo.x - 1.2, 0.0, lo.y - 1.2),
        Vec3::new(hi.x + 1.2, 0.0, hi.y + 1.2),
    );
    for (p, q) in [
        (
            Vec3::new(a.x - far, 0.0, a.z - far),
            Vec3::new(b.x + far, 0.0, a.z),
        ),
        (
            Vec3::new(a.x - far, 0.0, b.z),
            Vec3::new(b.x + far, 0.0, b.z + far),
        ),
        (Vec3::new(a.x - far, 0.0, a.z), Vec3::new(a.x, 0.0, b.z)),
        (Vec3::new(b.x, 0.0, a.z), Vec3::new(b.x + far, 0.0, b.z)),
    ] {
        m.append(&slab(
            Vec3::new(p.x, YARD_WALL - 0.6, p.z),
            Vec3::new(q.x, YARD_WALL - 0.02, q.z),
            PLATEAU,
            Look::Wall,
        ));
    }
    // Flat-topped hills far off, and boulders near the rim.
    let hash = |k: u32, salt: u32| {
        let mut x = k.wrapping_mul(0x9E37_79B9) ^ salt.wrapping_mul(0x85EB_CA6B);
        x ^= x >> 15;
        x = x.wrapping_mul(0x2C1B_3C6D);
        x ^= x >> 12;
        (x & 0xFFFF) as f32 / 65535.0
    };
    for k in 0..14u32 {
        let turn = (k as f32 + hash(k, 1) * 0.7) / 14.0 * std::f32::consts::TAU;
        let out = 150.0 + 190.0 * hash(k, 2);
        let c = Vec3::new(
            DECK6.x + turn.cos() * out,
            YARD_WALL,
            -5.0 + turn.sin() * out,
        );
        let wide = Vec3::new(18.0 + 40.0 * hash(k, 3), 0.0, 16.0 + 34.0 * hash(k, 4));
        let tall = 14.0 + 40.0 * hash(k, 5);
        let rock = BUTTES[k as usize % BUTTES.len()];
        m.append(&slab(c - wide, c + wide + Vec3::Y * tall, rock, Look::Wall));
        // A skirt of fallen rock round its foot, and a darker cap.
        m.append(&slab(
            c - wide * 1.35,
            c + wide * 1.35 + Vec3::Y * tall * 0.3,
            PLATEAU_DARK,
            Look::Wall,
        ));
        m.append(&slab(
            c - wide * 1.02 + Vec3::Y * tall,
            c + wide * 1.02 + Vec3::Y * (tall + 1.6),
            SEAM,
            Look::Wall,
        ));
    }
    for k in 0..16u32 {
        let turn = hash(k, 7) * std::f32::consts::TAU;
        let out = 16.0 + 50.0 * hash(k, 8);
        let c = Vec3::new(
            DECK6.x + turn.cos() * out,
            YARD_WALL,
            -5.0 + turn.sin() * out,
        );
        if c.x > a.x - 1.0 && c.x < b.x + 1.0 && c.z > a.z - 1.0 && c.z < b.z + 1.0 {
            continue;
        }
        let r = 0.5 + 1.6 * hash(k, 9);
        m.append(
            &Mesh::cuboid(Vec3::new(r, 0.6 * r, 0.8 * r))
                .transformed(
                    Mat4::from_translation(c + Vec3::Y * 0.3 * r)
                        * Mat4::from_rotation_y(hash(k, 10) * 3.0),
                )
                .painted(BUTTES[k as usize % BUTTES.len()], Look::Wall),
        );
    }
    // The rim of the cut, against the sky.
    for (a, b) in [
        (
            Vec3::new(lo.x - 1.2, YARD_WALL, lo.y - 1.2),
            Vec3::new(hi.x + 1.2, YARD_WALL + 0.25, lo.y + 0.2),
        ),
        (
            Vec3::new(lo.x - 1.2, YARD_WALL, hi.y - 0.2),
            Vec3::new(hi.x + 1.2, YARD_WALL + 0.25, hi.y + 1.2),
        ),
        (
            Vec3::new(lo.x - 1.2, YARD_WALL, lo.y),
            Vec3::new(lo.x + 0.2, YARD_WALL + 0.25, hi.y),
        ),
        (
            Vec3::new(hi.x - 0.2, YARD_WALL, lo.y),
            Vec3::new(hi.x + 1.2, YARD_WALL + 0.25, hi.y),
        ),
    ] {
        m.append(&slab(a, b, LEDGE, Look::Wall));
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_yard_is_cheap_to_draw() {
        let tris = yard().indices.len() / 3;
        assert!(tris < 2_500, "{tris} triangles");
    }
}
