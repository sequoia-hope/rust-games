//! The frame's time from the display, on the web.
//!
//! Bevy times a frame by an `Instant` its render side takes when it has
//! finished drawing (`bevy_render`'s `send_time`). Natively that follows a
//! presentation that waits for the display, so it is the display's pace.
//! In a browser nothing waits: the stamp is taken when the frame's CPU work
//! happens to end, and a frame that took 4 ms of work followed by one that
//! took 9 gives the game 21.7 ms and then 11.7 for two frames the display
//! shows 16.7 ms apart. Everything that moves by `dt` then moves 30 % too
//! far and 30 % too little on frames that are, on the screen, evenly
//! spaced: a judder no frame-time graph shows, because no frame was late.
//! (Measured in Rover's web build, headless Chrome at 60 Hz: the display's
//! intervals within 0.1 ms of each other, the game's `dt` from 10.5 to
//! 24.6 ms, more than a millisecond off on 28 % of frames. The kit's D17.)
//!
//! The browser knows when the frame is for: `document.timeline.currentTime`
//! is the time of the frame being produced, the same number
//! `requestAnimationFrame` hands its callbacks, and it advances by the
//! display's interval. [`DisplayClockPlugin`] gives Bevy's clock that
//! time's advance each frame (`TimeUpdateStrategy::ManualDuration`), so
//! `Time`, `Time<Real>` and `Time<Virtual>` step with the display.
//! `ClientPlugins` adds it on the web; natively there is nothing to do.
//!
//! It keeps the clock *locked* to the display's rather than adding up
//! differences: each frame the clock is advanced to where the display's
//! time says it should be. An update outside a frame (the same display
//! time twice), or a browser with no timeline, falls back to Bevy's own
//! stamp for that update, and the next frame makes up the difference.

use std::time::Duration;

use bevy::prelude::*;
use bevy::time::{TimeSystems, TimeUpdateStrategy};

/// Steps Bevy's clock with the display's frame time (the web only; added
/// by `ClientPlugins`). Leave it out with
/// `ClientPlugins.build().disable::<DisplayClockPlugin>()`.
pub struct DisplayClockPlugin;

impl Plugin for DisplayClockPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DisplayClock>()
            .add_systems(First, follow_display.before(TimeSystems));
    }
}

/// The lock between the display's time and Bevy's, and how often it held.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct DisplayClock {
    /// The display's time (s) and Bevy's real time (s) when the lock began.
    base: Option<(f64, f64)>,
    /// The display's time at the last update, s.
    last: Option<f64>,
    /// Updates stepped by the display's time.
    pub display: u64,
    /// Updates left to Bevy's own stamp (no timeline, an update between
    /// frames, the first).
    pub fallback: u64,
}

impl DisplayClock {
    /// What to step the clock by for an update at the display's time
    /// `now` (s), Bevy's real time standing at `elapsed` (s): `None` to
    /// leave the update to Bevy's own stamp.
    pub fn step(&mut self, now: Option<f64>, elapsed: f64) -> Option<Duration> {
        let step = now.and_then(|now| {
            let (base_now, base_elapsed) = *self.base.get_or_insert((now, elapsed));
            let fresh = self.last != Some(now);
            self.last = Some(now);
            // Where the display's time says the clock should be, less
            // where it is.
            let due = base_elapsed + (now - base_now) - elapsed;
            (fresh && due > 0.0 && due.is_finite()).then(|| Duration::from_secs_f64(due))
        });
        match step {
            Some(_) => self.display += 1,
            None => self.fallback += 1,
        }
        step
    }
}

fn follow_display(
    real: Res<Time<Real>>,
    mut clock: ResMut<DisplayClock>,
    mut strategy: ResMut<TimeUpdateStrategy>,
) {
    *strategy = match clock.step(frame_time(), real.elapsed_secs_f64()) {
        Some(step) => TimeUpdateStrategy::ManualDuration(step),
        None => TimeUpdateStrategy::Automatic,
    };
}

