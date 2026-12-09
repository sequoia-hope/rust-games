//! Procedural SFX, continuous loops, character voice babble, and 3D stereo
//! spatialization.
//!
//! Every synthesizer here runs strictly on fixed-size stack/struct state with
//! zero heap allocations and zero mutexes.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::Vec3;

/// Speed of sound in dry air (m/s) used for Doppler shift.
const SPEED_OF_SOUND: f32 = 343.0;

/// Every one-shot sound effect in the VR playground and its minigames.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SoundId {
    // Core vp_sim::Event sounds
    Grab,
    Release,
    Pull,
    Catch,
    Miss,
    ButtonOn,
    ButtonOff,
    Crush,
    Wear,
    Bump,
    Stroke,
    Erase,
    Snap,
    Click,
    Shot,
    DryFire,
    Empty,
    Seat,
    Eject,
    Chamber,
    Stash,
    Unstash,
    BackpackEmpty,
    Pocket,
    PlatesUp,
    Quiver,
    Nock,
    Loose,
    ArrowHit,
    Pop,
    BalloonBack,
    HookOut,
    Hooked,
    HookRefused,
    Reeled,

    // Phase 2/3 minigame SFX
    ArrowIgnite,
    ArrowExtinguish,
    Ignite,
    BurnCollapse,
    BeaconLit,
    RopeAttach,
    RopePull,
    DrawbridgeDown,
    ZiplineRigged,
    ZiplineStart,
    PadlockBreak,
    Shatter,
    DroneTelegraph,
    DroneShot,
    DroneHit,
    DroneDestroyed,
    CarrierWeakPoint,
    CarrierDestroyed,
    OrbShot,
    ShieldHit,
    PlayerStunned,
    MinigameStart,
    MinigameWin,
    DialogueNext,
    /// A bullet striking something: a bright tick and a gritty puff.
    Impact,

    // Holodeck story one-shots
    /// The deck unmaking an object at its door: seamless, glassy, a little wrong.
    DeckDissolve,
    /// The deck making an object: rising, gathering, locking into solid form.
    DeckMake,
    /// Main power dropping out: breaker clunk, descending mains hum, relays dropping, then silence.
    PowerLost,
    /// A 3 m log driven into the cut's mouth: heavy timber thud and water surging against it.
    LogLodged,
    /// Reconstituted as a copy in the deck: bright, clinical, slightly too cheerful.
    Reconstituted,
    /// The hut is saved: small, warm, understated relief.
    SavedRelief,
    /// Signing the Dissolution Incident Form: rubber stamp on paper.
    FormStamp,
    /// A 3 m wet log wrenching free of rocks in a river: grinding creak, release clunk, heavy splash-and-roll.
    LogFreed,
}

/// Complete list of all [`SoundId`] variants (useful for verification and test sweeps).
pub const ALL_SOUNDS: &[SoundId] = &[
    SoundId::Grab,
    SoundId::Release,
    SoundId::Pull,
    SoundId::Catch,
    SoundId::Miss,
    SoundId::ButtonOn,
    SoundId::ButtonOff,
    SoundId::Crush,
    SoundId::Wear,
    SoundId::Bump,
    SoundId::Stroke,
    SoundId::Erase,
    SoundId::Snap,
    SoundId::Click,
    SoundId::Shot,
    SoundId::DryFire,
    SoundId::Empty,
    SoundId::Seat,
    SoundId::Eject,
    SoundId::Chamber,
    SoundId::Stash,
    SoundId::Unstash,
    SoundId::BackpackEmpty,
    SoundId::Pocket,
    SoundId::PlatesUp,
    SoundId::Quiver,
    SoundId::Nock,
    SoundId::Loose,
    SoundId::ArrowHit,
    SoundId::Pop,
    SoundId::BalloonBack,
    SoundId::HookOut,
    SoundId::Hooked,
    SoundId::HookRefused,
    SoundId::Reeled,
    SoundId::ArrowIgnite,
    SoundId::ArrowExtinguish,
    SoundId::Ignite,
    SoundId::BurnCollapse,
    SoundId::BeaconLit,
    SoundId::RopeAttach,
    SoundId::RopePull,
    SoundId::DrawbridgeDown,
    SoundId::ZiplineRigged,
    SoundId::ZiplineStart,
    SoundId::PadlockBreak,
    SoundId::Shatter,
    SoundId::DroneTelegraph,
    SoundId::DroneShot,
    SoundId::DroneHit,
    SoundId::DroneDestroyed,
    SoundId::CarrierWeakPoint,
    SoundId::CarrierDestroyed,
    SoundId::OrbShot,
    SoundId::ShieldHit,
    SoundId::PlayerStunned,
    SoundId::MinigameStart,
    SoundId::MinigameWin,
    SoundId::DialogueNext,
    SoundId::Impact,
    SoundId::DeckDissolve,
    SoundId::DeckMake,
    SoundId::PowerLost,
    SoundId::LogLodged,
    SoundId::Reconstituted,
    SoundId::SavedRelief,
    SoundId::FormStamp,
    SoundId::LogFreed,
];

/// Exhaustively maps every [`vp_sim::Event`] variant to a [`SoundId`].
pub fn event_to_sound(e: &vp_sim::Event) -> SoundId {
    match e {
        vp_sim::Event::Grab { .. } => SoundId::Grab,
        vp_sim::Event::Release { .. } => SoundId::Release,
        vp_sim::Event::Pull { .. } => SoundId::Pull,
        vp_sim::Event::Catch { .. } => SoundId::Catch,
        vp_sim::Event::Miss { .. } => SoundId::Miss,
        vp_sim::Event::Button { on: true, .. } => SoundId::ButtonOn,
        vp_sim::Event::Button { on: false, .. } => SoundId::ButtonOff,
        vp_sim::Event::Crush { .. } => SoundId::Crush,
        vp_sim::Event::Wear { .. } => SoundId::Wear,
        vp_sim::Event::Bump { .. } => SoundId::Bump,
        vp_sim::Event::Stroke { .. } => SoundId::Stroke,
        vp_sim::Event::Erase { .. } => SoundId::Erase,
        vp_sim::Event::Snap { .. } => SoundId::Snap,
        vp_sim::Event::Click { .. } => SoundId::Click,
        vp_sim::Event::Shot { .. } => SoundId::Shot,
        vp_sim::Event::DryFire { .. } => SoundId::DryFire,
        vp_sim::Event::Empty { .. } => SoundId::Empty,
        vp_sim::Event::Seat { .. } => SoundId::Seat,
        vp_sim::Event::Eject { .. } => SoundId::Eject,
        vp_sim::Event::Chamber { .. } => SoundId::Chamber,
        vp_sim::Event::Stash { .. } => SoundId::Stash,
        vp_sim::Event::Unstash { .. } => SoundId::Unstash,
        vp_sim::Event::BackpackEmpty { .. } => SoundId::BackpackEmpty,
        vp_sim::Event::Pocket { .. } | vp_sim::Event::Holster { .. } => SoundId::Pocket,
        vp_sim::Event::PlatesUp => SoundId::PlatesUp,
        vp_sim::Event::Quiver { .. } => SoundId::Quiver,
        vp_sim::Event::Nock { .. } => SoundId::Nock,
        vp_sim::Event::Loose { .. } => SoundId::Loose,
        vp_sim::Event::ArrowHit { .. } => SoundId::ArrowHit,
        vp_sim::Event::Pop { .. } => SoundId::Pop,
        vp_sim::Event::BalloonBack { .. } => SoundId::BalloonBack,
        vp_sim::Event::HookOut { .. } => SoundId::HookOut,
        vp_sim::Event::Hooked { .. } => SoundId::Hooked,
        vp_sim::Event::HookRefused { .. } => SoundId::HookRefused,
        vp_sim::Event::Reeled => SoundId::Reeled,
        vp_sim::Event::ArrowIgnite { .. } => SoundId::ArrowIgnite,
        vp_sim::Event::ArrowExtinguish { .. } => SoundId::ArrowExtinguish,
        vp_sim::Event::Ignite { .. } => SoundId::Ignite,
        vp_sim::Event::BurnCollapse { .. } => SoundId::BurnCollapse,
        vp_sim::Event::BeaconLit { .. } => SoundId::BeaconLit,
        vp_sim::Event::RopeAttach { .. } => SoundId::RopeAttach,
        vp_sim::Event::RopePull { .. } => SoundId::RopePull,
        vp_sim::Event::DrawbridgeDown { .. } => SoundId::DrawbridgeDown,
        vp_sim::Event::ZiplineRigged { .. } => SoundId::ZiplineRigged,
        vp_sim::Event::ZiplineStart { .. } => SoundId::ZiplineStart,
        vp_sim::Event::PadlockBreak { .. } => SoundId::PadlockBreak,
        vp_sim::Event::Shatter { .. } => SoundId::Shatter,
        vp_sim::Event::DroneTelegraph { .. } => SoundId::DroneTelegraph,
        vp_sim::Event::DroneShot { .. } => SoundId::DroneShot,
        vp_sim::Event::DroneHit { .. } => SoundId::DroneHit,
        vp_sim::Event::DroneDestroyed { .. } => SoundId::DroneDestroyed,
        vp_sim::Event::CarrierWeakPoint { .. } => SoundId::CarrierWeakPoint,
        vp_sim::Event::CarrierDestroyed { .. } => SoundId::CarrierDestroyed,
        vp_sim::Event::OrbShot { .. } => SoundId::OrbShot,
        vp_sim::Event::ShieldHit { .. } => SoundId::ShieldHit,
        vp_sim::Event::PlayerStunned => SoundId::PlayerStunned,
        vp_sim::Event::MinigameStart { .. } => SoundId::MinigameStart,
        vp_sim::Event::MinigameWin { .. } => SoundId::MinigameWin,
        vp_sim::Event::MinigameLost { .. } => SoundId::BurnCollapse,
        vp_sim::Event::DialogueNext { .. } => SoundId::DialogueNext,
        vp_sim::Event::Portal { .. } => SoundId::ButtonOn,
        vp_sim::Event::Impact { .. } => SoundId::Impact,
    }
}

/// Continuous ambient or entity-attached procedural sound loops.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LoopKind {
    Fire,
    DroneHum,
    MountainWind,
    DepotHum,
    /// A light propeller aircraft's drone, high and far (Beacon Ridge's
    /// supply glider's motor), Doppler-shifted.
    GliderDrone,
    /// Broad 8 m jungle river: warm flowing water rush, non-fatiguing.
    JungleRiver,
    /// Jungle rain on foliage and ground, non-fatiguing.
    Rain,
    /// Deck 7's active threshold barrier: soft, slightly alien electrical hum.
    ThresholdHum,
    /// Water pouring down the cut into the hollow: turbulent cascade and splashes.
    WaterPour,
}

/// Character voice profiles for dialogue babble synthesis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CharacterVoice {
    /// Warm alto vowel-like formant syllables (~185-240 Hz).
    Maren,
    /// Cheerful robotic FM/pulse chirp syllables (~520-880 Hz).
    Tinker7,
}

/// Computes stereo `(left_gain, right_gain)` from listener head pose and optional
/// world position using `1.0 / (1.0 + d * 0.35)` distance attenuation and
/// constant-power stereo panning (right = `+X`, forward = `-Z`, up = `+Y`).
#[inline]
pub fn spatial_gains(listener: vp_sim::Pose, pos: Option<Vec3>) -> (f32, f32) {
    let Some(p) = pos else {
        return (0.707_106_77, 0.707_106_77);
    };
    let delta = p - listener.position;
    let d = delta.length();
    let atten = 1.0 / (1.0 + d * 0.35);
    let pan = if d > 1e-4 {
        let local = listener.rotation.inverse() * delta;
        (local.x / d).clamp(-1.0, 1.0)
    } else {
        0.0
    };
    // Keep 90% pan width so extreme hard-left/right still has subtle headphone
    // crossfeed while maintaining >22 dB channel separation.
    let theta = (pan * 0.9 + 1.0) * 0.5 * FRAC_PI_2;
    (atten * theta.cos(), atten * theta.sin())
}

