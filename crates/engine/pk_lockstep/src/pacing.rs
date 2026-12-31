//! The frame-to-tick arithmetic of a fixed-tick loop, with no engine and no
//! clock: the caller measures the frame and this says how many ticks to
//! run. It is the loop of Midnight Playground's `play/session.rs` with the
//! simulation taken out, so the kit's session, a headless runner and a test
//! share one definition of "how many ticks does this frame get".
//!
//! The rules (Midnight's SPEC 4.1, which snowboarding's loop matches):
//!
//! - A frame's time is clamped to `max_frame` before it is added to the
//!   accumulator; a longer frame (a stall, a backgrounded tab) does not
//!   produce a burst of ticks, the game slows down instead.
//! - At most `max_ticks` run per frame.
//! - A negative frame time (a clock that went back) and a NaN add nothing.
//! - A hair of tolerance (`1e-9` s) on the comparison, so that a frame of
//!   exactly `max_ticks * dt` runs `max_ticks` ticks whatever the rounding.
//! - What is left in the accumulator, as a fraction of a tick, is how far
//!   the drawn frame sits between the previous tick and the current one.
//!
//! "The previous tick" is the trap. It is the state one tick before the
//! current one, not the state the last frame ended on: a frame that runs
//! four ticks must draw between the third's end and the fourth's. A loop
//! that keeps the state from before the frame's *first* tick and blends
//! by the same fraction draws anywhere between a frame ago and now, a
//! different place each frame, and everything that moves judders (Rover
//! did, at four ticks a frame: its DECISIONS R8). So a loop should not
//! keep that pair itself: [`Tween`] keeps it, and [`Evenness`] with
//! [`frames`] is the test that a loop's drawn motion is even at the
//! displays' rates with ragged frame times.

/// The tolerance on "a whole tick has accumulated".
pub const EPS: f64 = 1e-9;

/// The loop's three constants.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pacing {
    /// The tick, s.
    pub dt: f64,
    /// Most ticks in one frame.
    pub max_ticks: u32,
    /// The longest frame time credited to the accumulator, s.
    pub max_frame: f64,
}

impl Pacing {
    pub const fn new(dt: f64, max_ticks: u32, max_frame: f64) -> Pacing {
        Pacing {
            dt,
            max_ticks,
            max_frame,
        }
    }

    /// `max_ticks` ticks of a simulation's `DT`, and a frame clamp of
    /// exactly that long (Midnight's six ticks and 1/20 s).
    pub fn of<S: crate::Simulation>(max_ticks: u32) -> Pacing {
        Pacing::new(S::DT, max_ticks, S::DT * f64::from(max_ticks))
    }

    /// Credits a frame and returns the ticks to run; `acc` is the time not
    /// yet stepped, which the caller keeps between frames.
    pub fn advance(&self, acc: &mut f64, frame_dt: f64) -> u32 {
        advance(acc, frame_dt, self.dt, self.max_ticks, self.max_frame)
    }

    /// How far the frame is from the previous tick (0) to the current (1).
    pub fn alpha(&self, acc: f64) -> f64 {
        alpha(acc, self.dt)
    }
}

/// Credits `frame_dt` (clamped to `0..=max_frame`, NaN as 0) to `acc`,
/// takes as many whole ticks of `dt` out of it as it holds, up to
/// `max_ticks`, and returns how many.
pub fn advance(acc: &mut f64, frame_dt: f64, dt: f64, max_ticks: u32, max_frame: f64) -> u32 {
    let credit = if frame_dt.is_nan() {
        0.0
    } else {
        frame_dt.clamp(0.0, max_frame)
    };
    *acc += credit;
    let mut n = 0;
    while *acc >= dt - EPS && n < max_ticks {
        *acc -= dt;
        n += 1;
    }
    n
}

/// The unstepped part of a tick, 0..=1.
pub fn alpha(acc: f64, dt: f64) -> f64 {
    if acc.is_nan() {
        0.0
    } else {
        (acc / dt).clamp(0.0, 1.0)
    }
}

/// A frame loop whole: the accumulator, and the two states a frame is drawn
/// between, which are always one tick apart.
///
/// `P` is whatever the drawing needs of a state (a pose, a few of them, a
/// whole state): the loop takes it with `snap`, at most twice a frame
/// however many ticks the frame runs.
///
/// ```
/// use pk_lockstep::pacing::{Pacing, Tween};
///
/// // A "simulation" that counts its ticks, at 240 Hz.
/// let mut ticks = 0u32;
/// let mut tween = Tween::new(Pacing::new(1.0 / 240.0, 24, 0.1), ticks);
/// let n = tween.frame(1.0 / 60.0 + 0.001, &mut ticks, |t| *t += 1, |t| *t);
/// assert_eq!(n, 4);
/// // The frame is drawn between the last two ticks, not across all four.
/// assert_eq!((*tween.prev(), *tween.curr()), (3, 4));
/// assert!((tween.alpha() - 0.24).abs() < 1e-6);
/// ```
#[derive(Clone, Debug)]
pub struct Tween<P> {
    pacing: Pacing,
    acc: f64,
    prev: P,
    curr: P,
}

