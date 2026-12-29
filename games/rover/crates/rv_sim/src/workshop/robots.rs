//! The other robots about the place, in the middle of being worked on.
//! Props, for now: nothing here moves. Each is built facing its frame's -Z.

use super::*;
use rapier3d::math::Rotation;
use std::f32::consts::PI;

const CREAM: Paint = paint(Look::Metal, 224, 214, 190);
const SKY: Paint = paint(Look::Metal, 92, 150, 178);
const OLIVE: Paint = paint(Look::Metal, 104, 112, 68);

/// A two-armed torso on a build stand, one arm off on the floor beside it.
pub fn on_the_stand(b: &mut Builder) {
    for a in [0.0f32, 2.1, 4.2] {
        b.beam(
            [0.0, 0.08, 0.0],
            [0.42 * a.sin(), 0.03, -0.42 * a.cos()],
            0.07,
            0.05,
            DARK,
        );
    }
    b.round([0.0, 0.05, 0.0], 0.05, 0.05, 0.72, STEEL);
    // Hips, waist, chest open at the front, head.
    b.round([0.0, 0.76, 0.0], 0.15, 0.17, 0.14, DARK);
    b.round([0.0, 0.9, 0.0], 0.08, 0.08, 0.1, STEEL);
    b.stand([0.0, 1.0, 0.03], [0.46, 0.42, 0.22], CREAM);
    for (x, y, w, h, p) in [
        (-0.1, 1.29, 0.14, 0.1, GREEN),
        (0.09, 1.3, 0.12, 0.08, COPPER),
        (0.0, 1.13, 0.32, 0.1, BLACK),
    ] {
        b.slab([x, y, -0.085], [w, h, 0.03], p);
    }
    shop::rope(
        b,
        &[
            [0.12, 1.2, -0.1],
            [0.2, 1.05, -0.2],
            [0.16, 0.85, -0.2],
            [0.1, 0.8, -0.1],
        ],
        0.009,
        RED,
    );
    shop::rope(
        b,
        &[
            [-0.1, 1.18, -0.1],
            [-0.16, 0.98, -0.18],
            [-0.05, 0.82, -0.14],
        ],
        0.009,
        YELLOW,
    );
    b.round([0.0, 1.42, 0.02], 0.05, 0.05, 0.07, STEEL);
    b.stand([0.0, 1.49, 0.0], [0.26, 0.2, 0.22], CREAM);
    b.slab([0.0, 1.6, -0.112], [0.22, 0.09, 0.01], BLACK);
    for x in [-0.055, 0.055] {
        b.rod([x, 1.6, -0.115], [x, 1.6, -0.125], 0.022, SKY_EYE);
    }
    b.rod([0.09, 1.69, 0.05], [0.09, 1.84, 0.05], 0.005, STEEL);
    // The arm that is on.
    b.ball([-0.3, 1.34, 0.03], 0.085, ORANGE);
    b.rod([-0.32, 1.3, 0.03], [-0.38, 1.02, 0.0], 0.045, CREAM);
    b.ball([-0.38, 1.0, 0.0], 0.055, DARK);
    b.rod([-0.38, 1.0, 0.0], [-0.33, 0.86, -0.24], 0.04, CREAM);
    hand(b, [-0.32, 0.84, -0.28]);
    // Its other shoulder, bare; that arm on a low crate at its side.
    b.rod([0.22, 1.34, 0.03], [0.29, 1.34, 0.03], 0.05, STEEL);
    b.at([0.62, 0.0, -0.1], 0.3, |b| {
        b.stand([0.0, 0.0, 0.0], [0.34, 0.3, 0.62], PLY);
        b.ball([0.0, 0.385, 0.2], 0.085, ORANGE);
        b.rod([0.0, 0.36, 0.16], [0.02, 0.345, -0.1], 0.045, CREAM);
        b.ball([0.02, 0.345, -0.12], 0.05, DARK);
    });
}

const SKY_EYE: Paint = paint(Look::Glow, 120, 214, 240);

fn hand(b: &mut Builder, [x, y, z]: [f32; 3]) {
    b.slab([x, y, z], [0.07, 0.05, 0.08], DARK);
    for dx in [-0.025, 0.025] {
        b.slab([x + dx, y - 0.005, z - 0.07], [0.018, 0.03, 0.08], STEEL);
    }
}

