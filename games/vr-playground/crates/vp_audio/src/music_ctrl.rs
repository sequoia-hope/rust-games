//! Area and mood music controller built read-only over `crates/music`.
//!
//! Supports both synchronous pre-rendering (`MusicController::new` for offline
//! renders and tests) and asynchronous lock-free background rendering via a
//! shared [`TrackBank`] (`MusicController::with_track_bank` for live startup).
//! Outputs silence in `AreaMusic::Hub`, handles click-free ~0.4 s equal-power
//! crossfades across area/mood transitions, smoothly fades in newly-arrived
//! background tracks over 1.0 s from frame 0, and smoothly ducks by -9 dB while
//! a character is speaking. Real-time playback (`process_block`) performs zero
//! allocations, zero deallocations, zero locks, and never calls into `crates/music`.

use std::f32::consts::FRAC_PI_2;
use std::ptr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU8, Ordering};

use music::generator::{Settings, generate};
use music::score::Song;
use music::song::SongPlayer;

use crate::mixer::BLOCK_FRAMES;

/// World area determining which musical palette plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AreaMusic {
    /// Quiet hub: outputs silence.
    Hub,
    /// Beacon Ridge (archery minigame): acoustic / orchestral palette.
    Bow,
    /// Relay Depot (pistol & drone defense minigame): synthwave / outrun / uplifting palette.
    Gun,
}

/// Dramatic state within a minigame area.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MusicMood {
    Intro,
    Gameplay,
    Victory,
}

pub(crate) const SLOT_COUNT: usize = 6;
/// Sentinel value in `TrackBank::priority` meaning no specific slot is prioritized.
const NO_PRIORITY: u8 = u8::MAX;
/// Pre-rendered seamless loop length in seconds per track.
const LOOP_SECS: f32 = 12.0;
/// Short boundary crossfade for seamless wraparound without clicks.
const LOOP_XFADE_SECS: f32 = 0.08;
/// Smooth crossfade duration in seconds on area or mood changes.
const XFADE_SECS: f32 = 0.4;
/// Smooth fade-in duration in seconds when a pending background track arrives.
const ARRIVE_FADE_SECS: f32 = 1.0;
/// Music gain reduction during character speech (-9 dB = 10^(-9/20) ≈ 0.3548).
pub const SPEECH_DUCK_GAIN: f32 = 0.354_813_4;
/// Nominal music bus trim so music sits cleanly under SFX and below -1.0 dBFS.
const MUSIC_BUS_GAIN: f32 = 0.55;

/// Maps an `(AreaMusic, MusicMood)` pair to its `0..6` track slot index (`None` for Hub).
#[inline]
pub fn slot_index(area: AreaMusic, mood: MusicMood) -> Option<usize> {
    match (area, mood) {
        (AreaMusic::Hub, _) => None,
        (AreaMusic::Bow, MusicMood::Intro) => Some(0),
        (AreaMusic::Bow, MusicMood::Gameplay) => Some(1),
        (AreaMusic::Bow, MusicMood::Victory) => Some(2),
        (AreaMusic::Gun, MusicMood::Intro) => Some(3),
        (AreaMusic::Gun, MusicMood::Gameplay) => Some(4),
        (AreaMusic::Gun, MusicMood::Victory) => Some(5),
    }
}

/// Pre-rendered seamlessly loopable stereo 16-bit PCM music buffer.
pub struct TrackBuf {
    samples: Box<[[i16; 2]]>,
}

impl TrackBuf {
    /// Wraps a stereo 16-bit PCM buffer into a [`TrackBuf`].
    pub fn new(samples: Box<[[i16; 2]]>) -> Self {
        Self { samples }
    }

    /// Returns the stereo PCM sample frames.
    #[inline]
    pub fn samples(&self) -> &[[i16; 2]] {
        &self.samples
    }

    /// Returns the number of stereo frames in this track.
    #[inline]
    pub fn len(&self) -> usize {
        self.samples.len()
    }

    /// Returns `true` if the buffer contains zero frames.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }
}

/// Lock-free, write-once bank of the 6 pre-rendered music tracks shared between
/// the background render worker and the real-time audio callback.
///
/// Each slot transitions at most once from null to a heap-allocated `TrackBuf`
/// via a Release store and is read with an Acquire load on the audio thread.
/// All non-null slots are freed exclusively in `Drop` when the final
/// `Arc<TrackBank>` drops on the main thread (after the audio stream has
/// stopped and the render worker has been joined).
pub struct TrackBank {
    slots: [AtomicPtr<TrackBuf>; SLOT_COUNT],
    priority: AtomicU8,
    stop: AtomicBool,
}

