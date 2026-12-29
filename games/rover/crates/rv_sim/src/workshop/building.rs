//! The shell: slab, cinder-block walls, tin roof on wooden trusses, windows
//! and the sign. The roll-up door's curtain is the simulation's own body
//! (`crate::sim`), drawn from [`curtain`].

use super::*;
use rapier3d::math::Rotation;

/// Windows in the side walls: (z from, z to, y from, y to), and which side.
const WINDOWS: [(f32, [f32; 4]); 5] = [
    (-1.0, [1.6, 3.4, 1.25, 2.45]),
    (-1.0, [5.2, 7.0, 1.25, 2.45]),
    (1.0, [2.4, 4.2, 1.45, 2.45]),
    (-1.0, [10.6, 12.2, 1.1, 2.2]),
    (1.0, [11.0, 12.4, 1.1, 2.2]),
];

/// The person door in the front wall: its middle (x) and width.
const PERSON: [f32; 2] = [3.1, 1.0];

pub fn build(b: &mut Builder) {
    let out = HALF_WIDTH + WALL;
    // The slab, a finger proud of the yard, and the apron down from the door.
    let floor = paint(Look::Slab, 158, 156, 150);
    // In two: the lounge's half is under its boards, and needs no detail.
    for (z0, z1, cell) in [
        (-WALL, PARTITION + 0.1, 0.25),
        (PARTITION + 0.1, DEPTH + WALL, 2.0),
    ] {
        b.slab(
            [0.0, -0.25, 0.5 * (z0 + z1)],
            [2.0 * out, 0.5, z1 - z0],
            floor,
        )
        .cell = cell;
    }
    let (x0, x1) = (
        DOOR_X - 0.5 * DOOR_WIDTH - 0.4,
        DOOR_X + 0.5 * DOOR_WIDTH + 0.4,
    );
    let (z0, z1) = (-WALL, -WALL - APRON);
    b.hull(
        &[
            [x0, 0.0, z0],
            [x1, 0.0, z0],
            [x0, YARD - 0.005, z1],
            [x1, YARD - 0.005, z1],
            [x0, -0.4, z0],
            [x1, -0.4, z0],
            [x0, -0.4, z1],
            [x1, -0.4, z1],
        ],
        paint(Look::Concrete, 150, 148, 142),
    )
    .cell = 0.35;

    // Front: the roll-up door and the person door.
    let door = [
        DOOR_X - 0.5 * DOOR_WIDTH,
        DOOR_X + 0.5 * DOOR_WIDTH,
        0.0,
        DOOR_HEIGHT,
    ];
    let person = [
        PERSON[0] - 0.5 * PERSON[1],
        PERSON[0] + 0.5 * PERSON[1],
        0.0,
        2.1,
    ];
    // Outer and inner leaves: weathered outside, painted inside.
    let leaves = |b: &mut Builder, xs: [f32; 2], z: f32, open: &[[f32; 4]], inner: f32| {
        b.wall(xs, z - 0.25 * inner * WALL, EAVES, 0.5 * WALL, open, BLOCK);
        b.wall(
            xs,
            z + 0.25 * inner * WALL,
            EAVES,
            0.5 * WALL,
            open,
            BLOCK_IN,
        );
    };
    leaves(b, [-out, out], -0.5 * WALL, &[door, person], 1.0);
    leaves(b, [-out, out], DEPTH + 0.5 * WALL, &[], -1.0);
    for side in [-1.0f32, 1.0] {
        let open: Vec<[f32; 4]> = WINDOWS
            .iter()
            .filter(|w| w.0 == side)
            // The wall's own X runs along -Z or +Z by its side.
            .map(|w| {
                let (a, c) = (w.1[0], w.1[1]);
                if side < 0.0 {
                    [-c, -a, w.1[2], w.1[3]]
                } else {
                    [a, c, w.1[2], w.1[3]]
                }
            })
            .collect();
        let xs = if side < 0.0 {
            [-DEPTH, 0.0]
        } else {
            [0.0, DEPTH]
        };
        // Turned so its +Z looks inward.
        let yaw = -side * std::f32::consts::FRAC_PI_2;
        b.at([side * (HALF_WIDTH + 0.5 * WALL), 0.0, 0.0], yaw, |b| {
            leaves(b, xs, 0.0, &open, 1.0);
            for o in &open {
                window(b, *o);
            }
        });
    }
    // The partition, its passage cased in oak.
    let gap = [
        PASSAGE_X - 0.5 * PASSAGE_WIDTH,
        PASSAGE_X + 0.5 * PASSAGE_WIDTH,
        0.0,
        PASSAGE_HEIGHT,
    ];
    b.wall(
        [-HALF_WIDTH, HALF_WIDTH],
        PARTITION - 0.05,
        EAVES,
        0.1,
        &[gap],
        BLOCK_IN,
    );
    // The lounge's side is plaster, a deep warm green.
    b.wall(
        [-HALF_WIDTH, HALF_WIDTH],
        PARTITION + 0.05,
        EAVES,
        0.1,
        &[gap],
        paint(Look::Plain, 112, 130, 106),
    );
    for x in [gap[0] + 0.035, gap[1] - 0.035] {
        b.stand(
            [x, 0.0, PARTITION],
            [0.08, PASSAGE_HEIGHT + 0.08, 0.26],
            OAK,
        );
    }
    b.slab(
        [PASSAGE_X, PASSAGE_HEIGHT - 0.035, PARTITION],
        [PASSAGE_WIDTH, 0.08, 0.26],
        OAK,
    );

    // The gables, front and back and over the partition.
    for (z, t) in [(-WALL, WALL), (DEPTH, WALL), (PARTITION - 0.05, 0.1)] {
        let top = EAVES + RISE;
        b.hull(
            &[
                [-out, EAVES, z],
                [out, EAVES, z],
                [0.0, top, z],
                [-out, EAVES, z + t],
                [out, EAVES, z + t],
                [0.0, top, z + t],
            ],
            if z < 0.0 || z > 13.0 {
                TIN_RUST
            } else {
                BLOCK_IN
            },
        )
        .cell = 0.9;
    }

    // The roof: two sheets on trusses, over the walls all round.
    let slope = (RISE / out).atan();
    let over = 0.55;
    let len = out / slope.cos() + over;
    for side in [-1.0f32, 1.0] {
        let turn = Rotation::from_rotation_z(-side * slope);
        let mid = 0.5 * len;
        b.turned(
            [
                side * mid * slope.cos(),
                EAVES + RISE + 0.05 - mid * slope.sin(),
                0.5 * DEPTH - 0.1,
            ],
            [len, 0.04, DEPTH + 1.9],
            turn,
            TIN,
        );
        // The eave's gutter.
        let e = len * slope.cos();
        b.slab(
            [
                side * (e + 0.05),
                EAVES + RISE - len * slope.sin() + 0.02,
                0.5 * DEPTH - 0.1,
            ],
            [0.1, 0.09, DEPTH + 1.9],
            DARK,
        );
    }
    b.slab(
        [0.0, EAVES + RISE + 0.09, 0.5 * DEPTH - 0.1],
        [0.34, 0.03, DEPTH + 1.9],
        DARK,
    );
    for z in [1.5, 3.6, 5.7, 7.8] {
        let y = EAVES - 0.02;
        b.slab([0.0, y, z], [2.0 * HALF_WIDTH, 0.16, 0.08], PINE);
        for side in [-1.0f32, 1.0] {
            b.beam(
                [side * HALF_WIDTH, y + 0.08, z],
                [0.0, y + RISE - 0.1, z],
                0.08,
                0.12,
                PINE,
            );
            b.beam(
                [side * 2.3, y, z],
                [side * 1.2, y + 0.95, z],
                0.06,
                0.08,
                PINE,
            );
            b.beam(
                [side * 0.4, y, z],
                [side * 1.2, y + 0.95, z],
                0.06,
                0.08,
                PINE,
            );
        }
        b.slab([0.0, y + 0.72, z], [0.08, 1.36, 0.08], PINE);
    }
    // Purlins, under the sheets.
    for k in 1..4 {
        let t = k as f32 / 4.0;
        for side in [-1.0f32, 1.0] {
            b.slab(
                [side * t * HALF_WIDTH, EAVES + RISE * (1.0 - t) - 0.03, 4.5],
                [0.07, 0.07, 8.9],
                PINE,
            );
        }
    }

    // The door's drum and tracks.
    b.rod(
        [door[0] - 0.12, DOOR_HEIGHT + 0.24, 0.24],
        [door[1] + 0.12, DOOR_HEIGHT + 0.24, 0.24],
        0.2,
        STEEL,
    );
    for x in [door[0] - 0.15, door[1] + 0.15] {
        b.slab([x, DOOR_HEIGHT + 0.24, 0.24], [0.05, 0.5, 0.48], DARK);
    }
    for x in [door[0] - 0.03, door[1] + 0.03] {
        b.stand([x, 0.0, DOOR_Z], [0.09, DOOR_HEIGHT, 0.12], DARK);
    }
    // Hazard stripes on the jambs, outside.
    for x in [door[0] - 0.09, door[1] + 0.09] {
        for k in 0..6 {
            let p = if k % 2 == 0 { YELLOW } else { BLACK };
            b.decal(
                [x, 0.1 + 0.2 * k as f32, -WALL - 0.004],
                [0.14, 0.2, 0.01],
                p,
            );
        }
    }

    // The person door, shut, with a small window and a step.
    b.stand([PERSON[0], 0.0, -0.1], [PERSON[1], 2.1, 0.05], TEAL);
    b.slab([PERSON[0], 1.6, -0.1], [0.4, 0.5, 0.06], SCREEN);
    b.ball([PERSON[0] - 0.38, 1.0, -0.15], 0.032, COPPER);
    b.ball([PERSON[0] - 0.38, 1.0, -0.05], 0.032, COPPER);
    b.stand(
        [PERSON[0], YARD, -0.5],
        [1.2, 0.05, 0.6],
        paint(Look::Concrete, 150, 148, 142),
    );

    // The sign over the door, on a board, with its two lamps.
    b.at([DOOR_X, 3.2, -WALL - 0.05], std::f32::consts::PI, |b| {
        b.slab([0.0, 0.0, 0.0], [3.4, 0.54, 0.06], WALNUT);
        b.at([0.0, 0.0, 0.04], 0.0, |b| {
            letters(b, "ROVER WORKS", 0.34, WARM)
        });
    });
    for l in super::light::lamps() {
        if let super::light::Fixture::Barn = l.fixture {
            let [x, y, z] = l.at;
            b.rod([x, y + 0.32, -WALL], [x, y + 0.32, z], 0.018, DARK);
            b.round([x, y + 0.04, z], 0.17, 0.04, 0.2, TEAL);
            b.rod([x, y + 0.24, z], [x, y + 0.32, z], 0.018, DARK);
            b.ball([x, y + 0.06, z], 0.045, WARM);
        }
    }

    // Solar panels on the sunny slope, and a stove pipe from the lounge.
    b.within(
        [-2.7, EAVES + RISE + 0.12 - 2.7 * slope.tan(), 6.0],
        Rotation::from_rotation_z(slope),
        |b| {
            for k in 0..4 {
                let z = (k as f32 - 1.5) * 1.75;
                b.slab(
                    [0.0, 0.05, z],
                    [2.6, 0.04, 1.65],
                    paint(Look::Metal, 26, 38, 66),
                );
                b.slab([0.0, 0.055, z], [0.03, 0.04, 1.65], STEEL);
            }
        },
    );
    let [sx, _, sz] = lounge::STOVE;
    b.round([sx, 0.7, sz], 0.075, 0.075, 4.6, DARK);
    b.round([sx, 5.34, sz], 0.17, 0.02, 0.14, DARK);
}