/// Computes the Doppler pitch multiplier `c / (c + v_radial)` for a moving
/// sound source relative to the listener's head.
///
/// Approaching sources (`v_radial < 0`) yield `> 1.0` (higher pitch);
/// receding sources (`v_radial > 0`) yield `< 1.0` (lower pitch).
#[inline]
pub fn doppler_factor(listener: vp_sim::Pose, pos: Vec3, vel: Vec3) -> f32 {
    let delta = pos - listener.position;
    let d = delta.length();
    if d <= 1e-4 {
        return 1.0;
    }
    let dir = delta / d;
    let v_radial = vel.dot(dir);
    let denom = (SPEED_OF_SOUND + v_radial).max(SPEED_OF_SOUND * 0.4);
    (SPEED_OF_SOUND / denom).clamp(0.5, 2.0)
}

/// Fast deterministic xorshift32 PRNG returning `[-1.0, 1.0]`.
#[inline]
fn next_noise(state: &mut u32) -> f32 {
    let mut x = *state;
    if x == 0 {
        x = 0x9E37_79B9;
    }
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *state = x;
    (x as i32 as f32) * (1.0 / 2_147_483_648.0)
}

#[inline]
fn next_unit(state: &mut u32) -> f32 {
    (next_noise(state) + 1.0) * 0.5
}

#[inline]
fn wrap_phase(p: f32) -> f32 {
    if !(0.0..1.0).contains(&p) {
        p - p.floor()
    } else {
        p
    }
}

#[inline]
fn svf_step(
    input: f32,
    cutoff_hz: f32,
    q: f32,
    sr: f32,
    lp: &mut f32,
    bp: &mut f32,
) -> (f32, f32, f32) {
    let f = (2.0 * (PI * cutoff_hz.clamp(20.0, sr * 0.42) / sr).sin()).min(0.95);
    let damp = (1.0 / q.max(0.5)).min(2.0);
    let hp = input - *lp - damp * *bp;
    *bp += f * hp;
    *lp += f * *bp;
    (*lp, *bp, hp)
}

#[inline]
fn pink_step(white: f32, b0: &mut f32, b1: &mut f32, b2: &mut f32) -> f32 {
    *b0 = 0.997_65 * *b0 + white * 0.099_046;
    *b1 = 0.963_00 * *b1 + white * 0.296_516_4;
    *b2 = 0.570_00 * *b2 + white * 1.052_691_3;
    (*b0 + *b1 + *b2 + white * 0.1848) * 0.22
}

/// One pre-allocated one-shot SFX voice slot.
#[derive(Clone, Copy, Debug)]
pub struct SfxVoice {
    pub active: bool,
    pub id: SoundId,
    pub pos: Option<Vec3>,
    pub gain: f32,
    pub age: u32,
    pub duration: u32,
    phase1: f32,
    phase2: f32,
    phase3: f32,
    phase4: f32,
    lp: f32,
    bp: f32,
    lp2: f32,
    bp2: f32,
    hp_prev: f32,
    hp_y_prev: f32,
    rng: u32,
}

impl Default for SfxVoice {
    fn default() -> Self {
        Self::new()
    }
}

impl SfxVoice {
    pub const fn new() -> Self {
        Self {
            active: false,
            id: SoundId::Click,
            pos: None,
            gain: 1.0,
            age: 0,
            duration: 1,
            phase1: 0.0,
            phase2: 0.0,
            phase3: 0.0,
            phase4: 0.0,
            lp: 0.0,
            bp: 0.0,
            lp2: 0.0,
            bp2: 0.0,
            hp_prev: 0.0,
            hp_y_prev: 0.0,
            rng: 0x1234_5678,
        }
    }

    pub fn trigger(&mut self, id: SoundId, pos: Option<Vec3>, gain: f32, sr: f32, seed: u32) {
        self.active = true;
        self.id = id;
        self.pos = pos;
        self.gain = gain.clamp(0.0, 2.0);
        self.age = 0;
        self.duration = (sound_duration_secs(id) * sr).round().max(64.0) as u32;
        self.phase1 = 0.0;
        self.phase2 = 0.0;
        self.phase3 = 0.0;
        self.phase4 = 0.0;
        self.lp = 0.0;
        self.bp = 0.0;
        self.lp2 = 0.0;
        self.bp2 = 0.0;
        self.hp_prev = 0.0;
        self.hp_y_prev = 0.0;
        self.rng = seed ^ 0xA5A5_1357;
    }

