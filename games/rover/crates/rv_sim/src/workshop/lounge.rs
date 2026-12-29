//! The lounge behind the shop: a rug, a couch by the wood stove, books, a
//! kitchenette, and warm light from a dozen small lamps.

use super::*;
use rapier3d::math::Rotation;
use std::f32::consts::{FRAC_PI_2, PI};

/// The wood stove, in the back left corner.
pub const STOVE: [f32; 3] = [-4.1, 0.0, 13.2];
const COUCH: Paint = paint(Look::Fabric, 122, 62, 42);
const CUSHION: Paint = paint(Look::Fabric, 146, 78, 52);
const PLASTER: Paint = paint(Look::Plain, 112, 130, 106);
/// The ceiling's height.
const CEILING: f32 = 2.75;

pub fn build(b: &mut Builder) {
    let (z0, z1) = (PARTITION + 0.1, DEPTH);
    let mid = 0.5 * (z0 + z1);
    // Boards underfoot (flush, laid on the slab), and a low wooden ceiling.
    b.slab(
        [0.0, 0.004, mid],
        [2.0 * HALF_WIDTH, 0.008, z1 - z0],
        BOARDS,
    )
    .cell = 0.3;
    b.slab(
        [0.0, CEILING + 0.03, mid],
        [2.0 * HALF_WIDTH, 0.06, z1 - z0],
        paint(Look::Wood, 206, 164, 112),
    )
    .cell = 0.4;
    for x in [-3.0, -1.0, 1.0, 3.0] {
        b.slab([x, CEILING - 0.07, mid], [0.12, 0.14, z1 - z0], WALNUT);
    }
    // Panelling to the waist along the back, plaster above.
    b.slab(
        [0.0, 0.5, z1 - 0.012],
        [2.0 * HALF_WIDTH, 1.0, 0.024],
        paint(Look::Wood, 128, 84, 54),
    )
    .cell = 0.35;
    b.slab([0.0, 1.02, z1 - 0.025], [2.0 * HALF_WIDTH, 0.05, 0.05], OAK);
    b.slab(
        [0.0, 1.9, z1 - 0.008],
        [2.0 * HALF_WIDTH, 1.75, 0.016],
        PLASTER,
    )
    .cell = 0.35;

    // The rug, striped, in front of the couch.
    b.at([-1.7, 0.008, 11.6], 0.06, |b| {
        b.stand(
            [0.0, 0.0, 0.0],
            [2.7, 0.012, 1.9],
            paint(Look::Fabric, 132, 44, 40),
        )
        .cell = 0.25;
        for (dx, w, p) in [
            (1.12, 0.1, paint(Look::Fabric, 214, 184, 132)),
            (0.9, 0.16, paint(Look::Fabric, 34, 72, 84)),
            (0.7, 0.05, paint(Look::Fabric, 214, 184, 132)),
        ] {
            for side in [-1.0f32, 1.0] {
                b.decal([side * dx, 0.013, 0.0], [w, 0.003, 1.86], p).cell = 0.25;
            }
        }
        for k in 0..3 {
            b.turned(
                [0.0, 0.013, (k as f32 - 1.0) * 0.55],
                [0.3, 0.003, 0.3],
                Rotation::from_rotation_y(FRAC_PI_2 / 2.0),
                paint(Look::Fabric, 214, 184, 132),
            )
            .solid = false;
        }
    });
    // The couch against the back wall, facing the shop; an armchair by the
    // stove.
    b.at([-1.6, 0.0, 13.35], PI, |b| {
        seat(b, 2.1);
        b.within([-0.6, 0.66, 0.02], Rotation::from_rotation_x(-0.35), |b| {
            b.slab(
                [0.0, 0.0, 0.0],
                [0.42, 0.4, 0.13],
                paint(Look::Fabric, 214, 164, 72),
            );
        });
        b.within([0.68, 0.66, 0.02], Rotation::from_rotation_x(-0.35), |b| {
            b.slab(
                [0.0, 0.0, 0.0],
                [0.42, 0.4, 0.13],
                paint(Look::Fabric, 40, 84, 92),
            );
        });
        // A blanket over one arm.
        b.slab(
            [1.06, 0.61, 0.05],
            [0.26, 0.03, 0.6],
            paint(Look::Fabric, 208, 196, 170),
        );
        b.slab(
            [1.195, 0.44, 0.05],
            [0.02, 0.36, 0.6],
            paint(Look::Fabric, 208, 196, 170),
        );
    });
    b.at([-4.0, 0.0, 10.7], FRAC_PI_2 + 0.45, |b| seat(b, 0.85));

    // The low table: a cable spool on its side, mugs, a book, a wheel hub.
    b.at([-1.6, 0.02, 11.75], 0.0, |b| {
        b.round([0.0, 0.0, 0.0], 0.42, 0.42, 0.045, PINE);
        b.round([0.0, 0.045, 0.0], 0.17, 0.17, 0.3, OAK);
        b.round([0.0, 0.345, 0.0], 0.42, 0.42, 0.045, PINE);
        b.round([0.16, 0.39, 0.1], 0.04, 0.04, 0.09, WHITE);
        b.round([-0.2, 0.39, 0.16], 0.04, 0.04, 0.09, TEAL);
        b.turned(
            [-0.05, 0.405, -0.16],
            [0.2, 0.03, 0.27],
            Rotation::from_rotation_y(0.4),
            RED,
        );
        b.turned(
            [-0.05, 0.43, -0.16],
            [0.18, 0.02, 0.25],
            Rotation::from_rotation_y(0.1),
            BLUE,
        );
    });

    stove(b);
    b.at([4.72, 0.0, 10.0], -FRAC_PI_2, bookshelf);
    b.at([3.05, 0.0, 13.65], PI, kitchen);
    lamps(b);

    // A record player on a cabinet under the partition, and records.
    b.at([-0.9, 0.0, PARTITION + 0.34], 0.0, |b| {
        b.stand([0.0, 0.1, 0.0], [1.4, 0.5, 0.42], WALNUT);
        for x in [-0.62, 0.62] {
            for z in [-0.16, 0.16] {
                b.round([x, 0.0, z], 0.015, 0.025, 0.1, DARK);
            }
        }
        for x in [-0.45, 0.0, 0.45] {
            b.slab([x, 0.35, 0.212], [0.42, 0.42, 0.008], OAK);
        }
        b.stand([-0.3, 0.6, 0.0], [0.46, 0.1, 0.36], OAK);
        b.round([-0.34, 0.7, 0.0], 0.15, 0.15, 0.012, BLACK);
        b.round([-0.34, 0.71, 0.0], 0.05, 0.05, 0.004, RED);
        b.rod([-0.12, 0.74, -0.12], [-0.22, 0.725, 0.06], 0.006, STEEL);
        for k in 0..9 {
            let p = [RED, TEAL, WHITE, ORANGE, BLACK, BLUE, GREEN, YELLOW, WALNUT][k];
            b.stand([0.2 + 0.035 * k as f32, 0.6, 0.0], [0.022, 0.31, 0.31], p);
        }
        // Speakers either side.
        for x in [-0.98, 0.98] {
            b.stand([x, 0.0, 0.0], [0.34, 0.95, 0.34], WALNUT);
            b.slab([x, 0.5, 0.172], [0.29, 0.84, 0.008], BLACK);
            b.rod([x, 0.36, 0.174], [x, 0.36, 0.182], 0.11, DARK);
            b.rod([x, 0.7, 0.174], [x, 0.7, 0.182], 0.05, DARK);
        }
    });
    // Pictures: hills, a rover, the sea; and a guitar.
    let hills = [
        paint(Look::Plain, 232, 178, 108),
        paint(Look::Plain, 88, 116, 92),
        paint(Look::Plain, 52, 78, 70),
    ];
    let sea = [
        paint(Look::Plain, 176, 204, 212),
        paint(Look::Plain, 64, 128, 146),
        paint(Look::Plain, 34, 84, 108),
    ];
    for (x, w, c) in [(-2.35, 0.95, hills), (-1.1, 0.7, sea)] {
        b.at([x, 1.75, DEPTH - 0.035], PI, |b| {
            b.slab([0.0, 0.0, 0.0], [w, 0.62, 0.03], BLACK);
            b.decal([0.0, 0.0, 0.017], [w - 0.08, 0.54, 0.004], c[0]);
            b.decal([0.0, -0.08, 0.02], [w - 0.08, 0.38, 0.004], c[1]);
            b.decal([0.0, -0.17, 0.023], [w - 0.08, 0.2, 0.004], c[2]);
        });
    }
    b.at([0.35, 0.0, 13.75], PI, |b| {
        b.within([0.0, 0.1, 0.0], Rotation::from_rotation_x(-0.14), |b| {
            let body = paint(Look::Wood, 186, 112, 52);
            b.rod([0.0, 0.2, 0.0], [0.0, 0.2, 0.1], 0.2, body);
            b.rod([0.0, 0.47, 0.0], [0.0, 0.47, 0.1], 0.145, body);
            b.rod([0.0, 0.4, 0.1], [0.0, 0.4, 0.104], 0.05, BLACK);
            b.slab([0.0, 0.8, 0.09], [0.055, 0.6, 0.025], WALNUT);
            b.slab([0.0, 1.16, 0.08], [0.075, 0.15, 0.02], WALNUT);
            b.slab([0.0, 0.14, 0.106], [0.13, 0.025, 0.012], BLACK);
        });
    });
    // Plants.
    b.at([-4.55, 0.0, 9.55], 0.0, |b| plant(b, 1.35));
    b.at([1.1, 0.0, 9.55], 1.0, |b| plant(b, 0.8));
}