/// A six-wheeled explorer up on stands, one wheel off and leaning on it.
pub fn explorer(b: &mut Builder) {
    let y = 0.62;
    b.slab([0.0, y, 0.0], [0.8, 0.26, 1.35], CREAM);
    b.slab(
        [0.0, y + 0.15, 0.05],
        [1.15, 0.035, 1.5],
        paint(Look::Metal, 26, 38, 66),
    );
    for z in [-0.42, 0.0, 0.46] {
        b.slab([0.0, y + 0.172, z + 0.05], [1.15, 0.012, 0.02], STEEL);
    }
    // The mast and its square head, tilted as if it had just looked up.
    b.rod(
        [0.24, y + 0.15, -0.55],
        [0.24, y + 0.82, -0.55],
        0.03,
        STEEL,
    );
    b.within(
        [0.24, y + 0.92, -0.57],
        Rotation::from_rotation_y(0.5) * Rotation::from_rotation_x(0.22),
        |b| {
            b.slab([0.0, 0.0, 0.0], [0.36, 0.19, 0.17], CREAM);
            b.rod([-0.09, 0.0, -0.085], [-0.09, 0.0, -0.11], 0.055, BLACK);
            b.rod([0.1, 0.02, -0.085], [0.1, 0.02, -0.1], 0.03, BLACK);
        },
    );
    // The dish.
    b.rod([-0.3, y + 0.15, 0.4], [-0.3, y + 0.42, 0.42], 0.014, STEEL);
    b.within(
        [-0.3, y + 0.47, 0.42],
        Rotation::from_rotation_x(0.6),
        |b| {
            b.round([0.0, 0.0, 0.0], 0.06, 0.23, 0.07, WHITE);
            b.rod([0.0, 0.05, 0.0], [0.0, 0.2, 0.0], 0.008, STEEL);
        },
    );
    // Rocker arms, wheels, and the bare axle.
    for side in [-1.0f32, 1.0] {
        let x = side * 0.5;
        b.beam([x, y - 0.05, 0.05], [x, 0.4, -0.62], 0.05, 0.06, STEEL);
        b.beam([x, y - 0.05, 0.05], [x, 0.44, 0.32], 0.05, 0.06, STEEL);
        b.beam([x, 0.4, 0.04], [x, 0.4, 0.66], 0.05, 0.05, STEEL);
        for (k, z) in [-0.64, 0.02, 0.66].into_iter().enumerate() {
            let off = side > 0.0 && k == 0;
            b.rod([x, 0.36, z], [x + side * 0.1, 0.36, z], 0.03, DARK);
            if !off {
                wheel(b, [x + side * 0.17, 0.36, z], 0.2, 0.2);
            }
        }
    }
    for (x, z) in [(-0.28, -0.4), (0.28, -0.4), (-0.28, 0.45), (0.28, 0.45)] {
        jack_stand(b, [x, 0.0, z], y - 0.13);
    }
    // The wheel that is off, flat on the ground by its axle.
    b.tire([0.95, 0.0, -1.0], 0.2, 0.2, DARK, STEEL);
}

/// An upright wheel, its axle along X.
fn wheel(b: &mut Builder, [x, y, z]: [f32; 3], r: f32, w: f32) {
    b.rod([x - 0.5 * w, y, z], [x + 0.5 * w, y, z], r, RUBBER);
    b.rod(
        [x - 0.5 * w - 0.004, y, z],
        [x + 0.5 * w + 0.004, y, z],
        0.6 * r,
        STEEL,
    );
}

fn jack_stand(b: &mut Builder, [x, y, z]: [f32; 3], h: f32) {
    b.round([x, y, z], 0.13, 0.035, 0.7 * h, RED);
    b.round([x, y + 0.6 * h, z], 0.022, 0.022, 0.4 * h - 0.02, STEEL);
    b.stand([x, y + h - 0.03, z], [0.1, 0.03, 0.06], STEEL);
}

