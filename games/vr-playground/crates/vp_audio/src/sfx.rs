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

    // Holodeck Level 1 arrival & orientation one-shots
    /// A small passenger shuttle setting down gently on a pad, heard from inside its cabin.
    ShuttleTouchdown,
    /// The shuttle's canopy hatch unsealing, lifting smoothly on a servo, and latching open.
    HatchOpen,
    /// A desk terminal accepting a signature: a short, friendly, soft two-note rising chime.
    SignedChime,
    /// A wristwatch strap clasping round a wrist: a small crisp clasp snap, then a tiny bright power-on blip.
    WatchOn,
    /// A heavy, well-engineered interior sliding door moving one metre on a servo with a soft sealed stop.
    DeckDoor,
    /// A holodeck room turning into an open outdoor place: rising, opening shimmer widening into air.
    ProgramStart,
    /// A holodeck program ending normally: shimmer folding neatly back into a quiet room on a resolved tone.
    ProgramEnd,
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
    SoundId::ShuttleTouchdown,
    SoundId::HatchOpen,
    SoundId::SignedChime,
    SoundId::WatchOn,
    SoundId::DeckDoor,
    SoundId::ProgramStart,
    SoundId::ProgramEnd,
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
    /// Inside a small passenger shuttle's cabin in smooth flight: low steady engine thrum and soft air rush.
    ShuttleCabin,
    /// A large glass atrium with twenty or thirty people at a distance: indistinct reverberant murmur and soft footsteps.
    CrowdMurmur,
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
    phase5: f32,
    phase6: f32,
    lp: f32,
    bp: f32,
    lp2: f32,
    bp2: f32,
    lp3: f32,
    bp3: f32,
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
            phase5: 0.0,
            phase6: 0.0,
            lp: 0.0,
            bp: 0.0,
            lp2: 0.0,
            bp2: 0.0,
            lp3: 0.0,
            bp3: 0.0,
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
        self.phase5 = 0.0;
        self.phase6 = 0.0;
        self.lp = 0.0;
        self.bp = 0.0;
        self.lp2 = 0.0;
        self.bp2 = 0.0;
        self.lp3 = 0.0;
        self.bp3 = 0.0;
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
            // Passenger shuttle setting down gently on a pad (inside cabin): organic mechanical + 180-520Hz turbine/jet-fan cabin flight lead-in, cushioned +4-5dB gear thumps at 0.42s & 0.72s, brief pneumatic strut sigh + cabin bulkhead settle (0.80..1.15s), monotonic spool-down (0.90..2.65s)
            SoundId::ShuttleTouchdown => {
                let atk = 0.5 * (1.0 - (PI * (t / 0.030).min(1.0)).cos());
                let end_fade = if t >= 2.68 {
                    0.0
                } else if t > 2.42 {
                    0.5 * (1.0 + (PI * ((t - 2.42) / 0.26)).cos())
                } else {
                    1.0
                };

                // Steady flight propulsion through 0.90 s, then strictly monotonic downward spool-down (0.90..2.65 s)
                let s_u = ((t - 0.90) / 1.75).clamp(0.0, 1.0);
                let spool = (1.0 - s_u).powf(1.28);
                let eng_env = atk * (0.02 + 0.98 * spool) * ((2.65 - t) / 0.34).clamp(0.0, 1.0);

                // Softened (~45% lower) pure 108/216/324 Hz mechanical engine tones + gentle 510->175 Hz turbine overtone
                let f_eng_a = 42.0 + 66.0 * spool; // 108 -> 42 Hz
                let f_eng_b = f_eng_a * 1.013; // twin-pod synchrophaser beat
                let f_turb = 175.0 + 335.0 * spool.powf(0.90); // 510 -> 175 Hz gentle turbine hum
                self.phase1 = wrap_phase(self.phase1 + f_eng_a * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + f_eng_b * inv_sr);
                self.phase3 = wrap_phase(self.phase3 + f_turb * inv_sr);

                let p1 = self.phase1 * TAU;
                let p2 = self.phase2 * TAU;
                let pt = self.phase3 * TAU;
                let blade_mod = 0.85 + 0.15 * (0.5 * p1).sin();
                let mech_thrum = blade_mod
                    * (0.19 * p1.sin()
                        + 0.13 * (2.0 * p1).sin()
                        + 0.055 * (3.0 * p1).sin()
                        + 0.055 * p2.sin()
                        + 0.036 * (2.0 * p2).sin()
                        + 0.045 * (0.5 * p1).sin());
                let turbine_hum =
                    (0.24 + 0.76 * spool) * (0.022 * pt.sin() + 0.007 * (2.0 * pt).sin());

                // Organic warm filtered turbine/jet-fan cabin air (180-520 Hz smooth pink noise) spooling smoothly DOWN in cutoff & level
                let pink = pink_step(n, &mut self.phase4, &mut self.phase5, &mut self.phase6);
                let (fuselage_lp, fan_low_bp, _) = svf_step(
                    blade_mod * pink,
                    165.0 + 135.0 * spool,
                    0.74,
                    sr,
                    &mut self.lp,
                    &mut self.bp,
                );
                let (turb_air_lp, jet_fan_bp, _) = svf_step(
                    blade_mod * pink,
                    185.0 + 335.0 * spool,
                    0.92,
                    sr,
                    &mut self.lp2,
                    &mut self.bp2,
                );
                let cabin_turbine_air = 0.30 * fuselage_lp
                    + 0.22 * fan_low_bp
                    + (0.14 + 0.38 * spool) * (0.72 * jet_fan_bp + 0.28 * turb_air_lp);
                let propulsion = 0.94 * eng_env * (mech_thrum + turbine_hum + cabin_turbine_air);

                // Two clearly felt (+4-5 dB over cruise) soft cushioned landing-gear thumps at 0.42 s (main gear) & 0.72 s (nose gear, softer & lower)
                let gear_thump = |at: f32, amp: f32, f_hi: f32, f_lo: f32| -> (f32, f32) {
                    let dt = t - at;
                    if (0.0..0.30).contains(&dt) {
                        let g_atk = 0.5 * (1.0 - (PI * (dt / 0.013).min(1.0)).cos());
                        let ph = f_lo * dt + ((f_hi - f_lo) / 26.0) * (1.0 - (-dt * 26.0).exp());
                        let body = 0.66 * (-dt * 16.0).exp() * (ph * TAU).sin()
                            + 0.36 * (-dt * 24.0).exp() * (dt * (f_lo * 2.0) * TAU).sin()
                            + 0.16 * (-dt * 38.0).exp() * (dt * (f_lo * 2.85) * TAU).sin();
                        let pad_env = amp * g_atk * (-dt * 30.0).exp();
                        (amp * g_atk * body, pad_env)
                    } else {
                        (0.0, 0.0)
                    }
                };
                let (thump1, pad1) = gear_thump(0.42, 0.88, 92.0, 62.0);
                let (thump2, pad2) = gear_thump(0.72, 0.66, 82.0, 55.0);

                // Unmistakable brief hull & oleo-strut settle (0.80..1.15 s: soft damped pneumatic strut sigh + subtle warm cabin bulkhead creak/settle)
                let settle_dt = t - 0.80;
                let strut_sigh_env = if (0.0..0.36).contains(&settle_dt) {
                    0.5 * (1.0 - (PI * (settle_dt / 0.036).min(1.0)).cos())
                        * (-settle_dt * 6.8).exp()
                } else {
                    0.0
                };
                let creak = |at: f32, dur: f32, f0: f32, f1: f32, amp: f32| -> f32 {
                    let dt = t - at;
                    if (0.0..dur).contains(&dt) {
                        let u_c = dt / dur;
                        let e = (u_c * PI).sin().powi(2);
                        let f = f0 + (f1 - f0) * u_c;
                        amp * e
                            * (0.66 * (dt * f * TAU).sin()
                                + 0.24 * (dt * f * 1.88 * TAU).sin()
                                + 0.10 * (dt * f * 2.75 * TAU).sin())
                    } else {
                        0.0
                    }
                };
                let hull_settle =
                    creak(0.81, 0.17, 138.0, 110.0, 0.24) + creak(0.96, 0.17, 114.0, 92.0, 0.19);

                let (gear_pad_lp, strut_bp, _) = svf_step(
                    0.75 * pink + 0.25 * n,
                    410.0 - 170.0 * (settle_dt / 0.34).clamp(0.0, 1.0),
                    1.05,
                    sr,
                    &mut self.lp3,
                    &mut self.bp3,
                );
                let gear_and_settle = thump1
                    + thump2
                    + 0.48 * (pad1 + pad2) * gear_pad_lp
                    + 0.62 * strut_sigh_env * (0.40 * gear_pad_lp + 0.68 * strut_bp)
                    + hull_settle;

                end_fade * 1.46 * (propulsion + gear_and_settle)
            }
            // Shuttle canopy hatch lifting open: pressurized valve release + 2.45->1.4kHz pneumatic seal hiss (0..0.24s), realistic 3-layer electromechanical actuator (135->225Hz torque hum + 480->920Hz Q=1.1 ball-screw/hydraulic friction + <=0.08 920->1480Hz gearbox whir, 0.25..1.28s), fuller crisp mechanical latch (1.30..1.46s)
            SoundId::HatchOpen => {
                let end_fade = if t >= 1.53 {
                    0.0
                } else if t > 1.44 {
                    0.5 * (1.0 + (PI * ((t - 1.44) / 0.09)).cos())
                } else {
                    1.0
                };

                let pink = pink_step(n, &mut self.phase4, &mut self.phase5, &mut self.phase6);

                // 1. Crisp pressurized pneumatic seal-release hiss (0.00..0.245 s: pressurized valve pop transient + tight 2450->1400 Hz air vent)
                let valve_pop = if (0.003..0.028).contains(&t) {
                    let dt = t - 0.003;
                    let e = (1.0 - (-dt * 1600.0).exp()) * (-dt * 185.0).exp();
                    e * (0.18 * (dt * 360.0 * TAU).sin()
                        + 0.22 * (dt * 820.0 * TAU).sin()
                        + 0.14 * (dt * 1740.0 * TAU).sin())
                } else {
                    0.0
                };
                let hiss_env = if t < 0.248 {
                    let atk = 0.5 * (1.0 - (PI * ((t - 0.004).max(0.0) / 0.012).min(1.0)).cos());
                    let dec = (-t * 10.2).exp() * ((0.248 - t) / 0.060).clamp(0.0, 1.0);
                    atk * dec
                } else {
                    0.0
                };
                let hiss_u = (t / 0.24).clamp(0.0, 1.0);
                let (_, hiss_bp, _) = svf_step(
                    0.72 * pink + 0.28 * n,
                    2450.0 - 1050.0 * hiss_u,
                    1.35,
                    sr,
                    &mut self.lp,
                    &mut self.bp,
                );
                let pneumatic = valve_pop + 0.92 * hiss_env * hiss_bp;

                // 2. Realistic 3-layer electromechanical canopy actuator (0.25..1.28 s: subtle 135->225 Hz torque hum + smooth 480->920 Hz Q=1.1 hydraulic/ball-screw friction + <=0.08 quiet 920->1480 Hz gearbox whir; zero slide-whistle pure sine!)
                let servo_dt = t - 0.25;
                let servo = if (0.0..1.03).contains(&servo_dt) {
                    let vel_in = if servo_dt < 0.16 {
                        0.5 * (1.0 - (PI * (servo_dt / 0.16)).cos())
                    } else {
                        1.0
                    };
                    let vel_out = if servo_dt > 0.82 {
                        0.5 * (1.0 + (PI * ((servo_dt - 0.82) / 0.21).clamp(0.0, 1.0)).cos())
                    } else {
                        1.0
                    };
                    let vel = vel_in * vel_out;
                    let lift_u = (servo_dt / 1.03).clamp(0.0, 1.0);
                    let curve = lift_u * lift_u * (3.0 - 2.0 * lift_u);

                    // (a) Subtle low motor torque hum (135 -> 225 Hz)
                    let f_torque = 135.0 + 90.0 * curve;
                    self.phase1 = wrap_phase(self.phase1 + f_torque * inv_sr);
                    self.phase2 = wrap_phase(self.phase2 + (2.0 * f_torque) * inv_sr);
                    let torque_hum =
                        0.135 * (self.phase1 * TAU).sin() + 0.048 * (self.phase2 * TAU).sin();

                    // (b) Smooth soft hydraulic / ball-screw linear actuator friction (pink 480 -> 920 Hz, Q=1.10)
                    let (act_lp, act_bp, _) = svf_step(
                        pink,
                        480.0 + 440.0 * curve,
                        1.10,
                        sr,
                        &mut self.lp2,
                        &mut self.bp2,
                    );
                    let actuator_friction = 0.56 * act_bp + 0.22 * act_lp;

                    // (c) Subtle quiet brushed-motor / gearbox high-mid whir (920 -> 1480 Hz at <= 0.08 amplitude)
                    let f_gear = 920.0 + 560.0 * curve;
                    self.phase3 = wrap_phase(self.phase3 + f_gear * inv_sr);
                    let (_, gear_bp, _) =
                        svf_step(pink, f_gear, 2.20, sr, &mut self.lp3, &mut self.bp3);
                    let gearbox_whir = 0.032 * (self.phase3 * TAU).sin() + 0.068 * gear_bp;

                    vel * (torque_hum + actuator_friction + gearbox_whir)
                } else {
                    0.0
                };

                // 3. Fuller, crisper physical hold-open mechanical latch click (1.302..1.465 s)
                let pawl_dt = t - 1.302;
                let pawl = if (0.0..0.024).contains(&pawl_dt) {
                    let e = (1.0 - (-pawl_dt * 2100.0).exp()) * (-pawl_dt * 190.0).exp();
                    let (_, p_bp, _) = svf_step(n, 1480.0, 1.35, sr, &mut self.lp3, &mut self.bp3);
                    e * (0.28 * (pawl_dt * 420.0 * TAU).sin() + 0.54 * p_bp)
                } else {
                    0.0
                };
                let latch_dt = t - 1.325;
                let latch_click = if (0.0..0.080).contains(&latch_dt) {
                    let e_snap = (1.0 - (-latch_dt * 3000.0).exp()) * (-latch_dt * 175.0).exp();
                    let e_body = (1.0 - (-latch_dt * 1600.0).exp()) * (-latch_dt * 108.0).exp();
                    let (_, click_bp, _) =
                        svf_step(n, 2550.0, 1.40, sr, &mut self.lp3, &mut self.bp3);
                    0.74 * e_snap * click_bp
                        + e_body
                            * (0.30 * (latch_dt * 380.0 * TAU).sin()
                                + 0.30 * (latch_dt * 1260.0 * TAU).sin()
                                + 0.20 * (latch_dt * 2620.0 * TAU).sin())
                } else {
                    0.0
                };

                end_fade * 1.92 * (pneumatic + 1.10 * servo + 0.78 * (pawl + latch_click))
            }
            // Desk terminal accepting a signature: short, friendly, soft two-note rising chime (A4 -> E5, zero percussive click, warm singing sustain)
            SoundId::SignedChime => {
                let end_fade = if t >= 0.78 {
                    0.0
                } else if t > 0.64 {
                    0.5 * (1.0 + (PI * ((t - 0.64) / 0.14)).cos())
                } else {
                    1.0
                };

                self.phase1 = wrap_phase(self.phase1 + 440.00 * inv_sr); // A4
                self.phase2 = wrap_phase(self.phase2 + 659.25 * inv_sr); // E5
                self.phase3 = wrap_phase(self.phase3 + 660.30 * inv_sr); // gentle E5 twin-tine warmth
                self.phase4 = wrap_phase(self.phase4 + 329.63 * inv_sr); // E4 warm desk-body undertone

                let dt1 = t - 0.006;
                let note1 = if dt1 >= 0.0 {
                    // Rounded 8 ms soft chime bloom (zero percussive tap/click!)
                    let atk = 0.5 * (1.0 - (PI * (dt1 / 0.009).min(1.0)).cos());
                    atk * (0.62 * (-dt1 * 4.8).exp() * (self.phase1 * TAU).sin()
                        + 0.20 * (-dt1 * 8.5).exp() * (self.phase1 * 2.0 * TAU).sin()
                        + 0.06 * (-dt1 * 18.0).exp() * (self.phase1 * 3.0 * TAU).sin())
                } else {
                    0.0
                };

                let dt2 = t - 0.195;
                let note2 = if dt2 >= 0.0 {
                    let atk = 0.5 * (1.0 - (PI * (dt2 / 0.009).min(1.0)).cos());
                    atk * (0.50 * (-dt2 * 4.2).exp() * (self.phase2 * TAU).sin()
                        + 0.20 * (-dt2 * 4.4).exp() * (self.phase3 * TAU).sin()
                        + 0.21 * (-dt2 * 7.8).exp() * (self.phase2 * 2.0 * TAU).sin()
                        + 0.12 * (-dt2 * 5.2).exp() * (self.phase4 * TAU).sin()
                        + 0.05 * (-dt2 * 16.0).exp() * (self.phase2 * 3.0 * TAU).sin())
                } else {
                    0.0
                };

                let (warm_chime, _, _) =
                    svf_step(note1 + note2, 2350.0, 0.70, sr, &mut self.lp, &mut self.bp);

                end_fade * 1.12 * warm_chime
            }
            // Wristwatch strap clasping round a wrist: 25ms 900-1600Hz strap contact brush + crisp two-micro-click deployant metal clasp snap (0.01..0.105s, peak ~ -6 dBFS), clean silence (0.11..0.255s), then 2093Hz electronic watch piezo blip with flat 45ms plateau + 60ms decay + ~8% LP-tamed 3rd harmonic (0.26..0.44s)
            SoundId::WatchOn => {
                let end_fade = if t >= 0.49 {
                    0.0
                } else if t > 0.43 {
                    0.5 * (1.0 + (PI * ((t - 0.43) / 0.06)).cos())
                } else {
                    1.0
                };

                let pink = pink_step(n, &mut self.phase4, &mut self.phase5, &mut self.phase6);

                // 1. Brief subtle 25 ms leather/nylon strap contact brush (900-1600 Hz soft filtered noise, 0.010..0.036 s)
                let strap_dt = t - 0.010;
                let strap_brush = if (0.0..0.026).contains(&strap_dt) {
                    let u_s = strap_dt / 0.026;
                    let e = (u_s * PI).sin().powi(2);
                    let (_, s_bp, _) = svf_step(
                        0.65 * pink + 0.35 * n,
                        1220.0,
                        1.25,
                        sr,
                        &mut self.lp3,
                        &mut self.bp3,
                    );
                    e * (0.16 * (strap_dt * 210.0 * TAU).sin() + 0.34 * s_bp)
                } else {
                    0.0
                };

                // Crisp two-micro-click metallic deployant buckle snap (0.036 s micro-click 1 -> 0.053 s buckle lock, peak ~ -6 dBFS)
                let dt_a = t - 0.036;
                let micro_click1 = if (0.0..0.022).contains(&dt_a) {
                    let atk = 1.0 - (-dt_a * 3400.0).exp();
                    let (_, click_bp, _) =
                        svf_step(n, 3100.0, 1.75, sr, &mut self.lp, &mut self.bp);
                    atk * (0.38 * (-dt_a * 175.0).exp() * (dt_a * 1780.0 * TAU).sin()
                        + 0.36 * (-dt_a * 215.0).exp() * (dt_a * 3380.0 * TAU).sin())
                        + 0.38 * (-dt_a * 205.0).exp() * click_bp
                } else {
                    0.0
                };

                let dt_b = t - 0.053;
                let micro_click2 = if (0.0..0.055).contains(&dt_b) {
                    let atk = 1.0 - (-dt_b * 3600.0).exp();
                    let gap_gate = ((0.055 - dt_b) / 0.010).clamp(0.0, 1.0);
                    let (_, snap_bp, snap_hp) =
                        svf_step(n, 3450.0, 1.65, sr, &mut self.lp2, &mut self.bp2);
                    let buckle_body = 0.42 * (-dt_b * 68.0).exp() * (dt_b * 535.0 * TAU).sin()
                        + 0.22 * (-dt_b * 82.0).exp() * (dt_b * 270.0 * TAU).sin();
                    let metal_latch = 0.50 * (-dt_b * 95.0).exp() * (dt_b * 1680.0 * TAU).sin()
                        + 0.46 * (-dt_b * 125.0).exp() * (dt_b * 3280.0 * TAU).sin()
                        + 0.24 * (-dt_b * 175.0).exp() * (dt_b * 4760.0 * TAU).sin();
                    gap_gate
                        * (atk * (buckle_body + metal_latch)
                            + 0.54 * (-dt_b * 155.0).exp() * (0.74 * snap_bp + 0.26 * snap_hp))
                } else {
                    0.0
                };

                // Exact 0.0 during 0.110..0.260 s (clean 150 ms silent gap!)
                let clasp = if t < 0.109 {
                    1.15 * (1.26 * (strap_brush + 0.72 * micro_click1 + micro_click2)).tanh()
                } else {
                    0.0
                };

                // 2. Electronic digital-watch piezo power-on blip at 0.260..0.440 s: steady 2093 Hz with crisp flat 45 ms plateau + clean 60 ms decay + ~8% LP-tamed 3rd harmonic (6279 Hz)
                let blip_dt = t - 0.260;
                let blip_raw = if (0.0..0.180).contains(&blip_dt) {
                    self.phase1 = wrap_phase(self.phase1 + 2093.00 * inv_sr);
                    self.phase2 = wrap_phase(self.phase2 + 4186.01 * inv_sr);
                    self.phase3 = wrap_phase(self.phase3 + 6279.01 * inv_sr);
                    let atk = 0.5 * (1.0 - (PI * (blip_dt / 0.0028).min(1.0)).cos());
                    let piezo_env = if blip_dt < 0.048 {
                        1.0
                    } else {
                        (-(blip_dt - 0.048) * 34.0).exp()
                    };
                    0.74 * atk
                        * piezo_env
                        * (0.86 * (self.phase1 * TAU).sin()
                            + 0.07 * (self.phase2 * TAU).sin()
                            + 0.085 * (self.phase3 * TAU).sin())
                } else {
                    0.0
                };
                let (blip_clean, _, _) = if t >= 0.255 {
                    svf_step(blip_raw, 6500.0, 0.70, sr, &mut self.lp3, &mut self.bp3)
                } else {
                    (0.0, 0.0, 0.0)
                };

                end_fade * 1.18 * (clasp + blip_clean)
            }
            // Heavy, well-engineered interior sliding door moving 1 m on a servo: 0.95s smooth precision roller-carriage glide (70-680 Hz velvet rail travel + quiet steady brushless drive), ending in a soft overdamped rubber-gasket stop
            SoundId::DeckDoor => {
                let end_fade = if t >= 1.22 {
                    0.0
                } else if t > 1.12 {
                    0.5 * (1.0 + (PI * ((t - 1.12) / 0.10)).cos())
                } else {
                    1.0
                };

                let pink = pink_step(n, &mut self.phase4, &mut self.phase5, &mut self.phase6);

                // 1. Soft magnetic-keep unlatch & gasket unseat (0.006..0.075 s, clean precision release, no harsh crack)
                let unseat_dt = t - 0.006;
                let unseat = if (0.0..0.070).contains(&unseat_dt) {
                    let click_e = 0.5
                        * (1.0 - (PI * (unseat_dt / 0.004).min(1.0)).cos())
                        * (-unseat_dt * 135.0).exp();
                    let mass_e = 0.5
                        * (1.0 - (PI * (unseat_dt / 0.010).min(1.0)).cos())
                        * (-unseat_dt * 42.0).exp();
                    click_e
                        * (0.20 * (unseat_dt * 560.0 * TAU).sin()
                            + 0.13 * (unseat_dt * 1120.0 * TAU).sin())
                        + mass_e
                            * (0.28 * (unseat_dt * 74.0 * TAU).sin()
                                + 0.18 * (unseat_dt * 148.0 * TAU).sin())
                } else {
                    0.0
                };

                // 2. Full, weighty 0.95 s glide (0.04..0.99 s; steady cruise plateau 0.18..0.82 s) conveying a heavy 1 m door rolling smoothly along a precision rail
                let move_dt = t - 0.04;
                let vel = if (0.0..0.95).contains(&move_dt) {
                    let v_in = if move_dt < 0.15 {
                        0.5 * (1.0 - (PI * (move_dt / 0.15)).cos())
                    } else {
                        1.0
                    };
                    let v_out = if move_dt > 0.77 {
                        0.5 * (1.0 + (PI * ((move_dt - 0.77) / 0.18).clamp(0.0, 1.0)).cos())
                    } else {
                        1.0
                    };
                    v_in * v_out
                } else {
                    0.0
                };

                // Heavy carriage nylon/steel roller rumble (70-220 Hz) + tactile mid-band precision linear-track bearing roll (280-680 Hz, zero gritty >900 Hz air hiss!)
                self.phase3 = wrap_phase(self.phase3 + (16.0 + 9.0 * vel) * inv_sr);
                let wheel_cadence = 0.86
                    + 0.09 * (self.phase3 * TAU).sin()
                    + 0.05 * (self.phase3 * 2.0 * TAU + 0.7).sin();

                let (mass_roll_lp, track_mid_bp, _) = svf_step(
                    pink * wheel_cadence,
                    185.0 + 45.0 * vel,
                    0.74,
                    sr,
                    &mut self.lp,
                    &mut self.bp,
                );
                let (_, bearing_glide_bp, _) = svf_step(
                    pink * wheel_cadence,
                    470.0 + 130.0 * vel,
                    0.88,
                    sr,
                    &mut self.lp2,
                    &mut self.bp2,
                );

                // Quiet, steady brushless servo motor purr (128/256/512 Hz, subtle supporting drive rather than dominant organ hum)
                let f_servo = 126.0 + 6.0 * vel;
                self.phase1 = wrap_phase(self.phase1 + f_servo * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + (2.0 * f_servo) * inv_sr);
                let servo_purr = 0.15 * (self.phase1 * TAU).sin()
                    + 0.11 * (self.phase2 * TAU).sin()
                    + 0.045 * (self.phase2 * 2.0 * TAU).sin();

                let slide_raw = vel
                    * (0.86 * mass_roll_lp
                        + 0.56 * track_mid_bp
                        + 0.64 * bearing_glide_bp
                        + 0.58 * servo_purr);

                // 3. Soft, overdamped rubber-gasket sealed stop at 0.96..1.18 s (warm cushioned elastomer compression + soft magnetic keep engage, zero hollow drum boom)
                let cushion_dt = t - 0.935;
                let gasket_cushion = if (0.0..0.12).contains(&cushion_dt) {
                    let u_g = cushion_dt / 0.12;
                    let g_env = (u_g * PI).sin().powi(2);
                    0.44 * g_env * (0.55 * bearing_glide_bp + 0.45 * track_mid_bp)
                } else {
                    0.0
                };

                let stop_dt = t - 0.982;
                let sealed_stop = if (0.0..0.19).contains(&stop_dt) {
                    let s_atk = 0.5 * (1.0 - (PI * (stop_dt / 0.012).min(1.0)).cos());
                    let ph = 56.0 * stop_dt + (22.0 / 34.0) * (1.0 - (-stop_dt * 34.0).exp());
                    let overdamped_settle = s_atk
                        * (0.34 * (-stop_dt * 34.0).exp() * (ph * TAU).sin()
                            + 0.24 * (-stop_dt * 44.0).exp() * (stop_dt * 136.0 * TAU).sin()
                            + 0.14 * (-stop_dt * 58.0).exp() * (stop_dt * 278.0 * TAU).sin());
                    let rubber_seal = 0.40
                        * s_atk
                        * (-stop_dt * 36.0).exp()
                        * (mass_roll_lp + 0.6 * track_mid_bp);
                    let latch_dt = stop_dt - 0.032;
                    let soft_keep = if (0.0..0.046).contains(&latch_dt) {
                        let le = 0.5
                            * (1.0 - (PI * (latch_dt / 0.004).min(1.0)).cos())
                            * (-latch_dt * 135.0).exp();
                        le * (0.15 * (latch_dt * 580.0 * TAU).sin()
                            + 0.10 * (latch_dt * 1140.0 * TAU).sin())
                    } else {
                        0.0
                    };
                    overdamped_settle + rubber_seal + soft_keep
                } else {
                    0.0
                };

                // Velvet 920 Hz lowpass removes 100% of harsh/lo-fi upper hiss while keeping smooth sliding rail foley intact
                let (door_clean, _, _) = svf_step(
                    unseat + slide_raw + gasket_cushion + sealed_stop,
                    920.0,
                    0.70,
                    sr,
                    &mut self.lp3,
                    &mut self.bp3,
                );

                end_fade * 1.92 * door_clean
            }
            // Holodeck room turning into an open outdoor place: rising, opening crystalline harmonic shimmer (0..1.15s) blossoming into natural outdoor breeze & foliage air (0.72..2.33s)
            SoundId::ProgramStart => {
                let atk = 1.0 - (-t * 55.0).exp();
                let end_fade = if t >= 2.33 {
                    0.0
                } else if t > 1.98 {
                    0.5 * (1.0 + (PI * ((t - 1.98) / 0.35)).cos())
                } else {
                    1.0
                };

                // 1. Rising, opening arpeggiated crystalline harmonic shimmer (0.00..1.35 s, ascending D-major-9 partials + opening filter aperture)
                let open_u = (t / 1.05).clamp(0.0, 1.0);
                let open = open_u * open_u * (3.0 - 2.0 * open_u);

                const SHIMMER_NOTES: &[(f32, f32, f32, f32)] = &[
                    (0.00, 146.83, 0.28, 2.2),  // D3
                    (0.09, 220.00, 0.28, 2.3),  // A3
                    (0.20, 293.66, 0.32, 2.4),  // D4
                    (0.32, 369.99, 0.30, 2.5),  // F#4
                    (0.44, 440.00, 0.30, 2.6),  // A4
                    (0.56, 659.25, 0.26, 2.8),  // E5 (9th)
                    (0.68, 739.99, 0.26, 2.9),  // F#5
                    (0.80, 880.00, 0.23, 3.1),  // A5
                    (0.92, 1174.66, 0.19, 3.4), // D6
                ];
                let mut shimmer_raw = 0.0f32;
                for &(onset, hz, amp, decay) in SHIMMER_NOTES {
                    let dt = t - onset;
                    if (0.0..1.45).contains(&dt) {
                        let e_in = 0.5 * (1.0 - (PI * (dt / 0.035).min(1.0)).cos());
                        let e_out = (-dt * decay).exp();
                        // Gentle chorus twin partial for airy crystalline breadth
                        let w = (dt * hz * TAU).sin() + 0.45 * (dt * (hz * 1.0022) * TAU).sin();
                        let oct =
                            0.22 * (-dt * (decay * 1.6)).exp() * (dt * (hz * 2.0) * TAU).sin();
                        shimmer_raw += amp * e_in * (e_out * 0.72 * w + oct);
                    }
                }
                let shimmer_fade = ((1.55 - t) / 0.55).clamp(0.0, 1.0);
                let (shimmer_open, _, _) = svf_step(
                    shimmer_raw * shimmer_fade,
                    440.0 + 3700.0 * open,
                    0.74,
                    sr,
                    &mut self.lp,
                    &mut self.bp,
                );

                // 2. Blossoming wide open into natural outdoor breeze & rustling foliage air (0.68..2.33 s, zero whistle chirps!)
                let pink = pink_step(n, &mut self.phase4, &mut self.phase5, &mut self.phase6);
                let air_env = if t > 0.62 {
                    let dt = t - 0.62;
                    let swell = 0.5 * (1.0 - (PI * (dt / 0.52).min(1.0)).cos());
                    let gust_arc = 0.78 + 0.22 * ((dt - 0.15) * 0.85 * PI).sin().max(0.0);
                    swell * gust_arc * (-dt * 0.22).exp()
                } else {
                    0.12 * open
                };

                self.phase1 = wrap_phase(self.phase1 + 0.58 * inv_sr);
                self.phase2 = wrap_phase(self.phase2 + 3.7 * inv_sr);
                self.phase3 = wrap_phase(self.phase3 + 6.1 * inv_sr);
                let breeze_gust = 0.5 + 0.5 * (self.phase1 * TAU - 0.8).sin();
                let foliage_rustle =
                    0.78 + 0.13 * (self.phase2 * TAU).sin() + 0.09 * (self.phase3 * TAU).sin();

                let (wind_lp, wind_bp, _) = svf_step(
                    pink,
                    210.0 + 210.0 * breeze_gust,
                    0.76,
                    sr,
                    &mut self.lp2,
                    &mut self.bp2,
                );
                let (_, leaves_bp, _) = svf_step(
                    pink * foliage_rustle,
                    920.0 + 480.0 * breeze_gust,
                    0.72,
                    sr,
                    &mut self.lp3,
                    &mut self.bp3,
                );
                let outdoor_air =
                    air_env * (0.72 * wind_lp + 0.44 * wind_bp + 0.24 * open * leaves_bp);

                1.28 * atk * end_fade * (0.96 * shimmer_open + 0.92 * outdoor_air)
            }
            // Holodeck program ending normally: bright airy D6+A5 opening shimmer + receding outdoor breeze (0..0.48s), slow non-overlapping downward steps (A5 @ 0.44s -> F#5 @ 0.78s -> D5 @ 1.12s) with 3600->480Hz filter close, settling softly (1.30..2.32s) onto a quieter enclosed-room D4+A3 tonic
            SoundId::ProgramEnd => {
                let atk = 0.5 * (1.0 - (PI * (t / 0.042).min(1.0)).cos());
                let end_fade = if t >= 2.33 {
                    0.0
                } else if t > 1.90 {
                    0.5 * (1.0 + (PI * ((t - 1.90) / 0.43)).cos())
                } else {
                    1.0
                };

                // 1. Open bright & airy (0.00..0.48 s): soft high shimmer (D6 + A5 only, zero lower tones!) + gentle receding outdoor breeze
                let pink = pink_step(n, &mut self.phase4, &mut self.phase5, &mut self.phase6);
                let air_close = ((1.02 - t) / 1.02).clamp(0.0, 1.0);
                let foliage_flutter = 0.78 + 0.22 * (t * 4.2 * TAU).sin();
                let (breeze_lp, breeze_bp, _) = svf_step(
                    pink * foliage_flutter,
                    280.0 + 1480.0 * air_close,
                    0.74,
                    sr,
                    &mut self.lp2,
                    &mut self.bp2,
                );
                let (_, quiet_room_bp, _) =
                    svf_step(pink, 185.0, 0.72, sr, &mut self.lp3, &mut self.bp3);
                let air_to_room = (air_close * air_close) * (0.48 * breeze_lp + 0.48 * breeze_bp)
                    + 0.032 * ((2.15 - t) / 2.15).clamp(0.0, 1.0) * quiet_room_bp;

                let open_in = 0.5 * (1.0 - (PI * (t / 0.065).min(1.0)).cos());
                let open_out = ((0.54 - t) / 0.26).clamp(0.0, 1.0);
                let shimmer_voice = |hz: f32, dt_v: f32| -> f32 {
                    (dt_v * hz * TAU).sin() + 0.50 * (dt_v * (hz * 1.0024) * TAU + 0.7).sin()
                };
                let high_open_shimmer = open_in
                    * open_out
                    * (0.28 * shimmer_voice(1174.66, t) + 0.14 * shimmer_voice(880.00, t));

                // 2. Clean, slow, unmistakable downward steps (A5 @ 0.44s -> F#5 @ 0.78s -> D5 @ 1.12s; 340 ms apart with controlled decay so zero upward ambiguity!)
                let fold_step = |onset: f32, hz: f32, amp: f32, gate_len: f32| -> f32 {
                    let dt = t - onset;
                    if (0.0..gate_len).contains(&dt) {
                        let e_in = 0.5 * (1.0 - (PI * (dt / 0.048).min(1.0)).cos());
                        let g_out = ((gate_len - dt) / 0.18).clamp(0.0, 1.0);
                        let dry = e_in
                            * g_out
                            * (-dt * 3.8).exp()
                            * (shimmer_voice(hz, dt)
                                + 0.12 * (-dt * 5.8).exp() * (dt * (hz * 2.0) * TAU).sin());
                        let echo_dt = dt - 0.058;
                        let echo = if echo_dt > 0.0 {
                            let ei = 0.5 * (1.0 - (PI * (echo_dt / 0.036).min(1.0)).cos());
                            0.20 * ei * g_out * (-echo_dt * 3.4).exp() * shimmer_voice(hz, echo_dt)
                        } else {
                            0.0
                        };
                        amp * (dry + echo)
                    } else {
                        0.0
                    }
                };
                let descending_fold = fold_step(0.44, 880.00, 0.34, 0.56) // A5
                    + fold_step(0.78, 739.99, 0.32, 0.56) // F#5
                    + fold_step(1.12, 587.33, 0.30, 0.62); // D5

                // 3. Settle softly (1.30..2.32 s) onto a noticeably quieter, warm, sustained enclosed-room tonic (D4 + A3)
                self.phase1 = wrap_phase(self.phase1 + 293.66 * inv_sr); // D4
                self.phase2 = wrap_phase(self.phase2 + 220.00 * inv_sr); // A3
                self.phase3 = wrap_phase(self.phase3 + 146.83 * inv_sr); // D3

                let settle_dt = (t - 1.28).max(0.0);
                let settle_in = if t > 1.28 {
                    0.5 * (1.0 - (PI * (settle_dt / 0.30).min(1.0)).cos())
                } else {
                    0.0
                };
                let settle_dec = (-settle_dt * 1.45).exp();
                let room_tonic = settle_in
                    * settle_dec
                    * (0.20 * (self.phase1 * TAU).sin()
                        + 0.16 * (self.phase2 * TAU).sin()
                        + 0.08 * (self.phase3 * TAU).sin());

                // Filter closes smoothly 3600 -> 1400 Hz across 0..1.20 s (keeping A5/F#5/D5 crystal clear) then folds 1400 -> 480 Hz over 1.20..1.72 s
                let cutoff = if t <= 1.20 {
                    let u1 = (t / 1.20).clamp(0.0, 1.0);
                    let s1 = u1 * u1 * (3.0 - 2.0 * u1);
                    3600.0 - 2200.0 * s1
                } else {
                    let u2 = ((t - 1.20) / 0.52).clamp(0.0, 1.0);
                    let s2 = u2 * u2 * (3.0 - 2.0 * u2);
                    1400.0 - 920.0 * s2
                };
                let (folded_tone, _, _) = svf_step(
                    high_open_shimmer + descending_fold + room_tonic,
                    cutoff,
                    0.70,
                    sr,
                    &mut self.lp,
                    &mut self.bp,
                );

                1.66 * atk * end_fade * (folded_tone + air_to_room)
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
        SoundId::ShuttleTouchdown => 2.75,
        SoundId::HatchOpen => 1.60,
        SoundId::SignedChime => 0.85,
        SoundId::WatchOn => 0.56,
        SoundId::DeckDoor => 1.28,
        SoundId::ProgramStart => 2.40,
        SoundId::ProgramEnd => 2.40,
    }
}

