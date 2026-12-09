//! The people of the pavilion: a dozen walkers going about on looped ways
//! (out to the pad and round the shuttle, round the atrium, along the
//! concourse, along the river), and a few pairs who stand and talk.
//!
//! They are seen, not met: nothing here has a collider, an arrow goes
//! through them, and none of them ever comes into a deck. What they do
//! notice is the player. A walker whose next metre would bring it nearer
//! than [`KEEP`] to the player stops until the way is clear, and the ones
//! behind it stop behind it. And they do not stand where the player has
//! to go: a walker goes into a doorway ([`DOORS`], [`OPENING`]) only when
//! it can get right through, backs out of one if the player steps in
//! front of it there, and no way of theirs goes by the hatch, the
//! sign-in spot or Deck 7's arch at all.
//!
//! Everything is a function of the time gone by and where the player has
//! stood: no randomness, the same run twice is the same crowd.

use glam::{Vec2, Vec3};

use crate::level;

/// How near the player's head (flat) a walker's next metre may bring it, m.
pub const KEEP: f32 = 0.9;
/// How far ahead a walker looks for the player, m.
pub const AHEAD: f32 = 1.0;
/// The least room a walker leaves behind the one ahead on the same way, m.
pub const GAP: f32 = 0.9;
/// How far a walk cycle (two steps) carries a walker, m.
pub const STRIDE: f32 = 1.5;
/// How fast a walker backs out of a doorway, m/s.
const BACK: f32 = 0.6;
/// How near a doorway's line the player may be for a walker to go in, m.
const DOORWAY_CLEAR: f32 = 1.3;
/// How far short of a doorway a walker waits to go in, m.
const SHY: f32 = 0.25;

/// A rectangle on the floor (x, z), corner to corner.
pub type Rect = (Vec2, Vec2);

/// Where nobody of the crowd ever is: the foot of the shuttle's ramp and
/// its hatch, the place before the sign-in desk, and before Deck 7's
/// arch.
pub const HATCH: Rect = (Vec2::new(2.9, -32.2), Vec2::new(5.1, -29.8));
pub const SIGN: Rect = (Vec2::new(2.6, -14.2), Vec2::new(5.4, -12.3));
pub const ARCH: Rect = (Vec2::new(3.65, -0.2), Vec2::new(5.2, 2.2));
/// The doorways walkers pass through and never stop in: the glass doors,
/// and the atrium's opening onto the concourse.
pub const DOORS: Rect = (Vec2::new(2.5, -22.6), Vec2::new(5.5, -20.4));
pub const OPENING: Rect = (Vec2::new(3.65, -6.4), Vec2::new(10.35, -4.6));

fn inside(r: Rect, p: Vec2) -> bool {
    p.x > r.0.x && p.x < r.1.x && p.y > r.0.y && p.y < r.1.y
}

/// What someone is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PersonKind {
    /// Walking somewhere (forward; or, with `stride` running backward, a
    /// step back out of a doorway).
    Walking,
    /// A walker stopped for the player or for the one ahead.
    Waiting,
    /// One of a pair, standing and talking.
    Talking,
}

/// One of the crowd, as drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Person {
    /// The feet.
    pub at: Vec3,
    /// The way they face (positive right from -Z, as everywhere).
    pub yaw: f32,
    /// Where they are in a walk cycle, 0 to 1; exactly 0 when standing.
    pub stride: f32,
    /// Which of the looks they have: a colour and a build, 0 to 11.
    pub look: u8,
    pub kind: PersonKind,
}

/// The ways the walkers go, each a closed loop of corners (x, z), and how
/// many walk it. Ways through a doorway keep to the right of it.
const WAYS: &[(&[[f32; 2]], usize)] = &[
    // In through the glass doors, round the atrium behind the desk, out
    // again, down the path and round the shuttle on the pad.
    (
        &[
            [3.0, -27.5],
            [3.0, -20.0],
            [1.0, -18.0],
            [-1.5, -14.5],
            [-1.5, -10.0],
            [0.0, -8.3],
            [4.5, -8.3],
            [6.1, -9.5],
            [6.1, -17.5],
            [5.0, -20.0],
            [5.0, -27.5],
            [6.5, -29.2],
            [8.4, -31.5],
            [8.4, -37.5],
            [6.5, -39.0],
            [1.5, -39.0],
            [-0.4, -37.5],
            [-0.4, -31.5],
            [1.5, -29.2],
        ],
        5,
    ),
    // Round the east of the atrium and down the concourse and back.
    (
        &[
            [7.2, -9.5],
            [7.2, 4.6],
            [8.0, 5.7],
            [8.8, 4.6],
            [8.8, -9.5],
            [10.4, -12.0],
            [10.4, -17.0],
            [9.0, -19.3],
            [7.6, -17.5],
            [7.3, -12.5],
        ],
        4,
    ),
    // Along the river, on the grass.
    (
        &[
            [11.8, -3.5],
            [11.8, 3.2],
            [13.6, 4.6],
            [16.0, 3.0],
            [16.6, -3.0],
            [16.6, -12.0],
            [16.2, -16.2],
            [14.2, -16.2],
            [13.6, -12.0],
            [13.0, -6.5],
        ],
        3,
    ),
];

