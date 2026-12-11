//! A tentacle where a hand was (Deck 5): the suit's manipulator arm, a
//! chain of beads solved as a soft body by position-based dynamics.
//!
//! From the elbow to the wrist it is the forearm, straight and held. At
//! the wrist it bends the way the hand bends, a little more than the hand
//! does; from there it runs on, the length of a hand and 18 inches more,
//! like a spring wire: stiff by the wrist, limp toward its blunt tip. It
//! falls, swings when the arm moves, and comes to rest when the arm is
//! still. It drags on what it lies on (wet and a little sticky).
//!
//! Nothing tracks the elbow: [`Arm::estimate`] guesses it from the hand
//! and the head, a shoulder below the eyes and a two-bone reach to the
//! wrist, leaned toward the line the hand's own forearm axis gives.
//!
//! The solver keeps a fixed small step whatever the frame rate, and its
//! bend constraint pushes the beads on either side of a bend as it pulls
//! the bend straight, so it never feeds energy into the chain: held
//! still, it is still.
//!
//! The hand frame is the playground's (`vp_sim::HandView::pose`): palm
//! down (-Y), fingers -Z, the forearm toward +Z.

use glam::{Quat, Vec3};
use vp_sim::Pose;

/// Elbow to wrist, m.
pub const FOREARM: f32 = 0.27;
/// Shoulder to elbow, m.
pub const UPPER_ARM: f32 = 0.30;
/// From the wrist to the tip, m: where the hand was, and 18 inches on.
pub const REACH: f32 = 0.62;
/// Its radius over the forearm: about a hand across.
pub const RADIUS: f32 = 0.043;
/// Its radius at the tip: blunt, not a point.
pub const TIP_RADIUS: f32 = 0.016;
/// The wrist in the hand frame, on the tentacle's axis (the watch sits
/// on top of it there, at `level::WRIST`).
pub const WRIST_IN_HAND: Vec3 = Vec3::new(0.0, -0.013, 0.10);
/// How much more than the hand the tentacle bends at the wrist.
const BEND_GAIN: f32 = 1.6;
/// Beads held along the forearm, from the elbow to the wrist.
pub const FOREARM_BEADS: usize = 4;
/// The first free bead; the one before it is held just past the wrist,
/// the way the hand points.
pub const ROOT: usize = FOREARM_BEADS + 1;
/// Free beads past the wrist.
pub const FREE: usize = 16;
/// All the beads.
pub const BEADS: usize = ROOT + FREE;
/// Space between beads past the wrist, m.
pub const LINK: f32 = REACH / (FREE + 1) as f32;
/// The suckers start about where the knuckles were.
pub const SUCKERS_FROM: usize = ROOT + 2;

const GRAVITY: f32 = 9.81;
/// The solver's step, s: fixed, so it acts the same at any frame rate.
pub const STEP: f32 = 1.0 / 480.0;
/// Passes of the links to a step.
const PASSES: usize = 2;
/// How much of its speed a bead keeps over a second in air.
const AIR_KEEP: f32 = 0.02;
/// How much a bead keeps of its speed along a surface it touches, a step:
/// wet, a little sticky.
const DRAG: f32 = 0.85;
/// How far the wrist may move in one frame before the tentacle is carried
/// along whole (a teleport), m.
const JUMP: f32 = 0.6;

/// How much of the way to straight each bend is pulled a step, at free
/// bead `k` from the wrist: a spring wire, firm at the wrist and limp at
/// the tip.
fn stiffness(k: usize) -> f32 {
    let u = k as f32 / (FREE - 1) as f32;
    1.0 * (1.0 - u).powf(0.7) + 0.05
}

/// The tentacle's radius at bead `i`.
pub fn radius(i: usize) -> f32 {
    if i < ROOT {
        return RADIUS;
    }
    let u = (i - ROOT + 1) as f32 / FREE as f32;
    RADIUS + (TIP_RADIUS - RADIUS) * u.powf(1.15)
}

/// An axis-aligned box the beads are kept out of: a floor, a wall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub center: Vec3,
    pub half: Vec3,
}

/// A ball the beads are kept out of: a rock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ball {
    pub center: Vec3,
    pub radius: f32,
}

/// What the tentacle is kept out of.
#[derive(Clone, Copy, Debug, Default)]
pub struct World<'a> {
    pub blocks: &'a [Block],
    pub balls: &'a [Ball],
}

