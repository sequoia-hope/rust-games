//! The front shop: Rover's bay in the middle, the long bench under the left
//! windows, tools, shelves and a robot half built.

use super::*;
use crate::parts::V;
use rapier3d::math::Rotation;
use std::f32::consts::{FRAC_PI_2, PI};

pub fn build(b: &mut Builder) {
    bay(b);
    // Along the left wall (its +X is the room): the frame's -Z is the wall.
    b.at([-HALF_WIDTH, 0.0, 4.2], FRAC_PI_2, bench);
    b.at([-4.55, 0.0, 7.75], FRAC_PI_2, drill_press);
    b.at([-3.0, 0.0, 8.5], PI, shelves);
    b.at([-0.7, 0.0, 8.5], PI, shelves);
    // Right wall.
    b.at([4.62, 0.0, 1.35], -FRAC_PI_2, tool_chest);
    b.at([4.5, 0.0, 3.3], -FRAC_PI_2, printers);
    b.at([4.35, 0.0, 5.3], -FRAC_PI_2, welder);
    b.at([4.4, 0.0, 6.6], 0.4, compressor);
    b.at([2.75, 0.0, 4.3], -0.5, robots::on_the_stand);
    b.at([4.3, 0.0, 8.0], 0.0, |b| {
        for k in 0..4 {
            b.tire(
                [0.02 * k as f32, 0.17 * k as f32, 0.0],
                0.33,
                0.165,
                RUBBER,
                STEEL,
            );
        }
    });
    lights(b);
    odds(b);
}

/// Rover's bay: painted lines, a chevron to the door, a charging post.
fn bay(b: &mut Builder) {
    let [x, z] = START;
    for side in [-1.0f32, 1.0] {
        b.decal([x + side * 0.85, 0.002, z], [0.07, 0.004, 2.2], YELLOW);
    }
    b.decal([x, 0.002, z + 1.1], [1.77, 0.004, 0.07], YELLOW);
    for k in 0..3 {
        for side in [-1.0f32, 1.0] {
            let part = b.turned(
                [x + side * 0.17, 0.002, 3.1 - 0.5 * k as f32],
                [0.42, 0.004, 0.09],
                Rotation::from_rotation_y(-side * 0.6),
                YELLOW,
            );
            part.solid = false;
        }
    }
    // The charger, off its back left corner: behind it, the camera that
    // follows Rover would look at nothing else.
    let (x, z) = (x - 1.25, z + 0.95);
    b.stand([x, 0.0, z], [0.34, 0.03, 0.34], DARK);
    b.stand([x, 0.03, z], [0.2, 0.85, 0.14], ORANGE);
    b.slab([x, 0.72, z - 0.075], [0.13, 0.09, 0.01], SCREEN);
    b.slab([x, 0.3, z - 0.1], [0.12, 0.07, 0.06], BLACK);
    rope(
        b,
        &[
            [x + 0.09, 0.45, z],
            [x + 0.22, 0.16, z - 0.03],
            [x + 0.36, 0.015, z + 0.1],
            [x + 0.55, 0.015, z + 0.45],
            [x + 0.5, 0.015, z + 0.95],
        ],
        0.013,
        BLACK,
    );
}

/// A cable or hose through `points`.
pub fn rope(b: &mut Builder, points: &[V], r: f32, p: Paint) {
    for w in points.windows(2) {
        b.rod(w[0], w[1], r, p);
    }
}