/// A four-legged walker sitting like a dog, a panel off its flank.
pub fn walker(b: &mut Builder) {
    // The body, nose up.
    b.within([0.0, 0.52, 0.05], Rotation::from_rotation_x(0.42), |b| {
        b.slab([0.0, 0.0, 0.0], [0.34, 0.24, 0.92], YELLOW);
        b.slab([0.0, 0.125, 0.05], [0.28, 0.02, 0.6], BLACK);
        b.slab([0.0, 0.02, -0.5], [0.26, 0.2, 0.14], BLACK);
        for x in [-0.07, 0.07] {
            b.rod([x, 0.04, -0.565], [x, 0.04, -0.58], 0.03, SKY_EYE);
        }
        b.slab([0.172, -0.01, 0.12], [0.008, 0.16, 0.34], BLACK);
        for (z, p) in [(0.02, GREEN), (0.14, COPPER), (0.23, STEEL)] {
            b.slab([0.178, -0.01, z], [0.01, 0.08, 0.08], p);
        }
    });
    for side in [-1.0f32, 1.0] {
        let x = side * 0.24;
        // Front legs straight down.
        b.ball([x, 0.72, -0.32], 0.09, BLACK);
        b.rod([x, 0.72, -0.32], [x, 0.38, -0.2], 0.05, YELLOW);
        b.rod([x, 0.38, -0.2], [x, 0.05, -0.36], 0.03, BLACK);
        b.ball([x, 0.045, -0.36], 0.045, RUBBER);
        // Back legs folded.
        b.ball([x, 0.34, 0.4], 0.09, BLACK);
        b.rod([x, 0.34, 0.4], [x, 0.3, 0.0], 0.05, YELLOW);
        b.rod([x, 0.3, 0.0], [x, 0.05, 0.36], 0.03, BLACK);
        b.ball([x, 0.045, 0.36], 0.045, RUBBER);
    }
    // The panel, on the ground.
    b.turned(
        [0.62, 0.02, 0.2],
        [0.2, 0.012, 0.36],
        Rotation::from_rotation_y(0.4),
        YELLOW,
    );
}

/// A tracked digger with its arm resting on the ground.
pub fn digger(b: &mut Builder) {
    for side in [-1.0f32, 1.0] {
        let x = side * 0.52;
        // The track: its run, its round ends, and wheels showing.
        b.slab([x, 0.24, 0.0], [0.26, 0.44, 1.2], RUBBER);
        for z in [-0.6, 0.6] {
            b.rod([x - 0.13, 0.24, z], [x + 0.13, 0.24, z], 0.22, RUBBER);
        }
        for z in [-0.58, -0.2, 0.2, 0.58] {
            b.rod(
                [x + side * 0.125, 0.22, z],
                [x + side * 0.14, 0.22, z],
                0.13,
                OLIVE,
            );
        }
        for k in 0..9 {
            let z = -0.6 + 0.15 * k as f32;
            b.slab([x, 0.465, z], [0.28, 0.02, 0.05], BLACK);
        }
    }
    b.slab([0.0, 0.36, 0.0], [0.78, 0.22, 1.1], OLIVE);
    b.round([0.0, 0.47, 0.0], 0.3, 0.3, 0.08, DARK);
    b.at([0.0, 0.55, 0.0], 0.35, |b| {
        b.stand([0.0, 0.0, 0.12], [0.76, 0.44, 0.86], OLIVE);
        b.stand([0.0, 0.44, 0.3], [0.6, 0.12, 0.44], DARK);
        b.slab([0.0, 0.22, 0.56], [0.6, 0.26, 0.03], BLACK);
        b.stand([-0.22, 0.44, -0.12], [0.22, 0.16, 0.2], BLACK);
        b.rod([-0.22, 0.53, -0.22], [-0.22, 0.53, -0.235], 0.055, SKY_EYE);
        // Boom, stick and bucket.
        b.beam([0.16, 0.2, -0.3], [0.16, 0.92, -0.95], 0.12, 0.16, ORANGE);
        b.beam([0.16, 0.92, -0.95], [0.16, 0.0, -1.55], 0.1, 0.13, ORANGE);
        b.rod([0.16, 0.24, -0.4], [0.16, 0.66, -0.9], 0.03, STEEL);
        b.rod([0.09, 0.92, -0.95], [0.23, 0.92, -0.95], 0.07, DARK);
        b.at([0.16, -0.3, -1.6], 0.0, |b| {
            b.slab([0.0, 0.0, 0.1], [0.42, 0.34, 0.03], DARK);
            b.slab([0.0, -0.16, -0.05], [0.42, 0.03, 0.3], DARK);
            for x in [-0.2, 0.2] {
                b.slab([x, -0.02, -0.04], [0.025, 0.3, 0.28], DARK);
            }
            for x in [-0.15, -0.05, 0.05, 0.15] {
                b.slab([x, -0.17, -0.24], [0.04, 0.025, 0.1], STEEL);
            }
        });
    });
}

