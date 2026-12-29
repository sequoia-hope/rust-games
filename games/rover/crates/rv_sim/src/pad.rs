//! The test pad (milestone 1): flat ground with a field of bumps, a ramp up
//! to a deck with a drop off its end, a flight of ledges, and a few rocks.
//! Everything here is fixed geometry; the renderer draws the same colliders
//! ([`crate::Sim::static_meshes`]), so what you see is what the wheels touch.

use rapier3d::prelude::*;

/// What a piece of the world is made of: its look, and its grip as a factor
/// on the tire's friction (rain will lower it, milestone 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Surface {
    Concrete,
    Dirt,
    Wood,
    Rock,
    /// Decomposed granite and gravel: the yard.
    Gravel,
    Metal,
}

impl Surface {
    pub fn grip(self) -> f32 {
        match self {
            Surface::Concrete => 1.0,
            Surface::Dirt => 0.8,
            Surface::Wood => 0.9,
            Surface::Rock => 1.05,
            Surface::Gravel => 0.85,
            Surface::Metal => 0.75,
        }
    }
}

/// Collision groups: the rover's parts collide with the world, not each other.
pub const ROVER: Group = Group::GROUP_1;
pub const WORLD: Group = Group::GROUP_2;

pub fn world_groups() -> InteractionGroups {
    InteractionGroups::new(WORLD, ROVER, InteractionTestMode::And)
}

/// Half the ground's side, m.
pub const GROUND_HALF: f32 = 40.0;

/// The wall's face: (x of its middle, z of the face facing +Z), and height.
pub const WALL: [f32; 2] = [-7.0, -12.0];
pub const WALL_HEIGHT: f32 = 1.5;

/// Where the rover starts, (x, z), facing -Z.
pub const START: [f32; 2] = [0.0, 6.0];

/// A tiny deterministic generator (splitmix64), for the rocks' shapes.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z >> 40) as f32 / (1u64 << 24) as f32
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next()
    }
}

/// A rock: a convex hull of points on a squashed, lumpy ellipsoid, sunk a
/// little into the ground. `half` is its size before lumps.
pub(crate) fn rock_points(seed: u64, half: [f32; 3]) -> Vec<Vector> {
    let mut rng = Rng(seed);
    let mut pts = Vec::new();
    let n = 28;
    for i in 0..n {
        // A Fibonacci sphere, jittered.
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / n as f32;
        let ring = (1.0 - y * y).sqrt();
        let a = i as f32 * 2.399_963 + rng.range(-0.3, 0.3);
        let lump = rng.range(0.8, 1.1);
        pts.push(Vector::new(
            a.cos() * ring * half[0] * lump,
            y * half[1] * lump,
            a.sin() * ring * half[2] * lump,
        ));
    }
    pts
}

/// One fixed piece: its collider and what it is made of.
pub struct Piece {
    pub collider: ColliderBuilder,
    pub surface: Surface,
}

fn piece(collider: ColliderBuilder, surface: Surface) -> Piece {
    Piece { collider, surface }
}

/// A box with its base centred at `at` (x, base y, z), turned `yaw` about Y.
fn block(half: [f32; 3], at: [f32; 3], yaw: f32, surface: Surface) -> Piece {
    piece(
        ColliderBuilder::cuboid(half[0], half[1], half[2])
            .translation(Vector::new(at[0], at[1] + half[1], at[2]))
            .rotation(Vector::new(0.0, yaw, 0.0)),
        surface,
    )
}