/// The long bench, its back to the wall: 5 m of it, with a pegboard over the
/// far end where no window is.
fn bench(b: &mut Builder) {
    let (len, deep, top) = (5.4, 0.75, 0.9);
    let z = 0.5 * deep + 0.03;
    b.slab([0.0, top - 0.03, z], [len, 0.06, deep], PLY).cell = 0.3;
    b.slab([0.0, 0.25, z], [len - 0.1, 0.03, deep - 0.1], PINE);
    for k in 0..5 {
        let x = (k as f32 - 2.0) * (len - 0.12) / 4.0;
        for dz in [-0.3, 0.3] {
            b.stand([x, 0.0, z + dz], [0.09, top - 0.06, 0.09], PINE);
        }
    }
    b.slab([0.0, top - 0.12, z + 0.33], [len - 0.1, 0.1, 0.04], PINE);
    // Under it: crates and bins.
    for (k, (w, h, p)) in [
        (0.5, 0.36, BLUE),
        (0.42, 0.3, RED),
        (0.55, 0.4, PLY),
        (0.4, 0.28, TEAL),
        (0.5, 0.34, DARK),
        (0.45, 0.38, PLY),
    ]
    .into_iter()
    .enumerate()
    {
        b.stand([-2.3 + 0.86 * k as f32, 0.27, z], [w, h, 0.5], p);
    }

    // The vise, at the end nearest the door.
    b.at([2.35, top, z + 0.22], 0.0, |b| {
        b.round([0.0, 0.0, 0.0], 0.09, 0.07, 0.07, BLUE);
        b.slab([0.0, 0.12, -0.02], [0.13, 0.1, 0.2], BLUE);
        b.slab([0.0, 0.16, 0.1], [0.17, 0.1, 0.04], STEEL);
        b.slab([0.0, 0.16, 0.16], [0.17, 0.1, 0.04], STEEL);
        b.rod([0.0, 0.1, 0.1], [0.0, 0.1, 0.3], 0.017, STEEL);
        b.rod([-0.11, 0.1, 0.29], [0.11, 0.1, 0.29], 0.009, STEEL);
    });
    // A screen and keyboard: Rover's telemetry.
    b.at([-0.1, top, z - 0.12], 0.12, |b| {
        b.stand([0.0, 0.0, 0.0], [0.24, 0.02, 0.18], BLACK);
        b.stand([0.0, 0.02, -0.03], [0.05, 0.16, 0.03], BLACK);
        b.slab([0.0, 0.34, 0.0], [0.66, 0.4, 0.035], BLACK);
        b.slab([0.0, 0.34, 0.018], [0.62, 0.36, 0.004], SCREEN);
        // A trace on it.
        for k in 0..12 {
            let y = 0.32 + 0.09 * (k as f32 * 1.1).sin();
            b.slab(
                [-0.27 + 0.049 * k as f32, y, 0.021],
                [0.04, 0.012, 0.004],
                paint(Look::Glow, 120, 230, 150),
            );
        }
        b.stand([0.02, 0.0, 0.28], [0.44, 0.02, 0.14], DARK);
        b.stand([0.33, 0.0, 0.29], [0.06, 0.025, 0.1], DARK);
    });
    // A soldering corner: a mat, a board, the iron, reels of wire.
    b.at([-1.35, top, z + 0.05], -0.1, |b| {
        b.stand([0.0, 0.0, 0.0], [0.55, 0.006, 0.4], TEAL);
        b.stand([0.05, 0.006, 0.02], [0.16, 0.006, 0.11], GREEN);
        for (x, z, p) in [(0.02, 0.0, BLACK), (0.08, 0.04, BLACK), (0.1, -0.01, STEEL)] {
            b.stand([x, 0.012, z], [0.03, 0.012, 0.03], p);
        }
        b.stand([-0.4, 0.0, -0.1], [0.14, 0.1, 0.16], BLUE);
        b.rod([-0.3, 0.02, 0.1], [-0.2, 0.09, 0.0], 0.008, ORANGE);
        for (k, p) in [RED, YELLOW, BLACK, GREEN].into_iter().enumerate() {
            b.rod(
                [-0.12 + 0.09 * k as f32, 0.05, -0.28],
                [-0.06 + 0.09 * k as f32, 0.05, -0.28],
                0.045,
                p,
            );
        }
    });
    // A gearbox in pieces.
    b.at([1.25, top, z + 0.08], 0.3, |b| {
        b.stand(
            [0.0, 0.0, 0.0],
            [0.5, 0.004, 0.36],
            paint(Look::Fabric, 126, 60, 48),
        );
        b.round([-0.12, 0.004, 0.0], 0.09, 0.09, 0.04, STEEL);
        b.round([-0.12, 0.044, 0.0], 0.03, 0.03, 0.05, DARK);
        b.round([0.09, 0.004, 0.07], 0.05, 0.05, 0.03, COPPER);
        b.round([0.13, 0.004, -0.08], 0.06, 0.06, 0.1, STEEL);
    });
    b.round([0.72, top, z + 0.2], 0.042, 0.042, 0.1, RED);
    // The desk lamp's arm (its light is in `light::lamps`).
    b.round([-0.75, top, z - 0.2], 0.08, 0.08, 0.02, DARK);
    b.rod(
        [-0.75, top, z - 0.2],
        [-0.9, top + 0.38, z - 0.24],
        0.012,
        DARK,
    );
    b.rod(
        [-0.9, top + 0.38, z - 0.24],
        [-1.1, top + 0.5, z],
        0.012,
        DARK,
    );
    b.round([-1.1, top + 0.43, z], 0.09, 0.03, 0.1, RED);

    // The pegboard, between the windows, with its tools.
    b.at([0.0, 1.85, 0.015], 0.0, |b| {
        b.slab([0.0, 0.0, 0.0], [1.6, 1.05, 0.03], PLY);
        for k in 0..6 {
            // Spanners, small to large.
            let (x, l) = (-0.68 + 0.09 * k as f32, 0.16 + 0.03 * k as f32);
            b.slab([x, 0.36 - 0.5 * l, 0.03], [0.022, l, 0.012], STEEL);
            b.slab([x, 0.38, 0.03], [0.045, 0.04, 0.014], STEEL);
            b.slab([x, 0.35 - l, 0.03], [0.04, 0.035, 0.014], STEEL);
        }
        for (k, p) in [RED, ORANGE, BLUE, GREEN].into_iter().enumerate() {
            let x = 0.0 + 0.1 * k as f32;
            b.rod([x, 0.4, 0.04], [x, 0.27, 0.04], 0.017, p);
            b.rod([x, 0.27, 0.04], [x, 0.1, 0.04], 0.006, STEEL);
        }
        // A hammer, a saw, a square.
        b.slab([0.52, 0.25, 0.04], [0.026, 0.3, 0.02], OAK);
        b.slab([0.52, 0.41, 0.04], [0.13, 0.04, 0.035], DARK);
        b.slab([-0.42, -0.3, 0.035], [0.44, 0.1, 0.006], STEEL);
        b.slab([-0.68, -0.29, 0.04], [0.12, 0.13, 0.025], OAK);
        b.slab([0.2, -0.28, 0.03], [0.026, 0.3, 0.008], STEEL);
        b.slab([0.28, -0.42, 0.03], [0.18, 0.026, 0.008], STEEL);
        b.round([0.55, -0.4, 0.06], 0.05, 0.05, 0.14, YELLOW);
    });
}

