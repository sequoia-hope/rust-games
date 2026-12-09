//! Lock-free, zero-allocation stereo audio mixer and offline rendering wrapper.

use std::sync::Arc;

use glam::Vec3;

use crate::clips::ClipBank;
use crate::music_ctrl::{AreaMusic, MusicController, MusicMood, TrackBank};
use crate::ring::{RingConsumer, RingProducer, ring_buffer};
use crate::sfx::{
    CharacterVoice, LoopKind, LoopSlot, SfxVoice, SoundId, VoiceSynth, spatial_gains,
};

/// Fixed native & offline sample rate (48 kHz stereo).
pub const SAMPLE_RATE: u32 = 48_000;
/// Internal fixed block size in stereo frames (zero-alloc scratch buffers).
pub const BLOCK_FRAMES: usize = 128;
/// Pre-allocated simultaneous one-shot SFX voice slots.
pub const MAX_SFX_VOICES: usize = 32;
/// Pre-allocated simultaneous continuous loop slots.
pub const MAX_LOOP_SLOTS: usize = 8;

/// Commands pushed from the simulation / game thread into the audio thread over
/// the SPSC ring buffer.
#[derive(Clone, Copy, Debug)]
pub enum AudioCommand {
    SetListener(vp_sim::Pose),
    TriggerSfx {
        id: SoundId,
        pos: Option<Vec3>,
        gain: f32,
    },
    SetMusic {
        area: AreaMusic,
        mood: MusicMood,
    },
    SetLoop {
        slot: u8,
        kind: LoopKind,
        pos: Vec3,
        vel: Vec3,
        gain: f32,
    },
    ClearLoop {
        slot: u8,
    },
    Speak {
        voice: CharacterVoice,
        active: bool,
    },
    /// Plays script line `line`'s recorded clip (`vp_sim::lines::ALL`'s
    /// index) from `pos`, in place of any line playing. Nothing happens if
    /// its clip is not loaded: the client babbles instead.
    SayLine {
        line: u16,
        pos: Vec3,
    },
    /// Fades out the line playing.
    StopLine,
}

/// A recorded line playing: which clip, where in it, from where.
#[derive(Clone, Copy, Debug)]
struct LineVoice {
    active: bool,
    line: usize,
    /// Position in the clip, its samples.
    cursor: f64,
    pos: Vec3,
    /// 0..1: fades in at the start and out on `StopLine`.
    env: f32,
    stopping: bool,
}

impl LineVoice {
    const IDLE: Self = Self {
        active: false,
        line: 0,
        cursor: 0.0,
        pos: Vec3::ZERO,
        env: 0.0,
        stopping: false,
    };
}

/// A spoken line's level, and how gently it falls off with distance: a
/// speaker 5 m away is still clear, as their subtitle is close by.
const LINE_GAIN: f32 = 1.1;
const LINE_FALLOFF: f32 = 0.2;
const LINE_FLOOR: f32 = 0.45;
/// How fast a line fades in and out, per second (8 ms and 25 ms).
const LINE_FADE_IN: f32 = 125.0;
const LINE_FADE_OUT: f32 = 40.0;

/// Left and right gains for a line from `pos`: panned as other sounds, but
/// falling off more gently.
fn line_gains(listener: vp_sim::Pose, pos: Vec3) -> (f32, f32) {
    let (gl, gr) = spatial_gains(listener, Some(pos));
    let d = (pos - listener.position).length();
    let usual = 1.0 / (1.0 + d * 0.35);
    let want = (1.0 / (1.0 + d * LINE_FALLOFF)).max(LINE_FLOOR);
    let k = LINE_GAIN * want / usual;
    (gl * k, gr * k)
}

/// C^1-smooth master soft-limiter guaranteeing `|out| <= 0.84 <= 0.85` (<= -1.4 dBFS).
#[inline]
pub fn soft_limit(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    const KNEE: f32 = 0.55;
    const HEADROOM: f32 = 0.29; // KNEE + HEADROOM = 0.84 (< 0.85)
    let ax = x.abs();
    if ax <= KNEE {
        x
    } else {
        let excess = (ax - KNEE) / HEADROOM;
        x.signum() * (KNEE + HEADROOM * excess.tanh())
    }
}

