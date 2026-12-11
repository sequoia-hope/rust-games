//! A tentacle where a hand was (Deck 5): a chain of beads, a soft body by
//! position-based dynamics. The forearm end is held by the hand, from a
//! little past the wrist to the knuckles; the rest, 18 inches of it,
//! hangs from there and flops: it falls, it swings when the arm moves,
//! it stiffens toward the root and goes limp toward its blunt tip, and it
//! drags on what it lies on (wet and a little sticky).
//!
//! The hand frame is the playground's (`vp_sim::HandView::pose`): palm
//! down (-Y), fingers -Z, the forearm toward +Z.

use glam::Vec3;
use vp_sim::Pose;

/// How far the tentacle runs on past the hand, m (18 inches).
pub const REACH: f32 = 0.457;
/// Its radius over the forearm and the hand: about a hand across.
pub const RADIUS: f32 = 0.043;
/// Its radius at the tip: blunt, not a point.
pub const TIP_RADIUS: f32 = 0.016;
/// Where the held part runs, in the hand frame: from a little past the
/// wrist (the watch sits at `level::WRIST`, z 0.10) to the knuckles. The
/// axis sits low enough that the watch rests on top of it as it rests on
/// a wrist.
pub const HELD: [Vec3; 4] = [
    Vec3::new(0.0, -0.013, 0.19),
    Vec3::new(0.0, -0.013, 0.10),
    Vec3::new(0.0, -0.015, 0.02),
    Vec3::new(0.0, -0.018, -0.06),
];
/// How many beads hang free past the knuckles.
pub const FREE: usize = 14;
/// All the beads.
pub const BEADS: usize = HELD.len() + FREE;
/// Space between free beads, m.
pub const LINK: f32 = REACH / FREE as f32;

const GRAVITY: f32 = 9.81;
/// Steps of the solver to a frame, and passes of its constraints to a
/// step.
const SUBSTEPS: usize = 4;
const PASSES: usize = 3;
/// How much of its speed a bead keeps over a second in air.
const AIR_KEEP: f32 = 0.06;
/// How much a bead keeps of its speed along a surface it touches, a step:
/// wet, a little sticky.
const DRAG: f32 = 0.55;
/// How far a hand may move in one frame before the tentacle is carried
/// along whole (a teleport), m.
const JUMP: f32 = 0.6;

/// How stiff the tentacle is at free bead `k` (0 at the knuckles): firm
/// near the hand, limp at the tip. The share of the way to straight a
/// bead is pulled each pass.
fn stiffness(k: usize) -> f32 {
    let u = k as f32 / (FREE - 1) as f32;
    0.03 * (1.0 - u).powf(2.0) + 0.002
}

/// The tentacle's radius at bead `i`.
pub fn radius(i: usize) -> f32 {
    if i < HELD.len() {
        return RADIUS;
    }
    let u = (i - HELD.len() + 1) as f32 / FREE as f32;
    RADIUS + (TIP_RADIUS - RADIUS) * u.powf(1.15)
}

/// An axis-aligned box the beads are kept out of: a floor, a wall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub center: Vec3,
    pub half: Vec3,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tentacle {
    /// The beads, from the forearm to the tip.
    pub at: [Vec3; BEADS],
    was: [Vec3; BEADS],
    /// The hand it last hung from.
    hand: Pose,
}

impl Tentacle {
    /// Hanging straight out of `hand`, still.
    pub fn new(hand: Pose) -> Tentacle {
        let mut at = [Vec3::ZERO; BEADS];
        for (i, a) in at.iter_mut().enumerate() {
            *a = hand.apply(local_rest(i));
        }
        Tentacle { at, was: at, hand }
    }

    /// The tip: the last bead's middle.
    pub fn tip(&self) -> Vec3 {
        self.at[BEADS - 1]
    }