    /// Synthesizes one mono sample for this voice and advances its internal state.
    pub fn next_sample(&mut self, sr: f32) -> f32 {
        if !self.active {
            return 0.0;
        }
        let t = self.age as f32 / sr;
        let u = (self.age as f32 / self.duration as f32).clamp(0.0, 1.0);
        let inv_sr = 1.0 / sr;
        let n = next_noise(&mut self.rng);

        let sample = match self.id {
            // Soft tactile palm/woody thump
            SoundId::Grab => {
                let env = (1.0 - (-t * 240.0).exp()) * (-t * 32.0).exp();
                let freq = 220.0 + 180.0 * (-t * 40.0).exp();
                self.phase1 = wrap_phase(self.phase1 + freq * inv_sr);
                let (_, bp, _) = svf_step(n, 1400.0, 1.8, sr, &mut self.lp, &mut self.bp);
                env * (0.65 * (self.phase1 * TAU).sin() + 0.35 * bp)
            }
            // Airy release whoosh + light click
            SoundId::Release => {
                let env = (1.0 - (-t * 160.0).exp()) * (-t * 24.0).exp();
                let freq = 340.0 - 160.0 * u;
                self.phase1 = wrap_phase(self.phase1 + freq * inv_sr);
                let (_, bp, _) = svf_step(
                    n,
                    900.0 + 900.0 * (1.0 - u),
                    1.4,
                    sr,
                    &mut self.lp,
                    &mut self.bp,
                );
                env * (0.35 * (self.phase1 * TAU).sin() + 0.65 * bp)
            }
            // Gravity-glove magnetic zip-whoosh upward
            SoundId::Pull => {
                let env = (1.0 - (-t * 80.0).exp()) * (-t * 7.5).exp();
                let f1 = 220.0 + 760.0 * u * u;
                let f2 = f1 * 1.5;
                self.phase1 = wrap_phase(self.phase1 + f1 * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + f2 * inv_sr);
                let (_, bp, _) =
                    svf_step(n, 600.0 + 2200.0 * u, 2.2, sr, &mut self.lp, &mut self.bp);
                env * (0.45 * (self.phase1 * TAU).sin()
                    + 0.3 * (self.phase2 * TAU).sin()
                    + 0.35 * bp)
            }
            // Crisp reassuring harmonic catch chime + thud
            SoundId::Catch => {
                let env_thud = (-t * 45.0).exp();
                let env_bell = (1.0 - (-t * 220.0).exp()) * (-t * 14.0).exp();
                self.phase1 = wrap_phase(self.phase1 + 170.0 * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + 660.0 * inv_sr);
                self.phase3 = wrap_phase(self.phase3 + 990.0 * inv_sr);
                0.45 * env_thud * (self.phase1 * TAU).sin()
                    + 0.4 * env_bell * ((self.phase2 * TAU).sin() + 0.5 * (self.phase3 * TAU).sin())
            }
            // Gentle downward muted sigh
            SoundId::Miss => {
                let env = (1.0 - (-t * 90.0).exp()) * (-t * 10.0).exp();
                let f = 360.0 - 170.0 * u;
                self.phase1 = wrap_phase(self.phase1 + f * inv_sr);
                let (lp, _, _) = svf_step(
                    (self.phase1 * TAU).sin() + 0.25 * n,
                    700.0,
                    0.9,
                    sr,
                    &mut self.lp,
                    &mut self.bp,
                );
                env * lp * 0.85
            }
            // Bright crisp UI / physical push button ON
            SoundId::ButtonOn => {
                let env = (1.0 - (-t * 400.0).exp()) * (-t * 26.0).exp();
                self.phase1 = wrap_phase(self.phase1 + 880.0 * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + 1320.0 * inv_sr);
                let click = (-t * 180.0).exp() * n * 0.45;
                env * (0.55 * (self.phase1 * TAU).sin() + 0.3 * (self.phase2 * TAU).sin()) + click
            }
            // Lower crisp button OFF
            SoundId::ButtonOff => {
                let env = (1.0 - (-t * 400.0).exp()) * (-t * 30.0).exp();
                self.phase1 = wrap_phase(self.phase1 + 520.0 * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + 780.0 * inv_sr);
                let click = (-t * 180.0).exp() * n * 0.4;
                env * (0.55 * (self.phase1 * TAU).sin() + 0.25 * (self.phase2 * TAU).sin()) + click
            }
            // Crumpling tin/cardboard crush burst
            SoundId::Crush => {
                let env = (1.0 - (-t * 180.0).exp()) * (-t * 11.0).exp();
                let grit = 1.0 + 0.6 * (t * 68.0 * TAU).sin().abs();
                let (_, bp, hp) = svf_step(
                    n * grit,
                    1800.0 - 900.0 * u,
                    2.0,
                    sr,
                    &mut self.lp,
                    &mut self.bp,
                );
                self.phase1 = wrap_phase(self.phase1 + (130.0 - 50.0 * u) * inv_sr);
                env * (0.55 * bp + 0.25 * hp + 0.35 * (self.phase1 * TAU).sin())
            }
            // Hollow bucket-on-head resonant bonk
            SoundId::Wear => {
                let env = (1.0 - (-t * 160.0).exp()) * (-t * 11.0).exp();
                self.phase1 = wrap_phase(self.phase1 + 195.0 * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + 312.0 * inv_sr);
                self.phase3 = wrap_phase(self.phase3 + 485.0 * inv_sr);
                env * (0.5 * (self.phase1 * TAU).sin()
                    + 0.35 * (self.phase2 * TAU).sin()
                    + 0.2 * (self.phase3 * TAU).sin())
            }
            // Solid damped surface bump
            SoundId::Bump => {
                let env = (1.0 - (-t * 300.0).exp()) * (-t * 36.0).exp();
                let f = 140.0 + 110.0 * (-t * 50.0).exp();
                self.phase1 = wrap_phase(self.phase1 + f * inv_sr);
                let (lp, _, _) = svf_step(n, 450.0, 1.2, sr, &mut self.lp, &mut self.bp);
                env * (0.7 * (self.phase1 * TAU).sin() + 0.4 * lp)
            }
            // Dry-erase marker squeak/swish
            SoundId::Stroke => {
                let env = (1.0 - (-t * 140.0).exp()) * (-t * 18.0).exp();
                let f = 1250.0 + 350.0 * (t * 24.0 * TAU).sin();
                self.phase1 = wrap_phase(self.phase1 + f * inv_sr);
                let (_, bp, _) = svf_step(n, 2200.0, 3.5, sr, &mut self.lp, &mut self.bp);
                env * (0.35 * (self.phase1 * TAU).sin() + 0.65 * bp)
            }
            // Felt whiteboard eraser scrub
            SoundId::Erase => {
                let env = (1.0 - (-t * 90.0).exp()) * (-t * 14.0).exp();
                let mod_hz = 1100.0 + 400.0 * (t * 16.0 * TAU).sin();
                let (_, bp, _) = svf_step(n, mod_hz, 2.0, sr, &mut self.lp, &mut self.bp);
                env * bp * 0.9
            }
            // Crisp mechanical latch / detent snap
            SoundId::Snap => {
                let env = (-t * 55.0).exp();
                self.phase1 = wrap_phase(self.phase1 + 1480.0 * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + 2650.0 * inv_sr);
                let (_, bp, _) = svf_step(n, 2800.0, 2.4, sr, &mut self.lp, &mut self.bp);
                env * (0.45 * (self.phase1 * TAU).sin()
                    + 0.3 * (self.phase2 * TAU).sin()
                    + 0.45 * bp)
            }
            // Ratchet valve click
            SoundId::Click => {
                let env = (-t * 90.0).exp();
                self.phase1 = wrap_phase(self.phase1 + 1900.0 * inv_sr);
                let (_, bp, _) = svf_step(n, 3200.0, 3.0, sr, &mut self.lp, &mut self.bp);
                env * (0.55 * (self.phase1 * TAU).sin() + 0.55 * bp)
            }
            // Punchy pistol crack + low transient + metallic tail
            SoundId::Shot => {
                let crack = (-t * 65.0).exp();
                let body = (-t * 18.0).exp();
                let f = 95.0 + 480.0 * (-t * 95.0).exp();
                self.phase1 = wrap_phase(self.phase1 + f * inv_sr);
                let (lp, bp, hp) = svf_step(
                    n,
                    2400.0 * (-t * 9.0).exp() + 350.0,
                    1.0,
                    sr,
                    &mut self.lp,
                    &mut self.bp,
                );
                (0.55 * crack * (hp + bp)
                    + 0.55 * body * (0.6 * lp + 0.5 * (self.phase1 * TAU).sin()))
                .tanh()
            }
            // Metallic dry-fire hammer click
            SoundId::DryFire => {
                let env = (-t * 75.0).exp();
                self.phase1 = wrap_phase(self.phase1 + 2150.0 * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + 3740.0 * inv_sr);
                env * (0.5 * (self.phase1 * TAU).sin() + 0.35 * (self.phase2 * TAU).sin() + 0.3 * n)
            }
            // Slide lock-back metallic clack
            SoundId::Empty => {
                let env = (-t * 40.0).exp();
                self.phase1 = wrap_phase(self.phase1 + 980.0 * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + 2310.0 * inv_sr);
                let (_, bp, _) = svf_step(n, 2400.0, 2.8, sr, &mut self.lp, &mut self.bp);
                env * (0.4 * (self.phase1 * TAU).sin()
                    + 0.35 * (self.phase2 * TAU).sin()
                    + 0.45 * bp)
            }
            // Magazine seating chunky double-click
            SoundId::Seat => {
                let env1 = (-t * 50.0).exp();
                let t2 = (t - 0.035).max(0.0);
                let env2 = if t > 0.035 { (-t2 * 60.0).exp() } else { 0.0 };
                self.phase1 = wrap_phase(self.phase1 + 420.0 * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + 1650.0 * inv_sr);
                let (_, bp, _) = svf_step(n, 1800.0, 2.0, sr, &mut self.lp, &mut self.bp);
                0.55 * env1 * ((self.phase1 * TAU).sin() + 0.5 * bp)
                    + 0.65 * env2 * ((self.phase2 * TAU).sin() + 0.4 * bp)
            }
            // Magazine eject spring release
            SoundId::Eject => {
                let env = (-t * 36.0).exp();
                let f = 1400.0 - 700.0 * u;
                self.phase1 = wrap_phase(self.phase1 + f * inv_sr);
                let (_, bp, _) = svf_step(n, 2100.0, 2.2, sr, &mut self.lp, &mut self.bp);
                env * (0.45 * (self.phase1 * TAU).sin() + 0.55 * bp)
            }
            // Slide rack metallic zip-clack
            SoundId::Chamber => {
                let env = (1.0 - (-t * 140.0).exp()) * (-t * 18.0).exp();
                let t2 = (t - 0.055).max(0.0);
                let snap = if t > 0.055 { (-t2 * 55.0).exp() } else { 0.0 };
                self.phase1 = wrap_phase(self.phase1 + (950.0 + 800.0 * u) * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + 2450.0 * inv_sr);
                let (_, bp, _) = svf_step(n, 2900.0, 2.5, sr, &mut self.lp, &mut self.bp);
                0.45 * env * (0.5 * (self.phase1 * TAU).sin() + 0.6 * bp)
                    + 0.65 * snap * (self.phase2 * TAU).sin()
            }
            // Backpack zip/pouch stash
            SoundId::Stash => {
                let env = (1.0 - (-t * 120.0).exp()) * (-t * 16.0).exp();
                let f = 320.0 + 380.0 * u;
                self.phase1 = wrap_phase(self.phase1 + f * inv_sr);
                let (_, bp, _) =
                    svf_step(n, 1600.0 + 800.0 * u, 2.0, sr, &mut self.lp, &mut self.bp);
                env * (0.45 * (self.phase1 * TAU).sin() + 0.55 * bp)
            }
            // Magazine draw from backpack
            SoundId::Unstash => {
                let env = (1.0 - (-t * 130.0).exp()) * (-t * 18.0).exp();
                let f = 620.0 - 220.0 * u;
                self.phase1 = wrap_phase(self.phase1 + f * inv_sr);
                let (_, bp, _) = svf_step(n, 1900.0, 2.2, sr, &mut self.lp, &mut self.bp);
                env * (0.45 * (self.phase1 * TAU).sin() + 0.55 * bp)
            }
            // Hollow empty pouch tap
            SoundId::BackpackEmpty => {
                let env = (-t * 32.0).exp();
                self.phase1 = wrap_phase(self.phase1 + 210.0 * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + 165.0 * inv_sr);
                env * (0.55 * (self.phase1 * TAU).sin() + 0.35 * (self.phase2 * TAU).sin())
            }
            // Wrist pocket magnetic tuck
            SoundId::Pocket => {
                let env = (1.0 - (-t * 200.0).exp()) * (-t * 24.0).exp();
                self.phase1 = wrap_phase(self.phase1 + (520.0 + 260.0 * u) * inv_sr);
                env * 0.75 * (self.phase1 * TAU).sin()
            }
            // Steel target plates clanging back up
            SoundId::PlatesUp => {
                let env = (1.0 - (-t * 150.0).exp()) * (-t * 7.5).exp();
                self.phase1 = wrap_phase(self.phase1 + 520.0 * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + 1140.0 * inv_sr);
                self.phase3 = wrap_phase(self.phase3 + 1870.0 * inv_sr);
                env * (0.45 * (self.phase1 * TAU).sin()
                    + 0.35 * (self.phase2 * TAU).sin()
                    + 0.25 * (self.phase3 * TAU).sin())
            }
            // Arrow sliding from leather quiver
            SoundId::Quiver => {
                let env = (1.0 - (-t * 110.0).exp()) * (-t * 15.0).exp();
                let (_, bp, _) =
                    svf_step(n, 2400.0 - 900.0 * u, 2.6, sr, &mut self.lp, &mut self.bp);
                self.phase1 = wrap_phase(self.phase1 + 440.0 * inv_sr);
                env * (0.75 * bp + 0.25 * (self.phase1 * TAU).sin())
            }
            // Arrow nock clicking onto bowstring
            SoundId::Nock => {
                let env = (-t * 68.0).exp();
                self.phase1 = wrap_phase(self.phase1 + 1320.0 * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + 1980.0 * inv_sr);
                env * (0.55 * (self.phase1 * TAU).sin() + 0.35 * (self.phase2 * TAU).sin())
            }
            // Elastic bowstring twang + arrow whoosh
            SoundId::Loose => {
                let env_str = (1.0 - (-t * 320.0).exp()) * (-t * 10.5).exp();
                let env_air = (1.0 - (-t * 120.0).exp()) * (-t * 16.0).exp();
                let f = 145.0 + 85.0 * (-t * 18.0).exp();
                self.phase1 = wrap_phase(self.phase1 + f * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + f * 2.02 * inv_sr);
                self.phase3 = wrap_phase(self.phase3 + f * 3.05 * inv_sr);
                let (_, bp, _) = svf_step(
                    n,
                    1600.0 + 1200.0 * (1.0 - u),
                    1.6,
                    sr,
                    &mut self.lp,
                    &mut self.bp,
                );
                let twang = (self.phase1 * TAU).sin()
                    + 0.5 * (self.phase2 * TAU).sin()
                    + 0.25 * (self.phase3 * TAU).sin();
                0.55 * env_str * twang + 0.45 * env_air * bp
            }
            // Bullet strike: a bright ricochet tick over a short gritty puff
            SoundId::Impact => {
                let env = (1.0 - (-t * 900.0).exp()) * (-t * 42.0).exp();
                let f = 2300.0 + 900.0 * (-t * 60.0).exp();
                self.phase1 = wrap_phase(self.phase1 + f * inv_sr);
                let (_, bp, hp) = svf_step(n, 3600.0, 1.6, sr, &mut self.lp, &mut self.bp);
                env * (0.35 * (self.phase1 * TAU).sin() + 0.5 * bp + 0.3 * hp)
            }
            // Woody thwack of arrow embedding in target
            SoundId::ArrowHit => {
                let env = (1.0 - (-t * 350.0).exp()) * (-t * 28.0).exp();
                let f = 185.0 + 170.0 * (-t * 65.0).exp();
                self.phase1 = wrap_phase(self.phase1 + f * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + 520.0 * inv_sr);
                let (_, bp, _) = svf_step(n, 1200.0, 2.0, sr, &mut self.lp, &mut self.bp);
                env * (0.65 * (self.phase1 * TAU).sin()
                    + 0.25 * (self.phase2 * TAU).sin()
                    + 0.35 * bp)
            }
            // Sharp rubber balloon pop
            SoundId::Pop => {
                let env = (-t * 58.0).exp();
                let f = 260.0 + 620.0 * (-t * 140.0).exp();
                self.phase1 = wrap_phase(self.phase1 + f * inv_sr);
                let (_, bp, hp) = svf_step(n, 1900.0, 1.0, sr, &mut self.lp, &mut self.bp);
                env * (0.55 * (self.phase1 * TAU).sin() + 0.45 * bp + 0.3 * hp)
            }
            // Playful upward rubbery inflate boing
            SoundId::BalloonBack => {
                let env = (1.0 - (-t * 100.0).exp()) * (-t * 11.0).exp();
                let f = 260.0 + 380.0 * u;
                self.phase1 = wrap_phase(self.phase1 + f * inv_sr);
                env * 0.75 * (self.phase1 * TAU).sin()
            }
            // Pneumatic harpoon launch + line whirr
            SoundId::HookOut => {
                let env = (1.0 - (-t * 220.0).exp()) * (-t * 9.0).exp();
                let f = 190.0 + 500.0 * (-t * 24.0).exp();
                self.phase1 = wrap_phase(self.phase1 + f * inv_sr);
                let (_, bp, _) = svf_step(n, 2200.0, 1.8, sr, &mut self.lp, &mut self.bp);
                env * (0.55 * (self.phase1 * TAU).sin() + 0.55 * bp)
            }
            // Heavy metallic grapple anchor bite
            SoundId::Hooked => {
                let env = (1.0 - (-t * 300.0).exp()) * (-t * 10.0).exp();
                self.phase1 = wrap_phase(self.phase1 + 640.0 * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + 1510.0 * inv_sr);
                self.phase3 = wrap_phase(self.phase3 + 2890.0 * inv_sr);
                let clank = (-t * 65.0).exp() * n * 0.45;
                env * (0.45 * (self.phase1 * TAU).sin()
                    + 0.35 * (self.phase2 * TAU).sin()
                    + 0.25 * (self.phase3 * TAU).sin())
                    + clank
            }
            // Ricochet ping when hook cannot anchor
            SoundId::HookRefused => {
                let env = (1.0 - (-t * 240.0).exp()) * (-t * 14.0).exp();
                let f = 1420.0 - 650.0 * u;
                self.phase1 = wrap_phase(self.phase1 + f * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + (f * 1.414) * inv_sr);
                env * (0.5 * (self.phase1 * TAU).sin() + 0.35 * (self.phase2 * TAU).sin())
            }
            // Reel-in motorized zip-click
            SoundId::Reeled => {
                let env = (1.0 - (-t * 180.0).exp()) * (-t * 16.0).exp();
                let f = 380.0 + 440.0 * u;
                self.phase1 = wrap_phase(self.phase1 + f * inv_sr);
                let rattle = 0.65 + 0.35 * (t * 48.0 * TAU).sin();
                env * rattle * (0.65 * (self.phase1 * TAU).sin() + 0.25 * n)
            }

            // ── Phase 2/3 Minigame SFX ──────────────────────────────────────

            // Arrow tip catching flame: bright whoosh + crackle
            SoundId::ArrowIgnite => {
                let env = (1.0 - (-t * 70.0).exp()) * (-t * 7.5).exp();
                let (_, bp, _) = svf_step(
                    n,
                    700.0 + 1800.0 * (1.0 - u),
                    1.5,
                    sr,
                    &mut self.lp,
                    &mut self.bp,
                );
                self.phase1 = wrap_phase(self.phase1 + (180.0 + 260.0 * u) * inv_sr);
                env * (0.75 * bp + 0.35 * (self.phase1 * TAU).sin())
            }
            // Flame fizzle/steam extinguish
            SoundId::ArrowExtinguish => {
                let env = (1.0 - (-t * 120.0).exp()) * (-t * 10.0).exp();
                let (_, _, hp) =
                    svf_step(n, 2200.0 - 1200.0 * u, 1.2, sr, &mut self.lp, &mut self.bp);
                env * hp * 0.8
            }
            // Larger fire ignition bloom
            SoundId::Ignite => {
                let env = (1.0 - (-t * 45.0).exp()) * (-t * 4.8).exp();
                let (lp, bp, _) = svf_step(
                    n,
                    380.0 + 1100.0 * (-t * 5.0).exp(),
                    1.2,
                    sr,
                    &mut self.lp,
                    &mut self.bp,
                );
                self.phase1 = wrap_phase(self.phase1 + (90.0 + 80.0 * (-t * 6.0).exp()) * inv_sr);
                env * (0.55 * lp + 0.55 * bp + 0.3 * (self.phase1 * TAU).sin())
            }
            // Burning barricade timbers giving way
            SoundId::BurnCollapse => {
                let env = (1.0 - (-t * 60.0).exp()) * (-t * 3.8).exp();
                let crack = if (t * 22.0).fract() < 0.25 { 1.4 } else { 0.7 };
                let (lp, bp, _) = svf_step(
                    n * crack,
                    420.0 + 600.0 * (1.0 - u),
                    1.4,
                    sr,
                    &mut self.lp,
                    &mut self.bp,
                );
                self.phase1 = wrap_phase(self.phase1 + (115.0 - 55.0 * u) * inv_sr);
                env * (0.55 * lp + 0.45 * bp + 0.4 * (self.phase1 * TAU).sin())
            }
            // Triumphant mountain signal beacon roar + warm fifth chord
            SoundId::BeaconLit => {
                let env_fire = (1.0 - (-t * 30.0).exp()) * (-t * 2.5).exp();
                let env_chime = (1.0 - (-t * 55.0).exp()) * (-t * 2.8).exp();
                let (lp, bp, _) = svf_step(
                    n,
                    520.0 + 900.0 * (1.0 - u),
                    1.2,
                    sr,
                    &mut self.lp,
                    &mut self.bp,
                );
                self.phase1 = wrap_phase(self.phase1 + 293.66 * inv_sr); // D4
                self.phase2 = wrap_phase(self.phase2 + 440.0 * inv_sr); // A4
                self.phase3 = wrap_phase(self.phase3 + 587.33 * inv_sr); // D5
                let chord = 0.45 * (self.phase1 * TAU).sin()
                    + 0.35 * (self.phase2 * TAU).sin()
                    + 0.25 * (self.phase3 * TAU).sin();
                0.5 * env_fire * (lp + bp) + 0.6 * env_chime * chord
            }
            // Rope snag/attach knot thump + creak
            SoundId::RopeAttach => {
                let env = (1.0 - (-t * 200.0).exp()) * (-t * 18.0).exp();
                self.phase1 = wrap_phase(self.phase1 + (280.0 - 90.0 * u) * inv_sr);
                let (_, bp, _) = svf_step(n, 1400.0, 2.2, sr, &mut self.lp, &mut self.bp);
                env * (0.6 * (self.phase1 * TAU).sin() + 0.45 * bp)
            }
            // Taut rope straining creak
            SoundId::RopePull => {
                let env = (1.0 - (-t * 60.0).exp()) * (-t * 8.0).exp();
                let f = 180.0 + 95.0 * (t * 9.0 * TAU).sin();
                self.phase1 = wrap_phase(self.phase1 + f * inv_sr);
                let (_, bp, _) = svf_step(n, 850.0, 3.0, sr, &mut self.lp, &mut self.bp);
                env * (0.55 * (self.phase1 * TAU).sin() + 0.45 * bp)
            }
            // Heavy timber drawbridge lowering + ground thud
            SoundId::DrawbridgeDown => {
                let env_groan = (1.0 - (-t * 20.0).exp()) * (1.0 - u).powf(0.6);
                let thud_t = (t - 0.52).max(0.0);
                let thud = if t > 0.52 {
                    (-thud_t * 14.0).exp()
                } else {
                    0.0
                };
                self.phase1 = wrap_phase(self.phase1 + (85.0 - 25.0 * u) * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + 58.0 * inv_sr);
                let (lp, _, _) = svf_step(n, 280.0, 1.3, sr, &mut self.lp, &mut self.bp);
                0.45 * env_groan * ((self.phase1 * TAU).sin() + 0.5 * lp)
                    + 0.75 * thud * ((self.phase2 * TAU).sin() + 0.6 * lp)
            }
            // Steel cable taut ping when zipline locks in
            SoundId::ZiplineRigged => {
                let env = (1.0 - (-t * 240.0).exp()) * (-t * 6.0).exp();
                self.phase1 = wrap_phase(self.phase1 + 330.0 * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + 662.0 * inv_sr);
                self.phase3 = wrap_phase(self.phase3 + 1325.0 * inv_sr);
                env * (0.5 * (self.phase1 * TAU).sin()
                    + 0.35 * (self.phase2 * TAU).sin()
                    + 0.25 * (self.phase3 * TAU).sin())
            }
            // Lift-line winch taking up the load: a ratchet's pawl clicking
            // over its teeth on a low geared hum (not a rising whistle: the
            // line hauls you up, it is no slide).
            SoundId::ZiplineStart => {
                // A pulley running away down the line: a whine rising as it
                // gathers speed over a rush of air.
                let env = (1.0 - (-t * 18.0).exp()) * (1.0 - u).powf(0.8);
                let whine_hz = 620.0 + 780.0 * u.sqrt() + 14.0 * (t * 38.0).sin();
                self.phase1 = wrap_phase(self.phase1 + whine_hz * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + 2.01 * whine_hz * inv_sr);
                let whine = 0.30 * (self.phase1 * TAU).sin() + 0.10 * (self.phase2 * TAU).sin();
                let (_, rush, _) =
                    svf_step(n, 900.0 + 1400.0 * u, 1.6, sr, &mut self.lp, &mut self.bp);
                env * (whine + 0.7 * rush)
            }
            // Sharp metallic padlock shackle snap
            SoundId::PadlockBreak => {
                let env = (-t * 14.0).exp();
                self.phase1 = wrap_phase(self.phase1 + 1180.0 * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + 2790.0 * inv_sr);
                self.phase3 = wrap_phase(self.phase3 + 4120.0 * inv_sr);
                let (_, bp, _) = svf_step(n, 3400.0, 2.5, sr, &mut self.lp, &mut self.bp);
                env * (0.4 * (self.phase1 * TAU).sin()
                    + 0.35 * (self.phase2 * TAU).sin()
                    + 0.25 * (self.phase3 * TAU).sin()
                    + 0.45 * bp)
            }
            // Crisp crystalline / ceramic shatter burst
            SoundId::Shatter => {
                let env = (1.0 - (-t * 320.0).exp()) * (-t * 7.5).exp();
                let sparkle = if next_unit(&mut self.rng) > 0.72 {
                    1.5
                } else {
                    0.6
                };
                let (_, bp, hp) =
                    svf_step(n * sparkle, 3600.0, 2.2, sr, &mut self.lp, &mut self.bp);
                self.phase1 = wrap_phase(self.phase1 + 2950.0 * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + 4420.0 * inv_sr);
                env * (0.45 * hp
                    + 0.4 * bp
                    + 0.25 * (self.phase1 * TAU).sin()
                    + 0.2 * (self.phase2 * TAU).sin())
            }
            // Rising high-tech drone charge-up warning telegraph
            SoundId::DroneTelegraph => {
                let env = (1.0 - (-t * 45.0).exp())
                    * (1.0 - 0.35 * u)
                    * (-((u - 0.92).max(0.0) * 18.0)).exp();
                let f = 440.0 + 980.0 * u * u;
                self.phase1 = wrap_phase(self.phase1 + f * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + (f * 1.5) * inv_sr);
                let pulse = 0.65 + 0.35 * (t * 28.0 * TAU).sin();
                env * pulse * (0.55 * (self.phase1 * TAU).sin() + 0.35 * (self.phase2 * TAU).sin())
            }
            // Electric pulse zap fired by security drone
            SoundId::DroneShot => {
                let env = (1.0 - (-t * 300.0).exp()) * (-t * 16.0).exp();
                let f = 1450.0 * (-t * 18.0).exp() + 240.0;
                self.phase1 = wrap_phase(self.phase1 + f * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + (f * 2.0) * inv_sr);
                let sig = (self.phase1 * TAU).sin() + 0.4 * (self.phase2 * TAU).sin();
                env * (0.75 * sig + 0.25 * n)
            }
            // Metallic chassis spark hit on drone
            SoundId::DroneHit => {
                let env = (1.0 - (-t * 350.0).exp()) * (-t * 20.0).exp();
                self.phase1 = wrap_phase(self.phase1 + 820.0 * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + 1930.0 * inv_sr);
                let (_, bp, _) = svf_step(n, 2600.0, 2.2, sr, &mut self.lp, &mut self.bp);
                env * (0.5 * (self.phase1 * TAU).sin()
                    + 0.35 * (self.phase2 * TAU).sin()
                    + 0.4 * bp)
            }
            // Drone power-down pop + electrical burst
            SoundId::DroneDestroyed => {
                let env_boom = (1.0 - (-t * 180.0).exp()) * (-t * 5.2).exp();
                let f_drop = 680.0 * (-t * 6.5).exp() + 65.0;
                self.phase1 = wrap_phase(self.phase1 + f_drop * inv_sr);
                let (lp, bp, _) = svf_step(
                    n,
                    900.0 * (-t * 4.0).exp() + 140.0,
                    1.3,
                    sr,
                    &mut self.lp,
                    &mut self.bp,
                );
                env_boom * (0.55 * (self.phase1 * TAU).sin() + 0.45 * lp + 0.35 * bp)
            }
            // Resonant crystal/core hit on carrier weak point
            SoundId::CarrierWeakPoint => {
                let env = (1.0 - (-t * 240.0).exp()) * (-t * 8.0).exp();
                self.phase1 = wrap_phase(self.phase1 + 523.25 * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + 1046.5 * inv_sr);
                self.phase3 = wrap_phase(self.phase3 + 1567.98 * inv_sr);
                env * (0.45 * (self.phase1 * TAU).sin()
                    + 0.35 * (self.phase2 * TAU).sin()
                    + 0.25 * (self.phase3 * TAU).sin())
            }
            // Big deep mechanical shutdown + celebratory bass boom
            SoundId::CarrierDestroyed => {
                let env = (1.0 - (-t * 120.0).exp()) * (-t * 2.6).exp();
                let f = 140.0 * (-t * 3.5).exp() + 42.0;
                self.phase1 = wrap_phase(self.phase1 + f * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + (420.0 * (-t * 4.5).exp() + 90.0) * inv_sr);
                let (lp, bp, _) = svf_step(
                    n,
                    650.0 * (-t * 3.0).exp() + 110.0,
                    1.1,
                    sr,
                    &mut self.lp,
                    &mut self.bp,
                );
                env * (0.5 * (self.phase1 * TAU).sin()
                    + 0.3 * (self.phase2 * TAU).sin()
                    + 0.55 * lp
                    + 0.25 * bp)
            }
            // Stun orb popped mid-air with pistol shot
            SoundId::OrbShot => {
                let env = (1.0 - (-t * 300.0).exp()) * (-t * 15.0).exp();
                let f = 920.0 + 680.0 * u;
                self.phase1 = wrap_phase(self.phase1 + f * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + (f * 1.5) * inv_sr);
                env * (0.55 * (self.phase1 * TAU).sin()
                    + 0.35 * (self.phase2 * TAU).sin()
                    + 0.25 * n)
            }
            // Energy shield absorbing an orb hit
            SoundId::ShieldHit => {
                let env = (1.0 - (-t * 240.0).exp()) * (-t * 9.5).exp();
                let f = 310.0 - 110.0 * u;
                self.phase1 = wrap_phase(self.phase1 + f * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + (f * 2.4) * inv_sr);
                env * (0.6 * (self.phase1 * TAU).sin() + 0.35 * (self.phase2 * TAU).sin())
            }
            // Brief non-violent static-warble dazzle when shield depletes
            SoundId::PlayerStunned => {
                let env = (1.0 - (-t * 60.0).exp()) * (-t * 4.2).exp();
                let wobble = 260.0 + 110.0 * (t * 14.0 * TAU).sin();
                self.phase1 = wrap_phase(self.phase1 + wobble * inv_sr);
                let (_, bp, _) = svf_step(n, 900.0, 2.5, sr, &mut self.lp, &mut self.bp);
                env * (0.6 * (self.phase1 * TAU).sin() + 0.35 * bp)
            }
            // Crisp ascending triad fanfare for minigame start
            SoundId::MinigameStart => {
                let step = if u < 0.33 {
                    440.0
                } else if u < 0.66 {
                    554.37
                } else {
                    659.25
                };
                let env = (1.0 - (-t * 80.0).exp()) * (1.0 - u).powf(0.45);
                self.phase1 = wrap_phase(self.phase1 + step * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + step * 2.0 * inv_sr);
                env * (0.65 * (self.phase1 * TAU).sin() + 0.2 * (self.phase2 * TAU).sin())
            }
            // Bright uplifting arpeggiated victory fanfare
            SoundId::MinigameWin => {
                let note = if u < 0.22 {
                    523.25 // C5
                } else if u < 0.44 {
                    659.25 // E5
                } else if u < 0.66 {
                    783.99 // G5
                } else {
                    1046.5 // C6
                };
                let env = (1.0 - (-t * 90.0).exp()) * (1.0 - u * 0.85);
                self.phase1 = wrap_phase(self.phase1 + note * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + note * 1.5 * inv_sr);
                self.phase3 = wrap_phase(self.phase3 + 523.25 * inv_sr);
                env * (0.5 * (self.phase1 * TAU).sin()
                    + 0.25 * (self.phase2 * TAU).sin()
                    + 0.2 * (self.phase3 * TAU).sin())
            }
            // Friendly soft chime for advancing dialogue
            SoundId::DialogueNext => {
                let env = (1.0 - (-t * 260.0).exp()) * (-t * 24.0).exp();
                self.phase1 = wrap_phase(self.phase1 + 740.0 * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + 1110.0 * inv_sr);
                env * (0.55 * (self.phase1 * TAU).sin() + 0.3 * (self.phase2 * TAU).sin())
            }

            // ── Holodeck Story One-Shots ────────────────────────────────────

            // Seamless, glassy, slightly uncanny unmaking at the threshold
            SoundId::DeckDissolve => {
                let env = (1.0 - (-t * 45.0).exp()) * (1.0 - u).powf(1.8);
                // Smooth downward glide of pure glassy intervals (B4, F#5, C#6 -> minor-second shift)
                let glide = 1.0 - 0.14 * u * u;
                self.phase1 = wrap_phase(self.phase1 + 493.88 * glide * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + 739.99 * glide * inv_sr);
                self.phase3 = wrap_phase(self.phase3 + 1108.73 * glide * inv_sr);
                // Subtle uncanny tritone ghost partial fading out faster
                self.phase4 = wrap_phase(self.phase4 + 698.46 * glide * inv_sr);
                let glass = 0.42 * (self.phase1 * TAU).sin()
                    + 0.30 * (self.phase2 * TAU).sin()
                    + 0.16 * (self.phase3 * TAU).sin()
                    + 0.14 * (1.0 - u) * (self.phase4 * TAU).sin();
                // Gentle non-resonant air hush sweeping softly down to silence
                let (air_lp, _, _) = svf_step(
                    n,
                    1100.0 * (1.0 - 0.75 * u) + 180.0,
                    0.65,
                    sr,
                    &mut self.lp,
                    &mut self.bp,
                );
                let (smooth_glass, _, _) = svf_step(
                    glass,
                    2600.0 * (1.0 - 0.72 * u) + 320.0,
                    0.70,
                    sr,
                    &mut self.lp2,
                    &mut self.bp2,
                );
                env * (0.78 * smooth_glass + 0.18 * air_lp)
            }
            // Reverse of dissolve: gathering crystalline energy locking into solid form
            SoundId::DeckMake => {
                let ramp = (u / 0.62).min(1.0);
                let gather_env = (1.0 - (-t * 28.0).exp()) * (0.35 + 0.65 * ramp);
                let rise = 0.85 + 0.15 * ramp;
                // Crystalline high-mid partials (no low-mid vocal bend) + bright solid lock-in ring
                self.phase1 = wrap_phase(self.phase1 + 880.0 * rise * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + 1318.51 * rise * inv_sr);
                self.phase3 = wrap_phase(self.phase3 + 1760.0 * rise * inv_sr);
                let gather = if u < 0.68 {
                    let fade = (1.0 - ((u - 0.62).max(0.0) / 0.06)).clamp(0.0, 1.0);
                    gather_env
                        * fade
                        * (0.45 * (self.phase1 * TAU).sin()
                            + 0.32 * (self.phase2 * TAU).sin()
                            + 0.22 * (self.phase3 * TAU).sin())
                } else {
                    0.0
                };
                let (shimmer_lp, _, _) = svf_step(
                    n,
                    600.0 + 2200.0 * ramp,
                    0.65,
                    sr,
                    &mut self.lp,
                    &mut self.bp,
                );
                let lock = if u >= 0.60 {
                    let lt = (u - 0.60) / 0.40;
                    let lock_env = (1.0 - (-lt * 60.0).exp()) * (-lt * 3.8).exp();
                    let click_env = (-lt * 55.0).exp();
                    self.phase4 = wrap_phase(self.phase4 + 523.25 * inv_sr);
                    let bell = 0.48 * (self.phase4 * TAU).sin()
                        + 0.34 * (self.phase4 * 2.0 * TAU).sin()
                        + 0.18 * (self.phase4 * 3.0 * TAU).sin();
                    let (_, click_bp, _) =
                        svf_step(n, 1950.0, 1.6, sr, &mut self.lp2, &mut self.bp2);
                    0.72 * lock_env * bell + 0.18 * click_env * click_bp
                } else {
                    0.0
                };
                gather + 0.14 * gather_env * shimmer_lp + lock
            }
            // Main power outage: heavy switchgear drop, electrical facility spin-down, crisp metallic relays, silence
            SoundId::PowerLost => {
                // Initial heavy main-breaker drop (low mechanical thump + sharp contact snap)
                let breaker_thud = (1.0 - (-t * 320.0).exp()) * (-t * 36.0).exp();
                let breaker_snap = (-t * 140.0).exp();
                self.phase4 = wrap_phase(self.phase4 + 72.0 * inv_sr);
                let (_, snap_bp, _) = svf_step(n, 2500.0, 2.0, sr, &mut self.lp, &mut self.bp);
                // Balanced mains hum + facility ventilation spin-down winding down smoothly to dead silence
                let smooth_end = if t > 0.82 {
                    ((0.96 - t) / 0.14).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                let hum_env = (1.0 - (-t * 100.0).exp()) * (-t * 1.9).exp() * smooth_end;
                let base_hz = 26.0 + 94.0 * (-t * 2.2).exp();
                self.phase1 = wrap_phase(self.phase1 + base_hz * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + (base_hz * 2.0) * inv_sr);
                self.phase3 = wrap_phase(self.phase3 + (base_hz * 3.0) * inv_sr);
                let hum = 0.34 * (self.phase1 * TAU).sin()
                    + 0.28 * (self.phase2 * TAU).sin()
                    + 0.18 * (self.phase3 * TAU).sin()
                    + 0.12 * (self.phase1 * 4.0 * TAU).sin()
                    + 0.08 * (self.phase1 * 6.0 * TAU).sin();
                let (fan_air, _, _) = svf_step(
                    n,
                    620.0 * (-t * 2.2).exp() + 110.0,
                    0.9,
                    sr,
                    &mut self.lp2,
                    &mut self.bp2,
                );
                // Loud, unmistakable metallic electromechanical relay dropouts at 0.09, 0.26, 0.48 s
                let relay = |at: f32, amp: f32| -> f32 {
                    let dt = t - at;
                    if (0.0..0.045).contains(&dt) {
                        amp * (1.0 - (-dt * 900.0).exp()) * (-dt * 95.0).exp()
                    } else {
                        0.0
                    }
                };
                let r_env = relay(0.09, 0.85) + relay(0.26, 0.72) + relay(0.48, 0.58);
                let relay_ping = if t > 0.06 {
                    0.35 * (t * 1680.0 * TAU).sin() + 0.25 * (t * 3150.0 * TAU).sin()
                } else {
                    0.0
                };
                let relays = r_env * (0.48 * snap_bp + relay_ping);
                0.42 * breaker_thud * (self.phase4 * TAU).sin()
                    + 0.32 * breaker_snap * snap_bp
                    + hum_env * (0.55 * hum + 0.22 * fan_air)
                    + relays
            }
            // Heavy 3 m log slamming & wedging + physically-based water splash bubble cloud & river surge
            SoundId::LogLodged => {
                // Phase 1 (0..0.30 s): crisp heavy hardwood slam (t=0.0) + far-end bank wedge (t=0.135)
                let wood_hit = |at: f32, amp: f32| -> f32 {
                    let dt = t - at;
                    if !(0.0..=0.30).contains(&dt) {
                        return 0.0;
                    }
                    let atk = 1.0 - (-dt * 1200.0).exp();
                    // Balanced fixed-pitch hardwood mass + trunk resonances (NOT muffled sub-bass, NOT drum pitch-drop)
                    let body = 0.42 * (-dt * 16.0).exp() * (dt * 52.0 * TAU).sin()
                        + 0.48 * (-dt * 20.0).exp() * (dt * 88.0 * TAU).sin()
                        + 0.40 * (-dt * 30.0).exp() * (dt * 176.0 * TAU).sin()
                        + 0.24 * (-dt * 48.0).exp() * (dt * 298.0 * TAU).sin();
                    amp * atk * (1.25 * body).tanh()
                };
                // Crisp woody slap & bark-splinter impact crack through SVF 1 (680-1450 Hz, 18 ms decay)
                let slap1 = (-t * 62.0).exp();
                let crack1 = if (0.008..0.045).contains(&t) {
                    0.75 * (-(t - 0.008) * 110.0).exp()
                } else {
                    0.0
                };
                let slap2 = if t >= 0.135 {
                    0.85 * (-(t - 0.135) * 68.0).exp()
                } else {
                    0.0
                };
                let crack2 = if (0.145..0.185).contains(&t) {
                    0.60 * (-(t - 0.145) * 120.0).exp()
                } else {
                    0.0
                };
                let wood_imp_env = slap1 + crack1 + slap2 + crack2;
                let (wood_lp, wood_bp, _) = svf_step(
                    n,
                    680.0 + 780.0 * (crack1 + crack2),
                    1.6,
                    sr,
                    &mut self.lp,
                    &mut self.bp,
                );
                let timber = wood_hit(0.0, 0.92)
                    + wood_hit(0.135, 0.72)
                    + wood_imp_env * (0.42 * wood_lp + 0.85 * wood_bp);

                // Phase 2 (0.035..1.20 s): warm river surge (SVF 2) + 24-bubble Van den Doel liquid splash cloud
                let wave = |start: f32, rise: f32, fall: f32| -> f32 {
                    let dt = t - start;
                    if dt >= 0.0 {
                        (1.0 - (-dt * rise).exp()) * (-dt * fall).exp()
                    } else {
                        0.0
                    }
                };
                let w_splash = wave(0.035, 26.0, 3.8);
                let w_surge1 = wave(0.22, 10.0, 2.5);
                let w_surge2 = wave(0.48, 7.5, 2.3);
                let fade_out = (1.0 - ((t - 0.88).max(0.0) / 0.32).min(1.0)).clamp(0.0, 1.0);
                let surge_env =
                    ((w_splash + 0.82 * w_surge1 + 0.55 * w_surge2) * 0.72).min(1.1) * fade_out;

                if next_unit(&mut self.rng) < 5.0 * inv_sr {
                    self.phase2 = next_unit(&mut self.rng);
                }
                self.phase1 += (self.phase2 - self.phase1) * (9.5 * inv_sr);
                let (river_lp, river_bp, _) = svf_step(
                    n,
                    250.0 + 280.0 * w_splash + 150.0 * self.phase1,
                    0.95,
                    sr,
                    &mut self.lp2,
                    &mut self.bp2,
                );

                // Physically-based Minnaert splash bubble & droplet cascade: (t0_s, f0_hz, amp)
                // Big plunge cavity bubbles (0.04-0.24s) -> churning surge bubbles (0.24-0.66s) -> falling droplets (0.66-1.06s)
                const SPLASH_BUBBLES: &[(f32, f32, f32)] = &[
                    (0.038, 235.0, 0.32),
                    (0.052, 390.0, 0.26),
                    (0.068, 620.0, 0.24),
                    (0.085, 310.0, 0.28),
                    (0.104, 880.0, 0.20),
                    (0.125, 470.0, 0.25),
                    (0.155, 265.0, 0.30),
                    (0.178, 740.0, 0.22),
                    (0.202, 1180.0, 0.16),
                    (0.228, 355.0, 0.24),
                    (0.265, 530.0, 0.22),
                    (0.305, 290.0, 0.24),
                    (0.342, 920.0, 0.17),
                    (0.388, 430.0, 0.20),
                    (0.435, 670.0, 0.18),
                    (0.485, 325.0, 0.20),
                    (0.540, 810.0, 0.16),
                    (0.595, 510.0, 0.16),
                    (0.660, 1080.0, 0.13),
                    (0.725, 760.0, 0.12),
                    (0.790, 1420.0, 0.10),
                    (0.855, 960.0, 0.09),
                    (0.925, 1680.0, 0.07),
                    (0.995, 1240.0, 0.06),
                ];
                let mut bubbles = 0.0f32;
                for &(t0, f0, amp) in SPLASH_BUBBLES {
                    let dt = t - t0;
                    if (0.0..0.095).contains(&dt) {
                        let decay = 26.0 + 0.072 * f0;
                        let env = (1.0 - (-dt * 600.0).exp()) * (-dt * decay).exp();
                        // Rising Minnaert chirp: f(dt) = f0 * (1 + 0.35 * (1 - exp(-40*dt)))
                        let phase = f0 * (1.35 * dt - (0.35 / 40.0) * (1.0 - (-dt * 40.0).exp()));
                        bubbles += amp * env * (phase * TAU).sin();
                    }
                }
                let water =
                    surge_env * (0.68 * river_lp + 0.42 * river_bp) + fade_out * 0.72 * bubbles;
                (timber + water).clamp(-1.35, 1.35)
            }
            // Bright, clinical, slightly-too-cheerful copy reconstitution chime
            SoundId::Reconstituted => {
                // Brief clinical materialization scan shimmer + soft solid tick
                let scan_env = if t < 0.22 {
                    (1.0 - (-t * 75.0).exp()) * (1.0 - t / 0.22)
                } else {
                    0.0
                };
                let scan_hz = 660.0 + 880.0 * (t / 0.22).clamp(0.0, 1.0);
                self.phase4 = wrap_phase(self.phase4 + scan_hz * inv_sr);
                let (scan_air, _, _) = svf_step(n, 1400.0, 0.9, sr, &mut self.lp, &mut self.bp);
                let note = |start: f32, amp: f32| -> f32 {
                    let dt = t - start;
                    if dt >= 0.0 {
                        amp * (1.0 - (-dt * 240.0).exp()) * (-dt * 5.2).exp()
                    } else {
                        0.0
                    }
                };
                self.phase1 = wrap_phase(self.phase1 + 523.25 * inv_sr); // C5
                self.phase2 = wrap_phase(self.phase2 + 659.25 * inv_sr); // E5
                self.phase3 = wrap_phase(self.phase3 + 880.0 * inv_sr); // A5
                let chime = note(0.14, 0.42) * (self.phase1 * TAU).sin()
                    + note(0.27, 0.42) * (self.phase2 * TAU).sin()
                    + note(0.40, 0.40) * (self.phase3 * TAU).sin();
                let (chime_lp, _, _) =
                    svf_step(chime, 2800.0, 0.7, sr, &mut self.lp2, &mut self.bp2);
                0.22 * scan_env * ((self.phase4 * TAU).sin() + 0.4 * scan_air) + chime_lp
            }
            // Small, warm, human acoustic relief: 3-note resolving sigh + soft warm breath
            SoundId::SavedRelief => {
                let n1 = (1.0 - (-t * 45.0).exp()) * (-t * 4.5).exp();
                let t2 = (t - 0.18).max(0.0);
                let n2 = if t > 0.18 {
                    (1.0 - (-t2 * 42.0).exp()) * (-t2 * 3.8).exp()
                } else {
                    0.0
                };
                let t3 = (t - 0.36).max(0.0);
                let n3 = if t > 0.36 {
                    (1.0 - (-t3 * 38.0).exp()) * (-t3 * 2.5).exp()
                } else {
                    0.0
                };
                // Warm D4 -> F#4 -> A4 resolving onto a soft warm D4+A4 cushion
                self.phase1 = wrap_phase(self.phase1 + 293.66 * inv_sr); // D4
                self.phase2 = wrap_phase(self.phase2 + 369.99 * inv_sr); // F#4
                self.phase3 = wrap_phase(self.phase3 + 440.0 * inv_sr); // A4
                self.phase4 = wrap_phase(self.phase4 + 146.83 * inv_sr); // D3 warm root
                let raw = 0.40 * n1 * (self.phase1 * TAU).sin()
                    + 0.42 * n2 * (self.phase2 * TAU).sin()
                    + 0.48 * n3 * (self.phase3 * TAU).sin()
                    + 0.24 * n3 * (self.phase4 * TAU).sin();
                let (sigh_air, _, _) = svf_step(n, 480.0, 0.7, sr, &mut self.lp2, &mut self.bp2);
                let (warm, _, _) = svf_step(raw, 1050.0, 0.75, sr, &mut self.lp, &mut self.bp);
                warm + 0.08 * n1 * sigh_air
            }
            // Physical rubber stamp hitting paper on a desk
            SoundId::FormStamp => {
                // Crisp subtle paper contact rustle + firm damped desk thump
                let thump_env = (1.0 - (-t * 500.0).exp()) * (-t * 46.0).exp();
                let f_thump = 82.0 + 75.0 * (-t * 80.0).exp();
                self.phase1 = wrap_phase(self.phase1 + f_thump * inv_sr);
                let slap_env = (1.0 - (-t * 700.0).exp()) * (-t * 70.0).exp();
                let (_, slap_bp, _) = svf_step(n, 1350.0, 1.3, sr, &mut self.lp, &mut self.bp);
                // Paper crispness + light spring-handle recoil click at t = 0.11 s
                let paper_env = (1.0 - (-t * 160.0).exp()) * (-t * 28.0).exp();
                let tc = (t - 0.11).max(0.0);
                let click_env = if t > 0.11 { (-tc * 105.0).exp() } else { 0.0 };
                self.phase2 = wrap_phase(self.phase2 + 1950.0 * inv_sr);
                let (_, paper_bp, _) = svf_step(n, 2400.0, 1.8, sr, &mut self.lp2, &mut self.bp2);
                0.68 * thump_env * (self.phase1 * TAU).sin()
                    + 0.48 * slap_env * slap_bp
                    + 0.18 * paper_env * paper_bp
                    + 0.22 * click_env * (0.5 * (self.phase2 * TAU).sin() + 0.5 * paper_bp)
            }
            // A 3 m wet log wrenching free from boulders in a river: organic wood creak & boulder crunch, heavy plunge splash & rolling log wake
            SoundId::LogFreed => {
                // Warm pink-shaped water/friction noise (1-pole pre-filter)
                self.phase2 += 0.14 * (n - self.phase2);
                let deep_n = self.phase2;

                let env_out = ((2.02 - t) / 0.28).clamp(0.0, 1.0);

                // Stage 1 (0.00..0.56 s): two slow, weighty wood-bending groans (Karplus/bowed stick-slip timbre, no clicks, no steady buzz)
                let groan = |start: f32, dur: f32, f0: f32, f1: f32| -> f32 {
                    let dt = t - start;
                    if (0.0..dur).contains(&dt) {
                        let u_g = dt / dur;
                        let env = (u_g * PI).sin().powf(0.8);
                        // Slow pitch sag & climb typical of heavy wet timber straining
                        let f = f0 + (f1 - f0) * u_g;
                        let wob = 1.0 + 0.04 * (dt * 11.0 * TAU).sin();
                        let ph = dt * f * wob;
                        let body = 0.50 * (ph * TAU).sin()
                            + 0.32 * (ph * 1.62 * TAU).sin()
                            + 0.20 * (ph * 2.48 * TAU).sin();
                        env * (0.65 * body + 0.55 * deep_n)
                    } else {
                        0.0
                    }
                };
                let creak =
                    groan(0.02, 0.26, 108.0, 132.0) * 0.90 + groan(0.28, 0.26, 124.0, 162.0) * 1.10;
                let (wood_lp, wood_bp, _) = svf_step(
                    creak,
                    290.0 + 130.0 * (t / 0.55).clamp(0.0, 1.0),
                    1.55,
                    sr,
                    &mut self.lp,
                    &mut self.bp,
                );

                // Heavy wet timber break-free drop + boulder knock at t = 0.54 s
                let free_dt = t - 0.54;
                let free_thud = if (0.0..0.28).contains(&free_dt) {
                    let env = (1.0 - (-free_dt * 240.0).exp()) * (-free_dt * 13.0).exp();
                    let body = 0.65 * (free_dt * 72.0 * TAU).sin()
                        + 0.44 * (free_dt * 136.0 * TAU).sin()
                        + 0.24 * (free_dt * 240.0 * TAU).sin();
                    env * (0.95 * body + 0.45 * (-free_dt * 70.0).exp() * deep_n)
                } else {
                    0.0
                };

                // Distinct heavy wet log roll knock at t = 1.16 s
                let roll_dt = t - 1.16;
                let roll_thud = if (0.0..0.32).contains(&roll_dt) {
                    let env = (1.0 - (-roll_dt * 180.0).exp()) * (-roll_dt * 10.5).exp();
                    let body = 0.68 * (roll_dt * 62.0 * TAU).sin()
                        + 0.42 * (roll_dt * 118.0 * TAU).sin()
                        + 0.22 * (roll_dt * 204.0 * TAU).sin();
                    env * body * 1.05
                } else {
                    0.0
                };

                let timber = 0.85 * wood_lp + 0.70 * wood_bp + free_thud + roll_thud;

                // Stage 2 & 3 (0.56..2.05 s): low-hiss river plunge + clear liquid splash bubbles + rolling wake
                let wave = |start: f32, rise: f32, fall: f32| -> f32 {
                    let dt = t - start;
                    if dt >= 0.0 {
                        (1.0 - (-dt * rise).exp()) * (-dt * fall).exp()
                    } else {
                        0.0
                    }
                };
                let plunge = wave(0.56, 32.0, 3.5);
                let surge1 = wave(0.84, 12.0, 2.7);
                let roll_surge = wave(1.18, 14.0, 2.3);
                let water_env =
                    (1.05 * plunge + 0.58 * surge1 + 0.85 * roll_surge).min(1.20) * env_out;

                // Deep water-cavity displacement plunge
                let plunge_dt = t - 0.56;
                let plunge_mass = if (0.0..0.38).contains(&plunge_dt) {
                    let p_env = (1.0 - (-plunge_dt * 140.0).exp()) * (-plunge_dt * 8.5).exp();
                    let f = 48.0 + 68.0 * (-plunge_dt * 10.5).exp();
                    p_env
                        * (0.85 * (plunge_dt * f * TAU).sin()
                            + 0.34 * (plunge_dt * f * 1.85 * TAU).sin())
                } else {
                    0.0
                };

                // Low-hiss deep water turbulence (cutoff strictly <= 380 Hz so zero steam/air hiss!)
                self.phase1 = wrap_phase(self.phase1 + 2.6 * inv_sr);
                let swirl = 0.5 + 0.5 * (self.phase1 * TAU).sin();
                let water_cut = (190.0 + 140.0 * plunge + 110.0 * roll_surge + 60.0 * swirl)
                    .clamp(180.0, 380.0);
                let (water_lp, water_bp, _) = svf_step(
                    deep_n * 1.25,
                    water_cut,
                    0.90,
                    sr,
                    &mut self.lp2,
                    &mut self.bp2,
                );

                // Dominant liquid splash & bubble cloud (warm-to-crisp water droplets 200..960 Hz so water is unmistakable)
                const SPLASH_BUBBLES: &[(f32, f32, f32)] = &[
                    (0.575, 220.0, 0.38),
                    (0.592, 355.0, 0.34),
                    (0.610, 520.0, 0.30),
                    (0.630, 270.0, 0.35),
                    (0.652, 680.0, 0.26),
                    (0.676, 410.0, 0.30),
                    (0.702, 840.0, 0.22),
                    (0.732, 305.0, 0.30),
                    (0.764, 575.0, 0.26),
                    (0.798, 245.0, 0.30),
                    (0.835, 720.0, 0.22),
                    (0.875, 450.0, 0.24),
                    (0.920, 910.0, 0.18),
                    (0.970, 330.0, 0.24),
                    (1.025, 610.0, 0.20),
                    (1.180, 240.0, 0.34),
                    (1.208, 415.0, 0.28),
                    (1.240, 640.0, 0.24),
                    (1.275, 325.0, 0.26),
                    (1.315, 790.0, 0.20),
                    (1.360, 480.0, 0.22),
                    (1.410, 280.0, 0.24),
                    (1.465, 660.0, 0.18),
                    (1.525, 385.0, 0.19),
                    (1.595, 860.0, 0.14),
                    (1.670, 520.0, 0.14),
                    (1.750, 710.0, 0.11),
                    (1.835, 560.0, 0.08),
                ];
                let mut bubbles = 0.0f32;
                for &(t0, f0, amp) in SPLASH_BUBBLES {
                    let dt = t - t0;
                    if (0.0..0.085).contains(&dt) {
                        let decay = 26.0 + 0.055 * f0;
                        let env = (1.0 - (-dt * 450.0).exp()) * (-dt * decay).exp();
                        let ph = f0 * (1.16 * dt - (0.16 / 34.0) * (1.0 - (-dt * 34.0).exp()));
                        bubbles += amp * env * (ph * TAU).sin();
                    }
                }

                let water = water_env * (0.72 * water_lp + 0.40 * water_bp)
                    + (1.05 * plunge_mass + 1.15 * bubbles) * env_out;

                env_out * (1.55 * (0.95 * timber + 1.15 * water)).tanh()
            }
        };

        self.age += 1;
        if self.age >= self.duration {
            self.active = false;
        }
        // First-order DC blocker: y[n] = x[n] - x[n-1] + 0.995 * y[n-1]
        let dc_out = sample - self.hp_prev + 0.995 * self.hp_y_prev;
        self.hp_prev = sample;
        self.hp_y_prev = dc_out;
        dc_out * self.gain * 0.55
    }
}

fn sound_duration_secs(id: SoundId) -> f32 {
    match id {
        SoundId::Click | SoundId::DryFire | SoundId::Nock => 0.08,
        SoundId::ButtonOn
        | SoundId::ButtonOff
        | SoundId::Snap
        | SoundId::Grab
        | SoundId::Pocket
        | SoundId::DialogueNext
        | SoundId::Pop
        | SoundId::Impact
        | SoundId::Bump => 0.14,
        SoundId::Release
        | SoundId::Seat
        | SoundId::Eject
        | SoundId::Empty
        | SoundId::BackpackEmpty
        | SoundId::ArrowHit
        | SoundId::RopeAttach
        | SoundId::OrbShot => 0.20,
        SoundId::Catch
        | SoundId::Miss
        | SoundId::Stroke
        | SoundId::Erase
        | SoundId::Chamber
        | SoundId::Stash
        | SoundId::Unstash
        | SoundId::Quiver
        | SoundId::BalloonBack
        | SoundId::HookRefused
        | SoundId::Reeled
        | SoundId::DroneShot
        | SoundId::DroneHit
        | SoundId::ShieldHit
        | SoundId::PadlockBreak => 0.28,
        SoundId::Shot
        | SoundId::Crush
        | SoundId::Wear
        | SoundId::Loose
        | SoundId::HookOut
        | SoundId::Hooked
        | SoundId::ArrowIgnite
        | SoundId::ArrowExtinguish
        | SoundId::RopePull
        | SoundId::Shatter
        | SoundId::CarrierWeakPoint => 0.38,
        SoundId::Pull
        | SoundId::PlatesUp
        | SoundId::Ignite
        | SoundId::DroneTelegraph
        | SoundId::DroneDestroyed
        | SoundId::ZiplineRigged
        | SoundId::PlayerStunned
        | SoundId::MinigameStart => 0.55,
        SoundId::BurnCollapse
        | SoundId::BeaconLit
        | SoundId::DrawbridgeDown
        | SoundId::ZiplineStart
        | SoundId::CarrierDestroyed
        | SoundId::MinigameWin
        | SoundId::Reconstituted => 0.85,
        SoundId::FormStamp => 0.24,
        SoundId::DeckDissolve | SoundId::DeckMake => 0.55,
        SoundId::SavedRelief => 0.95,
        SoundId::LogLodged => 1.20,
        SoundId::PowerLost => 1.15,
        SoundId::LogFreed => 2.05,
    }
}

/// One pre-allocated continuous loop slot.
#[derive(Clone, Copy, Debug)]
pub struct LoopSlot {
    pub active: bool,
    pub kind: LoopKind,
    pub pos: Vec3,
    pub vel: Vec3,
    pub target_gain: f32,
    gain: f32,
    phase1: f32,
    phase2: f32,
    phase3: f32,
    lfo_phase: f32,
    lfo_phase2: f32,
    lp1: f32,
    bp1: f32,
    lp2: f32,
    bp2: f32,
    lp3: f32,
    bp3: f32,
    crackle_env: f32,
    drop_hz: f32,
    rng: u32,
}

impl Default for LoopSlot {
    fn default() -> Self {
        Self::new(0x41C6_4E6D)
    }
}

impl LoopSlot {
    pub const fn new(seed: u32) -> Self {
        Self {
            active: false,
            kind: LoopKind::Fire,
            pos: Vec3::ZERO,
            vel: Vec3::ZERO,
            target_gain: 0.0,
            gain: 0.0,
            phase1: 0.0,
            phase2: 0.0,
            phase3: 0.0,
            lfo_phase: 0.0,
            lfo_phase2: 0.0,
            lp1: 0.0,
            bp1: 0.0,
            lp2: 0.0,
            bp2: 0.0,
            lp3: 0.0,
            bp3: 0.0,
            crackle_env: 0.0,
            drop_hz: 1200.0,
            rng: seed,
        }
    }