/// The time of the frame being produced, s: `document.timeline.currentTime`.
#[cfg(target_arch = "wasm32")]
pub fn frame_time() -> Option<f64> {
    use wasm_bindgen::JsValue;
    let document = web_sys::window()?.document()?;
    let timeline = js_sys::Reflect::get(&document, &JsValue::from_str("timeline")).ok()?;
    if timeline.is_undefined() || timeline.is_null() {
        return None;
    }
    let ms = js_sys::Reflect::get(&timeline, &JsValue::from_str("currentTime"))
        .ok()?
        .as_f64()?;
    ms.is_finite().then_some(ms / 1000.0)
}

/// Natively there is no display clock to read: Bevy's own stamp stands.
#[cfg(not(target_arch = "wasm32"))]
pub fn frame_time() -> Option<f64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A clock stepped as Bevy's would be: by the step given, or by a
    /// stamp of its own.
    fn run(clock: &mut DisplayClock, elapsed: &mut f64, now: Option<f64>, own: f64) -> f64 {
        let dt = clock.step(now, *elapsed).map_or(own, |d| d.as_secs_f64());
        *elapsed += dt;
        dt
    }

    #[test]
    fn the_clock_steps_by_the_displays_interval_whatever_its_own_stamp_says() {
        let mut clock = DisplayClock::default();
        let mut elapsed = 3.0;
        // The first update only starts the lock.
        assert_eq!(run(&mut clock, &mut elapsed, Some(10.0), 0.0), 0.0);
        for k in 1..=600 {
            // Bevy's own stamp would be ragged; it is not used.
            let own = if k % 2 == 0 { 0.0217 } else { 0.0117 };
            let dt = run(
                &mut clock,
                &mut elapsed,
                Some(10.0 + f64::from(k) / 60.0),
                own,
            );
            assert!((dt - 1.0 / 60.0).abs() < 1e-9, "frame {k}: {dt}");
        }
        assert!((elapsed - 13.0).abs() < 1e-9);
        assert_eq!((clock.display, clock.fallback), (600, 1));
    }

    #[test]
    fn an_update_between_frames_is_bevys_and_the_next_frame_makes_it_up() {
        let mut clock = DisplayClock::default();
        let mut elapsed = 0.0;
        run(&mut clock, &mut elapsed, Some(1.0), 0.0);
        run(&mut clock, &mut elapsed, Some(1.016), 0.0);
        // The same display time again (an update the browser ran outside
        // a frame): Bevy's stamp, here 5 ms.
        assert_eq!(run(&mut clock, &mut elapsed, Some(1.016), 0.005), 0.005);
        // The next frame gives only what is still due.
        let dt = run(&mut clock, &mut elapsed, Some(1.032), 0.0);
        assert!((dt - 0.011).abs() < 1e-9, "{dt}");
        assert!((elapsed - 0.032).abs() < 1e-9);
        // A browser with no timeline: always Bevy's.
        let mut none = DisplayClock::default();
        assert_eq!(none.step(None, 1.0), None);
        assert_eq!((none.display, none.fallback), (0, 1));
    }

    #[test]
    fn a_clock_that_ran_ahead_waits_for_the_display() {
        let mut clock = DisplayClock::default();
        let mut elapsed = 0.0;
        run(&mut clock, &mut elapsed, Some(1.0), 0.0);
        // Bevy's stamp ran a whole 50 ms on an update between frames.
        run(&mut clock, &mut elapsed, Some(1.0), 0.050);
        // Nothing is due at the next frame, or the one after; then the
        // display's time passes the clock's and it steps again.
        assert_eq!(clock.step(Some(1.016), elapsed), None);
        assert_eq!(clock.step(Some(1.032), elapsed), None);
        let step = clock.step(Some(1.064), elapsed).unwrap();
        assert!((step.as_secs_f64() - 0.014).abs() < 1e-9);
    }
}