/// Real-time stereo mixer. All voice slots, loop slots, and scratch buffers are
/// pre-allocated inline; `mix_block` never allocates and never locks a mutex.
pub struct Mixer {
    sample_rate: u32,
    listener: vp_sim::Pose,
    voices: [SfxVoice; MAX_SFX_VOICES],
    loops: [LoopSlot; MAX_LOOP_SLOTS],
    speech: VoiceSynth,
    /// Whether the babble is on (`Speak`), and whether the music is ducked.
    babbling: bool,
    ducked: bool,
    clips: Option<Arc<ClipBank>>,
    line: LineVoice,
    music: MusicController,
    rng_counter: u32,
    scratch_l: [f32; BLOCK_FRAMES],
    scratch_r: [f32; BLOCK_FRAMES],
}

impl Default for Mixer {
    fn default() -> Self {
        Self::new()
    }
}

impl Mixer {
    /// Constructs a new mixer at the default 48 kHz sample rate and pre-renders
    /// all 6 music tracks off-thread.
    pub fn new() -> Self {
        Self::with_sample_rate(SAMPLE_RATE)
    }

    /// Constructs a new mixer at an arbitrary hardware `sample_rate` and
    /// pre-renders all 6 music tracks synchronously at that rate.
    pub fn with_sample_rate(sample_rate: u32) -> Self {
        let sample_rate = sample_rate.max(8_000);
        Self::from_music(sample_rate, MusicController::new(sample_rate))
    }

    /// Constructs a new mixer immediately using a shared [`TrackBank`] that
    /// is populated asynchronously off the audio thread.
    ///
    /// SFX, loops, and character speech work immediately; pending music tracks
    /// output silence and fade in smoothly over 1.0 s once published.
    pub fn with_track_bank(sample_rate: u32, bank: Arc<TrackBank>) -> Self {
        let sample_rate = sample_rate.max(8_000);
        Self::from_music(
            sample_rate,
            MusicController::with_track_bank(sample_rate, bank),
        )
    }

    fn from_music(sample_rate: u32, music: MusicController) -> Self {
        Self {
            sample_rate,
            listener: vp_sim::Pose::IDENTITY,
            voices: [SfxVoice::new(); MAX_SFX_VOICES],
            loops: [
                LoopSlot::new(0x1111_2223),
                LoopSlot::new(0x2222_3335),
                LoopSlot::new(0x3333_4447),
                LoopSlot::new(0x4444_5559),
                LoopSlot::new(0x5555_666B),
                LoopSlot::new(0x6666_777D),
                LoopSlot::new(0x7777_888F),
                LoopSlot::new(0x8888_9991),
            ],
            speech: VoiceSynth::new(),
            babbling: false,
            ducked: false,
            clips: None,
            line: LineVoice::IDLE,
            music,
            rng_counter: 1,
            scratch_l: [0.0; BLOCK_FRAMES],
            scratch_r: [0.0; BLOCK_FRAMES],
        }
    }

    /// The recorded lines this mixer plays (`AudioCommand::SayLine`). The
    /// bank's clips are never freed here: it outlives the audio stream.
    pub fn with_clips(mut self, clips: Arc<ClipBank>) -> Self {
        self.clips = Some(clips);
        self
    }

    /// Whether a recorded line is playing.
    pub fn line_playing(&self) -> bool {
        self.line.active
    }

    fn update_ducking(&mut self) {
        let want = self.babbling || (self.line.active && !self.line.stopping);
        if want != self.ducked {
            self.ducked = want;
            self.music.set_ducking(want);
        }
    }

