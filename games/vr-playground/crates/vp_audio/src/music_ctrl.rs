//! Area and mood music controller built read-only over `crates/music`.
//!
//! Pre-generates all 6 `(Bow | Gun) x (Intro | Gameplay | Victory)` songs once
//! off the audio thread, cues each past quiet intro bars, handles smooth ~0.4 s
//! crossfades on area/mood transitions, outputs silence in `AreaMusic::Hub`,
//! and smoothly ducks by -9 dB while a character is speaking.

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

fn build_player(genre: &str, seed: u32, settings: &Settings, sr: f64) -> (SongPlayer, u32) {
    let song = generate(genre, seed, settings)
        .unwrap_or_else(|| generate("synthwave", seed, settings).expect("synthwave genre exists"));
    let (cue_bar, loop_end) = cue_and_loop_bars(&song);
    let mut player = SongPlayer::new(seed, sr);
    player.set_song(song);
    player.set_energy(1.0);
    if loop_end > cue_bar {
        player.set_loop(Some((cue_bar, loop_end)));
    }
    player.play(cue_bar, 0.0);

    // Pre-warm one block off the audio thread so drum lane caches & internal
    // event buffers initialize before real-time playback starts.
    let mut warm_l = [0.0f32; BLOCK_FRAMES];
    let mut warm_r = [0.0f32; BLOCK_FRAMES];
    for _ in 0..8 {
        player.process(&mut warm_l, &mut warm_r);
    }
    player.play(cue_bar, 0.0);

    (player, cue_bar)
}

/// Manages the 6 pre-generated music tracks, crossfading, and speech ducking.
pub struct MusicController {
    players: [SongPlayer; SLOT_COUNT],
    cue_bars: [u32; SLOT_COUNT],
    area: AreaMusic,
    mood: MusicMood,
    current: Option<usize>,
    previous: Option<usize>,
    xfade: f32,
    xfade_step: f32,
    duck_active: bool,
    duck_gain: f32,
    duck_attack: f32,
    duck_release: f32,
    cur_l: [f32; BLOCK_FRAMES],
    cur_r: [f32; BLOCK_FRAMES],
    prev_l: [f32; BLOCK_FRAMES],
    prev_r: [f32; BLOCK_FRAMES],
}

impl MusicController {
    /// Generates all 6 songs once (call off the audio thread) and primes their
    /// `SongPlayer`s at `sample_rate`.
    pub fn new(sample_rate: u32) -> Self {
        let sr = sample_rate as f64;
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

        let mut players_vec = Vec::with_capacity(SLOT_COUNT);
        let mut cue_bars = [0u32; SLOT_COUNT];
        for (i, (genre, seed, settings)) in specs.iter().enumerate() {
            let (player, cue) = build_player(genre, *seed, settings, sr);
            players_vec.push(player);
            cue_bars[i] = cue;
        }
        let players: [SongPlayer; SLOT_COUNT] = players_vec
            .try_into()
            .unwrap_or_else(|_| unreachable!("exactly 6 players created"));

        let sr_f = sample_rate as f32;
        Self {
            players,
            cue_bars,
            area: AreaMusic::Hub,
            mood: MusicMood::Intro,
            current: None,
            previous: None,
            xfade: 1.0,
            xfade_step: 1.0 / (XFADE_SECS * sr_f),
            duck_active: false,
            duck_gain: 1.0,
            duck_attack: 1.0 - (-1.0 / (0.035 * sr_f)).exp(),
            duck_release: 1.0 - (-1.0 / (0.160 * sr_f)).exp(),
            cur_l: [0.0; BLOCK_FRAMES],
            cur_r: [0.0; BLOCK_FRAMES],
            prev_l: [0.0; BLOCK_FRAMES],
            prev_r: [0.0; BLOCK_FRAMES],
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

    /// Switches target area/mood with a smooth ~0.4 s crossfade.
    pub fn set_music(&mut self, area: AreaMusic, mood: MusicMood) {
        self.area = area;
        self.mood = mood;
        let next = slot_index(area, mood);
        if next == self.current {
            return;
        }
        self.previous = self.current;
        self.current = next;
        if let Some(idx) = next {
            let cue = self.cue_bars[idx];
            if !self.players[idx].playing() {
                self.players[idx].play(cue, 0.0);
            }
        }
        self.xfade = 0.0;
    }

    /// Enables or disables smooth -9 dB speech ducking.
    pub fn set_ducking(&mut self, active: bool) {
        self.duck_active = active;
    }

    /// Renders `frames` (`<= BLOCK_FRAMES`) stereo samples into `out_l` and
    /// `out_r` (overwriting them). Never allocates or locks.
    pub fn process_block(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        let frames = out_l.len().min(out_r.len()).min(BLOCK_FRAMES);
        if frames == 0 {
            return;
        }

        // Fast path: Hub silence with no active crossfade tail.
        if self.current.is_none() && self.previous.is_none() {
            out_l[..frames].fill(0.0);
            out_r[..frames].fill(0.0);
            self.advance_duck(frames);
            return;
        }

        let has_cur = if let Some(idx) = self.current {
            self.players[idx].process(&mut self.cur_l[..frames], &mut self.cur_r[..frames]);
            true
        } else {
            false
        };

        let has_prev = if self.xfade < 1.0 {
            if let Some(idx) = self.previous {
                self.players[idx].process(&mut self.prev_l[..frames], &mut self.prev_r[..frames]);
                true
            } else {
                false
            }
        } else {
            self.previous = None;
            false
        };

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

            let (g_cur, g_prev) = if self.xfade < 1.0 {
                self.xfade = (self.xfade + self.xfade_step).min(1.0);
                let angle = self.xfade * FRAC_PI_2;
                (angle.sin(), angle.cos())
            } else {
                (1.0, 0.0)
            };

            let mut l = 0.0f32;
            let mut r = 0.0f32;
            if has_cur {
                l += self.cur_l[i] * g_cur;
                r += self.cur_r[i] * g_cur;
            }
            if has_prev {
                l += self.prev_l[i] * g_prev;
                r += self.prev_r[i] * g_prev;
            }

            let gain = self.duck_gain * MUSIC_BUS_GAIN;
            out_l[i] = l * gain;
            out_r[i] = r * gain;
        }

        if self.xfade >= 1.0 {
            self.previous = None;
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
