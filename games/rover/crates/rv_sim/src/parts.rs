//! What a level is built from: simple solids, each with a paint. One list
//! is both the colliders and the picture, so what you see is what the wheels
//! touch; only what no wheel could reach or feel (high up, thumb-sized, or a
//! painted line) is picture alone.

use rapier3d::prelude::*;

use crate::pad::Surface;

/// How a surface is drawn: the clients' shaders pick its detail by this
/// (the numbers are theirs too).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Look {
    /// Its colour, lit.
    Plain = 0,
    Concrete = 1,
    Dirt = 2,
    Wood = 3,
    Rock = 4,
    /// The land past the edge.
    Grass = 5,
    /// Lit from within (lamps).
    Glow = 6,
    /// Cinder blocks, 40 by 20 cm.
    Block = 7,
    /// Corrugated tin.
    Tin = 8,
    /// Decomposed granite with gravel in it.
    Gravel = 9,
    /// Smooth metal.
    Metal = 10,
    /// Woven: a rug, a couch.
    Fabric = 11,
    /// A trowelled slab with a joint every 3 m.
    Slab = 12,
    /// One piece of wood: grain, no planks.
    Timber = 13,
    /// The forest's floor: needles, leaves and twigs.
    Duff = 14,
    /// A redwood's bark: deep furrows up and down.
    Bark = 15,
    /// Foliage seen from afar: sprays of needles.
    Needles = 16,
    /// A road's blacktop.
    Asphalt = 17,
    /// A frond, or a leaf.
    Frond = 18,
}

impl Look {
    /// What a tire finds it to be.
    pub fn surface(self) -> Surface {
        match self {
            Look::Dirt | Look::Grass | Look::Duff | Look::Needles | Look::Frond => Surface::Dirt,
            Look::Wood | Look::Timber | Look::Bark => Surface::Wood,
            Look::Rock => Surface::Rock,
            Look::Gravel => Surface::Gravel,
            Look::Metal | Look::Tin => Surface::Metal,
            _ => Surface::Concrete,
        }
    }
}

/// A look and its colour (sRGB).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Paint {
    pub look: Look,
    pub color: [u8; 3],
}

pub const fn paint(look: Look, r: u8, g: u8, b: u8) -> Paint {
    Paint {
        look,
        color: [r, g, b],
    }
}

#[derive(Clone, Debug)]
pub enum Shape {
    /// Half-extents.
    Box([f32; 3]),
    /// About Y: the radii at the bottom and top, half the height.
    Round {
        bottom: f32,
        top: f32,
        half: f32,
    },
    Ball(f32),
    /// The convex hull of these.
    Hull(Vec<Vector>),
    /// Heights on a grid: `nx` by `nz` points over `size` (x, z), centred.
    /// `paints`, if any, is each point's own: the colours blend across a
    /// cell, which takes the look most of its corners have.
    Field {
        nx: usize,
        nz: usize,
        size: [f32; 2],
        heights: Vec<f32>,
        paints: Vec<Paint>,
    },
    /// Loose triangles: fronds (seen from `both` sides), a path's surface
    /// laid on the ground. Picture only.
    Sheet {
        tris: Vec<[Vector; 3]>,
        both: bool,
    },
}

#[derive(Clone, Debug)]
pub struct Part {
    pub shape: Shape,
    pub pose: Pose,
    pub paint: Paint,
    /// Whether it is a collider too.
    pub solid: bool,
    /// The longest triangle edge to draw it with, m: the light is baked at
    /// the corners.
    pub cell: f32,
    /// How many sides to draw a round with: 0 for as many as its size asks.
    pub sides: u8,
    /// A round drawn without its ends: a trunk, whose ends nobody sees.
    pub open: bool,
}

impl Part {
    /// Its collider, in the world.
    pub fn collider(&self) -> ColliderBuilder {
        match &self.shape {
            Shape::Box([x, y, z]) => ColliderBuilder::cuboid(*x, *y, *z),
            Shape::Round { bottom, top, half } if bottom == top => {
                ColliderBuilder::cylinder(*half, *bottom)
            }
            Shape::Round { bottom, top, half } => {
                let ring = |r: f32, y: f32| {
                    (0..16).map(move |k| {
                        let a = k as f32 / 16.0 * std::f32::consts::TAU;
                        Vector::new(r * a.cos(), y, r * a.sin())
                    })
                };
                let p: Vec<_> = ring(*bottom, -half).chain(ring(*top, *half)).collect();
                // A long thin one is past what the hull maker can do: a
                // cylinder round it will serve.
                ColliderBuilder::convex_hull(&p)
                    .unwrap_or_else(|| ColliderBuilder::cylinder(*half, bottom.max(*top)))
            }
            Shape::Ball(r) => ColliderBuilder::ball(*r),
            Shape::Hull(p) => ColliderBuilder::convex_hull(p).expect("a hull"),
            Shape::Sheet { tris: t, .. } => {
                let points = t.iter().flatten().copied().collect();
                let tris = (0..t.len() as u32)
                    .map(|k| [3 * k, 3 * k + 1, 3 * k + 2])
                    .collect();
                ColliderBuilder::trimesh(points, tris).expect("a sheet")
            }
            Shape::Field {
                nx,
                nz,
                size,
                heights,
                ..
            } => {
                let mut h = Array2::zeros(*nz, *nx);
                for iz in 0..*nz {
                    for ix in 0..*nx {
                        h[(iz, ix)] = heights[iz * nx + ix];
                    }
                }
                ColliderBuilder::heightfield(h, Vector::new(size[0], 1.0, size[1]))
            }
        }
        .position(self.pose)
    }
}