impl<P: Clone> Tween<P> {
    /// A loop standing at `first`, with nothing accumulated.
    pub fn new(pacing: Pacing, first: P) -> Tween<P> {
        Tween {
            pacing,
            acc: 0.0,
            prev: first.clone(),
            curr: first,
        }
    }

    /// One frame of `frame_dt` seconds: runs `step` for each tick that came
    /// due (see [`advance`]) and returns how many. `snap` reads what is
    /// drawn out of the simulation.
    pub fn frame<S: ?Sized>(
        &mut self,
        frame_dt: f64,
        sim: &mut S,
        mut step: impl FnMut(&mut S),
        snap: impl Fn(&S) -> P,
    ) -> u32 {
        let n = self.pacing.advance(&mut self.acc, frame_dt);
        for k in 0..n {
            if k + 1 == n {
                // What the last tick starts from: the state already held
                // if it is the frame's only tick.
                self.prev = if k == 0 { self.curr.clone() } else { snap(sim) };
            }
            step(sim);
        }
        if n > 0 {
            self.curr = snap(sim);
        }
        n
    }

    /// How far the frame is from [`Tween::prev`] (0) to [`Tween::curr`] (1).
    pub fn alpha(&self) -> f64 {
        self.pacing.alpha(self.acc)
    }

    /// The state one tick before the current one.
    pub fn prev(&self) -> &P {
        &self.prev
    }

    /// The state after the last tick.
    pub fn curr(&self) -> &P {
        &self.curr
    }

    /// A cut: the simulation was put somewhere else (a reset, a teleport, a
    /// new level), so nothing is drawn between the old place and the new.
    /// The accumulated time is kept.
    pub fn cut(&mut self, at: P) {
        self.prev = at.clone();
        self.curr = at;
    }

    pub fn pacing(&self) -> Pacing {
        self.pacing
    }

    /// A new tick length (a simulation whose rate was changed), kept with
    /// the time already accumulated.
    pub fn set_pacing(&mut self, pacing: Pacing) {
        self.pacing = pacing;
    }
}

/// The display rates a loop's test should cover, Hz.
pub const DISPLAYS: [f64; 4] = [60.0, 90.0, 120.0, 144.0];

/// Frame times for a test: a display at `hz`, each frame late or early by
/// up to `jitter` seconds (uniform), the same for the same `seed`. A real
/// browser's frames are a millisecond or two ragged; a phone's worse.
pub fn frames(hz: f64, jitter: f64, seed: u32) -> impl Iterator<Item = f64> {
    let mut rng = pk_math::Mulberry32::new(seed);
    std::iter::repeat_with(move || {
        let wobble = (rng.next_f64() * 2.0 - 1.0) * jitter;
        (1.0 / hz + wobble).max(1e-4)
    })
}

/// How evenly something drawn moves: for a test that runs a game's own
/// frame loop with [`frames`] and looks at what would be on screen.
///
/// Each frame, tell it how long the frame was and how far the drawn thing
/// moved, and how fast the thing was really going. A sound loop's drawn
/// motion is `speed * dt` every frame, whatever the frame times; a loop
/// that blends between the wrong states stands still on some frames and
/// moves double on others.
///
/// ```
/// use pk_lockstep::pacing::{Evenness, Pacing, Tween, frames};
///
/// let mut ticks = 0u32;
/// let pacing = Pacing::new(1.0 / 240.0, 24, 0.1);
/// let mut tween = Tween::new(pacing, 0.0f64);
/// let mut even = Evenness::default();
/// let mut last = None;
/// for dt in frames(60.0, 0.002, 1).take(600) {
///     // The drawn thing: the simulation's own time, which moves at 1.
///     tween.frame(dt, &mut ticks, |t| *t += 1, |t| f64::from(*t) / 240.0);
///     let drawn = tween.prev() + (tween.curr() - tween.prev()) * tween.alpha();
///     // (Not the first frame: the loop starts a tick behind, and stays so.)
///     if let Some(last) = last {
///         even.frame(dt, drawn - last, 1.0);
///     }
///     last = Some(drawn);
/// }
/// assert!(even.worst() < 1e-6, "{even:?}");
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Evenness {
    frames: u32,
    worst: f64,
    sum: f64,
}

impl Evenness {
    /// A frame of `dt` seconds in which the drawn thing moved `moved` while
    /// really going at `speed` (in `moved`'s unit a second).
    pub fn frame(&mut self, dt: f64, moved: f64, speed: f64) {
        let off = (moved / (speed * dt) - 1.0).abs();
        self.frames += 1;
        self.sum += off;
        if off > self.worst || off.is_nan() {
            self.worst = off;
        }
    }