/// Where the arm is: the forearm from elbow to wrist, and the way the
/// tentacle leaves the wrist.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arm {
    pub elbow: Vec3,
    pub wrist: Vec3,
    /// The way the tentacle runs on from the wrist, a unit vector.
    pub point: Vec3,
    /// The back of the forearm, square to it, a unit vector.
    pub up: Vec3,
}

impl Arm {
    /// The arm whose hand is at `hand`, the head at `head`; `right` for
    /// the right arm. The elbow is a guess: where a two-bone arm from a
    /// shoulder below the eyes would put it, swung halfway to where the
    /// hand's own forearm axis says.
    pub fn estimate(hand: Pose, head: Pose, right: bool) -> Arm {
        let s = if right { 1.0 } else { -1.0 };
        let fwd = {
            let f = head.rotation * Vec3::NEG_Z;
            Vec3::new(f.x, 0.0, f.z).normalize_or(Vec3::NEG_Z)
        };
        let side = fwd.cross(Vec3::Y);
        let shoulder = head.position + side * (0.19 * s) - Vec3::Y * 0.25 - fwd * 0.06;
        let wrist = hand.apply(WRIST_IN_HAND);
        // Two bones from the shoulder to the wrist, the elbow down and
        // out and a little back.
        let d = wrist - shoulder;
        let dir = d.normalize_or(Vec3::NEG_Y);
        let dist = d.length().clamp(0.08, UPPER_ARM + FOREARM - 0.002);
        let along = (UPPER_ARM * UPPER_ARM - FOREARM * FOREARM + dist * dist) / (2.0 * dist);
        let high = (UPPER_ARM * UPPER_ARM - along * along).max(0.0).sqrt();
        let pole = side * (0.4 * s) - Vec3::Y - fwd * 0.3;
        let off = (pole - dir * pole.dot(dir)).normalize_or(Vec3::NEG_Y);
        let ik_elbow = shoulder + dir * along + off * high;
        let by_body = (ik_elbow - wrist).normalize_or(hand.rotation * Vec3::Z);
        let by_hand = hand.rotation * Vec3::Z;
        let back = (by_body + by_hand).normalize_or(by_body);
        let elbow = wrist + back * FOREARM;
        // The bend at the wrist, made more of.
        let fingers = hand.rotation * Vec3::NEG_Z;
        let (axis, angle) = Quat::from_rotation_arc(-back, fingers).to_axis_angle();
        let point = if angle > 1e-4 && axis.is_finite() {
            Quat::from_axis_angle(axis, (angle * BEND_GAIN).min(1.9)) * -back
        } else {
            fingers
        };
        let up = {
            let u = hand.rotation * Vec3::Y;
            (u - back * u.dot(back)).normalize_or(back.any_orthonormal_vector())
        };
        Arm {
            elbow,
            wrist,
            point: point.normalize_or(fingers),
            up,
        }
    }

    /// Held bead `i` (below [`ROOT`]).
    pub fn bead(&self, i: usize) -> Vec3 {
        if i < FOREARM_BEADS {
            let u = i as f32 / (FOREARM_BEADS - 1) as f32;
            self.elbow.lerp(self.wrist, u)
        } else {
            self.wrist + self.point * LINK
        }
    }

    /// A frame at the wrist on the forearm's axis: -Z toward the hand,
    /// +Y the back of the forearm. The watch is worn here.
    pub fn wrist_frame(&self) -> Pose {
        let back = (self.elbow - self.wrist).normalize_or(Vec3::Z);
        let up = (self.up - back * self.up.dot(back)).normalize_or(back.any_orthonormal_vector());
        let x = up.cross(back);
        let rotation = Quat::from_mat3(&glam::Mat3::from_cols(x, up, back)).normalize();
        Pose::new(self.wrist, rotation)
    }

    fn shifted(&self, by: Vec3) -> Arm {
        Arm {
            elbow: self.elbow + by,
            wrist: self.wrist + by,
            ..*self
        }
    }