impl Part {
    /// Its lowest point's height and the half of its longest side, near
    /// enough to say whether a wheel could find it.
    fn reach(&self) -> (f32, f32) {
        let boxed = |h: Vector| {
            let r = self.pose.rotation;
            let w = (r * Vector::X).abs() * h.x
                + (r * Vector::Y).abs() * h.y
                + (r * Vector::Z).abs() * h.z;
            (self.pose.translation.y - w.y, w.max_element())
        };
        match &self.shape {
            Shape::Box([x, y, z]) => boxed(Vector::new(*x, *y, *z)),
            Shape::Round { bottom, top, half } => {
                let r = bottom.max(*top);
                boxed(Vector::new(r, *half, r))
            }
            Shape::Ball(r) => boxed(Vector::splat(*r)),
            Shape::Hull(points) => {
                let (mut lo, mut hi) = (Vector::splat(f32::MAX), Vector::splat(f32::MIN));
                for &q in points {
                    let w = self.pose.transform_point(q);
                    (lo, hi) = (lo.min(w), hi.max(w));
                }
                (lo.y, 0.5 * (hi - lo).max_element())
            }
            Shape::Field { .. } => (f32::MIN, f32::MAX),
            Shape::Sheet { .. } => (f32::MAX, 0.0),
        }
    }
}

/// Collects parts, in nested frames.
pub struct Builder {
    pub parts: Vec<Part>,
    frame: Pose,
}

pub type V = [f32; 3];

fn v(a: V) -> Vector {
    Vector::new(a[0], a[1], a[2])
}

impl Default for Builder {
    fn default() -> Self {
        Self {
            parts: Vec::new(),
            frame: Pose::from_parts(Vector::ZERO, Rotation::IDENTITY),
        }
    }
}

impl Builder {
    /// Builds `f`'s parts in a frame at `at`, turned `yaw` about Y (positive
    /// turns left, as the axes do).
    pub fn at(&mut self, at: V, yaw: f32, f: impl FnOnce(&mut Builder)) {
        self.within(at, Rotation::from_rotation_y(yaw), f);
    }

    /// The same, turned any way.
    pub fn within(&mut self, at: V, turn: Rotation, f: impl FnOnce(&mut Builder)) {
        let before = self.frame;
        self.frame = before * Pose::from_parts(v(at), turn);
        f(self);
        self.frame = before;
    }

    fn push(&mut self, shape: Shape, at: V, turn: Rotation, paint: Paint) -> &mut Part {
        let pose = self.frame * Pose::from_parts(v(at), turn);
        self.parts.push(Part {
            shape,
            pose,
            paint,
            solid: true,
            cell: 0.5,
            sides: 0,
            open: false,
        });
        let i = self.parts.len() - 1;
        // Rover's head is 0.7 m up, and it can climb onto things.
        let (low, size) = self.parts[i].reach();
        self.parts[i].solid = low < 1.9 && size > 0.035;
        &mut self.parts[i]
    }

    /// A box: its centre and its whole size.
    pub fn slab(&mut self, at: V, size: V, p: Paint) -> &mut Part {
        self.push(Shape::Box(size.map(|s| 0.5 * s)), at, Rotation::IDENTITY, p)
    }

    /// A box, turned.
    pub fn turned(&mut self, at: V, size: V, turn: Rotation, p: Paint) -> &mut Part {
        self.push(Shape::Box(size.map(|s| 0.5 * s)), at, turn, p)
    }

    /// A box standing on `at`.
    pub fn stand(&mut self, at: V, size: V, p: Paint) -> &mut Part {
        self.slab([at[0], at[1] + 0.5 * size[1], at[2]], size, p)
    }

    /// A line painted on a floor (or a poster on a wall): picture only.
    pub fn decal(&mut self, at: V, size: V, p: Paint) -> &mut Part {
        let part = self.slab(at, size, p);
        part.solid = false;
        part
    }