    /// The worst frame: how far its motion was from the true one, as a
    /// share of the true one (0 is even; 1 is a frame that stood still or
    /// moved double). NaN if a frame's numbers were.
    pub fn worst(&self) -> f64 {
        self.worst
    }

    /// The same, averaged over the frames.
    pub fn mean(&self) -> f64 {
        if self.frames == 0 {
            0.0
        } else {
            self.sum / f64::from(self.frames)
        }
    }

    pub fn frames(&self) -> u32 {
        self.frames
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a loop draws of a simulation that counts ticks: its time, s.
    fn drawn(t: &Tween<f64>) -> f64 {
        t.prev() + (t.curr() - t.prev()) * t.alpha()
    }

    #[test]
    fn a_tween_draws_evenly_at_every_display_and_tick_rate() {
        for tick_hz in [60.0, 120.0, 240.0, 1000.0] {
            for hz in DISPLAYS {
                for jitter in [0.0, 0.0003, 0.001, 0.003] {
                    let pacing = Pacing::new(1.0 / tick_hz, 200, 0.1);
                    let mut ticks = 0u32;
                    let mut tween = Tween::new(pacing, 0.0);
                    let mut even = Evenness::default();
                    let (mut last, mut real) = (0.0, 0.0);
                    for dt in frames(hz, jitter, 7).take(2000) {
                        tween.frame(dt, &mut ticks, |t| *t += 1, |t| f64::from(*t) / tick_hz);
                        real += dt;
                        let d = drawn(&tween);
                        let was = std::mem::replace(&mut last, d);
                        // The loop starts a tick behind what has passed (it
                        // stands at the start for the first tick's time),
                        // and stays so.
                        if real - dt < 1.0 / tick_hz + EPS {
                            continue;
                        }
                        even.frame(dt, d - was, 1.0);
                        let lag = real - d;
                        assert!(
                            (lag - 1.0 / tick_hz).abs() < 1e-9,
                            "{tick_hz} Hz ticks at {hz} Hz: lag {lag}"
                        );
                        assert!((tween.curr() - tween.prev() - 1.0 / tick_hz).abs() < 1e-12);
                    }
                    assert!(
                        even.worst() < 1e-6,
                        "{tick_hz} Hz ticks at {hz} Hz, jitter {jitter}: {even:?}"
                    );
                }
            }
        }
    }

    /// The loop the note at the top warns of, so the check is known to see
    /// it: the state from before the frame's first tick, blended by the
    /// fraction of one tick.
    #[test]
    fn evenness_sees_a_loop_that_keeps_the_frames_first_state() {
        let pacing = Pacing::new(1.0 / 240.0, 24, 0.1);
        let (mut acc, mut ticks) = (0.0, 0u32);
        let (mut prev, mut curr) = (0.0f64, 0.0f64);
        let mut even = Evenness::default();
        let mut last = 0.0;
        for dt in frames(60.0, 0.001, 7).take(2000) {
            let n = pacing.advance(&mut acc, dt);
            if n > 0 {
                prev = curr;
                ticks += n;
                curr = f64::from(ticks) / 240.0;
            }
            let d = prev + (curr - prev) * pacing.alpha(acc);
            even.frame(dt, d - last, 1.0);
            last = d;
        }
        assert!(even.worst() > 0.9, "{even:?}");
        assert!(even.mean() > 0.1, "{even:?}");
    }

    #[test]
    fn a_tween_snaps_twice_a_frame_at_most_and_cuts_clean() {
        use std::cell::Cell;
        let snaps = Cell::new(0);
        let mut ticks = 0u32;
        let mut tween = Tween::new(Pacing::new(1.0 / 240.0, 24, 0.1), 0u32);
        let n = tween.frame(
            0.05,
            &mut ticks,
            |t| *t += 1,
            |t| {
                snaps.set(snaps.get() + 1);
                *t
            },
        );
        assert_eq!((n, snaps.get()), (12, 2));
        assert_eq!((*tween.prev(), *tween.curr()), (11, 12));
        // One tick: the held state is the previous one, one snap.
        snaps.set(0);
        let n = tween.frame(
            1.0 / 240.0,
            &mut ticks,
            |t| *t += 1,
            |t| {
                snaps.set(snaps.get() + 1);
                *t
            },
        );
        assert_eq!((n, snaps.get()), (1, 1));
        assert_eq!((*tween.prev(), *tween.curr()), (12, 13));
        // No tick: nothing moves.
        let n = tween.frame(0.0, &mut ticks, |t| *t += 1, |t| *t);
        assert_eq!((n, *tween.prev(), *tween.curr()), (0, 12, 13));
        // A stall runs the most ticks a frame may and no more.
        let n = tween.frame(3.0, &mut ticks, |t| *t += 1, |t| *t);
        assert_eq!(n, 24);
        tween.cut(500);
        assert_eq!((*tween.prev(), *tween.curr()), (500, 500));
    }
}