    /// Applies one control command from the ring buffer. Never allocates or blocks.
    pub fn apply_command(&mut self, cmd: AudioCommand) {
        let sr = self.sample_rate as f32;
        match cmd {
            AudioCommand::SetListener(pose) => {
                self.listener = pose;
            }
            AudioCommand::TriggerSfx { id, pos, gain } => {
                let slot_idx = self.pick_voice_slot();
                self.rng_counter = self
                    .rng_counter
                    .wrapping_mul(1_664_525)
                    .wrapping_add(1_013_904_223);
                self.voices[slot_idx].trigger(id, pos, gain, sr, self.rng_counter);
            }
            AudioCommand::SetMusic { area, mood } => {
                self.music.set_music(area, mood);
            }
            AudioCommand::SetLoop {
                slot,
                kind,
                pos,
                vel,
                gain,
            } => {
                let idx = slot as usize;
                if idx < MAX_LOOP_SLOTS {
                    self.loops[idx].set(kind, pos, vel, gain);
                }
            }
            AudioCommand::ClearLoop { slot } => {
                let idx = slot as usize;
                if idx < MAX_LOOP_SLOTS {
                    self.loops[idx].clear();
                }
            }
            AudioCommand::Speak { voice, active } => {
                self.speech.set(voice, active, sr);
                self.babbling = active;
                self.update_ducking();
            }
            AudioCommand::SayLine { line, pos } => {
                let line = line as usize;
                if self.clips.as_ref().is_some_and(|c| c.has(line)) {
                    self.line = LineVoice {
                        active: true,
                        line,
                        cursor: 0.0,
                        pos,
                        env: 0.0,
                        stopping: false,
                    };
                }
                self.update_ducking();
            }
            AudioCommand::StopLine => {
                if self.line.active {
                    self.line.stopping = true;
                }
                self.update_ducking();
            }
        }
    }

    pub fn music(&self) -> &MusicController {
        &self.music
    }

    pub fn music_mut(&mut self) -> &mut MusicController {
        &mut self.music
    }

    fn pick_voice_slot(&self) -> usize {
        if let Some(idx) = self.voices.iter().position(|v| !v.active) {
            return idx;
        }
        // Voice stealing: steal the oldest active voice.
        let mut oldest_idx = 0;
        let mut oldest_age = 0;
        for (i, v) in self.voices.iter().enumerate() {
            if v.age >= oldest_age {
                oldest_age = v.age;
                oldest_idx = i;
            }
        }
        oldest_idx
    }

    /// Mixes stereo interleaved `f32` audio into `out_interleaved` (in `[L0, R0, L1, R1, ...]`).
    ///
    /// Never allocates and never locks a mutex.
    pub fn mix_block(&mut self, out_interleaved: &mut [f32]) {
        let total_frames = out_interleaved.len() / 2;
        if total_frames == 0 {
            return;
        }
        let sr = self.sample_rate as f32;
        let mut frame_offset = 0;

        while frame_offset < total_frames {
            let frames = (total_frames - frame_offset).min(BLOCK_FRAMES);

            // 1. Background music into pre-allocated scratch buffers.
            self.music
                .process_block(&mut self.scratch_l[..frames], &mut self.scratch_r[..frames]);

            // 2. Active one-shot SFX voices.
            let listener = self.listener;
            for voice in &mut self.voices {
                if !voice.active {
                    continue;
                }
                let (gl, gr) = spatial_gains(listener, voice.pos);
                for i in 0..frames {
                    let s = voice.next_sample(sr);
                    self.scratch_l[i] += s * gl;
                    self.scratch_r[i] += s * gr;
                    if !voice.active {
                        break;
                    }
                }
            }

            // 3. Active continuous loops (with Doppler on DroneHum).
            for slot in &mut self.loops {
                if !slot.active {
                    continue;
                }
                let (gl, gr) = spatial_gains(listener, Some(slot.pos));
                for i in 0..frames {
                    let s = slot.next_sample(listener, sr);
                    self.scratch_l[i] += s * gl;
                    self.scratch_r[i] += s * gr;
                    if !slot.active {
                        break;
                    }
                }
            }

            // 4. Character voice babble (centered / head-relative so dialogue is clear).
            for i in 0..frames {
                let v = self.speech.next_sample(sr);
                self.scratch_l[i] += v;
                self.scratch_r[i] += v;
            }

            // 4b. The recorded line, from where its speaker stands.
            if self.line.active {
                self.mix_line(frames, sr);
            }

            // 5. Master soft-limiter -> interleaved stereo output.
            let base = frame_offset * 2;
            for i in 0..frames {
                out_interleaved[base + i * 2] = soft_limit(self.scratch_l[i]);
                out_interleaved[base + i * 2 + 1] = soft_limit(self.scratch_r[i]);
            }

            frame_offset += frames;
        }

        // If an odd trailing sample was passed, zero it cleanly.
        if out_interleaved.len() % 2 == 1 {
            out_interleaved[out_interleaved.len() - 1] = 0.0;
        }
    }
}