    /// A frame of `dt` seconds with the hand at `hand`, kept out of
    /// `blocks` and of `other`'s beads (the other arm's tentacle).
    pub fn step(&mut self, dt: f32, hand: Pose, blocks: &[Block], other: Option<&Tentacle>) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        // A teleport carries the whole tentacle along, as it carries
        // the arm.
        if (hand.position - self.hand.position).length() > JUMP {
            let carry = hand.then(self.hand.inverse());
            for i in 0..BEADS {
                self.at[i] = carry.apply(self.at[i]);
                self.was[i] = carry.apply(self.was[i]);
            }
            self.hand = hand;
        }
        let h = dt.min(1.0 / 30.0) / SUBSTEPS as f32;
        let keep = AIR_KEEP.powf(h);
        let from = self.hand;
        for s in 1..=SUBSTEPS {
            // The held beads go with the hand, eased through the frame.
            let u = s as f32 / SUBSTEPS as f32;
            let now = Pose::new(
                from.position.lerp(hand.position, u),
                from.rotation.slerp(hand.rotation, u),
            );
            for (i, p) in HELD.iter().enumerate() {
                self.was[i] = self.at[i];
                self.at[i] = now.apply(*p);
            }
            // The free ones fly on as they were going, and fall.
            for i in HELD.len()..BEADS {
                let v = (self.at[i] - self.was[i]) * keep;
                self.was[i] = self.at[i];
                self.at[i] += v + Vec3::NEG_Y * GRAVITY * h * h;
            }
            for _ in 0..PASSES {
                self.shape();
                self.collide(blocks, other);
            }
            // What stretch is left, out of the links from the root on: a
            // flesh that never pulls out like taffy.
            for i in HELD.len()..BEADS {
                let d = self.at[i] - self.at[i - 1];
                let len = d.length();
                if len > gap(i) * 1.02 {
                    self.at[i] = self.at[i - 1] + d * (gap(i) * 1.02 / len);
                }
            }
        }
        self.hand = hand;
        // Nothing ever comes out of a solver like this as NaN, but if it
        // did, the tentacle would be lost from sight for good.
        if self.at.iter().any(|a| !a.is_finite()) {
            *self = Tentacle::new(hand);
        }
    }

    /// Bends each bead toward straight, then holds each link to its
    /// length, both its ends moving but for the held ones.
    fn shape(&mut self) {
        let n = HELD.len();
        let pull = |at: &mut [Vec3; BEADS], a: usize, b: usize, rest: f32, k: f32| {
            let (wa, wb) = (if a < n { 0.0 } else { 1.0 }, 1.0);
            let d = at[b] - at[a];
            let len = d.length();
            if len < 1e-6 {
                return;
            }
            let fix = d * ((len - rest) / len) * (k / (wa + wb));
            at[a] += fix * wa;
            at[b] -= fix * wb;
        };
        // The bend: each bead drawn toward going on straight from the
        // two before it.
        for k in 0..FREE {
            let i = n + k;
            let (a, b) = (self.at[i - 2], self.at[i - 1]);
            let on = b + (b - a).normalize_or(Vec3::NEG_Z) * gap(i);
            self.at[i] += (on - self.at[i]) * stiffness(k);
        }
        for i in n..BEADS {
            pull(&mut self.at, i - 1, i, gap(i), 1.0);
        }
        for i in (n..BEADS).rev() {
            pull(&mut self.at, i - 1, i, gap(i), 1.0);
        }
    }

    /// Pushes free beads out of the blocks and the other tentacle; a bead
    /// on something drags along it.
    fn collide(&mut self, blocks: &[Block], other: Option<&Tentacle>) {
        for i in HELD.len()..BEADS {
            let r = radius(i);
            let mut touched = false;
            for b in blocks {
                if let Some(out) = push_out(self.at[i], r, b) {
                    self.at[i] += out;
                    touched = true;
                }
            }
            if let Some(o) = other {
                for (j, q) in o.at.iter().enumerate() {
                    let reach = r + radius(j);
                    let d = self.at[i] - *q;
                    let len = d.length();
                    if len < reach && len > 1e-6 {
                        self.at[i] += d * ((reach - len) / len);
                        touched = true;
                    }
                }
            }
            if touched {
                self.was[i] = self.at[i] - (self.at[i] - self.was[i]) * DRAG;
            }
        }
    }
}

/// Bead `i` at rest in the hand frame: the held ones where they are held,
/// the free ones straight on from the knuckles.
fn local_rest(i: usize) -> Vec3 {
    let n = HELD.len();
    if i < n {
        return HELD[i];
    }
    let dir = (HELD[n - 1] - HELD[n - 2]).normalize();
    HELD[n - 1] + dir * LINK * (i - n + 1) as f32
}