fn drill_press(b: &mut Builder) {
    b.stand([0.0, 0.0, 0.0], [0.4, 0.06, 0.55], DARK);
    b.round([0.0, 0.06, -0.12], 0.04, 0.04, 1.55, STEEL);
    b.round([0.0, 0.92, 0.1], 0.17, 0.17, 0.03, DARK);
    b.slab([0.0, 1.55, 0.04], [0.24, 0.26, 0.56], TEAL);
    b.slab([0.0, 1.71, 0.02], [0.3, 0.09, 0.62], DARK);
    b.round([0.0, 1.28, 0.16], 0.028, 0.045, 0.15, STEEL);
    b.round([0.0, 1.12, 0.16], 0.008, 0.008, 0.17, STEEL);
    for k in 0..3 {
        let a = k as f32 * 2.1 + 0.4;
        b.rod(
            [0.12, 1.5, 0.12],
            [0.2, 1.5 + 0.22 * a.cos(), 0.12 + 0.22 * a.sin()],
            0.011,
            RED,
        );
    }
}

/// Open steel shelves of bins and boxes, their back to the frame's -Z.
fn shelves(b: &mut Builder) {
    for x in [-1.0, 1.0] {
        for z in [-0.2, 0.2] {
            b.stand([x, 0.0, z], [0.045, 2.1, 0.045], DARK);
        }
    }
    let colors = [BLUE, YELLOW, RED, PLY, TEAL, WHITE, PLY, ORANGE, DARK];
    for (row, y) in [0.14, 0.62, 1.1, 1.58, 2.06].into_iter().enumerate() {
        b.slab([0.0, y, 0.0], [2.05, 0.03, 0.46], STEEL);
        if row == 4 {
            break;
        }
        let mut x = -0.92;
        let mut k = row * 5 + 1;
        while x < 0.72 {
            let w = 0.17 + 0.045 * ((k * 7) % 5) as f32;
            let h = 0.14 + 0.04 * ((k * 5) % 6) as f32;
            b.stand(
                [x + 0.5 * w, y + 0.015, 0.02],
                [w, h, 0.34],
                colors[(k * 4 + row) % colors.len()],
            );
            // Its label.
            b.slab(
                [x + 0.5 * w, y + 0.4 * h, 0.193],
                [0.5 * w, 0.04, 0.004],
                WHITE,
            );
            x += w + 0.035;
            k += 1;
        }
    }
    // On top: a coil of hose and a long box.
    b.round([-0.55, 2.075, 0.0], 0.2, 0.2, 0.1, YELLOW);
    b.stand([0.4, 2.075, 0.0], [0.8, 0.2, 0.3], PLY);
}