/// A couch or armchair `w` wide between its arms, facing +Z.
fn seat(b: &mut Builder, w: f32) {
    b.stand([0.0, 0.08, 0.0], [w + 0.4, 0.22, 0.85], COUCH);
    b.stand([0.0, 0.3, -0.33], [w + 0.4, 0.52, 0.2], COUCH);
    for side in [-1.0f32, 1.0] {
        b.stand([side * (0.5 * w + 0.1), 0.3, 0.0], [0.2, 0.28, 0.85], COUCH);
        for z in [-0.35, 0.35] {
            b.round([side * (0.5 * w + 0.12), 0.0, z], 0.02, 0.03, 0.08, WALNUT);
        }
    }
    let n = (w / 0.7).round().max(1.0);
    for k in 0..n as usize {
        let x = (k as f32 + 0.5) / n * w - 0.5 * w;
        b.stand([x, 0.3, 0.08], [w / n - 0.02, 0.15, 0.68], CUSHION);
        b.within([x, 0.62, -0.18], Rotation::from_rotation_x(-0.14), |b| {
            b.slab([0.0, 0.0, 0.0], [w / n - 0.02, 0.42, 0.14], CUSHION);
        });
    }
}

fn stove(b: &mut Builder) {
    let [x, _, z] = STOVE;
    b.stand(
        [x, 0.008, z],
        [1.3, 0.03, 1.2],
        paint(Look::Rock, 96, 88, 82),
    );
    b.at([x, 0.038, z], PI - 0.7, |b| {
        for px in [-0.2, 0.2] {
            for pz in [-0.16, 0.16] {
                b.stand([px, 0.0, pz], [0.05, 0.16, 0.05], BLACK);
            }
        }
        b.stand([0.0, 0.16, 0.0], [0.56, 0.52, 0.44], BLACK);
        b.stand([0.0, 0.68, 0.0], [0.62, 0.03, 0.5], DARK);
        // The fire, behind the door's bars.
        b.slab(
            [0.0, 0.42, 0.222],
            [0.38, 0.28, 0.01],
            paint(Look::Glow, 255, 108, 24),
        );
        for k in 0..4 {
            let h = [0.1, 0.17, 0.13, 0.08][k];
            b.slab(
                [-0.12 + 0.08 * k as f32, 0.29 + 0.5 * h, 0.229],
                [0.05, h, 0.006],
                paint(Look::Glow, 255, 190, 70),
            );
        }
        for y in [0.28, 0.42, 0.56] {
            b.slab([0.0, y, 0.236], [0.42, 0.016, 0.012], BLACK);
        }
        b.slab([0.0, 0.42, 0.236], [0.016, 0.28, 0.012], BLACK);
        // A kettle.
        b.round([0.12, 0.71, 0.02], 0.1, 0.07, 0.13, TEAL);
        b.rod([0.2, 0.76, 0.02], [0.28, 0.83, 0.02], 0.016, TEAL);
    });
    // Split logs, stacked in a crate.
    b.at([x + 1.05, 0.008, z + 0.4], 0.0, |b| {
        for row in 0..4 {
            for k in 0..(4 - row % 2) {
                let px = -0.2 + 0.13 * k as f32 + 0.065 * (row % 2) as f32;
                let y = 0.065 + 0.115 * row as f32;
                b.rod([px, y, -0.2], [px, y, 0.2], 0.062, OAK);
            }
        }
    });
}