/// The test pad's pieces.
pub fn pieces() -> Vec<Piece> {
    let mut out = Vec::new();

    // The ground: a slab whose top is y = 0.
    out.push(piece(
        ColliderBuilder::cuboid(GROUND_HALF, 0.5, GROUND_HALF)
            .translation(Vector::new(0.0, -0.5, 0.0)),
        Surface::Concrete,
    ));

    // A field of smooth bumps (a height field) ahead and to the left of the
    // start: moguls up to 18 cm, flat at its edges so the wheels roll on.
    {
        let n = 33;
        let size = 8.0;
        let mut h = Array2::zeros(n, n);
        for iz in 0..n {
            for ix in 0..n {
                let u = ix as f32 / (n - 1) as f32;
                let v = iz as f32 / (n - 1) as f32;
                // Not below 0: sin(π) is a hair negative in f32, and a
                // negative's fractional power is NaN.
                let edge =
                    ((u * std::f32::consts::PI).sin() * (v * std::f32::consts::PI).sin()).max(0.0);
                let waves =
                    0.5 + 0.25 * (u * 17.0).sin() * (v * 13.0).cos() + 0.25 * ((u + v) * 9.0).sin();
                h[(iz, ix)] = 0.18 * edge.powf(0.7) * waves;
            }
        }
        out.push(piece(
            ColliderBuilder::heightfield(h, Vector::new(size, 1.0, size))
                .translation(Vector::new(-6.0, 0.0, -4.0)),
            Surface::Dirt,
        ));
    }

    // A ramp up to a wooden deck, 45 cm high, ending in a drop: drive up it,
    // over the deck, and off the far end (or turn around).
    {
        let (x, z0) = (5.0, -1.0);
        let (half_w, len, high) = (0.9, 3.2, 0.45);
        // The ramp: a wedge rising toward -Z.
        let w = [
            Vector::new(x - half_w, 0.0, z0),
            Vector::new(x + half_w, 0.0, z0),
            Vector::new(x - half_w, 0.0, z0 - len),
            Vector::new(x + half_w, 0.0, z0 - len),
            Vector::new(x - half_w, high, z0 - len),
            Vector::new(x + half_w, high, z0 - len),
        ];
        out.push(piece(
            ColliderBuilder::convex_hull(&w).expect("a wedge"),
            Surface::Wood,
        ));
        out.push(block(
            [half_w, 0.5 * high, 1.2],
            [x, 0.0, z0 - len - 1.2],
            0.0,
            Surface::Wood,
        ));
    }

    // Ledges: 8, 16, 24 and 32 cm steps side by side, to find out what
    // Rover can climb square-on.
    for (i, h) in [0.08f32, 0.16, 0.24, 0.32].into_iter().enumerate() {
        out.push(block(
            [0.7, 0.5 * h, 1.5],
            [-1.6 + 1.6 * i as f32, 0.0, -9.0],
            0.0,
            Surface::Concrete,
        ));
    }

    // A wall: concrete, 1.5 m high and square across the way, past the bump
    // field. The real Rover drives into a wall like this and climbs it,
    // front wheels on the face and rears pushing, until it flips over.
    out.push(block(
        [2.0, 0.5 * WALL_HEIGHT, 0.2],
        [WALL[0], 0.0, WALL[1] - 0.2],
        0.0,
        Surface::Concrete,
    ));

    // Rocks, to the right of the start: one to drive round, some to climb.
    let rocks: [(u64, [f32; 3], [f32; 3]); 6] = [
        (1, [0.55, 0.30, 0.45], [6.5, 0.0, 6.0]),
        (2, [0.35, 0.20, 0.40], [5.2, 0.0, 7.4]),
        (3, [0.80, 0.45, 0.70], [8.6, 0.0, 4.2]),
        (4, [0.25, 0.14, 0.30], [4.6, 0.0, 4.8]),
        (5, [0.45, 0.24, 0.55], [7.0, 0.0, 8.6]),
        (6, [1.20, 0.38, 0.90], [10.4, 0.0, 7.0]),
    ];
    for (seed, half, at) in rocks {
        let pts = rock_points(seed, half);
        let yaw = Rng(seed * 77).range(0.0, std::f32::consts::TAU);
        out.push(piece(
            ColliderBuilder::convex_hull(&pts)
                .expect("a rock")
                // Sunk a fifth of its height, so no wheel catches under it.
                .translation(Vector::new(at[0], at[1] + 0.6 * half[1], at[2]))
                .rotation(Vector::new(0.0, yaw, 0.0)),
            Surface::Rock,
        ));
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rocks_are_the_same_every_time() {
        assert_eq!(rock_points(3, [1.0; 3]), rock_points(3, [1.0; 3]));
        assert_ne!(rock_points(3, [1.0; 3]), rock_points(4, [1.0; 3]));
    }
}