/// A window's frame and bars, in its wall's frame.
fn window(b: &mut Builder, [x0, x1, y0, y1]: [f32; 4]) {
    let (mx, my) = (0.5 * (x0 + x1), 0.5 * (y0 + y1));
    let (w, h) = (x1 - x0, y1 - y0);
    b.slab([mx, y0 + 0.02, 0.03], [w + 0.12, 0.05, 0.3], PINE);
    b.slab([mx, y1 - 0.025, 0.0], [w, 0.05, 0.1], PINE);
    for x in [x0 + 0.025, x1 - 0.025, mx] {
        b.slab([x, my, 0.0], [0.05, h, 0.08], PINE);
    }
    b.slab([mx, my, 0.0], [w, 0.03, 0.05], PINE);
}

/// The door's curtain, closed: its slats, in the curtain's own frame (its
/// middle at the origin).
pub fn curtain() -> Vec<Part> {
    let mut b = Builder::default();
    let n = 27;
    let h = DOOR_HEIGHT / n as f32;
    for k in 0..n {
        let y = -0.5 * DOOR_HEIGHT + (k as f32 + 0.5) * h;
        let p = if k == 0 {
            DARK
        } else {
            paint(Look::Metal, 186, 188, 184)
        };
        // Each slat bellies out, so the light picks it out from the next.
        b.slab([0.0, y, 0.0], [DOOR_WIDTH, h, 0.6 * DOOR_THICK], p);
        b.slab([0.0, y, 0.0], [DOOR_WIDTH, 0.5 * h, DOOR_THICK], p);
    }
    b.parts
}