    pub fn set(&mut self, kind: LoopKind, pos: Vec3, vel: Vec3, gain: f32) {
        if !self.active || self.kind != kind {
            self.kind = kind;
            self.lp1 = 0.0;
            self.bp1 = 0.0;
            self.lp2 = 0.0;
            self.bp2 = 0.0;
            self.lp3 = 0.0;
            self.bp3 = 0.0;
        }
        self.active = true;
        self.pos = pos;
        self.vel = vel;
        self.target_gain = gain.clamp(0.0, 2.0);
    }

    pub fn clear(&mut self) {
        self.target_gain = 0.0;
    }

    /// Synthesizes one mono sample for this loop using listener-relative Doppler
    /// where applicable, returning `(sample, still_active)`.
    pub fn next_sample(&mut self, listener: vp_sim::Pose, sr: f32) -> f32 {
        if !self.active {
            return 0.0;
        }
        // Smooth gain slew (~25 ms) so SetLoop/ClearLoop never click.
        let slew = 1.0 / (0.025 * sr);
        self.gain += (self.target_gain - self.gain) * slew;
        if self.target_gain <= 1e-5 && self.gain <= 1e-4 {
            self.gain = 0.0;
            self.active = false;
            return 0.0;
        }

        let inv_sr = 1.0 / sr;
        let n = next_noise(&mut self.rng);

        let raw = match self.kind {
            LoopKind::Fire => {
                // Low warm hearth rumble + mid flame flutter + stochastic crackles
                self.lfo_phase = wrap_phase(self.lfo_phase + 3.2 * inv_sr);
                let flutter = 0.75 + 0.25 * (self.lfo_phase * TAU).sin();
                let (rumble, _, _) = svf_step(n, 150.0, 0.8, sr, &mut self.lp1, &mut self.bp1);
                let (_, mid, _) =
                    svf_step(n, 520.0 * flutter, 1.4, sr, &mut self.lp2, &mut self.bp2);
                let crackle_prob = 86.4 * inv_sr;
                if next_unit(&mut self.rng) < crackle_prob {
                    self.crackle_env = 0.5 + 0.5 * next_unit(&mut self.rng);
                }
                self.crackle_env *= (-385.0 * inv_sr).exp();
                let crackle = self.crackle_env * n;
                0.55 * rumble + 0.35 * mid + 0.35 * crackle
            }
            LoopKind::DroneHum => {
                // Quad-rotor electric hum with radial Doppler pitch shift
                let doppler = doppler_factor(listener, self.pos, self.vel);
                let base_hz = 165.0 * doppler;
                self.phase1 = wrap_phase(self.phase1 + base_hz * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + (base_hz * 2.0) * inv_sr);
                self.phase3 = wrap_phase(self.phase3 + (base_hz * 3.0) * inv_sr);
                self.lfo_phase = wrap_phase(self.lfo_phase + (28.0 * doppler) * inv_sr);
                let rotor_am = 0.85 + 0.15 * (self.lfo_phase * TAU).sin();
                let (_, air, _) =
                    svf_step(n, 600.0 * doppler, 2.0, sr, &mut self.lp1, &mut self.bp1);
                rotor_am
                    * (0.58 * (self.phase1 * TAU).sin()
                        + 0.24 * (self.phase2 * TAU).sin()
                        + 0.12 * (self.phase3 * TAU).sin())
                    + 0.08 * air
            }
            LoopKind::MountainWind => {
                // Slow sweeping alpine breeze
                self.lfo_phase = wrap_phase(self.lfo_phase + 0.18 * inv_sr);
                let gust = 0.5 + 0.5 * (self.lfo_phase * TAU).sin();
                let cutoff = 260.0 + 340.0 * gust;
                let (_, breeze, _) = svf_step(n, cutoff, 2.2, sr, &mut self.lp1, &mut self.bp1);
                let (_, airy, _) = svf_step(n, 1150.0, 1.4, sr, &mut self.lp2, &mut self.bp2);
                (0.35 + 0.45 * gust) * (0.75 * breeze + 0.2 * airy)
            }
            LoopKind::GliderDrone => {
                // A small propeller engine far overhead: a buzzing fundamental
                // with the blades' chop, softened by distance.
                let doppler = doppler_factor(listener, self.pos, self.vel);
                let base_hz = 84.0 * doppler;
                self.phase1 = wrap_phase(self.phase1 + base_hz * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + 2.0 * base_hz * inv_sr);
                self.phase3 = wrap_phase(self.phase3 + 3.02 * base_hz * inv_sr);
                self.lfo_phase = wrap_phase(self.lfo_phase + 23.0 * doppler * inv_sr);
                let chop = 0.7 + 0.3 * (self.lfo_phase * TAU).sin();
                let buzz = 0.5 * (self.phase1 * TAU).sin()
                    + 0.3 * (self.phase2 * TAU).sin()
                    + 0.2 * (self.phase3 * TAU).sin();
                let (soft, _, _) = svf_step(
                    buzz + 0.25 * n,
                    420.0,
                    0.9,
                    sr,
                    &mut self.lp1,
                    &mut self.bp1,
                );
                chop * soft
            }
            LoopKind::DepotHum => {
                // Twilight industrial substation resonance
                self.phase1 = wrap_phase(self.phase1 + 60.0 * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + 120.0 * inv_sr);
                self.phase3 = wrap_phase(self.phase3 + 180.35 * inv_sr);
                let (air, _, _) = svf_step(n, 260.0, 1.0, sr, &mut self.lp1, &mut self.bp1);
                0.42 * (self.phase1 * TAU).sin()
                    + 0.28 * (self.phase2 * TAU).sin()
                    + 0.16 * (self.phase3 * TAU).sin()
                    + 0.22 * air
            }
            LoopKind::JungleRiver => {
                // Broad 8 m jungle river: warm deep current + organic aperiodic mid turbulence
                // (all energy rolled off cleanly below ~1 kHz so zero hiss fatigue over 60 s)
                self.phase3 += 0.72 * inv_sr;
                if self.phase3 >= 1.0 {
                    self.phase3 -= 1.0;
                    self.lfo_phase2 = next_unit(&mut self.rng);
                }
                self.lfo_phase += (self.lfo_phase2 - self.lfo_phase) * (2.2 * inv_sr);
                let (body, _, _) = svf_step(n, 210.0, 0.85, sr, &mut self.lp1, &mut self.bp1);
                let (mid_lp, mid_bp, _) = svf_step(
                    n,
                    460.0 + 180.0 * self.lfo_phase,
                    0.85,
                    sr,
                    &mut self.lp2,
                    &mut self.bp2,
                );
                // Subtle soft eddy laps using pre-filtered water noise (never raw white noise)
                if next_unit(&mut self.rng) < 9.0 * inv_sr {
                    self.crackle_env = (self.crackle_env + 0.35).min(0.8);
                }
                self.crackle_env *= (-6.5 * inv_sr).exp();
                let (_, eddy, _) = svf_step(
                    mid_lp,
                    320.0 + 140.0 * self.lfo_phase,
                    1.2,
                    sr,
                    &mut self.lp3,
                    &mut self.bp3,
                );
                (0.86 + 0.14 * self.lfo_phase)
                    * (0.58 * body + 0.34 * mid_lp + 0.20 * mid_bp + 0.26 * self.crackle_env * eddy)
            }
            LoopKind::Rain => {
                // Velvety pink jungle rain + smooth non-clicking wet canopy drops (zero SVF hiss or crackling)
                let pink = pink_step(n, &mut self.lp1, &mut self.bp1, &mut self.lp2);
                let a_hi = (TAU * 2400.0 * inv_sr).min(0.95);
                self.bp2 += a_hi * (pink - self.bp2);
                let a_lo = (TAU * 160.0 * inv_sr).min(0.95);
                self.lp3 += a_lo * (self.bp2 - self.lp3);
                let rain_bed = self.bp2 - self.lp3;

                if self.phase2 <= 0.0 || self.phase2 >= 1.0 {
                    if next_unit(&mut self.rng) < 30.0 * inv_sr {
                        self.phase2 = 0.001;
                        self.phase1 = 0.0;
                        let r = next_unit(&mut self.rng);
                        self.crackle_env = 0.25 + 0.75 * r * r;
                        self.drop_hz = 650.0 + 950.0 * next_unit(&mut self.rng);
                    } else {
                        self.phase2 = 0.0;
                    }
                }
                let wet_drop = if self.phase2 > 0.0 {
                    self.phase2 += inv_sr / 0.010;
                    let u = self.phase2.min(1.0);
                    let s = (u * PI).sin();
                    let d_env = s * s;
                    self.phase1 =
                        wrap_phase(self.phase1 + self.drop_hz * (1.0 + 0.12 * u) * inv_sr);
                    0.08 * d_env * self.crackle_env * ((self.phase1 * TAU).sin() + 2.5 * rain_bed)
                } else {
                    0.0
                };
                1.55 * (0.76 * rain_bed + wet_drop)
            }
            LoopKind::ThresholdHum => {
                // Soft, slightly alien electrical hum of an active holodeck threshold
                self.phase1 = wrap_phase(self.phase1 + 60.0 * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + 120.0 * inv_sr);
                self.phase3 = wrap_phase(self.phase3 + 240.6 * inv_sr);
                self.lfo_phase = wrap_phase(self.lfo_phase + 0.45 * inv_sr);
                let shimmer = 0.78 + 0.22 * (self.lfo_phase * TAU).sin();
                let (corona, _, _) = svf_step(n, 320.0, 1.2, sr, &mut self.lp1, &mut self.bp1);
                0.38 * (self.phase1 * TAU).sin()
                    + 0.26 * (self.phase2 * TAU).sin()
                    + 0.12 * shimmer * (self.phase3 * TAU).sin()
                    + 0.08 * corona
            }
            LoopKind::WaterPour => {
                // Water pouring into a flooded hollow: hollow basin slosh + turbulent stream + wet splashes (zero sine bloops)
                self.phase3 += 4.2 * inv_sr;
                if self.phase3 >= 1.0 {
                    self.phase3 -= 1.0;
                    self.lfo_phase2 = next_unit(&mut self.rng);
                }
                self.lfo_phase += (self.lfo_phase2 - self.lfo_phase) * (11.0 * inv_sr);

                // Layer 1: Hollow-cavity low-mid sloshing & echoing basin depth (210-380 Hz, Q=2.1)
                if next_unit(&mut self.rng) < 8.5 * inv_sr {
                    self.phase1 = (self.phase1 + 0.65).min(1.2);
                    self.phase2 = 210.0 + 170.0 * next_unit(&mut self.rng);
                }
                self.phase1 *= (-9.5 * inv_sr).exp();
                let hollow_hz = self.phase2.clamp(210.0, 380.0);
                let (hollow_lp, hollow_bp, _) =
                    svf_step(n, hollow_hz, 2.1, sr, &mut self.lp1, &mut self.bp1);
                let hollow = (0.38 + 0.62 * self.phase1) * (0.45 * hollow_lp + 0.55 * hollow_bp);

                // Layer 2: Modulated turbulent pouring water column (460-900 Hz, Q=1.05)
                let (stream_lp, stream_bp, _) = svf_step(
                    n,
                    460.0 + 440.0 * self.lfo_phase,
                    1.05,
                    sr,
                    &mut self.lp2,
                    &mut self.bp2,
                );
                let stream = (0.55 + 0.45 * self.lfo_phase) * (0.50 * stream_lp + 0.42 * stream_bp);

                // Layer 3: Overlapping wet liquid splashes (520-1500 Hz resonant noise bursts, Q=2.4)
                if next_unit(&mut self.rng) < 26.0 * inv_sr {
                    self.crackle_env =
                        (self.crackle_env + 0.45 + 0.55 * next_unit(&mut self.rng)).min(1.4);
                    self.drop_hz = 520.0 + 980.0 * next_unit(&mut self.rng);
                }
                self.crackle_env *= (-18.0 * inv_sr).exp();
                let (_, splash_bp, _) = svf_step(
                    stream_lp + 0.45 * n,
                    self.drop_hz.clamp(520.0, 1500.0),
                    2.4,
                    sr,
                    &mut self.lp3,
                    &mut self.bp3,
                );
                let splashes = 0.78 * self.crackle_env * splash_bp;

                0.95 * (hollow + stream + splashes)
            }
        };

        raw * self.gain * 0.42
    }
}

/// Zero-allocation character voice babble synthesizer.
#[derive(Clone, Copy, Debug)]
pub struct VoiceSynth {
    active: bool,
    voice: CharacterVoice,
    env: f32,
    syllable_pos: u32,
    syllable_len: u32,
    pause_len: u32,
    f0: f32,
    f0_target: f32,
    formant1: f32,
    formant2: f32,
    phase: f32,
    mod_phase: f32,
    lp1: f32,
    bp1: f32,
    lp2: f32,
    bp2: f32,
    rng: u32,
}

impl Default for VoiceSynth {
    fn default() -> Self {
        Self::new()
    }
}

impl VoiceSynth {
    pub const fn new() -> Self {
        Self {
            active: false,
            voice: CharacterVoice::Maren,
            env: 0.0,
            syllable_pos: 0,
            syllable_len: 6400,
            pause_len: 1600,
            f0: 210.0,
            f0_target: 210.0,
            formant1: 600.0,
            formant2: 1400.0,
            phase: 0.0,
            mod_phase: 0.0,
            lp1: 0.0,
            bp1: 0.0,
            lp2: 0.0,
            bp2: 0.0,
            rng: 0x517C_C1B7,
        }
    }

