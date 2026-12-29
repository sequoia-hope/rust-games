//! The yard: a rounded pad of decomposed granite in front of the workshop
//! and down its sides, with a covered bench, a container, stacks of things
//! kept in case, and robots. The forest starts at its edge.

use super::*;
use rapier3d::math::Rotation;
use rapier3d::prelude::Vector;
use std::f32::consts::{FRAC_PI_2, PI};

use crate::parts::V;

/// The ground's height: the land's.
pub fn height(x: f32, z: f32) -> f32 {
    land::height(x, z)
}

/// `at` on the ground.
fn on(x: f32, z: f32) -> V {
    [x, height(x, z), z]
}

pub fn build(b: &mut Builder) {
    // The robots being worked on.
    b.at(on(-7.4, -6.4), -0.7, robots::explorer);
    b.at(on(5.6, -4.6), 0.75, robots::walker);
    b.at(on(-6.4, -11.4), -1.1, robots::digger);
    b.at(on(10.4, -3.0), 0.9, robots::on_the_hoist);
    b.at(on(1.15, -0.85), 0.35, robots::little_one);

    b.at(on(7.6, -10.6), -0.12, canopy);
    b.at(on(-10.6, 1.0), 0.0, container);
    b.at(on(-8.0, 8.6), 0.0, tank);
    stacks(b);
    lamp_post(b, on(-4.6, -12.4));
    lamp_post(b, on(11.6, -7.2));

    // A bench by the person door, and pots.
    b.at(on(4.6, -0.62), PI, |b| {
        b.slab([0.0, 0.44, 0.0], [1.2, 0.05, 0.36], PINE);
        for x in [-0.48, 0.48] {
            b.stand([x, 0.0, 0.0], [0.07, 0.42, 0.32], PINE);
        }
    });
    b.at(on(2.35, -0.62), 0.4, |b| lounge::plant(b, 0.9));
}

/// A tin-roofed shelter over an outdoor bench with an engine on it.
fn canopy(b: &mut Builder) {
    let (w, d) = (4.4, 3.0);
    for x in [-0.5 * w, 0.5 * w] {
        b.stand([x, -0.1, -0.5 * d], [0.13, 2.85, 0.13], PINE);
        b.stand([x, -0.1, 0.5 * d], [0.13, 2.45, 0.13], PINE);
        b.beam(
            [x, 2.72, -0.5 * d - 0.3],
            [x, 2.27, 0.5 * d + 0.3],
            0.08,
            0.14,
            PINE,
        );
    }
    for z in [-0.5 * d, 0.0, 0.5 * d] {
        let y = 2.55 - 0.125 * z / 0.83;
        b.slab([0.0, y, z], [w + 0.5, 0.1, 0.07], PINE);
    }
    b.turned(
        [0.0, 2.64, 0.0],
        [w + 0.8, 0.035, d + 1.0],
        Rotation::from_rotation_x(0.125),
        TIN_RUST,
    );
    // The bench, a door on trestles.
    b.slab([-0.3, 0.86, -0.75], [2.7, 0.07, 0.85], PLY).cell = 0.3;
    for x in [-1.35, 0.75] {
        for z in [-1.05, -0.45] {
            b.beam([x - 0.16, 0.0, z], [x, 0.84, z], 0.06, 0.06, PINE);
            b.beam([x + 0.16, 0.0, z], [x, 0.84, z], 0.06, 0.06, PINE);
        }
        b.slab([x, 0.4, -0.75], [0.06, 0.08, 0.6], PINE);
    }
    b.at([-0.9, 0.895, -0.75], 0.2, |b| {
        // A big motor, its end cap off.
        b.rod([-0.26, 0.2, 0.0], [0.24, 0.2, 0.0], 0.18, BLUE);
        for k in 0..6 {
            let x = -0.2 + 0.075 * k as f32;
            b.rod([x, 0.2, 0.0], [x + 0.02, 0.2, 0.0], 0.2, DARK);
        }
        b.rod([0.24, 0.2, 0.0], [0.4, 0.2, 0.0], 0.03, STEEL);
        b.stand([0.0, 0.0, 0.0], [0.4, 0.05, 0.3], DARK);
        b.round([0.55, 0.0, 0.18], 0.17, 0.17, 0.05, BLUE);
    });
    b.stand([0.35, 0.895, -0.8], [0.4, 0.2, 0.22], RED);
    b.rod([0.17, 1.13, -0.8], [0.53, 1.13, -0.8], 0.012, STEEL);
    b.round([0.8, 0.895, -0.6], 0.04, 0.04, 0.09, WHITE);
    // A chair, a cooler, and a drum for a side table.
    b.at([0.6, 0.0, 0.65], 2.6, |b| {
        let p = paint(Look::Fabric, 58, 98, 132);
        b.slab([0.0, 0.42, 0.0], [0.5, 0.03, 0.46], p);
        b.within([0.0, 0.7, 0.26], Rotation::from_rotation_x(0.25), |b| {
            b.slab([0.0, 0.0, 0.0], [0.5, 0.56, 0.025], p);
        });
        for x in [-0.25, 0.25] {
            b.rod([x, 0.0, -0.22], [x, 0.6, 0.24], 0.013, STEEL);
            b.rod([x, 0.0, 0.26], [x, 0.6, -0.2], 0.013, STEEL);
            b.slab([x, 0.61, 0.0], [0.05, 0.02, 0.46], PINE);
        }
    });
    b.stand([1.5, 0.0, 0.5], [0.6, 0.36, 0.36], RED);
    b.stand([1.5, 0.36, 0.5], [0.62, 0.06, 0.38], WHITE);
    drum(b, [-1.6, 0.0, 0.55], BLUE);
}

