//! The workshop, its yard (milestone 2) and the forest it stands in
//! (milestone 3). The front shop opens onto the yard through a roll-up door
//! in its -Z wall; behind the shop, through a passage, is the lounge. The
//! building sits on a bench cut just under a ridge ([`land`]): the highway
//! is behind it, and in front the hillside falls away under redwoods
//! ([`forest`]).
//!
//! Everything is a [`Part`]: the simulation collides with the solid ones and
//! the clients draw them all ([`mesh`]), lit by light worked out ahead
//! ([`light`]).

pub mod building;
pub mod forest;
pub mod land;
pub mod light;
pub mod lounge;
pub mod mesh;
pub mod robots;
pub mod shop;
pub mod yard;

use rapier3d::prelude::{Pose, Rotation, Vector};

use crate::pad::Piece;
use crate::parts::{Builder, Look, Paint, Part, paint};

/// The building's inside: half its width (x), and its depth (z from 0, the
/// front wall's inner face, to the back).
pub const HALF_WIDTH: f32 = 5.0;
pub const DEPTH: f32 = 14.0;
/// The wall between the shop and the lounge: its middle, z.
pub const PARTITION: f32 = 9.0;
pub const WALL: f32 = 0.2;
/// The walls' height at the eaves, and how much higher the ridge is.
pub const EAVES: f32 = 3.2;
pub const RISE: f32 = 1.5;

/// The roll-up door's opening: its middle (x), width and height.
pub const DOOR_X: f32 = -1.4;
pub const DOOR_WIDTH: f32 = 3.2;
pub const DOOR_HEIGHT: f32 = 2.7;
/// How thick the curtain is, and its middle (z): just inside the wall.
pub const DOOR_THICK: f32 = 0.05;
pub const DOOR_Z: f32 = 0.06;

/// The passage to the lounge: its middle and width (x), and height.
pub const PASSAGE_X: f32 = 2.2;
pub const PASSAGE_WIDTH: f32 = 1.5;
pub const PASSAGE_HEIGHT: f32 = 2.2;

/// The yard's height below the slab, and how far the apron slopes down to it.
pub const YARD: f32 = -0.06;
pub const APRON: f32 = 1.4;
/// The fog: what is `d` m off shows through it by exp(-(FOG d)^2), thin
/// close by and closing in, so that past [`FOG_HIDES`] nothing does.
pub const FOG: f32 = 1.0 / 52.0;
pub const FOG_HIDES: f32 = 105.0;

/// Round the building and its pad, where the light in the air is kept
/// finely ([`light::probe`]): half its width (x), and z from and to.
pub const YARD_HALF: f32 = 16.0;
pub const YARD_Z: [f32; 2] = [-24.0, 18.0];

/// Rover's bay on the shop floor, facing the door.
pub const START: [f32; 2] = [DOOR_X, 5.4];

/// The floor's height at (x, z): the slab, the apron, or the yard.
pub fn floor(x: f32, z: f32) -> f32 {
    let out = HALF_WIDTH + WALL;
    if x.abs() <= out && (-WALL..=DEPTH + WALL).contains(&z) {
        return 0.0;
    }
    if (x - DOOR_X).abs() < 0.5 * DOOR_WIDTH + 0.4 && z < -WALL && z > -WALL - APRON {
        return YARD * (-WALL - z) / APRON;
    }
    land::height(x, z)
}

// The colours used all over.
pub const BLOCK: Paint = paint(Look::Block, 176, 172, 162);
pub const BLOCK_IN: Paint = paint(Look::Block, 206, 202, 190);
pub const TIN: Paint = paint(Look::Tin, 150, 158, 162);
pub const TIN_RUST: Paint = paint(Look::Tin, 146, 96, 66);
pub const PINE: Paint = paint(Look::Timber, 196, 154, 102);
pub const OAK: Paint = paint(Look::Timber, 138, 94, 58);
pub const WALNUT: Paint = paint(Look::Timber, 92, 60, 40);
pub const PLY: Paint = paint(Look::Timber, 208, 172, 122);
pub const BOARDS: Paint = paint(Look::Wood, 168, 118, 74);
pub const STEEL: Paint = paint(Look::Metal, 158, 163, 168);
pub const DARK: Paint = paint(Look::Metal, 46, 49, 53);
pub const BLACK: Paint = paint(Look::Plain, 24, 25, 27);
pub const RUBBER: Paint = paint(Look::Plain, 27, 27, 28);
pub const RED: Paint = paint(Look::Metal, 178, 38, 32);
pub const ORANGE: Paint = paint(Look::Metal, 236, 138, 32);
pub const YELLOW: Paint = paint(Look::Plain, 236, 190, 44);
pub const BLUE: Paint = paint(Look::Metal, 44, 92, 150);
pub const TEAL: Paint = paint(Look::Metal, 38, 124, 122);
pub const GREEN: Paint = paint(Look::Plain, 74, 116, 62);
pub const WHITE: Paint = paint(Look::Plain, 232, 230, 222);
pub const COPPER: Paint = paint(Look::Metal, 190, 112, 66);
pub const WARM: Paint = paint(Look::Glow, 255, 196, 112);
pub const COOL: Paint = paint(Look::Glow, 255, 244, 222);
pub const SCREEN: Paint = paint(Look::Glow, 40, 92, 104);