/// One uncorrelated formant-filtered noise murmur voice inside [`CrowdState`].
#[derive(Clone, Copy, Debug)]
struct MurmurCluster {
    pink_lp: f32,
    syl_pos: u32,
    syl_len: u32,
    gap_len: u32,
    syllables_left: u8,
    f1: f32,
    f2: f32,
    f1_target: f32,
    f2_target: f32,
    amp: f32,
    lp1: f32,
    bp1: f32,
    lp2: f32,
    bp2: f32,
}

impl MurmurCluster {
    const fn new() -> Self {
        Self {
            pink_lp: 0.0,
            syl_pos: 0,
            syl_len: 14_400,
            gap_len: 3600,
            syllables_left: 4,
            f1: 480.0,
            f2: 1360.0,
            f1_target: 480.0,
            f2_target: 1360.0,
            amp: 0.70,
            lp1: 0.0,
            bp1: 0.0,
            lp2: 0.0,
            bp2: 0.0,
        }
    }
}

/// Compact (~7.4 KB), zero-allocation sunlit glass-atrium crowd murmur & unmodulated 1/6-rate (8 kHz, 29-70 ms) FDN state.
#[derive(Clone, Copy, Debug)]
struct CrowdState {
    voices: [MurmurCluster; 12],
    ltass_lp1: f32,
    ltass_bp1: f32,
    ltass_lp2: f32,
    ltass_bp2: f32,
    step_timer: u32,
    steps_left: u8,
    step_right: bool,
    step_pos: u32,
    step_amp: f32,
    step_hz: f32,
    step_click_hz: f32,
    step_lp: f32,
    step_bp: f32,
    sub: u8,
    in_accum: f32,
    hp_x: f32,
    hp_y: f32,
    ap1_idx: u16,
    ap2_idx: u16,
    fdn_idx: [u16; 4],
    fdn_lp: [f32; 4],
    prev_wet: f32,
    curr_wet: f32,
    ap1: [f32; 59],
    ap2: [f32; 97],
    line0: [f32; 233],
    line1: [f32; 317],
    line2: [f32; 431],
    line3: [f32; 563],
}

