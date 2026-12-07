//! Area and mood music controller built read-only over `crates/music`.
//!
//! Pre-renders all 6 `(Bow | Gun) x (Intro | Gameplay | Victory)` looping
//! stereo PCM buffers once off the audio thread at startup, outputs silence in
//! `AreaMusic::Hub`, handles click-free ~0.4 s equal-power crossfades across
//! area/mood transitions (including mid-crossfade changes and automatic rewind on
//! re-entry), and smoothly ducks by -9 dB while a character is speaking.
//! Real-time playback (`process_block`) performs zero allocations, zero locks,
//! and never calls into `crates/music`.

use std::f32::consts::FRAC_PI_2;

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

const SLOT_COUNT: usize = 6;
/// Pre-rendered seamless loop length in seconds per track.
const LOOP_SECS: f32 = 12.0;
/// Short boundary crossfade for seamless wraparound without clicks.
const LOOP_XFADE_SECS: f32 = 0.08;
/// Smooth crossfade duration in seconds on area or mood changes.
const XFADE_SECS: f32 = 0.4;
/// Music gain reduction during character speech (-9 dB = 10^(-9/20) ≈ 0.3548).
pub const SPEECH_DUCK_GAIN: f32 = 0.354_813_4;
/// Nominal music bus trim so music sits cleanly under SFX and below -1.0 dBFS.
const MUSIC_BUS_GAIN: f32 = 0.55;

#[inline]
fn slot_index(area: AreaMusic, mood: MusicMood) -> Option<usize> {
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
/// PCM vector, then drops `SongPlayer` completely before audio playback starts.
fn render_track(genre: &str, seed: u32, settings: &Settings, sr: u32) -> Vec<[i16; 2]> {
    let song = generate(genre, seed, settings)
        .unwrap_or_else(|| generate("synthwave", seed, settings).expect("synthwave genre exists"));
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
    pcm
}

/// Manages the 6 pre-rendered music buffers, click-free crossfades, and speech ducking.
pub struct MusicController {
    tracks: [Vec<[i16; 2]>; SLOT_COUNT],
    cursors: [usize; SLOT_COUNT],
    gains: [f32; SLOT_COUNT],
    area: AreaMusic,
    mood: MusicMood,
    current: Option<usize>,
    xfade_step: f32,
    duck_active: bool,
    duck_gain: f32,
    duck_attack: f32,
    duck_release: f32,
}

impl MusicController {
    /// Pre-generates and pre-renders all 6 music tracks once (call off the
    /// audio thread) at `sample_rate`.
    pub fn new(sample_rate: u32) -> Self {
        let sr = sample_rate.max(8_000);
        let default_settings = Settings::default();
        let bow_victory_settings = Settings {
            mode: Some(4), // Ionian major for triumphant mountain victory
            bpm: Some(106.0),
            ..Settings::default()
        };
        let specs: [(&str, u32, Settings); SLOT_COUNT] = [
            // (Bow, Intro): warm alpine fingerpicked acoustic guitar
            ("acoustic", 101, default_settings),
            // (Bow, Gameplay): heroic orchestral ridge score
            ("orchestral", 202, default_settings),
            // (Bow, Victory): bright major orchestral fanfare
            ("orchestral", 303, bow_victory_settings),
            // (Gun, Intro): twilight industrial synthwave
            ("synthwave", 404, default_settings),
            // (Gun, Gameplay): high-energy outrun drone defense
            ("outrun", 505, default_settings),
            // (Gun, Victory): euphoric uplifting victory anthem
            ("uplifting", 606, default_settings),
        ];

        let mut tracks_vec = Vec::with_capacity(SLOT_COUNT);
        for (genre, seed, settings) in &specs {
            tracks_vec.push(render_track(genre, *seed, settings, sr));
        }
        let tracks: [Vec<[i16; 2]>; SLOT_COUNT] = tracks_vec
            .try_into()
            .unwrap_or_else(|_| unreachable!("exactly 6 tracks created"));

        let sr_f = sr as f32;
        Self {
            tracks,
            cursors: [0; SLOT_COUNT],
            gains: [0.0; SLOT_COUNT],
            area: AreaMusic::Hub,
            mood: MusicMood::Intro,
            current: None,
            xfade_step: 1.0 / (XFADE_SECS * sr_f),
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
        }
    }

    /// Enables or disables smooth -9 dB speech ducking.
    pub fn set_ducking(&mut self, active: bool) {
        self.duck_active = active;
    }

    /// Renders `frames` (`<= BLOCK_FRAMES`) stereo samples into `out_l` and
    /// `out_r` (overwriting them). Strictly allocation-free and lock-free.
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
            let track = &self.tracks[slot];
            let len = track.len();
            let mut cursor = self.cursors[slot];
            let mut gain = self.gains[slot];
            for i in 0..frames {
                if target_active {
                    gain = (gain + self.xfade_step).min(1.0);
                } else {
                    gain = (gain - self.xfade_step).max(0.0);
                }
                if gain > 0.0 && len > 0 {
                    let [sl, sr_s] = track[cursor];
                    let g = (gain * FRAC_PI_2).sin();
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