fn bookshelf(b: &mut Builder) {
    let (w, h, d) = (1.5, 2.1, 0.3);
    for x in [-0.5 * w, 0.5 * w] {
        b.stand([x, 0.0, 0.0], [0.04, h, d], WALNUT);
    }
    b.stand([0.0, 0.0, -0.5 * d + 0.01], [w, h, 0.02], WALNUT);
    let spines = [
        RED,
        BLUE,
        paint(Look::Plain, 196, 160, 96),
        GREEN,
        BLACK,
        paint(Look::Plain, 158, 74, 44),
        WHITE,
        TEAL,
        paint(Look::Plain, 92, 52, 84),
        ORANGE,
    ];
    for row in 0..6 {
        let y = 0.05 + 0.4 * row as f32;
        b.stand([0.0, y, 0.0], [w, 0.03, d], WALNUT);
        if row == 5 {
            break;
        }
        let mut x = -0.5 * w + 0.03;
        let mut k = row * 11 + 3;
        let stop = [0.5, 0.2, 0.66, 0.1, 0.4][row];
        while x < stop {
            let t = 0.028 + 0.011 * ((k * 7) % 4) as f32;
            let tall = 0.21 + 0.025 * ((k * 5) % 5) as f32;
            b.stand(
                [x + 0.5 * t, y + 0.03, 0.02],
                [t - 0.003, tall, 0.2],
                spines[(k * 3) % spines.len()],
            );
            x += t;
            k += 1;
        }
        // Something on the rest of the shelf.
        match row {
            1 => {
                b.round([0.48, y + 0.03, 0.02], 0.08, 0.11, 0.2, COPPER);
            }
            3 => b.at([0.42, y + 0.03, 0.02], 0.5, small_rover),
            4 => {
                b.ball([0.58, y + 0.14, 0.02], 0.1, BLUE);
                b.round([0.58, y + 0.03, 0.02], 0.06, 0.02, 0.03, COPPER);
            }
            _ => {}
        }
    }
}