fn drum(b: &mut Builder, [x, y, z]: V, p: Paint) {
    b.round([x, y, z], 0.29, 0.29, 0.88, p);
    for h in [0.0, 0.29, 0.58, 0.86] {
        b.round([x, y + h, z], 0.3, 0.3, 0.025, p);
    }
}

/// A shipping container, one door open on shelves of parts.
fn container(b: &mut Builder) {
    let (w, h, l) = (2.44, 2.59, 6.1);
    let p = paint(Look::Tin, 38, 104, 112);
    let frame = paint(Look::Metal, 30, 84, 92);
    b.stand([0.0, 0.05, 0.0], [w, 0.12, l], OAK);
    b.slab([-0.5 * w + 0.03, 0.1 + 0.5 * h, 0.0], [0.06, h - 0.1, l], p);
    b.slab([0.5 * w - 0.03, 0.1 + 0.5 * h, 0.0], [0.06, h - 0.1, l], p);
    b.slab([0.0, 0.1 + 0.5 * h, -0.5 * l + 0.03], [w, h - 0.1, 0.06], p);
    b.slab([0.0, h + 0.05, 0.0], [w, 0.06, l], p);
    for x in [-0.5 * w, 0.5 * w] {
        for z in [-0.5 * l, 0.5 * l] {
            b.stand([x, 0.0, z], [0.15, h + 0.1, 0.15], frame);
        }
        b.slab([x, h + 0.04, 0.0], [0.12, 0.12, l], frame);
    }
    // Its doors: one shut, one swung wide.
    b.slab(
        [-0.25 * w, 0.1 + 0.5 * h, 0.5 * l - 0.02],
        [0.5 * w - 0.08, h - 0.16, 0.05],
        p,
    );
    b.at([0.5 * w, 0.0, 0.5 * l + 0.05], -2.0, |b| {
        b.slab(
            [-0.25 * w, 0.1 + 0.5 * h, 0.0],
            [0.5 * w - 0.08, h - 0.16, 0.05],
            p,
        );
        for x in [-0.4, -0.75] {
            b.rod([x, 0.2, 0.045], [x, h, 0.045], 0.018, STEEL);
        }
    });
    for x in [-0.4, -0.75] {
        b.rod(
            [x, 0.2, 0.5 * l + 0.03],
            [x, h, 0.5 * l + 0.03],
            0.018,
            STEEL,
        );
    }
    // Inside: crates.
    b.stand([0.6, 0.17, 1.5], [0.9, 0.7, 0.9], PLY);
    b.stand([0.55, 0.87, 1.55], [0.6, 0.5, 0.6], PINE);
    b.stand([-0.5, 0.17, 1.2], [0.8, 1.1, 0.8], PLY);
}

/// A water tank on a block stand, with a downpipe's worth of rust.
fn tank(b: &mut Builder) {
    for x in [-0.6, 0.6] {
        b.stand([x, -0.1, 0.0], [0.4, 0.6, 1.5], BLOCK);
    }
    b.stand([0.0, 0.5, 0.0], [1.8, 0.1, 1.8], PINE);
    b.round([0.0, 0.6, 0.0], 0.85, 0.85, 1.7, GREEN);
    for y in [0.9, 1.3, 1.7, 2.1] {
        b.round([0.0, y, 0.0], 0.87, 0.87, 0.05, GREEN);
    }
    b.round([0.0, 2.3, 0.0], 0.85, 0.2, 0.3, GREEN);
    b.rod([-0.84, 0.75, 0.0], [-1.0, 0.75, 0.0], 0.03, COPPER);
}