fn tool_chest(b: &mut Builder) {
    b.stand([0.0, 0.1, 0.0], [1.0, 0.82, 0.5], RED);
    b.stand([0.0, 0.92, -0.02], [0.94, 0.42, 0.42], RED);
    b.stand([0.0, 1.34, -0.02], [0.96, 0.02, 0.44], BLACK);
    for (y, h) in [(0.22, 0.2), (0.44, 0.2), (0.63, 0.14), (0.79, 0.14)] {
        b.slab(
            [0.0, y, 0.252],
            [0.94, h - 0.015, 0.008],
            paint(Look::Metal, 200, 48, 40),
        );
        b.slab([0.0, y + 0.3 * h, 0.265], [0.86, 0.018, 0.02], STEEL);
    }
    for y in [1.0, 1.1, 1.2] {
        b.slab(
            [0.0, y, 0.192],
            [0.88, 0.085, 0.008],
            paint(Look::Metal, 200, 48, 40),
        );
        b.slab([0.0, y + 0.025, 0.204], [0.8, 0.014, 0.018], STEEL);
    }
    for x in [-0.42, 0.42] {
        for z in [-0.18, 0.18] {
            b.rod([x - 0.02, 0.05, z], [x + 0.02, 0.05, z], 0.05, RUBBER);
        }
    }
    // A radio on it.
    b.stand([-0.2, 1.36, 0.0], [0.34, 0.2, 0.12], WALNUT);
    b.rod([-0.28, 1.46, 0.055], [-0.28, 1.46, 0.066], 0.06, BLACK);
    b.slab([-0.12, 1.49, 0.062], [0.12, 0.05, 0.004], WARM);
    b.rod([-0.05, 1.56, -0.04], [0.1, 1.9, -0.04], 0.004, STEEL);
    b.round([0.25, 1.36, 0.0], 0.042, 0.042, 0.1, WHITE);
}

/// Two 3D printers on a cabinet, one with a wheel half printed.
fn printers(b: &mut Builder) {
    b.stand(
        [0.0, 0.0, 0.0],
        [1.5, 0.85, 0.65],
        paint(Look::Plain, 92, 98, 104),
    );
    for x in [-0.37, 0.37] {
        b.slab(
            [x, 0.42, 0.33],
            [0.7, 0.76, 0.01],
            paint(Look::Plain, 112, 118, 124),
        );
        b.slab([x * 0.2, 0.5, 0.345], [0.02, 0.16, 0.02], STEEL);
    }
    b.stand([0.0, 0.85, 0.0], [1.54, 0.03, 0.68], PLY);
    for (k, x) in [-0.37, 0.37].into_iter().enumerate() {
        b.at([x, 0.88, 0.0], 0.0, |b| {
            b.stand([0.0, 0.0, 0.0], [0.5, 0.09, 0.5], BLACK);
            for px in [-0.23, 0.23] {
                for pz in [-0.23, 0.23] {
                    b.stand([px, 0.09, pz], [0.035, 0.46, 0.035], ORANGE);
                }
            }
            b.stand([0.0, 0.55, 0.0], [0.5, 0.03, 0.5], BLACK);
            b.stand([0.0, 0.12, 0.0], [0.36, 0.01, 0.36], STEEL);
            b.rod([-0.22, 0.36, 0.0], [0.22, 0.36, 0.0], 0.008, STEEL);
            b.slab([0.06, 0.34, 0.03], [0.06, 0.09, 0.06], DARK);
            b.slab([0.0, 0.045, 0.252], [0.14, 0.05, 0.006], SCREEN);
            if k == 0 {
                b.round([0.0, 0.13, 0.0], 0.13, 0.13, 0.09, ORANGE);
                b.round([0.0, 0.13, 0.0], 0.05, 0.05, 0.1, BLACK);
            } else {
                b.stand([0.0, 0.13, 0.0], [0.14, 0.05, 0.1], WHITE);
            }
            // The reel over it.
            b.rod(
                [-0.04, 0.72, -0.12],
                [0.04, 0.72, -0.12],
                0.1,
                [TEAL, RED][k],
            );
        });
    }
}