/// A model of Rover on the shelf.
fn small_rover(b: &mut Builder) {
    b.slab([0.0, 0.09, 0.0], [0.13, 0.05, 0.2], ORANGE);
    b.slab([0.0, 0.118, 0.0], [0.11, 0.008, 0.16], BLACK);
    b.rod([0.0, 0.12, -0.05], [0.0, 0.18, -0.05], 0.006, STEEL);
    b.slab([0.0, 0.185, -0.05], [0.05, 0.022, 0.025], BLACK);
    for x in [-0.085, 0.085] {
        for z in [-0.075, 0.075] {
            b.rod([x - 0.016, 0.04, z], [x + 0.016, 0.04, z], 0.04, RUBBER);
        }
    }
}

/// A counter with a sink and a coffee machine, a fridge beside it.
fn kitchen(b: &mut Builder) {
    b.stand([-0.3, 0.0, 0.0], [1.7, 0.86, 0.6], TEAL);
    b.stand([-0.3, 0.86, 0.01], [1.74, 0.04, 0.64], PLY);
    for x in [-0.86, -0.3, 0.26] {
        b.slab(
            [x, 0.45, 0.303],
            [0.52, 0.76, 0.01],
            paint(Look::Metal, 48, 138, 134),
        );
        b.slab([x + 0.2, 0.62, 0.315], [0.015, 0.12, 0.015], COPPER);
    }
    b.slab([0.2, 0.902, 0.02], [0.46, 0.008, 0.36], STEEL);
    b.slab([0.2, 0.907, 0.02], [0.4, 0.006, 0.3], DARK);
    b.rod([0.2, 0.9, -0.2], [0.2, 1.16, -0.2], 0.014, STEEL);
    b.rod([0.2, 1.16, -0.2], [0.2, 1.14, -0.02], 0.012, STEEL);
    b.at([-0.55, 0.9, -0.05], 0.0, |b| {
        b.stand([0.0, 0.0, 0.0], [0.3, 0.05, 0.36], BLACK);
        b.stand([0.0, 0.05, -0.12], [0.3, 0.3, 0.12], RED);
        b.stand([0.0, 0.3, 0.0], [0.3, 0.1, 0.36], RED);
        b.round(
            [0.0, 0.05, 0.05],
            0.05,
            0.06,
            0.12,
            paint(Look::Plain, 60, 34, 22),
        );
        b.slab([0.1, 0.35, 0.182], [0.03, 0.03, 0.005], WARM);
    });
    for (k, p) in [WHITE, TEAL, ORANGE, WHITE].into_iter().enumerate() {
        b.round(
            [-1.02 + 0.1 * k as f32, 0.9, 0.12 - 0.09 * (k % 2) as f32],
            0.036,
            0.038,
            0.085,
            p,
        );
    }
    // A shelf over it, with jars.
    b.slab([-0.3, 1.62, -0.18], [1.6, 0.035, 0.24], OAK);
    for (k, p) in [COPPER, WHITE, GREEN, RED, PLY, TEAL, WHITE, ORANGE]
        .into_iter()
        .enumerate()
    {
        let h = 0.13 + 0.03 * (k % 3) as f32;
        b.round([-0.96 + 0.19 * k as f32, 1.638, -0.18], 0.05, 0.05, h, p);
    }
    // The fridge, rounded and cream, with magnets.
    b.at([-1.55, 0.0, 0.0], 0.0, |b| {
        let cream = paint(Look::Metal, 222, 206, 170);
        b.stand([0.0, 0.05, 0.0], [0.62, 1.55, 0.6], cream);
        b.slab([0.0, 1.12, 0.303], [0.6, 0.012, 0.006], DARK);
        b.slab([0.24, 0.88, 0.325], [0.03, 0.3, 0.03], STEEL);
        b.slab([0.24, 1.28, 0.325], [0.03, 0.18, 0.03], STEEL);
        for (x, y, p) in [(-0.1, 0.9, RED), (0.02, 0.78, YELLOW), (-0.16, 0.7, BLUE)] {
            b.slab([x, y, 0.306], [0.05, 0.05, 0.012], p);
        }
        b.slab([-0.05, 1.32, 0.305], [0.2, 0.15, 0.004], WHITE);
    });
}