impl Default for TrackBank {
    fn default() -> Self {
        Self::new()
    }
}

impl TrackBank {
    /// Creates an empty track bank with all 6 slots pending (`null`).
    pub fn new() -> Self {
        Self {
            slots: [const { AtomicPtr::new(ptr::null_mut()) }; SLOT_COUNT],
            priority: AtomicU8::new(NO_PRIORITY),
            stop: AtomicBool::new(false),
        }
    }

    /// Hints to the background render worker which `(area, mood)` slot should
    /// be rendered next. Lock-free and allocation-free.
    #[inline]
    pub fn set_priority(&self, area: AreaMusic, mood: MusicMood) {
        let p = slot_index(area, mood).map_or(NO_PRIORITY, |idx| idx as u8);
        self.priority.store(p, Ordering::Release);
    }

    /// Returns the currently prioritized slot index (`0..6`), if any.
    #[inline]
    pub fn priority_slot(&self) -> Option<usize> {
        let p = self.priority.load(Ordering::Acquire) as usize;
        (p < SLOT_COUNT).then_some(p)
    }

    /// Signals the background render worker to abort promptly.
    #[inline]
    pub fn request_stop(&self) {
        self.stop.store(true, Ordering::Release);
    }

    /// Returns `true` if cancellation has been requested.
    #[inline]
    pub fn is_stopped(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }

    /// Direct reference to the stop flag for chunked cancellation inside `render_slot`.
    #[cfg(not(target_arch = "wasm32"))]
    #[inline]
    pub(crate) fn stop_flag(&self) -> &AtomicBool {
        &self.stop
    }

    /// Loads the raw pointer for `slot` with `Acquire` ordering (`null` if pending).
    #[inline]
    pub fn slot_ptr(&self, slot: usize) -> *mut TrackBuf {
        self.slots[slot].load(Ordering::Acquire)
    }

    /// Returns `true` if `slot` has finished rendering and is ready to play.
    #[inline]
    pub fn is_slot_ready(&self, slot: usize) -> bool {
        slot < SLOT_COUNT && !self.slots[slot].load(Ordering::Acquire).is_null()
    }

    /// Returns how many of the 6 slots are currently populated.
    pub fn ready_count(&self) -> usize {
        self.slots
            .iter()
            .filter(|s| !s.load(Ordering::Acquire).is_null())
            .count()
    }

    /// Publishes `buf` into `slot` (write-once, Release ordering).
    /// Returns `true` on success, or `false` if `slot` was out of range or already populated.
    pub fn publish(&self, slot: usize, buf: TrackBuf) -> bool {
        self.publish_boxed(slot, Box::new(buf))
    }

    /// Publishes an already-boxed [`TrackBuf`] into `slot` with zero allocations.
    /// Returns `true` on success, or `false` (dropping `buf` on the caller thread)
    /// if `slot` was out of range or already populated.
    pub fn publish_boxed(&self, slot: usize, buf: Box<TrackBuf>) -> bool {
        if slot >= SLOT_COUNT {
            return false;
        }
        let raw = Box::into_raw(buf);
        if self.slots[slot]
            .compare_exchange(ptr::null_mut(), raw, Ordering::Release, Ordering::Relaxed)
            .is_ok()
        {
            true
        } else {
            // SAFETY: `raw` was just produced by `Box::into_raw` and CAS failed,
            // so no other thread can observe it; free it immediately on the caller thread.
            unsafe {
                drop(Box::from_raw(raw));
            }
            false
        }
    }

    /// Picks the next unrendered slot, preferring the prioritized slot first
    /// and otherwise the lowest unrendered index in `0..6`.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn next_unrendered_slot(&self) -> Option<usize> {
        if let Some(prio) = self.priority_slot()
            && self.slots[prio].load(Ordering::Acquire).is_null()
        {
            return Some(prio);
        }
        (0..SLOT_COUNT).find(|&i| self.slots[i].load(Ordering::Acquire).is_null())
    }
}