impl CrowdState {
    // Vocal-tract scale multipliers across 12 talkers keeping F1 in 340..680 Hz and F2 in 950..1850 Hz
    const TRACTS: [f32; 12] = [
        0.90, 1.05, 0.94, 1.10, 0.92, 1.07, 0.98, 1.12, 1.01, 0.95, 1.08, 1.03,
    ];

    const VOWELS: [(f32, f32); 8] = [
        (500.0, 1340.0), // uh / schwa
        (600.0, 1160.0), // ah
        (460.0, 1600.0), // eh
        (415.0, 1060.0), // oh
        (385.0, 1640.0), // ih
        (545.0, 1450.0), // open mid
        (440.0, 1240.0), // rounded mid
        (490.0, 1520.0), // front mid
    ];

    const fn new() -> Self {
        Self {
            voices: [MurmurCluster::new(); 12],
            ltass_lp1: 0.0,
            ltass_bp1: 0.0,
            ltass_lp2: 0.0,
            ltass_bp2: 0.0,
            step_timer: 86_400,
            steps_left: 2,
            step_right: false,
            step_pos: 99_999,
            step_amp: 0.0,
            step_hz: 180.0,
            step_click_hz: 1050.0,
            step_lp: 0.0,
            step_bp: 0.0,
            sub: 0,
            in_accum: 0.0,
            hp_x: 0.0,
            hp_y: 0.0,
            ap1_idx: 0,
            ap2_idx: 0,
            fdn_idx: [0; 4],
            fdn_lp: [0.0; 4],
            prev_wet: 0.0,
            curr_wet: 0.0,
            ap1: [0.0; 59],
            ap2: [0.0; 97],
            line0: [0.0; 233],
            line1: [0.0; 317],
            line2: [0.0; 431],
            line3: [0.0; 563],
        }
    }