    pub fn set(&mut self, voice: CharacterVoice, active: bool, sr: f32) {
        let switched = self.voice != voice || (!self.active && active);
        self.voice = voice;
        self.active = active;
        if switched && active {
            self.pick_next_syllable(sr);
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    fn pick_next_syllable(&mut self, sr: f32) {
        self.syllable_pos = 0;
        let r1 = next_unit(&mut self.rng);
        let r2 = next_unit(&mut self.rng);
        let r3 = next_unit(&mut self.rng);
        match self.voice {
            CharacterVoice::Maren => {
                // Warm alto vowel-like syllables ~185-240 Hz
                self.syllable_len = ((0.11 + 0.08 * r1) * sr) as u32;
                self.pause_len = ((0.025 + 0.025 * r2) * sr) as u32;
                self.f0 = 185.0 + 45.0 * r1;
                self.f0_target = 185.0 + 55.0 * r3;
                const VOWELS: [(f32, f32); 5] = [
                    (700.0, 1220.0), // ah
                    (530.0, 1840.0), // eh
                    (390.0, 920.0),  // oo
                    (500.0, 1020.0), // oh
                    (420.0, 2050.0), // ih
                ];
                let idx = ((r2 * VOWELS.len() as f32) as usize).min(VOWELS.len() - 1);
                self.formant1 = VOWELS[idx].0;
                self.formant2 = VOWELS[idx].1;
            }
            CharacterVoice::Tinker7 => {
                // Cheerful robotic FM/pulse chirp syllables ~520-880 Hz
                self.syllable_len = ((0.065 + 0.055 * r1) * sr) as u32;
                self.pause_len = ((0.02 + 0.025 * r2) * sr) as u32;
                self.f0 = 520.0 + 280.0 * r1;
                self.f0_target = 540.0 + 340.0 * r3;
                self.formant1 = 1.5; // FM ratio
                self.formant2 = 1.2 + 1.4 * r2; // FM index
            }
        }
    }

    pub fn next_sample(&mut self, sr: f32) -> f32 {
        let target_env = if self.active { 1.0 } else { 0.0 };
        let slew = 1.0 / (0.015 * sr);
        self.env += (target_env - self.env) * slew;
        if !self.active && self.env < 1e-4 {
            self.env = 0.0;
            return 0.0;
        }

        let total = self.syllable_len + self.pause_len;
        if self.syllable_pos >= total {
            self.pick_next_syllable(sr);
        }
        let pos = self.syllable_pos;
        self.syllable_pos += 1;

        if pos >= self.syllable_len {
            return 0.0;
        }

        let u = pos as f32 / self.syllable_len.max(1) as f32;
        // Raised-cosine syllable envelope for smooth consonant-free babble
        let syl_env = (u * PI).sin().powf(0.6);
        let pitch = self.f0 + (self.f0_target - self.f0) * u;
        let inv_sr = 1.0 / sr;

        let raw = match self.voice {
            CharacterVoice::Maren => {
                self.phase = wrap_phase(self.phase + pitch * inv_sr);
                // Soft glottal saw+pulse blend
                let glottal = (2.0 * self.phase - 1.0) * 0.65 + (self.phase * TAU).sin() * 0.35;
                let (_, f1, _) = svf_step(
                    glottal,
                    self.formant1,
                    4.5,
                    sr,
                    &mut self.lp1,
                    &mut self.bp1,
                );
                let (_, f2, _) = svf_step(
                    glottal,
                    self.formant2,
                    5.5,
                    sr,
                    &mut self.lp2,
                    &mut self.bp2,
                );
                (0.68 * f1 + 0.42 * f2) * 0.9
            }
            CharacterVoice::Tinker7 => {
                self.phase = wrap_phase(self.phase + pitch * inv_sr);
                self.mod_phase = wrap_phase(self.mod_phase + (pitch * self.formant1) * inv_sr);
                let fm = (self.phase * TAU + self.formant2 * (self.mod_phase * TAU).sin()).sin();
                let pulse = if self.phase < 0.38 { 0.45 } else { -0.45 };
                0.7 * fm + 0.25 * pulse
            }
        };

        raw * syl_env * self.env * 0.32
    }
}