/// The length of the link into bead `i`.
fn gap(i: usize) -> f32 {
    if i < HELD.len() {
        (HELD[i] - HELD[i - 1]).length()
    } else {
        LINK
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
    use glam::Quat;

    const DT: f32 = 1.0 / 72.0;

    fn hand_at(p: Vec3) -> Pose {
        Pose::new(p, Quat::IDENTITY)
    }

    fn floor() -> Block {
        Block {
            center: Vec3::new(0.0, -0.1, 0.0),
            half: Vec3::new(5.0, 0.1, 5.0),
        }
    }

    #[test]
    fn held_out_level_it_droops_and_keeps_its_length() {
        let hand = hand_at(Vec3::new(0.0, 1.2, 0.0));
        let mut t = Tentacle::new(hand);
        for _ in 0..(6.0 / DT) as usize {
            t.step(DT, hand, &[floor()], None);
        }
        let knuckles = hand.apply(HELD[HELD.len() - 1]);
        // It droops: the tip below the knuckles, but held up some way out
        // by the root's stiffness, not hanging straight down.
        let drop = knuckles.y - t.tip().y;
        let out = knuckles.z - t.tip().z;
        assert!(drop > 0.15, "the tip hangs {drop} m below the knuckles");
        assert!(out > 0.05, "the tip is {out} m out from the hand");
        let mut len = 0.0;
        for i in HELD.len()..BEADS {
            len += (t.at[i] - t.at[i - 1]).length();
        }
        assert!((len - REACH).abs() < 0.01, "length {len}");
    }

    #[test]
    fn it_follows_the_hand_and_swings_behind_it() {
        let mut hand = hand_at(Vec3::new(0.0, 1.2, 0.0));
        let mut t = Tentacle::new(hand);
        for _ in 0..144 {
            t.step(DT, hand, &[], None);
        }
        // A quick sweep right: the tip lags left of the hand's line.
        for _ in 0..12 {
            hand.position.x += 0.04;
            t.step(DT, hand, &[], None);
        }
        assert!(
            t.tip().x < hand.position.x - 0.05,
            "tip {} hand {}",
            t.tip().x,
            hand.position.x
        );
        // It settles back under the hand, never more than its length off.
        for _ in 0..360 {
            t.step(DT, hand, &[], None);
        }
        assert!((t.tip().x - hand.position.x).abs() < 0.03);
        assert!(t.tip().distance(hand.position) < REACH + 0.12);
    }

    #[test]
    fn it_comes_down_onto_the_floor_and_never_through_it() {
        let hand = hand_at(Vec3::new(0.0, 0.25, 0.0));
        let mut t = Tentacle::new(hand);
        for _ in 0..360 {
            t.step(DT, hand, &[floor()], None);
            for i in HELD.len()..BEADS {
                assert!(t.at[i].y > radius(i) - 0.01, "bead {i} at {}", t.at[i].y);
            }
        }
        // It comes down onto the floor (heaped there: a hand this low
        // has more tentacle than height).
        assert!(t.tip().y < 0.12, "tip at {}", t.tip().y);
    }

    #[test]
    fn the_two_tentacles_do_not_pass_through_each_other() {
        let a = hand_at(Vec3::new(-0.06, 1.0, 0.0));
        let b = hand_at(Vec3::new(0.06, 1.0, 0.0));
        let (mut l, mut r) = (Tentacle::new(a), Tentacle::new(b));
        for _ in 0..360 {
            l.step(DT, a, &[], Some(&r));
            r.step(DT, b, &[], Some(&l));
        }
        for i in HELD.len()..BEADS {
            let gap = l.at[i].distance(r.at[i]);
            assert!(gap > 1.6 * radius(i), "bead {i} {gap}");
        }
    }

    #[test]
    fn a_teleport_carries_it_and_a_wild_arm_never_breaks_it() {
        let mut hand = hand_at(Vec3::new(0.0, 1.2, 0.0));
        let mut t = Tentacle::new(hand);
        for _ in 0..72 {
            t.step(DT, hand, &[floor()], None);
        }
        hand.position += Vec3::new(8.0, 0.0, -5.0);
        t.step(DT, hand, &[floor()], None);
        assert!(t.tip().distance(hand.position) < REACH + 0.2);
        for k in 0..720 {
            let a = k as f32 * 0.37;
            hand = Pose::new(
                Vec3::new(8.0 + a.sin() * 0.5, 1.2 + (2.0 * a).cos() * 0.4, -5.0),
                Quat::from_rotation_x(a * 1.3) * Quat::from_rotation_y(a * 0.7),
            );
            t.step(DT, hand, &[floor()], None);
            assert!(t.at.iter().all(|p| p.is_finite()));
            assert!(t.tip().distance(hand.position) < REACH + 0.25);
        }
    }
}