    fn pick_syllable(cluster: &mut MurmurCluster, idx: usize, sr: f32, rng: &mut u32) {
        let tract = Self::TRACTS[idx];
        let r0 = next_unit(rng);
        let r1 = next_unit(rng);

        cluster.syl_pos = 0;
        cluster.syl_len = ((0.20 + 0.22 * r0) * sr) as u32;
        if cluster.syllables_left <= 1 {
            // Staggered conversational phrase pauses (0.48..1.44 s) after 3..5 syllables so ~6-7 of 12 voices murmur organically with natural breathing room and <=2.5 dB 1s RMS steadiness
            let skew = 0.45 * r1 + 0.55 * r1 * r1;
            cluster.gap_len = ((0.48 + 0.96 * skew) * sr) as u32;
            cluster.syllables_left = 3 + (next_unit(rng) * 3.0) as u8;
            cluster.amp = 0.58 + 0.26 * next_unit(rng);
        } else {
            cluster.gap_len = ((0.028 + 0.068 * r1) * sr) as u32;
            cluster.syllables_left -= 1;
        }
        let v_idx =
            ((next_unit(rng) * Self::VOWELS.len() as f32) as usize).min(Self::VOWELS.len() - 1);
        cluster.f1_target = (Self::VOWELS[v_idx].0 * tract).clamp(340.0, 680.0);
        cluster.f2_target = (Self::VOWELS[v_idx].1 * tract).clamp(950.0, 1850.0);
    }