impl Drop for TrackBank {
    fn drop(&mut self) {
        for slot in &mut self.slots {
            let ptr = *slot.get_mut();
            if !ptr.is_null() {
                // SAFETY: `Drop` has exclusive `&mut self` access after the final
                // `Arc<TrackBank>` drops (on the main thread, after the audio stream
                // stopped and the render worker joined). Every non-null pointer was
                // allocated via `Box::into_raw(Box::new(buf))`.
                unsafe {
                    drop(Box::from_raw(ptr));
                }
            }
        }
    }
}

/// Returns the `(genre, seed, Settings)` specification for slot `0..6`.
fn track_spec(slot: usize) -> (&'static str, u32, Settings) {
    let default_settings = Settings::default();
    let bow_victory_settings = Settings {
        mode: Some(4), // Ionian major for triumphant mountain victory
        bpm: Some(106.0),
        ..Settings::default()
    };
    match slot {
        // (Bow, Intro): warm alpine fingerpicked acoustic guitar
        0 => ("acoustic", 101, default_settings),
        // (Bow, Gameplay): heroic orchestral ridge score
        1 => ("orchestral", 202, default_settings),
        // (Bow, Victory): bright major orchestral fanfare
        2 => ("orchestral", 303, bow_victory_settings),
        // (Gun, Intro): twilight industrial synthwave
        3 => ("synthwave", 404, default_settings),
        // (Gun, Gameplay): high-energy outrun drone defense
        4 => ("outrun", 505, default_settings),
        // (Gun, Victory): euphoric uplifting victory anthem
        5 => ("uplifting", 606, default_settings),
        _ => unreachable!("slot index must be in 0..6"),
    }
}

/// Picks a non-quiet starting bar (first section with energy >= 0.45, falling
/// back to energy >= 0.4 or bar 4) and a loop end bar before any quiet outro.
fn cue_and_loop_bars(song: &Song) -> (u32, u32) {
    let cue = song
        .sections
        .iter()
        .find(|s| s.energy >= 0.45)
        .or_else(|| song.sections.iter().find(|s| s.energy >= 0.4))
        .map(|s| s.bar)
        .unwrap_or_else(|| 4.min(song.bars.saturating_sub(1)));

    let end = song
        .sections
        .iter()
        .rev()
        .find(|s| s.energy >= 0.4 && s.bar + s.bars > cue)
        .map(|s| s.bar + s.bars)
        .unwrap_or(song.bars)
        .max(cue + 4)
        .min(song.bars);

    (cue, end)
}