impl Mixer {
    /// Adds `frames` of the line playing to the scratch buffers, resampled
    /// from the clip's rate (linear interpolation).
    fn mix_line(&mut self, frames: usize, sr: f32) {
        let Some(clip) = self.clips.as_deref().and_then(|c| c.get(self.line.line)) else {
            self.line.active = false;
            self.update_ducking();
            return;
        };
        let (gl, gr) = line_gains(self.listener, self.line.pos);
        let step = clip.rate as f64 / sr as f64;
        let n = clip.samples.len();
        let (fade_in, fade_out) = (LINE_FADE_IN / sr, LINE_FADE_OUT / sr);
        let v = &mut self.line;
        for i in 0..frames {
            let k = v.cursor as usize;
            if k + 1 >= n || (v.stopping && v.env <= 0.0) {
                v.active = false;
                break;
            }
            let t = (v.cursor - k as f64) as f32;
            let a = clip.samples[k] as f32;
            let b = clip.samples[k + 1] as f32;
            let s = (a + (b - a) * t) * (1.0 / 32768.0);
            v.env = if v.stopping {
                (v.env - fade_out).max(0.0)
            } else {
                (v.env + fade_in).min(1.0)
            };
            self.scratch_l[i] += s * gl * v.env;
            self.scratch_r[i] += s * gr * v.env;
            v.cursor += step;
        }
        if !self.line.active {
            self.update_ducking();
        }
    }
}

/// Deterministic offline wrapper over the SPSC ring buffer and [`Mixer`] for
/// headless audio renders, clip export, and automated tests.
pub struct OfflineMixer {
    producer: RingProducer<AudioCommand, 256>,
    consumer: RingConsumer<AudioCommand, 256>,
    mixer: Mixer,
}

impl Default for OfflineMixer {
    fn default() -> Self {
        Self::new()
    }
}

impl OfflineMixer {
    pub fn new() -> Self {
        Self::with_mixer(Mixer::new())
    }

    /// Constructs an offline mixer with a [`ClipBank`] attached for `SayLine`.
    pub fn with_clips(clips: Arc<ClipBank>) -> Self {
        Self::with_mixer(Mixer::new().with_clips(clips))
    }

    /// Constructs an offline mixer wrapping a pre-configured [`Mixer`].
    pub fn with_mixer(mixer: Mixer) -> Self {
        let (producer, consumer) = ring_buffer::<AudioCommand, 256>();
        Self {
            producer,
            consumer,
            mixer,
        }
    }

    /// Queues an [`AudioCommand`] through the lock-free ring buffer.
    pub fn push(&mut self, cmd: AudioCommand) {
        if let Err(cmd) = self.producer.push(cmd) {
            // Drain pending commands before retrying so offline scripts never lose commands.
            self.drain_commands();
            let _ = self.producer.push(cmd);
        }
    }

    /// Drains queued commands into the mixer and renders `frames` stereo frames
    /// (returning `frames * 2` interleaved `f32` samples).
    pub fn render_frames(&mut self, frames: usize) -> Vec<f32> {
        self.drain_commands();
        let mut out = vec![0.0f32; frames * 2];
        self.mixer.mix_block(&mut out);
        out
    }

    pub fn mixer(&self) -> &Mixer {
        &self.mixer
    }

    pub fn mixer_mut(&mut self) -> &mut Mixer {
        &mut self.mixer
    }

    fn drain_commands(&mut self) {
        while let Some(cmd) = self.consumer.pop() {
            self.mixer.apply_command(cmd);
        }
    }
}