    fn step_fdn(&mut self, x: f32) {
        // ~230 Hz highpass at 8 kHz inside reverb tank (exp(-2*pi*230/8000) = 0.835)
        let hp = x - self.hp_x + 0.835 * self.hp_y;
        self.hp_x = x;
        self.hp_y = hp;

        // Early-reflection allpasses [59, 97] = 7.4 ms, 12.1 ms at 8 kHz
        let i_ap1 = self.ap1_idx as usize;
        let b1 = self.ap1[i_ap1];
        let v1 = hp - 0.50 * b1;
        self.ap1[i_ap1] = v1;
        let ap1_out = b1 + 0.50 * v1;
        self.ap1_idx = if i_ap1 + 1 >= 59 {
            0
        } else {
            (i_ap1 + 1) as u16
        };

        let i_ap2 = self.ap2_idx as usize;
        let b2 = self.ap2[i_ap2];
        let v2 = ap1_out - 0.50 * b2;
        self.ap2[i_ap2] = v2;
        let ap_out = b2 + 0.50 * v2;
        self.ap2_idx = if i_ap2 + 1 >= 97 {
            0
        } else {
            (i_ap2 + 1) as u16
        };

        // 4-line unmodulated prime-tap FDN [233, 317, 431, 563] at 8 kHz (29.1, 39.6, 53.9, 70.4 ms)
        let idx0 = self.fdn_idx[0] as usize;
        let idx1 = self.fdn_idx[1] as usize;
        let idx2 = self.fdn_idx[2] as usize;
        let idx3 = self.fdn_idx[3] as usize;

        let d0 = self.line0[idx0];
        let d1 = self.line1[idx1];
        let d2 = self.line2[idx2];
        let d3 = self.line3[idx3];

        // Smooth 0.45 damping & calm 0.46 feedback at 8 kHz (zero metallic congestion)
        self.fdn_lp[0] += 0.45 * (d0 - self.fdn_lp[0]);
        self.fdn_lp[1] += 0.45 * (d1 - self.fdn_lp[1]);
        self.fdn_lp[2] += 0.45 * (d2 - self.fdn_lp[2]);
        self.fdn_lp[3] += 0.45 * (d3 - self.fdn_lp[3]);

        let [l0, l1, l2, l3] = self.fdn_lp;
        let half_sum = 0.5 * (l0 + l1 + l2 + l3);
        let fb = 0.46;
        let inj = 0.52 * ap_out;

        self.line0[idx0] = fb * (l0 - half_sum) + inj;
        self.line1[idx1] = fb * (l1 - half_sum) - inj;
        self.line2[idx2] = fb * (l2 - half_sum) + inj;
        self.line3[idx3] = fb * (l3 - half_sum) - inj;

        self.fdn_idx[0] = if idx0 + 1 >= 233 {
            0
        } else {
            (idx0 + 1) as u16
        };
        self.fdn_idx[1] = if idx1 + 1 >= 317 {
            0
        } else {
            (idx1 + 1) as u16
        };
        self.fdn_idx[2] = if idx2 + 1 >= 431 {
            0
        } else {
            (idx2 + 1) as u16
        };
        self.fdn_idx[3] = if idx3 + 1 >= 563 {
            0
        } else {
            (idx3 + 1) as u16
        };

        self.prev_wet = self.curr_wet;
        self.curr_wet = 0.72 * (l0 + l1 + l2 + l3);
    }