/// The pairs who stand and talk: where each of the two stands (x, z).
const PAIRS: &[[[f32; 2]; 2]] = &[
    [[11.0, -7.6], [11.0, -6.7]],
    [[-2.9, -10.0], [-2.9, -9.1]],
    [[0.9, -24.6], [1.7, -25.0]],
];

/// A way as walked: its corners cut round, and how far along each point is.
#[derive(Clone, Debug)]
struct Way {
    points: Vec<Vec2>,
    along: Vec<f32>,
    length: f32,
    /// The stretches of it inside a doorway, from and to (m along).
    doorways: Vec<(f32, f32)>,
}

impl Way {
    fn new(corners: &[[f32; 2]]) -> Way {
        let mut points: Vec<Vec2> = corners.iter().map(|&[x, z]| Vec2::new(x, z)).collect();
        // Corners cut twice (Chaikin): no walker turns on the spot.
        for _ in 0..2 {
            let n = points.len();
            let mut cut = Vec::with_capacity(2 * n);
            for k in 0..n {
                let (a, b) = (points[k], points[(k + 1) % n]);
                cut.push(a.lerp(b, 0.25));
                cut.push(a.lerp(b, 0.75));
            }
            points = cut;
        }
        let mut along = vec![0.0];
        for k in 0..points.len() {
            let d = (points[(k + 1) % points.len()] - points[k]).length();
            along.push(along[k] + d);
        }
        let length = *along.last().expect("a way has corners");
        let mut way = Way {
            points,
            along,
            length,
            doorways: Vec::new(),
        };
        // Its doorways: it starts outside them all.
        let step = 0.05;
        let mut open: Option<f32> = None;
        let mut s = 0.0;
        while s < length {
            let p = way.at(s);
            let within = inside(DOORS, p) || inside(OPENING, p);
            match (within, open) {
                (true, None) => open = Some(s),
                (false, Some(from)) => {
                    way.doorways.push((from, s));
                    open = None;
                }
                _ => {}
            }
            s += step;
        }
        way
    }

    /// The point `s` along the way (round and round).
    fn at(&self, s: f32) -> Vec2 {
        let s = s.rem_euclid(self.length);
        let n = self.points.len();
        let k = self.along.partition_point(|&d| d <= s).clamp(1, n) - 1;
        let (a, b) = (self.points[k], self.points[(k + 1) % n]);
        let span = self.along[k + 1] - self.along[k];
        if span < 1e-9 {
            return a;
        }
        a.lerp(b, (s - self.along[k]) / span)
    }