/// Renders one `SongPlayer` off-thread into a seamlessly loopable `i16` stereo
/// [`TrackBuf`], checking `stop` every `BLOCK_FRAMES` (128 frames) so shutdown
/// cancels promptly without waiting for a full render.
fn render_track(
    genre: &str,
    seed: u32,
    settings: &Settings,
    sr: u32,
    stop: Option<&AtomicBool>,
) -> Option<TrackBuf> {
    if stop.is_some_and(|flag| flag.load(Ordering::Acquire)) {
        return None;
    }

    let song = generate(genre, seed, settings)
        .unwrap_or_else(|| generate("synthwave", seed, settings).expect("synthwave genre exists"));

    if stop.is_some_and(|flag| flag.load(Ordering::Acquire)) {
        return None;
    }

    let (cue_bar, loop_end) = cue_and_loop_bars(&song);
    let mut player = SongPlayer::new(seed, sr as f64);
    player.set_song(song);
    player.set_energy(1.0);
    if loop_end > cue_bar {
        player.set_loop(Some((cue_bar, loop_end)));
    }
    player.play(cue_bar, 0.0);

    let main_frames = ((LOOP_SECS * sr as f32).round() as usize).max(BLOCK_FRAMES * 4);
    let xfade_frames = ((LOOP_XFADE_SECS * sr as f32).round() as usize)
        .max(BLOCK_FRAMES)
        .min(main_frames / 4);

    let total_render = main_frames + xfade_frames;
    let mut rendered = Vec::with_capacity(total_render);
    let mut block_l = [0.0f32; BLOCK_FRAMES];
    let mut block_r = [0.0f32; BLOCK_FRAMES];

    while rendered.len() < total_render {
        if stop.is_some_and(|flag| flag.load(Ordering::Acquire)) {
            return None;
        }
        let take = (total_render - rendered.len()).min(BLOCK_FRAMES);
        block_l[..take].fill(0.0);
        block_r[..take].fill(0.0);
        player.process(&mut block_l[..take], &mut block_r[..take]);
        // Drain any emitted engine events so SongPlayer's internal vec never grows unboundedly.
        let _ = player.take_events();
        for i in 0..take {
            rendered.push([block_l[i], block_r[i]]);
        }
    }

    if stop.is_some_and(|flag| flag.load(Ordering::Acquire)) {
        return None;
    }

    // Equal-power overlap the post-loop tail back onto the head for click-free looping.
    let mut pcm = Vec::with_capacity(main_frames);
    for (i, &[l, r]) in rendered[..main_frames].iter().enumerate() {
        let (sl, sr_sample) = if i < xfade_frames {
            let t = i as f32 / xfade_frames as f32;
            let [tl, tr] = rendered[main_frames + i];
            let g_head = (t * FRAC_PI_2).sin();
            let g_tail = (t * FRAC_PI_2).cos();
            (l * g_head + tl * g_tail, r * g_head + tr * g_tail)
        } else {
            (l, r)
        };
        let to_i16 = |x: f32| (x.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        pcm.push([to_i16(sl), to_i16(sr_sample)]);
    }
    Some(TrackBuf::new(pcm.into_boxed_slice()))
}

/// Renders one track slot (`0..6`) at `sample_rate`, returning `None` if `slot`
/// is out of bounds or cancelled via `stop`.
pub fn render_slot(slot: usize, sample_rate: u32, stop: Option<&AtomicBool>) -> Option<TrackBuf> {
    if slot >= SLOT_COUNT {
        return None;
    }
    let sr = sample_rate.max(8_000);
    let (genre, seed, settings) = track_spec(slot);
    render_track(genre, seed, &settings, sr, stop)
}

/// Manages the 6 music slots (either synchronously pre-rendered or arriving
/// asynchronously via [`TrackBank`]), click-free crossfades, 1.0 s arrival
/// fade-ins, and -9 dB speech ducking.
pub struct MusicController {
    bank: Arc<TrackBank>,
    cursors: [usize; SLOT_COUNT],
    gains: [f32; SLOT_COUNT],
    arriving: [bool; SLOT_COUNT],
    arrive_gains: [f32; SLOT_COUNT],
    area: AreaMusic,
    mood: MusicMood,
    current: Option<usize>,
    xfade_step: f32,
    arrive_step: f32,
    duck_active: bool,
    duck_gain: f32,
    duck_attack: f32,
    duck_release: f32,
}

impl MusicController {
    /// Pre-generates and pre-renders all 6 music tracks synchronously (call off
    /// the audio thread, e.g. for offline renders and automated tests) at `sample_rate`.
    pub fn new(sample_rate: u32) -> Self {
        let sr = sample_rate.max(8_000);
        let bank = Arc::new(TrackBank::new());
        for slot in 0..SLOT_COUNT {
            let buf =
                render_slot(slot, sr, None).expect("unstopped render_slot must always succeed");
            bank.publish(slot, buf);
        }
        Self::with_track_bank(sr, bank)
    }

    /// Constructs a controller backed by an asynchronously populated [`TrackBank`].
    ///
    /// Returns immediately without rendering any tracks; pending (`null`) slots
    /// output silence and fade in smoothly over 1.0 s from frame 0 once published.
    pub fn with_track_bank(sample_rate: u32, bank: Arc<TrackBank>) -> Self {
        let sr_f = sample_rate.max(8_000) as f32;
        Self {
            bank,
            cursors: [0; SLOT_COUNT],
            gains: [0.0; SLOT_COUNT],
            arriving: [false; SLOT_COUNT],
            arrive_gains: [1.0; SLOT_COUNT],
            area: AreaMusic::Hub,
            mood: MusicMood::Intro,
            current: None,
            xfade_step: 1.0 / (XFADE_SECS * sr_f),
            arrive_step: 1.0 / (ARRIVE_FADE_SECS * sr_f),
            duck_active: false,
            duck_gain: 1.0,
            duck_attack: 1.0 - (-1.0 / (0.035 * sr_f)).exp(),
            duck_release: 1.0 - (-1.0 / (0.160 * sr_f)).exp(),
        }
    }

    pub fn area(&self) -> AreaMusic {
        self.area
    }

    pub fn mood(&self) -> MusicMood {
        self.mood
    }

    pub fn is_ducking(&self) -> bool {
        self.duck_active
    }

    pub fn track_bank(&self) -> &Arc<TrackBank> {
        &self.bank
    }

    /// Switches target area/mood with a smooth, per-slot ramped ~0.4 s crossfade.
    pub fn set_music(&mut self, area: AreaMusic, mood: MusicMood) {
        self.area = area;
        self.mood = mood;
        let next = slot_index(area, mood);
        if next == self.current {
            return;
        }
        self.current = next;
        if let Some(idx) = next
            && self.gains[idx] <= 1e-5
        {
            // Track finished fading out: rewind cleanly to start on re-entry.
            self.cursors[idx] = 0;
            if self.bank.is_slot_ready(idx) {
                self.arriving[idx] = false;
                self.arrive_gains[idx] = 1.0;
            }
        }
    }

    /// Enables or disables smooth -9 dB speech ducking.
    pub fn set_ducking(&mut self, active: bool) {
        self.duck_active = active;
    }

    /// Renders `frames` (`<= BLOCK_FRAMES`) stereo samples into `out_l` and
    /// `out_r` (overwriting them). Strictly allocation-free, deallocation-free,
    /// and lock-free.
    pub fn process_block(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        let frames = out_l.len().min(out_r.len()).min(BLOCK_FRAMES);
        if frames == 0 {
            return;
        }

        out_l[..frames].fill(0.0);
        out_r[..frames].fill(0.0);

        let any_audible = self.current.is_some() || self.gains.iter().any(|&g| g > 0.0);
        if !any_audible {
            self.advance_duck(frames);
            return;
        }

        const INV_I16: f32 = 1.0 / 32767.0;
        for slot in 0..SLOT_COUNT {
            let target_active = self.current == Some(slot);
            if !target_active && self.gains[slot] <= 0.0 {
                continue;
            }
            let ptr = self.bank.slot_ptr(slot);
            if ptr.is_null() {
                // Pending background track: output silence and arm the 1.0 s arrival fade-in.
                self.arriving[slot] = true;
                self.arrive_gains[slot] = 0.0;
                self.gains[slot] = 0.0;
                continue;
            }
            // SAFETY: Every non-null pointer in `TrackBank` is published once via
            // `Box::into_raw` with Release ordering, loaded here with Acquire
            // ordering, and remains immutable and valid for the lifetime of `self.bank`.
            let track = unsafe { (&*ptr).samples() };
            let len = track.len();

            if self.arriving[slot] {
                // Track just became ready while active: start at frame 0 and
                // ramp in smoothly over 1.0 s via `arrive_gains[slot]`.
                self.arriving[slot] = false;
                self.cursors[slot] = 0;
                self.arrive_gains[slot] = 0.0;
                self.gains[slot] = if target_active { 1.0 } else { 0.0 };
            }

            let mut cursor = self.cursors[slot];
            let mut gain = self.gains[slot];
            let mut arrive_gain = self.arrive_gains[slot];
            for i in 0..frames {
                if target_active {
                    gain = (gain + self.xfade_step).min(1.0);
                    if arrive_gain < 1.0 {
                        arrive_gain = (arrive_gain + self.arrive_step).min(1.0);
                    }
                } else {
                    gain = (gain - self.xfade_step).max(0.0);
                }
                if gain > 0.0 && arrive_gain > 0.0 && len > 0 {
                    let [sl, sr_s] = track[cursor];
                    let g = (gain * FRAC_PI_2).sin() * arrive_gain;
                    out_l[i] += sl as f32 * INV_I16 * g;
                    out_r[i] += sr_s as f32 * INV_I16 * g;
                    cursor += 1;
                    if cursor >= len {
                        cursor = 0;
                    }
                }
            }
            self.cursors[slot] = cursor;
            self.gains[slot] = gain;
            self.arrive_gains[slot] = arrive_gain;
        }

        let duck_target = if self.duck_active {
            SPEECH_DUCK_GAIN
        } else {
            1.0
        };
        let duck_coeff = if duck_target < self.duck_gain {
            self.duck_attack
        } else {
            self.duck_release
        };

        for i in 0..frames {
            self.duck_gain += (duck_target - self.duck_gain) * duck_coeff;
            let bus = self.duck_gain * MUSIC_BUS_GAIN;
            out_l[i] *= bus;
            out_r[i] *= bus;
        }
    }

    fn advance_duck(&mut self, frames: usize) {
        let duck_target = if self.duck_active {
            SPEECH_DUCK_GAIN
        } else {
            1.0
        };
        let duck_coeff = if duck_target < self.duck_gain {
            self.duck_attack
        } else {
            self.duck_release
        };
        for _ in 0..frames {
            self.duck_gain += (duck_target - self.duck_gain) * duck_coeff;
        }
    }
}