/// The lamps' stands and shades (their light is in `light::lamps`).
fn lamps(b: &mut Builder) {
    let shade = paint(Look::Glow, 235, 158, 84);
    let mut bulbs = Vec::new();
    for l in light::lamps() {
        let [x, y, z] = l.at;
        match l.fixture {
            light::Fixture::Floor => {
                b.round([x, 0.0, z], 0.15, 0.15, 0.025, DARK);
                b.rod([x, 0.0, z], [x, y - 0.12, z], 0.013, COPPER);
                b.round([x, y - 0.12, z], 0.2, 0.13, 0.24, shade);
            }
            light::Fixture::Table => {
                b.round([x, y - 0.32, z], 0.07, 0.04, 0.2, TEAL);
                b.round([x, y - 0.12, z], 0.13, 0.08, 0.17, shade);
            }
            light::Fixture::String => bulbs.push(l.at),
            _ => {}
        }
    }
    // The string's wire runs bulb to bulb, sagging, with more bulbs on it.
    for w in bulbs.windows(2) {
        let (a, c) = (w[0], w[1]);
        let n = 6;
        let at = |k: usize| {
            let t = k as f32 / n as f32;
            [
                a[0] + (c[0] - a[0]) * t,
                a[1] + 0.09 - 0.34 * t * (1.0 - t),
                a[2] + (c[2] - a[2]) * t,
            ]
        };
        for k in 0..n {
            b.rod(at(k), at(k + 1), 0.005, BLACK);
            let p = at(k);
            b.ball([p[0], p[1] - 0.045, p[2]], 0.028, WARM);
        }
    }
    // The side table the small lamp stands on, by the couch.
    b.round([-3.05, 0.0, 13.45], 0.16, 0.16, 0.02, DARK);
    b.round([-3.05, 0.02, 13.45], 0.025, 0.025, 0.5, DARK);
    b.round([-3.05, 0.52, 13.45], 0.22, 0.22, 0.03, WALNUT);
}

/// A potted plant about `h` high.
pub fn plant(b: &mut Builder, h: f32) {
    b.round(
        [0.0, 0.0, 0.0],
        0.13,
        0.18,
        0.3,
        paint(Look::Plain, 176, 92, 60),
    );
    b.round(
        [0.0, 0.285, 0.0],
        0.165,
        0.165,
        0.02,
        paint(Look::Dirt, 62, 44, 32),
    );
    for k in 0..11 {
        let a = k as f32 * 2.4;
        let lift = 0.45 + 0.55 * ((k * 7) % 11) as f32 / 10.0;
        let r = 0.36 * (1.25 - 0.6 * lift) * h.min(1.2);
        let top = 0.3 + (h - 0.3) * lift;
        let (s, c) = a.sin_cos();
        let tip = [r * c, top, r * s];
        b.rod(
            [0.02 * c, 0.29, 0.02 * s],
            [0.6 * tip[0], top - 0.08, 0.6 * tip[2]],
            0.008,
            GREEN,
        )
        .solid = false;
        // A leaf: a thin kite, drooping from its stem.
        let (px, pz) = (-s * 0.07, c * 0.07);
        let green = if k % 3 == 0 {
            paint(Look::Plain, 96, 140, 70)
        } else {
            paint(Look::Plain, 58, 104, 56)
        };
        b.hull(
            &[
                [0.5 * tip[0], top - 0.1, 0.5 * tip[2]],
                [tip[0] + px, top, tip[2] + pz],
                [tip[0] - px, top, tip[2] - pz],
                [tip[0], top + 0.012, tip[2]],
                [1.7 * tip[0], top - 0.12, 1.7 * tip[2]],
            ],
            green,
        )
        .solid = false;
    }
}