    /// An upright cylinder or cone standing on `at`.
    pub fn round(&mut self, at: V, bottom: f32, top: f32, height: f32, p: Paint) -> &mut Part {
        let half = 0.5 * height;
        self.push(
            Shape::Round { bottom, top, half },
            [at[0], at[1] + half, at[2]],
            Rotation::IDENTITY,
            p,
        )
    }

    /// A round bar from `a` to `b`.
    pub fn rod(&mut self, a: V, b: V, r: f32, p: Paint) -> &mut Part {
        let (a, b) = (v(a), v(b));
        let (d, mid) = (b - a, 0.5 * (a + b));
        self.push(
            Shape::Round {
                bottom: r,
                top: r,
                half: 0.5 * d.length(),
            },
            [mid.x, mid.y, mid.z],
            Rotation::from_rotation_arc(Vector::Y, d.normalize()),
            p,
        )
    }

    /// A square bar from `a` to `b`, `w` across and `h` deep, level sided.
    pub fn beam(&mut self, a: V, b: V, w: f32, h: f32, p: Paint) -> &mut Part {
        let (a, b) = (v(a), v(b));
        let (d, mid) = (b - a, 0.5 * (a + b));
        // Yaw then pitch, so its top faces up however it slopes.
        let flat = (d.x * d.x + d.z * d.z).sqrt();
        let turn =
            Rotation::from_rotation_y(d.x.atan2(d.z)) * Rotation::from_rotation_x(-d.y.atan2(flat));
        self.push(
            Shape::Box([0.5 * w, 0.5 * h, 0.5 * d.length()]),
            [mid.x, mid.y, mid.z],
            turn,
            p,
        )
    }

    pub fn ball(&mut self, at: V, r: f32, p: Paint) -> &mut Part {
        self.push(Shape::Ball(r), at, Rotation::IDENTITY, p)
    }

    pub fn hull(&mut self, points: &[V], p: Paint) -> &mut Part {
        let pts = points.iter().map(|&q| v(q)).collect();
        self.push(Shape::Hull(pts), [0.0; 3], Rotation::IDENTITY, p)
    }

    /// Ground: heights on a grid of `nx` by `nz` points, centred at `at`.
    pub fn field(
        &mut self,
        at: V,
        [nx, nz]: [usize; 2],
        size: [f32; 2],
        heights: Vec<f32>,
        paints: Vec<Paint>,
        p: Paint,
    ) {
        self.push(
            Shape::Field {
                nx,
                nz,
                size,
                heights,
                paints,
            },
            at,
            Rotation::IDENTITY,
            p,
        )
        .solid = true;
    }

    /// Loose triangles, in the frame: picture only.
    pub fn sheet(&mut self, tris: Vec<[V; 3]>, both: bool, p: Paint) -> &mut Part {
        let tris = tris.into_iter().map(|t| t.map(v)).collect();
        let part = self.push(Shape::Sheet { tris, both }, [0.0; 3], Rotation::IDENTITY, p);
        part.solid = false;
        part
    }

    /// A tire and its rim lying on its side at `at` (its bottom's middle).
    pub fn tire(&mut self, at: V, r: f32, w: f32, rubber: Paint, rim: Paint) {
        self.round(at, r, r, w, rubber);
        self.round(
            [at[0], at[1] + 0.002, at[2]],
            0.55 * r,
            0.55 * r,
            w + 0.006,
            rim,
        );
    }

    /// A wall `t` thick along the frame's X from `x0` to `x1` at `z`, `h`
    /// high, with openings (x from, x to, y from, y to).
    pub fn wall(
        &mut self,
        [x0, x1]: [f32; 2],
        z: f32,
        h: f32,
        t: f32,
        openings: &[[f32; 4]],
        p: Paint,
    ) {
        let mut cuts = vec![x0, x1];
        for o in openings {
            cuts.extend([o[0], o[1]]);
        }
        cuts.sort_by(f32::total_cmp);
        for w in cuts.windows(2) {
            let (a, b) = (w[0], w[1]);
            if b - a < 1e-4 {
                continue;
            }
            let mid = 0.5 * (a + b);
            let mut up = |y0: f32, y1: f32| {
                if y1 - y0 > 1e-4 {
                    let part = self.slab([mid, 0.5 * (y0 + y1), z], [b - a, y1 - y0, t], p);
                    part.cell = 0.4;
                }
            };
            match openings.iter().find(|o| mid > o[0] && mid < o[1]) {
                Some(o) => {
                    up(0.0, o[2]);
                    up(o[3], h);
                }
                None => up(0.0, h),
            }
        }
    }
}
