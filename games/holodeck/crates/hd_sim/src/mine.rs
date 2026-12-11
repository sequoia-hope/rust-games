//! Deck 5's training: the ore belt. Rocks ride a conveyor past the
//! trainee at the waist, from their left to their right: shiny ones (ore)
//! and dull ones (slag), big and small. The suit's tentacles take them:
//! the trigger fires a tentacle's suckers for a moment, and a rock its
//! sucker side touches in that moment sticks, as long as the trigger is
//! held. Every rock is to be sorted: ore into the bin on the trainee's
//! right ([`ORE_BIN`]), slag into the one on their left. A rock in the
//! wrong bin is a mistake, and one that rides off the end of the belt is
//! missed. Each rock sorted quickens the belt ([`Mine::pace`]), so a
//! trainee who has the knack is soon kept busy; a mistake or a miss eases
//! it.
//!
//! The rocks are not the playground's props: they ride the belt, hang
//! from a tentacle, or fall, and nothing else, in this module alone.

use glam::{Vec2, Vec3};
use vp_sim::facing;

use crate::level::{DECK5_SPOT, DECK5_YAW};
use crate::tentacle::{Ball, Block, Tentacle};

/// How long a shift sends rocks down the belt, s.
pub const SHIFT: f32 = 90.0;
/// How fast the belt runs at the start of a shift, m/s.
pub const BELT_SPEED: f32 = 0.28;
/// The belt's pace, against its first: where a shift starts, the most it
/// comes to, and what a rock sorted adds and a mistake or a miss takes.
pub const PACE_FIRST: f32 = 1.0;
pub const PACE_MOST: f32 = 2.2;
const PACE_UP: f32 = 0.08;
const PACE_DOWN: f32 = 0.12;
/// The pace past which rocks may come two at once.
pub const PACE_PAIRS: f32 = 1.45;
/// The bin ore goes in (on the trainee's right); slag goes in the other.
pub const ORE_BIN: usize = 1;
pub const SLAG_BIN: usize = 0;
/// The belt's top, m above the floor.
pub const BELT_TOP: f32 = 0.82;
/// How far ahead of the trainee the belt's middle runs, m.
pub const BELT_AHEAD: f32 = 0.62;
/// Half the belt's width (toward and away from the trainee) and length.
pub const BELT_HALF: Vec2 = Vec2::new(0.24, 2.6);
/// The bins: how far to each side of the trainee, and ahead; half their
/// width; their rim's height.
pub const BIN_SIDE: f32 = 0.62;
pub const BIN_AHEAD: f32 = 0.12;
pub const BIN_HALF: f32 = 0.2;
pub const BIN_TOP: f32 = 0.62;
/// How long the suckers bite after the trigger is pulled, s.
pub const BITE: f32 = 0.35;
/// How far a rock may be from the sucker side and still be bitten, m.
const SLACK: f32 = 0.015;
/// The trigger's pull that fires the suckers, and the one that lets go.
const PULLED: f32 = 0.6;
const LET_GO: f32 = 0.35;
const GRAVITY: f32 = 9.81;

/// Where the trainee stands, and their ahead and right, level.
fn frame() -> (Vec3, Vec3, Vec3) {
    let r = facing(DECK5_YAW);
    (DECK5_SPOT, r * Vec3::NEG_Z, r * Vec3::X)
}

/// A point `right` along the belt (from its middle, the way it runs) and
/// `across` it (positive away from the trainee), `up` from the floor.
pub fn on_belt(right: f32, across: f32, up: f32) -> Vec3 {
    let (spot, ahead, side) = frame();
    spot + ahead * (BELT_AHEAD + across) + side * right + Vec3::Y * up
}

/// The way the belt runs, level.
pub fn belt_way() -> Vec3 {
    frame().2
}

/// Bin `k`'s floor middle: 0 on the left, 1 on the right.
pub fn bin(k: usize) -> Vec3 {
    let (spot, ahead, side) = frame();
    let s = if k == 0 { -1.0 } else { 1.0 };
    spot + side * (BIN_SIDE * s) + ahead * BIN_AHEAD
}