/// A welder on a cart with its bottle.
fn welder(b: &mut Builder) {
    b.stand([0.0, 0.12, 0.0], [0.5, 0.03, 0.9], DARK);
    for x in [-0.24, 0.24] {
        b.rod([x - 0.02, 0.1, -0.35], [x + 0.02, 0.1, -0.35], 0.1, RUBBER);
        b.rod(
            [x - 0.015, 0.05, 0.38],
            [x + 0.015, 0.05, 0.38],
            0.05,
            RUBBER,
        );
    }
    b.stand([0.0, 0.15, 0.12], [0.36, 0.46, 0.56], BLUE);
    b.slab([0.0, 0.48, 0.405], [0.28, 0.18, 0.008], BLACK);
    b.slab(
        [-0.05, 0.51, 0.412],
        [0.1, 0.05, 0.006],
        paint(Look::Glow, 200, 60, 30),
    );
    b.round(
        [0.0, 0.15, -0.32],
        0.11,
        0.11,
        1.05,
        paint(Look::Metal, 82, 90, 84),
    );
    b.round(
        [0.0, 1.2, -0.32],
        0.11,
        0.04,
        0.1,
        paint(Look::Metal, 82, 90, 84),
    );
    b.round([0.0, 1.3, -0.32], 0.03, 0.03, 0.09, COPPER);
    b.stand([0.0, 0.85, -0.19], [0.42, 0.03, 0.03], STEEL);
    // The mask on top, and the torch's cable.
    b.within([0.05, 0.72, 0.1], Rotation::from_rotation_x(-0.5), |b| {
        b.slab([0.0, 0.0, 0.0], [0.24, 0.3, 0.12], BLACK);
        b.slab([0.0, 0.05, 0.062], [0.12, 0.07, 0.006], TEAL);
    });
    rope(
        b,
        &[
            [-0.12, 0.35, 0.4],
            [-0.3, 0.1, 0.5],
            [-0.5, 0.02, 0.42],
            [-0.62, 0.02, 0.1],
            [-0.5, 0.02, -0.2],
        ],
        0.015,
        BLACK,
    );
}

fn compressor(b: &mut Builder) {
    b.rod([-0.42, 0.36, 0.0], [0.42, 0.36, 0.0], 0.2, RED);
    for x in [-0.42, 0.42] {
        b.ball([x, 0.36, 0.0], 0.195, RED);
    }
    for x in [-0.3, 0.3] {
        b.stand([x, 0.0, 0.0], [0.05, 0.2, 0.32], DARK);
    }
    b.stand([0.02, 0.56, 0.0], [0.6, 0.03, 0.26], DARK);
    b.rod([-0.26, 0.7, 0.0], [0.0, 0.7, 0.0], 0.1, DARK);
    b.stand([0.18, 0.59, 0.0], [0.16, 0.26, 0.18], STEEL);
    b.rod([0.2, 0.72, 0.1], [0.2, 0.72, 0.13], 0.14, BLACK);
    b.round([-0.36, 0.55, 0.0], 0.04, 0.04, 0.06, WHITE);
}

/// The high-bay lights' shades and cords (their light is in `light::lamps`).
fn lights(b: &mut Builder) {
    for l in light::lamps() {
        if let light::Fixture::Bay = l.fixture {
            let [x, y, z] = l.at;
            b.round(
                [x, y + 0.05, z],
                0.24,
                0.07,
                0.18,
                paint(Look::Metal, 40, 72, 62),
            );
            b.rod([x, y + 0.23, z], [x, EAVES, z], 0.008, BLACK);
            b.round([x, y + 0.04, z], 0.1, 0.1, 0.02, COOL);
        }
    }
}