    fn lerp(&self, to: &Arm, u: f32) -> Arm {
        Arm {
            elbow: self.elbow.lerp(to.elbow, u),
            wrist: self.wrist.lerp(to.wrist, u),
            point: self.point.lerp(to.point, u).normalize_or(to.point),
            up: self.up.lerp(to.up, u).normalize_or(to.up),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tentacle {
    /// The beads, from the elbow to the tip, in the world.
    pub at: [Vec3; BEADS],
    /// The beads as the solver has them, from `origin`, and where they
    /// were a step ago. Deck 5 is a kilometre out, where an f32 is good
    /// to a twentieth of a millimetre; gravity moves a bead less than
    /// that in a step, and the rounding would set the tentacle shivering.
    local: [Vec3; BEADS],
    was: [Vec3; BEADS],
    origin: Vec3,
    /// The arm it last hung from.
    arm: Arm,
    /// Time not yet stepped, s.
    spare: f32,
    /// A load hung on a bead (a rock in its suckers): which, and its mass
    /// against a bead's at the wrist.
    load: Option<(usize, f32)>,
}

impl Tentacle {
    /// Running straight on from the wrist, still.
    pub fn new(arm: Arm) -> Tentacle {
        let mut at = [Vec3::ZERO; BEADS];
        for (i, a) in at.iter_mut().enumerate() {
            *a = if i < ROOT {
                arm.bead(i)
            } else {
                arm.wrist + arm.point * LINK * (i - FOREARM_BEADS) as f32
            };
        }
        let origin = arm.wrist;
        let local = at.map(|a| a - origin);
        Tentacle {
            at,
            local,
            was: local,
            origin,
            arm,
            spare: 0.0,
            load: None,
        }
    }

    /// The tip: the last bead's middle.
    pub fn tip(&self) -> Vec3 {
        self.at[BEADS - 1]
    }

    /// The arm it hangs from.
    pub fn arm(&self) -> Arm {
        self.arm
    }

    /// Bead `i`'s speed, m/s.
    pub fn speed(&self, i: usize) -> Vec3 {
        (self.local[i] - self.was[i]) / STEP
    }

    /// Hangs `mass` (against a bead's at the wrist) on bead `i`, or takes
    /// the load off.
    pub fn set_load(&mut self, load: Option<(usize, f32)>) {
        self.load = load.filter(|(i, m)| (ROOT..BEADS).contains(i) && *m > 0.0);
    }

    /// Carries the tentacle with the player, moved by `delta` (a snap
    /// turn or a teleport, in the world): its shape and its swing go
    /// along as they are, so a turn of the body is not a fling.
    pub fn carry(&mut self, delta: Pose) {
        let r = delta.rotation;
        for i in 0..BEADS {
            // From the origin, a move is only its turn.
            self.local[i] = r * self.local[i];
            self.was[i] = r * self.was[i];
            self.at[i] = delta.apply(self.at[i]);
        }
        self.origin = delta.apply(self.origin);
        self.arm = Arm {
            elbow: delta.apply(self.arm.elbow),
            wrist: delta.apply(self.arm.wrist),
            point: r * self.arm.point,
            up: r * self.arm.up,
        };
    }

    /// Gives bead `i` a speed of `v` m/s (a knock).
    pub fn knock(&mut self, i: usize, v: Vec3) {
        if i >= ROOT {
            self.was[i] = self.local[i] - v * STEP;
        }
    }

    /// The sucker-side bead touching a ball at `center` of `radius`, if
    /// one is within `slack` of it: the nearest.
    pub fn touching(&self, center: Vec3, radius_: f32, slack: f32) -> Option<usize> {
        (SUCKERS_FROM - 1..BEADS)
            .map(|i| (i, self.at[i].distance(center) - radius_ - radius(i)))
            .filter(|(_, gap)| *gap < slack)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// A frame of `dt` seconds with the arm at `arm`, kept out of
    /// `world` and of `other`'s beads (the other arm's tentacle).
    pub fn step(&mut self, dt: f32, arm: Arm, world: World, other: Option<&Tentacle>) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        // A teleport carries the whole tentacle along, as it carries
        // the arm.
        if (arm.wrist - self.arm.wrist).length() > JUMP {
            let carry = arm.wrist_frame().then(self.arm.wrist_frame().inverse());
            let origin = arm.wrist;
            for i in 0..BEADS {
                self.local[i] = carry.apply(self.local[i] + self.origin) - origin;
                self.was[i] = carry.apply(self.was[i] + self.origin) - origin;
            }
            self.origin = origin;
            self.arm = arm;
        }
        self.spare = (self.spare + dt.min(0.1)).min(0.1);
        let steps = (self.spare / STEP) as usize;
        self.spare -= steps as f32 * STEP;
        // The world as the solver sees it: from the origin.
        let o = self.origin;
        let blocks: Vec<Block> = world
            .blocks
            .iter()
            .map(|b| Block {
                center: b.center - o,
                ..*b
            })
            .collect();
        let balls: Vec<Ball> = world
            .balls
            .iter()
            .map(|b| Ball {
                center: b.center - o,
                ..*b
            })
            .collect();
        let others = other.map(|t| t.at.map(|p| p - o));
        let near = World {
            blocks: &blocks,
            balls: &balls,
        };
        let from = self.arm.shifted(-o);
        let to = arm.shifted(-o);
        for s in 1..=steps {
            let now = from.lerp(&to, s as f32 / steps as f32);
            self.substep(&now, near, others.as_ref());
        }
        if steps > 0 {
            self.arm = arm;
        }
        self.at = self.local.map(|p| p + o);
        // Nothing ever comes out of a solver like this as NaN, but if it
        // did, the tentacle would be lost from sight for good.
        if self.local.iter().any(|a| !a.is_finite()) {
            *self = Tentacle::new(arm);
        }
    }

    fn weight(&self, i: usize) -> f32 {
        if i < ROOT {
            return 0.0;
        }
        let r = radius(i) / RADIUS;
        let mut m = (r * r).max(0.25);
        if let Some((b, extra)) = self.load
            && b == i
        {
            m += extra;
        }
        1.0 / m
    }

    fn substep(&mut self, arm: &Arm, world: World, other: Option<&[Vec3; BEADS]>) {
        let keep = AIR_KEEP.powf(STEP);
        for i in 0..ROOT {
            self.was[i] = self.local[i];
            self.local[i] = arm.bead(i);
        }
        for i in ROOT..BEADS {
            let v = (self.local[i] - self.was[i]) * keep;
            self.was[i] = self.local[i];
            self.local[i] += v + Vec3::NEG_Y * GRAVITY * STEP * STEP;
        }
        let w: [f32; BEADS] = std::array::from_fn(|i| self.weight(i));
        for _ in 0..PASSES {
            // The bends: each three beads drawn toward a straight line, the
            // middle one one way and its neighbours the other, so the pull
            // is balanced.
            for i in ROOT - 1..BEADS - 1 {
                let (a, b, c) = (i - 1, i, i + 1);
                let bend = self.local[a] - 2.0 * self.local[b] + self.local[c];
                let sum = w[a] + 4.0 * w[b] + w[c];
                if sum <= 0.0 {
                    continue;
                }
                let fix = bend * (stiffness(c - ROOT) / sum);
                self.local[a] -= fix * w[a];
                self.local[b] += fix * (2.0 * w[b]);
                self.local[c] -= fix * w[c];
            }
            // The links, held to their lengths.
            for i in ROOT..BEADS {
                self.link(i, &w);
            }
            for i in (ROOT..BEADS).rev() {
                self.link(i, &w);
            }
        }
        self.collide(world, other);
        // What stretch is left, from the root on: a flesh that never
        // pulls out like taffy.
        for i in ROOT..BEADS {
            let d = self.local[i] - self.local[i - 1];
            let len = d.length();
            if len > LINK * 1.03 {
                self.local[i] = self.local[i - 1] + d * (LINK * 1.03 / len);
            }
        }
    }

    fn link(&mut self, i: usize, w: &[f32; BEADS]) {
        let (a, b) = (i - 1, i);
        let sum = w[a] + w[b];
        let d = self.local[b] - self.local[a];
        let len = d.length();
        if sum <= 0.0 || len < 1e-6 {
            return;
        }
        let fix = d * ((len - LINK) / len / sum);
        self.local[a] += fix * w[a];
        self.local[b] -= fix * w[b];
    }

    /// Pushes free beads out of the world and the other tentacle; a bead
    /// on something drags along it.
    fn collide(&mut self, world: World, other: Option<&[Vec3; BEADS]>) {
        for i in ROOT..BEADS {
            let r = radius(i);
            let mut touched = false;
            for b in world.blocks {
                if let Some(out) = push_out(self.local[i], r, b) {
                    self.local[i] += out;
                    touched = true;
                }
            }
            let mut ball = |center: Vec3, reach: f32, at: &mut Vec3| {
                let d = *at - center;
                let len = d.length();
                if len < reach && len > 1e-6 {
                    *at += d * ((reach - len) / len);
                    touched = true;
                }
            };
            for b in world.balls {
                ball(b.center, r + b.radius, &mut self.local[i]);
            }
            if let Some(o) = other {
                for (j, q) in o.iter().enumerate() {
                    ball(*q, r + radius(j), &mut self.local[i]);
                }
            }
            if touched {
                self.was[i] = self.local[i] - (self.local[i] - self.was[i]) * DRAG;
            }
        }
    }
}

/// How far to move a ball at `p` of radius `r` to clear `b`, if it is in.
fn push_out(p: Vec3, r: f32, b: &Block) -> Option<Vec3> {
    let d = p - b.center;
    let near = b.center + d.clamp(-b.half, b.half);
    let off = p - near;
    let dist = off.length();
    if dist > 1e-6 {
        return (dist < r).then(|| off * ((r - dist) / dist));
    }
    // The middle is inside: out by the nearest face.
    let depth = b.half - d.abs();
    let (axis, by) = if depth.x <= depth.y && depth.x <= depth.z {
        (Vec3::X, depth.x)
    } else if depth.y <= depth.z {
        (Vec3::Y, depth.y)
    } else {
        (Vec3::Z, depth.z)
    };
    let sign = if d.dot(axis) >= 0.0 { 1.0 } else { -1.0 };
    Some(axis * sign * (by + r))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 72.0;

    /// A straight arm out ahead (-Z) at `at` (the wrist), the hand
    /// bent `bend` radians down at the wrist.
    fn arm_at(at: Vec3, bend: f32) -> Arm {
        Arm {
            elbow: at + Vec3::Z * FOREARM,
            wrist: at,
            point: Quat::from_rotation_x(-bend) * Vec3::NEG_Z,
            up: Vec3::Y,
        }
    }

    fn floor() -> Block {
        Block {
            center: Vec3::new(0.0, -0.1, 0.0),
            half: Vec3::new(5.0, 0.1, 5.0),
        }
    }

    fn run(t: &mut Tentacle, arm: Arm, secs: f32, world: World) {
        for _ in 0..(secs / DT) as usize {
            t.step(DT, arm, world, None);
        }
    }

    /// The most any bead moves in a frame over `secs`, the arm still.
    fn most_moved(t: &mut Tentacle, arm: Arm, secs: f32, world: World) -> f32 {
        let mut most = 0.0f32;
        for _ in 0..(secs / DT) as usize {
            let was = t.at;
            t.step(DT, arm, world, None);
            for (p, q) in was.iter().zip(&t.at) {
                most = most.max(p.distance(*q));
            }
        }
        most
    }

    fn length(t: &Tentacle) -> f32 {
        (ROOT..BEADS).map(|i| t.at[i].distance(t.at[i - 1])).sum()
    }

    #[test]
    fn held_out_level_it_droops_like_a_spring_wire_and_keeps_its_length() {
        let arm = arm_at(Vec3::new(0.0, 1.2, 0.0), 0.0);
        let mut t = Tentacle::new(arm);
        run(&mut t, arm, 5.0, World::default());
        let drop = arm.wrist.y - t.tip().y;
        let out = arm.wrist.z - t.tip().z;
        eprintln!("drop {drop} out {out}");
        // It droops, but the wrist holds it up some way out: not hanging
        // straight down, not sticking straight out.
        assert!(drop > 0.15 && drop < 0.4, "the tip hangs {drop} m below");
        assert!(out > 0.4, "the tip is {out} m out from the wrist");
        // Stiff by the wrist: the first links barely bend.
        let first = (t.at[ROOT + 2] - t.at[ROOT - 1]).normalize();
        assert!(first.dot(Vec3::NEG_Z) > 0.93, "first links {first}");
        let len = length(&t);
        assert!((len - (REACH - LINK)).abs() < 0.015, "length {len}");
    }

    #[test]
    fn held_still_it_is_still() {
        for (bend, y) in [(0.0, 1.2), (0.7, 1.2), (-0.6, 1.0), (1.4, 1.4)] {
            let arm = arm_at(Vec3::new(0.0, y, 0.0), bend);
            let mut t = Tentacle::new(arm);
            run(&mut t, arm, 3.0, World::default());
            let moved = most_moved(&mut t, arm, 2.0, World::default());
            assert!(
                moved < 2e-4,
                "bend {bend}: a bead moved {moved} m in a frame"
            );
        }
        // Lying on the floor too.
        let arm = arm_at(Vec3::new(0.0, 0.3, 0.0), 0.8);
        let mut t = Tentacle::new(arm);
        let w = [floor()];
        let world = World {
            blocks: &w,
            balls: &[],
        };
        run(&mut t, arm, 3.0, world);
        let moved = most_moved(&mut t, arm, 2.0, world);
        assert!(
            moved < 2e-4,
            "on the floor a bead moved {moved} m in a frame"
        );
    }

    #[test]
    fn knocked_it_swings_and_settles() {
        let arm = arm_at(Vec3::new(0.0, 1.2, 0.0), 0.3);
        let mut t = Tentacle::new(arm);
        run(&mut t, arm, 3.0, World::default());
        let rest = t.tip();
        t.knock(BEADS - 1, Vec3::X * 2.0);
        t.knock(BEADS - 2, Vec3::X * 1.5);
        let mut far = 0.0f32;
        for _ in 0..(0.4 / DT) as usize {
            t.step(DT, arm, World::default(), None);
            far = far.max(t.tip().distance(rest));
        }
        assert!(far > 0.06, "the knock moved the tip only {far} m");
        // Settled within two seconds of the knock.
        run(&mut t, arm, 1.6, World::default());
        let moved = most_moved(&mut t, arm, 0.5, World::default());
        assert!(moved < 5e-4, "still moving {moved} m a frame");
        assert!(t.tip().distance(rest) < 0.01, "came back to {}", t.tip());
    }

    #[test]
    fn it_bends_at_the_wrist_with_the_hand() {
        let straight = arm_at(Vec3::new(0.0, 1.2, 0.0), 0.0);
        let bent = arm_at(Vec3::new(0.0, 1.2, 0.0), 0.6);
        let (mut a, mut b) = (Tentacle::new(straight), Tentacle::new(bent));
        run(&mut a, straight, 3.0, World::default());
        run(&mut b, bent, 3.0, World::default());
        let way = |t: &Tentacle| (t.at[ROOT + 3] - t.at[FOREARM_BEADS - 1]).normalize();
        let drop = |t: &Tentacle| -way(t).y;
        assert!(drop(&b) > drop(&a) + 0.3, "{} {}", way(&a), way(&b));
    }

    #[test]
    fn the_same_at_any_frame_rate() {
        let arm = arm_at(Vec3::new(0.0, 1.2, 0.0), 0.2);
        let mut a = Tentacle::new(arm);
        let mut b = Tentacle::new(arm);
        for _ in 0..(3.0 * 72.0) as usize {
            a.step(1.0 / 72.0, arm, World::default(), None);
        }
        for _ in 0..(3.0 * 90.0) as usize {
            b.step(1.0 / 90.0, arm, World::default(), None);
        }
        assert!(a.tip().distance(b.tip()) < 0.005);
    }

    #[test]
    fn it_follows_the_arm_and_swings_behind_it() {
        let mut arm = arm_at(Vec3::new(0.0, 1.2, 0.0), 0.5);
        let mut t = Tentacle::new(arm);
        run(&mut t, arm, 2.0, World::default());
        for _ in 0..12 {
            arm.wrist.x += 0.04;
            arm.elbow.x += 0.04;
            t.step(DT, arm, World::default(), None);
        }
        assert!(
            t.tip().x < arm.wrist.x - 0.05,
            "tip {} wrist {}",
            t.tip(),
            arm.wrist
        );
        run(&mut t, arm, 3.0, World::default());
        assert!((t.tip().x - arm.wrist.x).abs() < 0.01);
    }

    #[test]
    fn a_load_weighs_it_down() {
        let arm = arm_at(Vec3::new(0.0, 1.2, 0.0), 0.0);
        let mut t = Tentacle::new(arm);
        run(&mut t, arm, 3.0, World::default());
        let light = t.tip().y;
        t.set_load(Some((BEADS - 3, 4.0)));
        run(&mut t, arm, 3.0, World::default());
        assert!(t.tip().y < light - 0.03, "{light} {}", t.tip().y);
    }

    #[test]
    fn it_comes_down_onto_the_floor_and_never_through_it() {
        let arm = arm_at(Vec3::new(0.0, 0.3, 0.0), 0.9);
        let mut t = Tentacle::new(arm);
        let w = [floor()];
        for _ in 0..360 {
            t.step(
                DT,
                arm,
                World {
                    blocks: &w,
                    balls: &[],
                },
                None,
            );
            for i in ROOT..BEADS {
                assert!(t.at[i].y > radius(i) - 0.01, "bead {i} at {}", t.at[i].y);
            }
        }
        assert!(t.tip().y < 0.05, "tip at {}", t.tip().y);
    }

    #[test]
    fn the_two_tentacles_do_not_pass_through_each_other() {
        let a = arm_at(Vec3::new(-0.06, 1.0, 0.0), 1.2);
        let b = arm_at(Vec3::new(0.06, 1.0, 0.0), 1.2);
        let (mut l, mut r) = (Tentacle::new(a), Tentacle::new(b));
        for _ in 0..360 {
            l.step(DT, a, World::default(), Some(&r));
            r.step(DT, b, World::default(), Some(&l));
        }
        for i in ROOT..BEADS {
            let gap = l.at[i].distance(r.at[i]);
            assert!(gap > 1.6 * radius(i), "bead {i} {gap}");
        }
    }

    #[test]
    fn a_teleport_carries_it_and_a_wild_arm_never_breaks_it() {
        let w = [floor()];
        let world = World {
            blocks: &w,
            balls: &[],
        };
        let mut arm = arm_at(Vec3::new(0.0, 1.2, 0.0), 0.0);
        let mut t = Tentacle::new(arm);
        run(&mut t, arm, 1.0, world);
        arm = arm_at(Vec3::new(8.0, 1.2, -5.0), 0.0);
        t.step(DT, arm, world, None);
        assert!(t.tip().distance(arm.wrist) < REACH + 0.05);
        let head = Pose::new(Vec3::new(8.0, 1.6, -4.7), Quat::IDENTITY);
        for k in 0..720 {
            let a = k as f32 * 0.37;
            let hand = Pose::new(
                Vec3::new(8.0 + a.sin() * 0.5, 1.2 + (2.0 * a).cos() * 0.4, -5.0),
                Quat::from_rotation_x(a * 1.3) * Quat::from_rotation_y(a * 0.7),
            );
            arm = Arm::estimate(hand, head, true);
            t.step(DT, arm, world, None);
            assert!(t.at.iter().all(|p| p.is_finite()));
            assert!(t.tip().distance(arm.wrist) < REACH + 0.1);
        }
    }

    #[test]
    fn the_elbow_is_a_forearm_back_from_the_wrist_and_below_the_shoulder() {
        let head = Pose::new(Vec3::new(0.0, 1.6, 0.0), Quat::IDENTITY);
        // The right hand ahead at the waist, palm down, fingers ahead.
        let hand = Pose::new(Vec3::new(0.25, 1.0, -0.35), Quat::IDENTITY);
        let arm = Arm::estimate(hand, head, true);
        assert!((arm.elbow.distance(arm.wrist) - FOREARM).abs() < 1e-4);
        assert!(arm.elbow.z > arm.wrist.z, "the elbow is behind the wrist");
        assert!(
            arm.elbow.y < 1.35 && arm.elbow.y > 0.9,
            "elbow {}",
            arm.elbow
        );
        // The hand points the way it points, near enough: a straight wrist
        // for a hand held level ahead.
        assert!(arm.point.dot(Vec3::NEG_Z) > 0.8, "point {}", arm.point);
        // Bent down at the wrist: the tentacle leaves it pointing lower
        // than the hand does.
        let down = Pose::new(hand.position, Quat::from_rotation_x(-0.6));
        let bent = Arm::estimate(down, head, true);
        let fingers = down.rotation * Vec3::NEG_Z;
        assert!(
            bent.point.y < fingers.y - 0.05,
            "{} {}",
            bent.point,
            fingers
        );
        // The wrist frame's -Z runs down the forearm to the hand.
        let f = arm.wrist_frame();
        let toward = f.rotation * Vec3::NEG_Z;
        assert!(toward.dot((arm.wrist - arm.elbow).normalize()) > 0.999);
        assert!((f.rotation * Vec3::Y).dot(Vec3::Y) > 0.5);
    }
}