/// The belt and the bins, as boxes for the tentacles: the belt's bed,
/// and each bin's four walls and floor.
pub fn blocks() -> Vec<Block> {
    let (_, ahead, side) = frame();
    let span = |v: Vec3| v.abs();
    let mut out = vec![Block {
        center: on_belt(0.0, 0.0, BELT_TOP - 0.06),
        half: span(ahead * BELT_HALF.x) + span(side * BELT_HALF.y) + Vec3::Y * 0.06,
    }];
    for k in 0..2 {
        let c = bin(k);
        let wall = 0.012;
        let h = BIN_TOP * 0.5;
        for (d, along) in [(ahead, side), (side, ahead)] {
            for s in [-1.0, 1.0] {
                out.push(Block {
                    center: c + d * (BIN_HALF * s) + Vec3::Y * h,
                    half: span(d * wall) + span(along * BIN_HALF) + Vec3::Y * h,
                });
            }
        }
        out.push(Block {
            center: c + Vec3::Y * 0.02,
            half: span(ahead * BIN_HALF) + span(side * BIN_HALF) + Vec3::Y * 0.02,
        });
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Where {
    /// Riding the belt.
    Belt,
    /// In the suckers of tentacle `hand`, at bead `bead`, `off` from it.
    Held { hand: usize, bead: usize, off: Vec3 },
    /// Falling, at this speed.
    Falling(Vec3),
    /// In bin `k`, banked.
    Binned(usize),
    /// Off the end of the belt or on the floor: gone.
    Gone,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rock {
    /// Its number, counting from 1 over the shift: a name for it.
    pub id: u32,
    pub at: Vec3,
    pub radius: f32,
    /// Shiny: ore, wanted.
    pub ore: bool,
    pub place: Where,
    /// Its lumps, for the drawing: a seed.
    pub seed: u32,
    /// How long it has been gone, s (it is dropped from the list after a
    /// while).
    gone: f32,
}

impl Rock {
    /// Its mass against a tentacle bead's at the wrist.
    pub fn mass(&self) -> f32 {
        (self.radius / 0.05).powi(3) * 1.2
    }
}

/// Something that happened at the belt, for sound, the haptics and the
/// story.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MineEvent {
    /// Tentacle `hand`'s suckers fired.
    Fired {
        hand: usize,
    },
    /// They bit on rock `id`.
    Bit {
        hand: usize,
        id: u32,
        ore: bool,
    },
    /// They bit on nothing: fired too early, or too late.
    Whiffed {
        hand: usize,
    },
    /// They let rock `id` go.
    LetGo {
        hand: usize,
        id: u32,
    },
    /// Rock `id` fell into bin `bin`: the right one for it, or not.
    Binned {
        id: u32,
        ore: bool,
        bin: usize,
        right: bool,
        at: Vec3,
    },
    /// A rock went off the end of the belt or to the floor.
    Lost {
        id: u32,
        ore: bool,
        at: Vec3,
    },
    /// The belt quickened past [`PACE_PAIRS`] for the first time this
    /// shift: the trainee has the knack.
    Quickened,
    /// A shift began, or ended.
    Started,
    Ended,
}

/// How the shift went.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    /// Ore in the ore bin.
    pub ore: u32,
    /// Slag in the slag bin.
    pub slag: u32,
    /// Rocks in the wrong bin.
    pub wrong: u32,
    /// Rocks that went off the end or to the floor.
    pub lost: u32,
    /// Rocks that came down the belt.
    pub sent: u32,
}

impl Tally {
    /// Rocks in the right bin.
    pub fn sorted(&self) -> u32 {
        self.ore + self.slag
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mine {
    pub rocks: Vec<Rock>,
    pub tally: Tally,
    /// Time into the shift, s; `None` before the first.
    pub shift: Option<f32>,
    /// How many shifts have ended.
    pub shifts: u32,
    /// Time to the next rock, s.
    next: f32,
    /// What is left of each tentacle's bite, s.
    pub bite: [f32; 2],
    /// Whether each trigger was pulled, last frame.
    pulled: [bool; 2],
    /// The belt's travel, m: for the drawing of its slats.
    pub travel: f32,
    /// The belt's pace against its first ([`PACE_FIRST`] to
    /// [`PACE_MOST`]): its speed, and how often rocks come.
    pub pace: f32,
    /// Whether it has quickened past [`PACE_PAIRS`] this shift.
    quickened: bool,
    rng: u32,
    count: u32,
    pub events: Vec<MineEvent>,
}

impl Default for Mine {
    fn default() -> Self {
        Mine {
            rocks: Vec::new(),
            tally: Tally::default(),
            shift: None,
            shifts: 0,
            next: 0.0,
            bite: [0.0; 2],
            pulled: [false; 2],
            travel: 0.0,
            pace: PACE_FIRST,
            quickened: false,
            rng: 0x2545_f491,
            count: 0,
            events: Vec::new(),
        }
    }
}

impl Mine {
    /// Whether the belt is running.
    pub fn running(&self) -> bool {
        self.shift.is_some_and(|t| t < SHIFT) || self.rocks.iter().any(|r| r.place == Where::Belt)
    }

    /// Whether a shift has ended and no other has begun.
    pub fn done(&self) -> bool {
        self.shifts > 0 && self.shift.is_none()
    }

    /// Starts a shift: the tally from nothing, the first rock soon.
    pub fn start(&mut self) {
        self.rocks.retain(|r| matches!(r.place, Where::Held { .. }));
        self.tally = Tally::default();
        self.shift = Some(0.0);
        self.next = 5.0;
        self.count = 0;
        self.pace = PACE_FIRST;
        self.quickened = false;
        self.events.push(MineEvent::Started);
    }

    fn random(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng >> 8) as f32 / (1u32 << 24) as f32
    }

    /// The rocks as balls the tentacles are kept out of: those on the
    /// belt and falling (not those already held).
    pub fn balls(&self) -> Vec<Ball> {
        self.rocks
            .iter()
            .filter(|r| matches!(r.place, Where::Belt | Where::Falling(_)))
            .map(|r| Ball {
                center: r.at,
                radius: r.radius,
            })
            .collect()
    }

    /// What tentacle `hand` holds, if anything: rock and bead, and its
    /// mass, to hang on it.
    pub fn load(&self, hand: usize) -> Option<(usize, f32)> {
        self.rocks.iter().find_map(|r| match r.place {
            Where::Held { hand: h, bead, .. } if h == hand => Some((bead, r.mass())),
            _ => None,
        })
    }

    /// The rock tentacle `hand` holds.
    pub fn held(&self, hand: usize) -> Option<&Rock> {
        self.rocks
            .iter()
            .find(|r| matches!(r.place, Where::Held { hand: h, .. } if h == hand))
    }

    /// A frame: the belt runs, rocks come, the suckers bite or let go by
    /// the triggers (`trigger`, each hand's pull) and the tentacles
    /// (`None` for one not grown), and what falls lands.
    pub fn step(&mut self, dt: f32, trigger: [f32; 2], tentacles: [Option<&Tentacle>; 2]) {
        self.events.clear();
        let dt = dt.clamp(0.0, 0.1);
        let speed = BELT_SPEED * self.pace;
        if self.running() {
            self.travel += speed * dt;
        }
        // Rocks come for a shift's length.
        if let Some(t) = &mut self.shift {
            *t += dt;
            let sending = *t < SHIFT;
            if sending {
                self.next -= dt;
                if self.next <= 0.0 {
                    self.send();
                }
            } else if !self.rocks.iter().any(|r| r.place == Where::Belt) {
                self.shift = None;
                self.shifts += 1;
                self.events.push(MineEvent::Ended);
            }
        }
        // The triggers: a pull fires the suckers; letting go drops what
        // they hold.
        for h in 0..2 {
            let pull = trigger[h];
            let was = self.pulled[h];
            let now = if was { pull > LET_GO } else { pull > PULLED };
            self.pulled[h] = now;
            if self.bite[h] > 0.0 && self.bite[h] <= dt {
                self.events.push(MineEvent::Whiffed { hand: h });
            }
            self.bite[h] = (self.bite[h] - dt).max(0.0);
            if tentacles[h].is_none() {
                continue;
            }
            if now && !was {
                self.bite[h] = BITE;
                self.events.push(MineEvent::Fired { hand: h });
            }
            if !now && was {
                self.let_go(h, tentacles[h]);
            }
        }
        // A biting tentacle takes the nearest rock it touches.
        for (h, t) in tentacles.iter().enumerate() {
            let Some(t) = *t else { continue };
            if self.bite[h] <= 0.0 || self.held(h).is_some() {
                continue;
            }
            let bit = self
                .rocks
                .iter()
                .enumerate()
                .filter(|(_, r)| matches!(r.place, Where::Belt | Where::Falling(_)))
                .filter_map(|(k, r)| t.touching(r.at, r.radius, SLACK).map(|b| (k, b)))
                .min_by(|a, b| {
                    let d = |(k, b): &(usize, usize)| t.at[*b].distance(self.rocks[*k].at);
                    d(a).total_cmp(&d(b))
                });
            if let Some((k, bead)) = bit {
                let r = &mut self.rocks[k];
                r.place = Where::Held {
                    hand: h,
                    bead,
                    off: r.at - t.at[bead],
                };
                self.bite[h] = 0.0;
                self.events.push(MineEvent::Bit {
                    hand: h,
                    id: r.id,
                    ore: r.ore,
                });
            }
        }
        let belt = belt_way() * speed * dt;
        let end = BELT_HALF.y + 0.1;
        let mut lost = Vec::new();
        let mut binned = Vec::new();
        for r in &mut self.rocks {
            match r.place {
                Where::Belt => {
                    r.at += belt;
                    if along(r.at) > end {
                        r.place = Where::Falling(belt / dt.max(1e-3));
                    }
                }
                Where::Held { hand, bead, off } => match tentacles[hand] {
                    Some(t) => r.at = t.at[bead] + off,
                    None => r.place = Where::Falling(Vec3::ZERO),
                },
                Where::Falling(v) => {
                    let v = v + Vec3::NEG_Y * GRAVITY * dt;
                    let was = r.at;
                    r.at += v * dt;
                    r.place = Where::Falling(v);
                    if let Some(k) = (0..2).find(|&k| in_bin(k, r.at, r.radius)) {
                        r.place = Where::Binned(k);
                        r.at.y = bin(k).y + 0.04 + r.radius;
                        binned.push((r.id, r.ore, k, r.at));
                    } else if on_bed(r.at) && was.y - r.radius >= BELT_TOP - 0.01 {
                        if r.at.y - r.radius <= BELT_TOP {
                            r.at.y = BELT_TOP + r.radius;
                            r.place = Where::Belt;
                        }
                    } else if r.at.y - r.radius <= 0.0 {
                        r.at.y = r.radius;
                        r.place = Where::Gone;
                        lost.push((r.id, r.ore, r.at));
                    }
                }
                Where::Binned(_) => {}
                Where::Gone => r.gone += dt,
            }
        }
        for (id, ore, bin, at) in binned {
            let right = bin == if ore { ORE_BIN } else { SLAG_BIN };
            match (right, ore) {
                (true, true) => self.tally.ore += 1,
                (true, false) => self.tally.slag += 1,
                (false, _) => self.tally.wrong += 1,
            }
            self.quicken(right);
            self.events.push(MineEvent::Binned {
                id,
                ore,
                bin,
                right,
                at,
            });
        }
        for (id, ore, at) in lost {
            self.tally.lost += 1;
            // Only while the shift runs: the belt emptying after it does
            // not ease the pace of the next.
            if self.shift.is_some() {
                self.quicken(false);
            }
            self.events.push(MineEvent::Lost { id, ore, at });
        }
        // The banked and the gone are cleared away in time.
        self.rocks.retain(|r| r.gone < 2.0);
        let mut binned_left = self
            .rocks
            .iter()
            .filter(|r| matches!(r.place, Where::Binned(_)))
            .count();
        self.rocks.retain(|r| {
            let drop = matches!(r.place, Where::Binned(_)) && binned_left > 24;
            if drop {
                binned_left -= 1;
            }
            !drop
        });
    }

    fn let_go(&mut self, hand: usize, t: Option<&Tentacle>) {
        for r in &mut self.rocks {
            if let Where::Held { hand: h, bead, .. } = r.place
                && h == hand
            {
                let v = t.map_or(Vec3::ZERO, |t| t.speed(bead));
                r.place = Where::Falling(v.clamp_length_max(6.0));
                self.events.push(MineEvent::LetGo { hand, id: r.id });
            }
        }
    }

    /// The pace up after a rock sorted, down after a mistake or a miss.
    fn quicken(&mut self, up: bool) {
        self.pace = if up {
            self.pace + PACE_UP
        } else {
            self.pace - PACE_DOWN
        }
        .clamp(PACE_FIRST, PACE_MOST);
        if self.pace > PACE_PAIRS && !self.quickened {
            self.quickened = true;
            self.events.push(MineEvent::Quickened);
        }
    }

    /// A rock (or, at a quick pace, sometimes two side by side) onto the
    /// belt's near end; the next comes sooner the quicker the pace.
    fn send(&mut self) {
        let pair = self.pace > PACE_PAIRS && self.random() < 0.35;
        if pair {
            self.send_one(-1.0);
            self.send_one(1.0);
        } else {
            self.send_one(0.0);
        }
        self.next = (1.4 + self.random() * 1.2) / self.pace;
    }

    /// One rock: `side` -1 or 1 keeps it to the near or the far half of
    /// the belt (one of a pair), 0 anywhere across it.
    fn send_one(&mut self, side: f32) {
        let ore = self.random() < 0.5;
        let radius = 0.03 + self.random() * 0.045;
        let room = BELT_HALF.x - radius - 0.03;
        let across = if side == 0.0 {
            (self.random() - 0.5) * 2.0 * room
        } else {
            side * (0.25 + 0.75 * self.random()) * room
        };
        self.count += 1;
        let seed = (self.random() * u32::MAX as f32) as u32;
        self.rocks.push(Rock {
            id: self.count,
            at: on_belt(-BELT_HALF.y + 0.1, across, BELT_TOP + radius),
            radius,
            ore,
            place: Where::Belt,
            seed,
            gone: 0.0,
        });
        self.tally.sent += 1;
    }
}

/// How far along the belt `p` is from its middle, m.
fn along(p: Vec3) -> f32 {
    (p - on_belt(0.0, 0.0, 0.0)).dot(belt_way())
}

/// Whether `p` is over the belt's bed.
fn on_bed(p: Vec3) -> bool {
    let d = p - on_belt(0.0, 0.0, 0.0);
    let (_, ahead, side) = frame();
    d.dot(side).abs() <= BELT_HALF.y && d.dot(ahead).abs() <= BELT_HALF.x
}

/// Whether a rock at `p` of radius `r` has come down inside bin `k`.
fn in_bin(k: usize, p: Vec3, r: f32) -> bool {
    let d = p - bin(k);
    let flat = Vec2::new(d.x, d.z);
    flat.x.abs() < BIN_HALF && flat.y.abs() < BIN_HALF && p.y - r < BIN_TOP * 0.6
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tentacle::{self, Arm, World};

    const DT: f32 = 1.0 / 72.0;

    #[test]
    fn rocks_ride_the_belt_and_what_goes_off_the_end_is_missed() {
        let mut m = Mine::default();
        m.start();
        let mut sent = 0;
        for _ in 0..(SHIFT / DT) as usize + (30.0 / DT) as usize {
            m.step(DT, [0.0; 2], [None, None]);
            sent = sent.max(m.rocks.iter().map(|r| r.id).max().unwrap_or(0));
        }
        assert!(sent > 30, "{sent} rocks came");
        assert!(m.done());
        assert_eq!(m.tally.sorted(), 0);
        assert_eq!(m.tally.lost, m.tally.sent);
        assert!(m.tally.sent > 30);
        // Missing every rock keeps the belt at its first pace.
        assert_eq!(m.pace, PACE_FIRST);
    }

    #[test]
    fn the_bed_and_the_bins_are_where_they_are_said_to_be() {
        let b = blocks();
        let top = b[0].center.y + b[0].half.y;
        assert!((top - BELT_TOP).abs() < 1e-4);
        // The belt is ahead of the trainee, the bins to the sides.
        let (spot, ahead, side) = frame();
        assert!((on_belt(0.0, 0.0, 0.0) - spot).dot(ahead) > 0.5);
        assert!((bin(0) - spot).dot(side) < -0.5 && (bin(1) - spot).dot(side) > 0.5);
        // A rock dropped over a bin lands in it.
        let mut m = Mine::default();
        m.rocks.push(Rock {
            id: 1,
            at: bin(1) + Vec3::Y * 1.0,
            radius: 0.05,
            ore: true,
            place: Where::Falling(Vec3::ZERO),
            seed: 0,
            gone: 0.0,
        });
        for _ in 0..72 {
            m.step(DT, [0.0; 2], [None, None]);
        }
        assert_eq!(m.rocks[0].place, Where::Binned(1));
        assert_eq!(m.tally.ore, 1);
    }

    /// Drops a rock into bin `k`, and runs the mine until it lands: how
    /// often it said it quickened.
    fn drop_in(m: &mut Mine, k: usize, ore: bool) -> usize {
        m.count += 1;
        m.rocks.push(Rock {
            id: m.count,
            at: bin(k) + Vec3::Y * 1.0,
            radius: 0.05,
            ore,
            place: Where::Falling(Vec3::ZERO),
            seed: 0,
            gone: 0.0,
        });
        let mut quickened = 0;
        for _ in 0..72 {
            m.step(DT, [0.0; 2], [None, None]);
            quickened += m
                .events
                .iter()
                .filter(|e| **e == MineEvent::Quickened)
                .count();
        }
        quickened
    }

    #[test]
    fn ore_goes_right_and_slag_left_and_sorting_quickens_the_belt() {
        let mut m = Mine::default();
        drop_in(&mut m, ORE_BIN, true);
        drop_in(&mut m, SLAG_BIN, false);
        assert_eq!((m.tally.ore, m.tally.slag, m.tally.wrong), (1, 1, 0));
        let quick = m.pace;
        assert!(quick > PACE_FIRST);
        drop_in(&mut m, SLAG_BIN, true);
        assert_eq!(m.tally.wrong, 1);
        assert!(m.pace < quick, "a mistake eased nothing");
        // A run of sorting: the belt comes to its quickest, and says so
        // once.
        let mut quickened = 0;
        for k in 0..30 {
            quickened += drop_in(
                &mut m,
                if k % 2 == 0 { ORE_BIN } else { SLAG_BIN },
                k % 2 == 0,
            );
        }
        assert_eq!(m.pace, PACE_MOST);
        assert!(m.tally.sorted() > 30);
        assert_eq!(quickened, 1);
    }

    #[test]
    fn at_a_quick_pace_rocks_come_faster_and_sometimes_in_pairs() {
        let count = |pace: f32| {
            let mut m = Mine::default();
            m.start();
            let mut pairs = 0;
            for _ in 0..(60.0 / DT) as usize {
                m.pace = pace;
                let before = m.count;
                m.step(DT, [0.0; 2], [None, None]);
                if m.count == before + 2 {
                    pairs += 1;
                }
            }
            (m.count, pairs)
        };
        let (slow, slow_pairs) = count(PACE_FIRST);
        let (quick, quick_pairs) = count(PACE_MOST);
        assert_eq!(slow_pairs, 0);
        assert!(quick_pairs > 3, "{quick_pairs} pairs at the quickest");
        assert!(
            quick > slow * 2,
            "{quick} rocks at the quickest, {slow} at the first"
        );
    }

    /// A tentacle laid along the belt where a rock will pass under it,
    /// its trigger pulled at `pull` s.
    fn bite_at(pull: f32) -> Mine {
        let mut m = Mine::default();
        let rock = Rock {
            id: 1,
            at: on_belt(-0.5, 0.0, BELT_TOP + 0.05),
            radius: 0.05,
            ore: true,
            place: Where::Belt,
            seed: 0,
            gone: 0.0,
        };
        m.rocks.push(rock);
        // The arm out over the belt, the tentacle hanging onto it just
        // downstream of the rock.
        let (spot, ahead, side) = frame();
        let wrist = spot + ahead * 0.35 + Vec3::Y * 1.15;
        let arm = Arm {
            elbow: wrist - ahead * tentacle::FOREARM,
            wrist,
            point: (ahead - Vec3::Y * 1.2).normalize(),
            up: Vec3::Y,
        };
        let _ = side;
        let mut t = Tentacle::new(arm);
        let blocks = blocks();
        let mut time = 0.0;
        for _ in 0..(4.0 / DT) as usize {
            let balls = m.balls();
            let world = World {
                blocks: &blocks,
                balls: &balls,
            };
            t.set_load(m.load(0));
            t.step(DT, arm, world, None);
            let trigger = if time >= pull { 1.0 } else { 0.0 };
            m.step(DT, [trigger, 0.0], [Some(&t), None]);
            time += DT;
        }
        m
    }

    #[test]
    fn the_suckers_bite_only_when_fired_as_the_rock_touches() {
        // The rock reaches the tentacle at about 1.6 s.
        let early = bite_at(0.2);
        assert!(early.held(0).is_none(), "fired early, it still bit");
        let timely = (0..12)
            .map(|k| 1.2 + k as f32 * 0.1)
            .find(|&t| bite_at(t).held(0).is_some());
        assert!(timely.is_some(), "never bit, whenever fired");
    }
}