/// What makes it lived in.
fn odds(b: &mut Builder) {
    // A stool at the bench, a bin, a broom, a jack, cones, a drip tray.
    b.at([-3.85, 0.0, 4.6], 0.3, stool);
    b.at([-3.75, 0.0, 2.7], 1.2, stool);
    b.round([-4.7, 0.0, 0.75], 0.2, 0.24, 0.6, DARK);
    b.rod([-4.88, 0.05, 1.12], [-4.95, 1.5, 1.14], 0.014, PINE);
    b.stand([-4.86, 0.0, 1.12], [0.1, 0.12, 0.34], YELLOW);
    b.at([0.75, 0.0, 7.9], 0.7, |b| {
        b.stand([0.0, 0.03, 0.0], [0.28, 0.1, 0.62], RED);
        b.round([0.0, 0.13, -0.2], 0.06, 0.05, 0.04, STEEL);
        b.rod([0.0, 0.12, 0.28], [0.0, 0.85, 0.62], 0.017, STEEL);
        for x in [-0.15, 0.15] {
            b.rod([x - 0.02, 0.05, 0.24], [x + 0.02, 0.05, 0.24], 0.05, DARK);
        }
    });
    b.at([1.0, 0.0, 0.75], 0.0, cone);
    b.at([1.28, 0.0, 1.05], 0.5, cone);
    // A fire extinguisher and the door's buttons by the door.
    b.round([0.62, 0.75, 0.12], 0.07, 0.07, 0.36, RED);
    b.round([0.62, 1.11, 0.12], 0.025, 0.025, 0.08, BLACK);
    b.slab([0.62, 1.55, 0.03], [0.13, 0.24, 0.06], YELLOW);
    b.slab([0.62, 1.6, 0.064], [0.05, 0.05, 0.01], GREEN);
    b.slab([0.62, 1.5, 0.064], [0.05, 0.05, 0.01], RED);
    // Drawings and a plan of Rover pinned to the partition.
    b.at([0.95, 1.75, PARTITION - 0.105], PI, |b| {
        b.decal(
            [0.0, 0.0, 0.0],
            [0.9, 0.6, 0.006],
            paint(Look::Plain, 38, 74, 126),
        );
        let ink = paint(Look::Plain, 200, 216, 232);
        for (x, y, w, h) in [
            (0.0, 0.03, 0.42, 0.012),
            (0.0, -0.09, 0.42, 0.012),
            (-0.21, -0.03, 0.012, 0.13),
            (0.21, -0.03, 0.012, 0.13),
            (0.1, 0.09, 0.012, 0.12),
            (0.1, 0.15, 0.09, 0.03),
            (0.0, -0.24, 0.6, 0.006),
        ] {
            b.decal([x, y, 0.004], [w, h, 0.004], ink);
        }
        for x in [-0.18, 0.18] {
            b.at([x, -0.11, 0.004], 0.0, |b| {
                for k in 0..8 {
                    let a = k as f32 * PI / 4.0;
                    b.decal(
                        [0.075 * a.cos(), 0.075 * a.sin(), 0.0],
                        [0.035, 0.035, 0.004],
                        ink,
                    );
                }
            });
        }
    });
    // A wall clock over the passage.
    b.rod(
        [PASSAGE_X, 2.65, PARTITION - 0.13],
        [PASSAGE_X, 2.65, PARTITION - 0.1],
        0.19,
        BLACK,
    );
    b.rod(
        [PASSAGE_X, 2.65, PARTITION - 0.137],
        [PASSAGE_X, 2.65, PARTITION - 0.129],
        0.165,
        WHITE,
    );
    b.slab(
        [PASSAGE_X, 2.7, PARTITION - 0.14],
        [0.012, 0.11, 0.004],
        BLACK,
    );
    b.slab(
        [PASSAGE_X - 0.035, 2.65, PARTITION - 0.14],
        [0.08, 0.014, 0.004],
        BLACK,
    );
    // Lengths of tube and bar in a rack up on the trusses.
    for (k, p) in [STEEL, COPPER, STEEL, PINE, DARK, PINE]
        .into_iter()
        .enumerate()
    {
        b.rod(
            [3.1 + 0.11 * k as f32, 3.34, 1.2],
            [3.1 + 0.11 * k as f32, 3.34, 6.2],
            0.035,
            p,
        );
    }
}

fn stool(b: &mut Builder) {
    b.round([0.0, 0.6, 0.0], 0.17, 0.17, 0.05, WALNUT);
    b.round([0.0, 0.3, 0.0], 0.13, 0.13, 0.02, STEEL);
    for k in 0..4 {
        let a = k as f32 * FRAC_PI_2 + 0.78;
        let (s, c) = a.sin_cos();
        b.rod(
            [0.2 * c, 0.0, 0.2 * s],
            [0.12 * c, 0.6, 0.12 * s],
            0.013,
            DARK,
        );
    }
}

pub fn cone(b: &mut Builder) {
    let p = paint(Look::Plain, 236, 96, 28);
    b.stand([0.0, 0.0, 0.0], [0.28, 0.025, 0.28], p);
    b.round([0.0, 0.025, 0.0], 0.1, 0.07, 0.15, p);
    b.round([0.0, 0.175, 0.0], 0.07, 0.05, 0.1, WHITE);
    b.round([0.0, 0.275, 0.0], 0.05, 0.02, 0.15, p);
}