    /// The doorway that `s` is in or that is next ahead of it: how far
    /// ahead it begins (negative inside it) and ends.
    fn doorway(&self, s: f32) -> Option<(f32, f32)> {
        let s = s.rem_euclid(self.length);
        self.doorways
            .iter()
            .map(|&(from, to)| {
                let to_end = (to - s).rem_euclid(self.length);
                (to_end - (to - from), to_end)
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }
}

#[derive(Clone, Copy, Debug)]
struct Walker {
    way: usize,
    /// How far along its way, m (it only grows, but for a step back).
    s: f32,
    speed: f32,
    look: u8,
    /// Its walk cycle, and how fast it went last step, m/s.
    phase: f32,
    v: f32,
}

/// The crowd.
#[derive(Clone, Debug)]
pub struct People {
    ways: Vec<Way>,
    walkers: Vec<Walker>,
    out: Vec<Person>,
}

impl Default for People {
    fn default() -> Self {
        Self::new()
    }
}

impl People {
    pub fn new() -> People {
        let ways: Vec<Way> = WAYS.iter().map(|(corners, _)| Way::new(corners)).collect();
        let mut walkers = Vec::new();
        for (w, &(_, count)) in WAYS.iter().enumerate() {
            let way = &ways[w];
            for k in 0..count {
                // Spread along the way, each a little off the even
                // spacing, and none starting in or at a doorway.
                let n = walkers.len();
                let mut s =
                    way.length * (k as f32 + 0.37 * ((n * 5) % 3) as f32 / 3.0) / count as f32;
                while way
                    .doorway(s)
                    .is_some_and(|(from, to)| from < 1.5 && to > -0.5)
                {
                    s += 0.5;
                }
                walkers.push(Walker {
                    way: w,
                    s,
                    speed: 1.1 + 0.07 * ((n * 3) % 5) as f32,
                    look: ((n * 5 + 2) % 12) as u8,
                    phase: 0.13 * n as f32,
                    v: 0.0,
                });
            }
        }
        let mut people = People {
            ways,
            walkers,
            out: Vec::new(),
        };
        people.step(0.0, None);
        people
    }

    /// Everyone, as they are now: the walkers, then the pairs.
    pub fn people(&self) -> &[Person] {
        &self.out
    }

    /// `dt` seconds go by, the player's head at `player` (x, z) if they
    /// are down among the crowd.
    pub fn step(&mut self, dt: f32, player: Option<Vec2>) {
        let before: Vec<f32> = self.walkers.iter().map(|w| w.s).collect();
        for i in 0..self.walkers.len() {
            let w = self.walkers[i];
            let way = &self.ways[w.way];
            // The one ahead on the same way, and the room left behind it.
            let room = (0..self.walkers.len())
                .filter(|&j| j != i && self.walkers[j].way == w.way)
                .map(|j| (before[j] - w.s).rem_euclid(way.length))
                .fold(f32::INFINITY, f32::min)
                - GAP;
            // The player in the next metre, and nearer there than here.
            let near = |s: f32| player.map_or(f32::INFINITY, |p| (way.at(s) - p).length());
            let now = near(w.s);
            let ahead = (1..=10)
                .map(|k| near(w.s + AHEAD * k as f32 / 10.0))
                .fold(f32::INFINITY, f32::min);
            let stopped = ahead < KEEP && ahead < now - 0.005;
            let doorway = way.doorway(w.s);
            let within = doorway.is_some_and(|(from, _)| from <= 0.0);
            let mut step = w.speed * dt;
            if let Some((from, to)) = doorway
                && !within
                && step > from - SHY
            {
                // At a doorway: in only if the way is clear right through
                // it and there is room to stand beyond.
                let mut clear = room + GAP > to + GAP + 0.3;
                let mut s = from - 0.3;
                while clear && s < to + 1.0 {
                    clear = near(w.s + s) > DOORWAY_CLEAR;
                    s += 0.1;
                }
                if !clear {
                    step = step.min((from - SHY).max(0.0));
                }
            }
            if stopped {
                step = 0.0;
                if let Some((from, _)) = doorway
                    && from < SHY
                {
                    // In a doorway, or on its line: a step back out of
                    // it, unless that is toward the player too.
                    let back = (BACK * dt).min(SHY - from).max(0.0);
                    if near(w.s - back) >= now - 1e-4 {
                        step = -back;
                    }
                }
            }
            // Never into the one ahead; pushed back if it steps back.
            if step > room {
                step = room.max(-BACK * dt).min(step);
            }
            let w = &mut self.walkers[i];
            w.s += step;
            w.v = if dt > 0.0 { step / dt } else { 0.0 };
            w.phase = (w.phase + step / STRIDE).rem_euclid(1.0);
        }
        self.out.clear();
        for w in &self.walkers {
            let way = &self.ways[w.way];
            let at = way.at(w.s);
            let d = way.at(w.s + 0.3) - way.at(w.s - 0.3);
            let moving = w.v.abs() > 0.05;
            self.out.push(Person {
                at: Vec3::new(at.x, level::floor_y(at.x, at.y), at.y),
                yaw: d.x.atan2(-d.y),
                stride: if moving { w.phase.max(1e-4) } else { 0.0 },
                look: w.look,
                kind: if moving {
                    PersonKind::Walking
                } else {
                    PersonKind::Waiting
                },
            });
        }
        for (k, pair) in PAIRS.iter().enumerate() {
            for side in 0..2 {
                let at = Vec2::from(pair[side]);
                let to = Vec2::from(pair[1 - side]) - at;
                self.out.push(Person {
                    at: Vec3::new(at.x, level::floor_y(at.x, at.y), at.y),
                    yaw: to.x.atan2(-to.y),
                    stride: 0.0,
                    look: ((k * 2 + side) * 7 % 12) as u8,
                    kind: PersonKind::Talking,
                });
            }
        }
    }

    /// How many of the crowd walk (they come first in [`People::people`]).
    pub fn walkers(&self) -> usize {
        self.walkers.len()
    }

    /// Which way walker `k` goes (an index into [`People::ways`]).
    pub fn way_of(&self, k: usize) -> usize {
        self.walkers[k].way
    }

    /// Every way's points (x, z), for tests of where they go.
    pub fn ways(&self) -> Vec<Vec<Vec2>> {
        self.ways.iter().map(|w| w.points.clone()).collect()
    }

    /// Where the pairs stand (x, z).
    pub fn pairs() -> Vec<Vec2> {
        PAIRS.iter().flatten().map(|&p| Vec2::from(p)).collect()
    }
}