/// A big old lifter hanging from an engine hoist, dreaming.
pub fn on_the_hoist(b: &mut Builder) {
    for side in [-1.0f32, 1.0] {
        b.beam(
            [side * 0.45, 0.09, -0.9],
            [side * 0.3, 0.09, 0.8],
            0.09,
            0.09,
            BLUE,
        );
        for z in [-0.88, 0.78] {
            let x = side * if z < 0.0 { 0.45 } else { 0.3 };
            b.rod([x - 0.03, 0.05, z], [x + 0.03, 0.05, z], 0.05, DARK);
        }
    }
    b.slab([0.0, 0.09, 0.78], [0.7, 0.09, 0.09], BLUE);
    b.stand([0.0, 0.13, 0.78], [0.11, 1.75, 0.11], BLUE);
    b.beam([0.0, 1.8, 0.82], [0.0, 2.15, -0.45], 0.1, 0.12, BLUE);
    b.rod([0.0, 0.7, 0.7], [0.0, 1.9, 0.3], 0.04, STEEL);
    b.rod([0.0, 2.1, -0.4], [0.0, 1.66, -0.4], 0.012, STEEL);
    b.at([0.0, 0.0, -0.4], 0.35, |b| {
        b.round([0.0, 1.58, 0.0], 0.06, 0.03, 0.08, DARK);
        b.stand([0.0, 0.98, 0.0], [0.62, 0.6, 0.38], SKY);
        b.slab([0.0, 1.3, -0.195], [0.4, 0.2, 0.012], WHITE);
        for k in 0..4 {
            b.slab(
                [0.0, 1.06 + 0.035 * k as f32, -0.195],
                [0.36, 0.014, 0.014],
                DARK,
            );
        }
        for side in [-1.0f32, 1.0] {
            b.ball([side * 0.38, 1.46, 0.0], 0.11, DARK);
            b.rod(
                [side * 0.4, 1.42, 0.0],
                [side * 0.44, 1.0, -0.02],
                0.06,
                SKY,
            );
            b.rod(
                [side * 0.44, 1.0, -0.02],
                [side * 0.42, 0.62, -0.08],
                0.05,
                STEEL,
            );
            hand(b, [side * 0.42, 0.57, -0.08]);
            b.rod(
                [side * 0.17, 0.98, 0.0],
                [side * 0.18, 0.62, 0.02],
                0.07,
                DARK,
            );
            b.rod(
                [side * 0.18, 0.62, 0.02],
                [side * 0.18, 0.4, 0.05],
                0.05,
                STEEL,
            );
        }
    });
    // Its feet, set out neatly in front.
    for x in [-0.16, 0.14] {
        b.stand([x, 0.0, -1.25], [0.17, 0.1, 0.32], SKY);
        b.round([x, 0.1, -1.18], 0.05, 0.05, 0.06, STEEL);
    }
}

/// A little round-topped one on two wheels, waiting by the door with a
/// broken antenna.
pub fn little_one(b: &mut Builder) {
    for side in [-1.0f32, 1.0] {
        wheel(b, [side * 0.2, 0.12, 0.0], 0.12, 0.07);
    }
    b.round([0.0, 0.1, 0.0], 0.15, 0.17, 0.32, WHITE);
    b.round([0.0, 0.26, 0.0], 0.173, 0.175, 0.04, ORANGE);
    b.ball([0.0, 0.43, 0.0], 0.165, WHITE);
    b.rod([-0.05, 0.47, -0.145], [-0.05, 0.47, -0.17], 0.034, BLACK);
    b.rod([0.06, 0.46, -0.145], [0.06, 0.46, -0.165], 0.022, SKY_EYE);
    b.rod([0.05, 0.57, 0.04], [0.09, 0.68, 0.04], 0.005, STEEL);
    b.rod([0.09, 0.68, 0.04], [0.18, 0.64, 0.05], 0.005, STEEL);
    b.stand([0.0, 0.0, 0.16], [0.05, 0.1, 0.05], DARK);
}

/// Which way each prop looks, for the yard: a half turn is toward +Z.
pub const BACK: f32 = PI;