/// Drums, pallets, tires, a gravel heap, blocks, boulders and cones.
fn stacks(b: &mut Builder) {
    for (x, z, p) in [
        (-6.3, 1.2, BLUE),
        (-6.95, 1.35, RED),
        (-6.55, 1.9, paint(Look::Metal, 142, 88, 56)),
    ] {
        drum(b, on(x, z), p);
    }
    for (x, z, n, yaw) in [(-6.6, 4.4, 5, 0.1), (-6.7, 6.1, 3, -0.15)] {
        b.at(on(x, z), yaw, |b| {
            for k in 0..n {
                let y = 0.14 * k as f32;
                for dx in [-0.5, 0.0, 0.5] {
                    b.stand([dx, y, 0.0], [0.09, 0.09, 1.0], PINE);
                }
                for j in 0..6 {
                    b.stand(
                        [0.0, y + 0.09, -0.44 + 0.176 * j as f32],
                        [1.15, 0.03, 0.12],
                        PINE,
                    );
                }
            }
        });
    }
    for (x, z, n) in [(7.0, 2.4, 4), (7.75, 2.7, 3), (7.3, 3.25, 2)] {
        let g = on(x, z);
        for k in 0..n {
            b.tire(
                [g[0], g[1] + 0.2 * k as f32, g[2]],
                0.36,
                0.19,
                RUBBER,
                DARK,
            );
        }
    }
    // The heap: a low cone Rover can try.
    let g = on(-9.0, -14.2);
    let mut points = Vec::new();
    for ring in 0..4 {
        let t = ring as f32 / 3.0;
        for k in 0..11 {
            let a = k as f32 / 11.0 * 2.0 * PI + 0.3 * ring as f32;
            let r = 1.9 * (1.0 - t).powf(0.8) * (1.0 + 0.1 * (3.0 * a + ring as f32).sin()) + 0.12;
            points.push([
                g[0] + r * a.cos(),
                g[1] - 0.1 + 0.95 * t,
                g[2] + r * a.sin(),
            ]);
        }
    }
    b.hull(&points, paint(Look::Gravel, 146, 138, 126));
    // Cinder blocks left over from the walls, and boulders dragged clear.
    b.at(on(7.2, 6.5), 0.1, |b| {
        for row in 0..3 {
            for k in 0..(5 - row) {
                b.stand(
                    [0.42 * k as f32 + 0.21 * row as f32, 0.205 * row as f32, 0.0],
                    [0.4, 0.2, 0.2],
                    paint(Look::Concrete, 162, 158, 150),
                );
            }
        }
    });
    for (seed, x, z, r) in [
        (11u64, -14.6, 6.0, 0.8),
        (12, -13.6, 7.3, 0.5),
        (13, 13.6, -12.5, 1.0),
        (14, 12.6, -14.0, 0.55),
        (15, 0.6, -18.6, 0.42),
    ] {
        let [gx, gy, gz] = on(x, z);
        let pts: Vec<V> = crate::pad::rock_points(seed, [r, 0.6 * r, 0.85 * r])
            .into_iter()
            .map(|p: Vector| [gx + p.x, gy + 0.35 * r + p.y, gz + p.z])
            .collect();
        b.hull(&pts, paint(Look::Rock, 128, 120, 110));
    }
    // A cone slalom down the middle: something to drive.
    for k in 0..5 {
        let z = -8.0 - 1.9 * k as f32;
        b.at(on(1.6 + 0.5 * k as f32, z), 0.3 * k as f32, shop::cone);
    }
    // Planks laid over blocks: a low teeter of a bridge.
    b.at(on(-3.4, -13.4), FRAC_PI_2 + 0.25, |b| {
        for z in [-0.75, 0.75] {
            b.stand(
                [0.0, -0.05, z],
                [1.5, 0.25, 0.2],
                paint(Look::Concrete, 162, 158, 150),
            );
        }
        b.slab([0.0, 0.225, 0.0], [1.4, 0.05, 1.8], PINE);
        b.beam([0.0, 0.0, -2.1], [0.0, 0.225, -0.85], 1.4, 0.05, PINE);
        b.beam([0.0, 0.225, 0.85], [0.0, 0.0, 2.1], 1.4, 0.05, PINE);
    });
}

fn lamp_post(b: &mut Builder, [x, y, z]: V) {
    b.round(
        [x, y - 0.1, z],
        0.16,
        0.16,
        0.3,
        paint(Look::Concrete, 162, 158, 150),
    );
    b.rod([x, y, z], [x, y + 4.2, z], 0.05, DARK);
    b.rod([x, y + 4.15, z], [x + 0.7, y + 4.3, z], 0.03, DARK);
    b.slab([x + 0.8, y + 4.28, z], [0.42, 0.07, 0.2], DARK);
    b.slab([x + 0.82, y + 4.24, z], [0.32, 0.02, 0.15], COOL);
}