    fn reset(&mut self, mut seed: u32) {
        *self = Self::new();
        for i in 0..12 {
            Self::pick_syllable(&mut self.voices[i], i, 48_000.0, &mut seed);
            self.voices[i].f1 = self.voices[i].f1_target;
            self.voices[i].f2 = self.voices[i].f2_target;
            self.voices[i].pink_lp = 0.0;
            self.voices[i].syllables_left = 1 + (i as u8 % 4);
            if i % 3 == 2 {
                self.voices[i].syl_pos =
                    self.voices[i].syl_len + (self.voices[i].gap_len * (i as u32 * 7 % 11) / 11);
            } else {
                let span = self.voices[i].syl_len.max(1);
                self.voices[i].syl_pos = ((i as u32 * 17 + 5) % 29) * span / 29;
            }
        }
        // Pre-warm the 8 kHz glass-atrium FDN tank (~90 ms = 720 ticks) so sec 0 starts in steady room equilibrium
        let mut warm_lp = 0.0f32;
        for _ in 0..720 {
            warm_lp += 0.32 * (next_noise(&mut seed) - warm_lp);
            self.step_fdn(0.085 * warm_lp);
        }
        self.step_timer = 76_800; // 1.6 s first distant step, then randomized 3.5..9.5 s gaps
        self.steps_left = 3;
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
    pink0: f32,
    pink1: f32,
    pink2: f32,
    crackle_env: f32,
    drop_hz: f32,
    rng: u32,
    crowd: CrowdState,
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
            pink0: 0.0,
            pink1: 0.0,
            pink2: 0.0,
            crackle_env: 0.0,
            drop_hz: 1200.0,
            rng: seed,
            crowd: CrowdState::new(),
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
            self.pink0 = 0.0;
            self.pink1 = 0.0;
            self.pink2 = 0.0;
            if kind == LoopKind::CrowdMurmur {
                self.crowd.reset(self.rng ^ 0x9E37_79B9);
            }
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
            LoopKind::ShuttleCabin => {
                // Smooth passenger shuttle cabin in cruise flight: rich multi-harmonic twin-engine cabin prop/turbine thrum (58/116/174/232 Hz + gentle synchrophaser beat) + steady 350-700 Hz pressurized cabin HVAC/slipstream (800-3000 Hz clear for speech)
                self.phase1 = wrap_phase(self.phase1 + 58.0 * inv_sr); // Engine A fundamental (58 Hz)
                self.phase2 = wrap_phase(self.phase2 + 58.74 * inv_sr); // Engine B slight twin-pod offset (0.74 Hz mechanical beat)
                self.phase3 = wrap_phase(self.phase3 + 29.0 * inv_sr); // Sub-rotor / blade-pass cadence
                self.lfo_phase = wrap_phase(self.lfo_phase + 536.0 * inv_sr); // Quiet insulated high-bypass turbine shaft tone

                let blade = 0.91 + 0.09 * (self.phase3 * TAU).sin();
                let p1 = self.phase1 * TAU;
                let p2 = self.phase2 * TAU;

                let engine_a = 0.145 * p1.sin()
                    + 0.125 * (2.0 * p1).sin()
                    + 0.072 * (3.0 * p1).sin()
                    + 0.042 * (4.0 * p1).sin()
                    + 0.018 * (5.0 * p1).sin()
                    + 0.010 * (6.0 * p1).sin();
                // Secondary engine at ~22% weight creates an authentic aircraft twin-engine mechanical beat without deep 1s RMS cancellation
                let engine_b =
                    0.032 * p2.sin() + 0.028 * (2.0 * p2).sin() + 0.015 * (3.0 * p2).sin();
                let turbine_purr = 0.011 * (self.lfo_phase * TAU).sin();

                let thrum = blade * (engine_a + engine_b + turbine_purr);

                // Steady laminar fuselage boundary-layer + 350-700 Hz pressurized cabin HVAC airflow (no wind/surf gusting; sharp rolloff above 700 Hz)
                let pink = pink_step(n, &mut self.pink0, &mut self.pink1, &mut self.pink2);
                let (fuselage_lp, _, _) =
                    svf_step(pink, 175.0, 0.72, sr, &mut self.lp1, &mut self.bp1);
                let (_, hvac_bp, _) = svf_step(pink, 500.0, 0.95, sr, &mut self.lp2, &mut self.bp2);
                let (hvac_clean, _, _) =
                    svf_step(hvac_bp, 680.0, 0.72, sr, &mut self.lp3, &mut self.bp3);

                let cabin_air = 0.23 * fuselage_lp + 0.34 * hvac_clean;

                0.76 * (thrum + cabin_air)
            }
            LoopKind::CrowdMurmur => {
                // Large glass atrium with 20-30 people at a distance:
                // 12 uncorrelated noise-excited formant voices (Q=1.75..1.95, wider phrase pauses so ~5-7 voices murmur organically) + <=12% warm 320-1300 Hz room bed + aperiodic distant footsteps + lush 1/6-rate (8 kHz, 29-70 ms) prime-tap glass-atrium FDN (fb=0.46, damping=0.45, lp=2500 Hz)
                let pink = pink_step(n, &mut self.pink0, &mut self.pink1, &mut self.pink2);

                // 1. Super-soft (<= 12%) warm 320-1300 Hz room bed anchoring space without dense static wall
                let (_, ltass_warm, _) = svf_step(
                    pink,
                    430.0,
                    0.82,
                    sr,
                    &mut self.crowd.ltass_lp1,
                    &mut self.crowd.ltass_bp1,
                );
                let (_, ltass_speech, _) = svf_step(
                    pink,
                    1040.0,
                    0.88,
                    sr,
                    &mut self.crowd.ltass_lp2,
                    &mut self.crowd.ltass_bp2,
                );
                let steady_ltass = 0.56 * ltass_warm + 0.44 * ltass_speech;

                // 2. 12 uncorrelated noise-excited formant voices (Q=1.75/1.95, soft pink-tilted noise, zero pitched sine buzz, wider pauses for dynamic breathing room)
                let mut voices_sum = 0.0f32;
                for i in 0..12 {
                    let total = self.crowd.voices[i].syl_len + self.crowd.voices[i].gap_len;
                    if self.crowd.voices[i].syl_pos >= total {
                        CrowdState::pick_syllable(&mut self.crowd.voices[i], i, sr, &mut self.rng);
                    }
                    let v_noise = next_noise(&mut self.rng);
                    let c = &mut self.crowd.voices[i];
                    let pos = c.syl_pos;
                    c.syl_pos += 1;

                    c.pink_lp += 0.17 * (v_noise - c.pink_lp);
                    c.f1 += (c.f1_target - c.f1) * (9.0 * inv_sr);
                    c.f2 += (c.f2_target - c.f2) * (9.0 * inv_sr);

                    if pos < c.syl_len {
                        let u = pos as f32 / c.syl_len.max(1) as f32;
                        let syl_env = 0.5 * (1.0 - (u * TAU).cos());
                        let exc = 2.25 * c.pink_lp;

                        let (_, v1_bp, _) = svf_step(exc, c.f1, 1.75, sr, &mut c.lp1, &mut c.bp1);
                        let (_, v2_bp, _) = svf_step(exc, c.f2, 1.95, sr, &mut c.lp2, &mut c.bp2);
                        voices_sum += c.amp * syl_env * (0.66 * v1_bp + 0.48 * v2_bp);
                    }
                }

                // ~12% soft room bed + ~88% organic multi-group murmur voices, highpassed cleanly at 230 Hz
                let raw_murmur = 0.15 * steady_ltass + 0.34 * voices_sum;
                let (_, _, murmur_hp) =
                    svf_step(raw_murmur, 230.0, 0.71, sr, &mut self.lp1, &mut self.bp1);

                // 3. Gentle, aperiodic distant atrium footsteps (180 Hz sole + 1050 Hz soft heel, 3.5..9.5 s random gaps, 1..4 steps)
                if self.crowd.step_timer == 0 {
                    self.crowd.step_pos = 0;
                    self.crowd.step_right = !self.crowd.step_right;
                    let r_step = next_unit(&mut self.rng);
                    let r_tone = next_unit(&mut self.rng);
                    self.crowd.step_amp = 0.46 + 0.18 * r_step;
                    self.crowd.step_hz = if self.crowd.step_right {
                        174.0 + 14.0 * r_step
                    } else {
                        186.0 + 16.0 * r_step
                    };
                    self.crowd.step_click_hz = 980.0 + 160.0 * r_tone;
                    if self.crowd.steps_left <= 1 {
                        self.crowd.steps_left = 1 + (next_unit(&mut self.rng) * 4.0) as u8;
                        self.crowd.step_timer =
                            ((3.5 + 6.0 * next_unit(&mut self.rng)) * sr) as u32;
                    } else {
                        self.crowd.steps_left -= 1;
                        self.crowd.step_timer =
                            ((0.52 + 0.14 * next_unit(&mut self.rng)) * sr) as u32;
                    }
                } else {
                    self.crowd.step_timer -= 1;
                }

                let step_len = (0.028 * sr) as u32;
                let footstep = if self.crowd.step_pos < step_len {
                    let dt = self.crowd.step_pos as f32 * inv_sr;
                    self.crowd.step_pos += 1;
                    let atk = 1.0 - (-dt * 1700.0).exp();
                    let stone_sole = (-dt * 195.0).exp() * (dt * self.crowd.step_hz * TAU).sin();
                    let (sole_lp, heel_bp, _) = svf_step(
                        0.68 * pink + 0.32 * n,
                        self.crowd.step_click_hz,
                        1.35,
                        sr,
                        &mut self.crowd.step_lp,
                        &mut self.crowd.step_bp,
                    );
                    let heel_tap = (-dt * 255.0).exp() * (0.76 * heel_bp + 0.24 * sole_lp);
                    self.crowd.step_amp * atk * (0.40 * stone_sole + 0.88 * heel_tap)
                } else {
                    0.0
                };

                // 4. Lush 1/6-rate (8 kHz -> [233, 317, 431, 563] = 29, 40, 54, 70 ms!) glass-atrium FDN eliminating 103 Hz tin-can comb boxiness
                let (send_aa, _, _) = svf_step(
                    murmur_hp + 0.24 * footstep,
                    2650.0,
                    0.70,
                    sr,
                    &mut self.lp2,
                    &mut self.bp2,
                );
                self.crowd.in_accum += send_aa * (1.0 / 6.0);

                if self.crowd.sub >= 5 {
                    self.crowd.sub = 0;
                    let x = self.crowd.in_accum;
                    self.crowd.in_accum = 0.0;
                    self.crowd.step_fdn(x);
                } else {
                    self.crowd.sub += 1;
                }

                let frac = (self.crowd.sub as f32 + 1.0) * (1.0 / 6.0);
                let wet_interp =
                    self.crowd.prev_wet + (self.crowd.curr_wet - self.crowd.prev_wet) * frac;

                // Output reconstruction & tone LP at 2500 Hz (Q=0.70)
                let (atrium_mix, _, _) = svf_step(
                    0.24 * murmur_hp + 0.14 * footstep + 1.05 * wet_interp,
                    2500.0,
                    0.70,
                    sr,
                    &mut self.lp3,
                    &mut self.bp3,
                );

                2.45 * atrium_mix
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