/// Every part of the level whose light is baked: all but the trees and
/// ferns ([`forest::flora`]).
pub fn parts() -> &'static [Part] {
    static PARTS: std::sync::OnceLock<Vec<Part>> = std::sync::OnceLock::new();
    PARTS.get_or_init(|| {
        let mut b = Builder::default();
        let l = land::get();
        b.field(
            [
                0.5 * (land::X[0] + land::X[1]),
                0.0,
                0.5 * (land::Z[0] + land::Z[1]),
            ],
            [land::NX, land::NZ],
            [land::X[1] - land::X[0], land::Z[1] - land::Z[0]],
            l.heights.clone(),
            l.paints.clone(),
            land::DUFF,
        );
        building::build(&mut b);
        shop::build(&mut b);
        lounge::build(&mut b);
        yard::build(&mut b);
        forest::build(&mut b);
        b.parts
    })
}

/// The solid ones, as the simulation takes them, and what keeps Rover on
/// the map: nothing to see, along its edges and the highway's near side.
pub fn pieces() -> Vec<Piece> {
    let ([x0, x1], [z0, z1]) = (land::EDGE_X, land::EDGE_Z);
    let wall = |x: f32, z: f32, hx: f32, hz: f32| Piece {
        collider: rapier3d::prelude::ColliderBuilder::cuboid(hx, 30.0, hz)
            .translation(Vector::new(x, 0.0, z)),
        surface: crate::pad::Surface::Wood,
    };
    let (mx, mz) = (0.5 * (x0 + x1), 0.5 * (z0 + z1));
    let (hx, hz) = (0.5 * (x1 - x0) + 1.0, 0.5 * (z1 - z0) + 1.0);
    parts()
        .iter()
        .chain(forest::flora())
        .filter(|p| p.solid)
        .map(|p| Piece {
            collider: p.collider(),
            surface: p.paint.look.surface(),
        })
        .chain([
            wall(x0 - 0.5, mz, 0.5, hz),
            wall(x1 + 0.5, mz, 0.5, hz),
            wall(mx, z0 - 0.5, hx, 0.5),
            wall(mx, z1 + 0.5, hx, 0.5),
        ])
        .collect()
}

/// Where the door's curtain is (its middle) when it is `lift` m up.
pub fn door_pose(lift: f32) -> Pose {
    Pose::from_parts(
        Vector::new(DOOR_X, 0.5 * DOOR_HEIGHT + lift, DOOR_Z),
        Rotation::IDENTITY,
    )
}

/// Capital letters five wide and seven high, for signs: one bit a cell.
fn glyph(c: char) -> [u8; 7] {
    match c {
        'A' => [14, 17, 17, 31, 17, 17, 17],
        'B' => [30, 17, 17, 30, 17, 17, 30],
        'C' => [14, 17, 16, 16, 16, 17, 14],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'E' => [31, 16, 16, 30, 16, 16, 31],
        'F' => [31, 16, 16, 30, 16, 16, 16],
        'G' => [14, 17, 16, 23, 17, 17, 14],
        'H' => [17, 17, 17, 31, 17, 17, 17],
        'I' => [14, 4, 4, 4, 4, 4, 14],
        'K' => [17, 18, 20, 24, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'N' => [17, 25, 21, 19, 17, 17, 17],
        'O' => [14, 17, 17, 17, 17, 17, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'V' => [17, 17, 17, 17, 17, 10, 4],
        'W' => [17, 17, 17, 21, 21, 27, 17],
        'Y' => [17, 17, 10, 4, 4, 4, 4],
        _ => [0; 7],
    }
}

/// Words in raised letters `h` high, centred at the frame's origin and read
/// from its +Z side.
pub fn letters(b: &mut Builder, text: &str, h: f32, p: Paint) {
    let px = h / 7.0;
    let width = text.chars().count() as f32 * 6.0 * px - px;
    for (i, c) in text.chars().enumerate() {
        for (row, bits) in glyph(c).into_iter().enumerate() {
            // Each run of cells in a row is one bar.
            let mut x = 0;
            while x < 5 {
                let on = |x: usize| x < 5 && bits & (16 >> x) != 0;
                if !on(x) {
                    x += 1;
                    continue;
                }
                let from = x;
                while on(x) {
                    x += 1;
                }
                let n = (x - from) as f32;
                b.decal(
                    [
                        -0.5 * width + (i as f32 * 6.0 + from as f32 + 0.5 * n) * px,
                        (3.0 - row as f32) * px,
                        0.0,
                    ],
                    [n * px, px, 0.025],
                    p,
                );
            }
        }
    }
}
