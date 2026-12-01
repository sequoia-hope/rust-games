//! The lab's instruments (`tools/music-lab/instruments.js`), line for line.
//!
//!   tb303  the acid bassline: one saw/square oscillator into an 18 dB
//!          diode-leaning ladder, a filter envelope whose decay the knob
//!          sets, accent (shorter, harder envelope; louder; and the accent
//!          capacitor that builds up over consecutive accents: the "wow"),
//!          slide (no retrigger, fixed-time portamento).
//!   juno   a Juno-style polysynth: DCO saw + PWM pulse + square sub + noise
//!          per voice, a high-pass, a saturating 4-pole ladder, ADSRs, then
//!          the BBD chorus (I, II, I+II; `chorusMs` and `chorusLp` set
//!          the measured sweep and low-pass) on the whole instrument. `unison`
//!          up to 7 detuned oscillators per voice (the JP-8000 supersaw,
//!          with its spread: the outer pairs further apart than the inner),
//!          and `vowel` a formant bank after the voices (a choir).
//!   mono   a Moog-style monosynth: up to three drifting oscillators, ladder
//!          with drive, filter and amp ADSRs, glide, vibrato, bend.
//!   fm     a DX-style 4-operator FM voice with a few algorithms (EP, bell,
//!          stack, organ), per-operator envelopes, velocity to index,
//!          feedback.
//!   string a plucked or struck string (Karplus-Strong as Jaffe and Smith
//!          extended it): a pick burst, felt piano hammer, or harpsichord
//!          quill into a tuned delay loop with damping, optional allpass
//!          dispersion (`inharm`), three soundboard resonances, then the amp.
//!   bowed  a bowed string (solo violin, viola, cello, chamber strings,
//!          fiddle): Helmholtz saw + bow-position comb + rosin bow transient
//!          into a 3-formant wooden body, with legato slurs and desk spread.
//!   wind   an acoustic woodwind or concert flute: air-jet edge excitation
//!          with breath chiff (`reed` unset/0) or cylindrical/conical reed
//!          excitation through three vocalic woodwind formants.
//!   modal  a 5-mode struck bar/bell resonator (`celesta`, `vibraphone`,
//!          `marimba`, `tubularBells`) or a 2-oscillator morphing harmonic
//!          wavetable / CS-80 synthesizer (`wave: "wt"`).
//!   drums  TR-808 and TR-909 kits synthesised per hit (kick, snare, clap,
//!          hats, ride, crash, rim, cowbell, toms, shaker, snap, boom,
//!          swell), and a latin kit (congas, bongos, timbales and their
//!          cáscara, campana, güiro, maracas, clave) for chicha.
//!
//! Every voice adds into a stereo pair; instruments own their voices and
//! gate timing (a note knows its length in samples), so the sequencer only
//! fires.
//!
//! An instrument owns its [`Lab`] patch and reads it live, as the JS
//! instrument holds the object the engine mutates: section automation
//! writes through [`Instrument::lab_mut`]. The kit tables (`KITS`,
//! `SAMPLE_TWEAK`) are generated into [`crate::kits`]; `BPATCH` is
//! [`crate::patches`]. Not ported: the page's knob tables (`KNOBS`,
//! `FM_OP_KNOBS`, `DRUM_KNOBS`) and `patchName` / `voiceTrack`, which map
//! the JS game's tracks to patches (this crate does not hold those tracks
//! yet).

use crate::dsp::{
    Adsr, Chorus, Decay, Drift, Ladder, OSC_PULSE, OSC_SAW, OSC_SUB, OSC_TRI, OnePole, Osc, Rng,
    Sine, Svf, TAU, clamp, mtof, sin1, tanh,
};
use crate::json::Val;
use crate::track::{Lab, OscSpec};
use crate::{js_round, to_i32, to_u32};
use std::sync::OnceLock;

fn cents(c: f64) -> f64 {
    2f64.powf(c / 1200.0)
}

/// JS truthiness of a numeric parameter: `if (p.drive)` is false for a
/// missing key, 0 and NaN.
fn tru(o: Option<f64>) -> Option<f64> {
    o.filter(|v| *v != 0.0 && !v.is_nan())
}

fn truthy(o: Option<f64>) -> bool {
    tru(o).is_some()
}

/// `Math.sign`: 0 for 0 (Rust's `signum` gives 1).
fn js_sign(x: f64) -> f64 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        x
    }
}

/// `trigger`'s options (`opt.glideFrom`, `opt.accent`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TriggerOpt {
    pub glide_from: Option<f64>,
    pub accent: bool,
}

// ── TB-303 ───────────────────────────────────────────────────────
#[derive(Clone, Debug)]
pub struct Tb303 {
    p: Lab,
    osc: Osc,
    f: Ladder,
    fenv: Decay,
    /// The accent capacitor.
    acc: f64,
    amp: f64,
    gate: bool,
    left: i32,
    hz: f64,
    target: f64,
    r: Rng,
    drift: Drift,
    hp_in: OnePole,
    dc: OnePole,
    accent: f64,
    k: u32,
    hzc: Option<f64>,
    /// Set by `trigger`, read by nothing (as in the JS).
    pub amp_target: f64,
    vel: f64,
    sr: f64,
}

impl Tb303 {
    /// The JS default is `seed = 1`.
    pub fn new(patch: Lab, seed: u32, sr: f64) -> Tb303 {
        let mut r = Rng::new(seed);
        let drift = Drift::new(&mut r, 2.0, 0.6, sr);
        Tb303 {
            p: patch,
            osc: Osc::new(0.0),
            f: Ladder::new(),
            fenv: Decay::new(0.3, sr),
            acc: 0.0,
            amp: 0.0,
            gate: false,
            left: 0,
            hz: 110.0,
            target: 110.0,
            r,
            drift,
            hp_in: OnePole::new(30.0, sr),
            dc: OnePole::new(20.0, sr),
            accent: 0.0,
            k: 0,
            hzc: None,
            amp_target: 0.0,
            vel: 0.0,
            sr,
        }
    }

    pub fn trigger(&mut self, midis: &[f64], vel: f64, dur_s: f64, opt: &TriggerOpt) {
        let Some(&m0) = midis.first() else { return };
        let p = &self.p;
        let m = m0 + 12.0 * p.oct.unwrap_or(0.0);
        self.target = mtof(m);
        // A slide carries the gate over: no new envelope, the pitch glides.
        let sliding = opt.glide_from.is_some() && self.gate;
        if !sliding {
            self.hz = self.target;
            self.accent = if opt.accent { 1.0 } else { 0.0 };
            self.fenv.set(if self.accent != 0.0 {
                0.2
            } else {
                p.decay.unwrap_or(0.4)
            });
            self.fenv.hit(1.0);
            self.amp_target = 1.0;
        }
        self.gate = true;
        self.left = to_i32(dur_s).max(1);
        self.vel = vel;
    }

    /// Adds into `out`.
    pub fn run(&mut self, out: &mut [f64; 2]) {
        let sr = self.sr;
        let p = &self.p;
        if !self.gate && self.amp < 1e-5 {
            return;
        }
        if self.left > 0 {
            self.left -= 1;
            if self.left == 0 {
                self.gate = false;
            }
        }
        let env = self.fenv.run();
        let acc_amt = p.accent.unwrap_or(0.6) * self.accent;
        // Control rate (every 16 samples): pitch, the accent capacitor,
        // cutoff.
        self.k = (self.k + 1) & 15;
        if self.k == 0 || self.hzc.is_none() {
            // Fixed-time slide (about 60 ms on the hardware), exponential.
            self.hz += (self.target - self.hz)
                * (1.0 - (-16.0 / (p.glide.unwrap_or(0.06) * sr / 3.0)).exp());
            self.hzc = Some(self.hz * cents(self.drift.run(&mut self.r, 16)));
            // The accent capacitor (C13, 1 µF) charges from the accented
            // envelope and leaks with τ_discharge ≈ 100 ms (sound-design §2.1).
            let k_acc = if env * acc_amt > self.acc {
                0.014
            } else {
                1.0 - (-16.0 / (0.100 * sr)).exp()
            };
            self.acc += (env * acc_amt - self.acc) * k_acc;
            let cut = p.cutoff.unwrap_or(400.0)
                * 2f64
                    .powf(p.env.unwrap_or(0.6) * 5.5 * env + acc_amt * 1.2 * env + self.acc * 3.0);
            self.f.set(
                cut.min(16000.0),
                clamp(p.res.unwrap_or(0.7) * 0.97 + self.acc * 0.1, 0.0, 1.0),
                sr,
            );
        }
        let hz = self.hzc.unwrap_or(self.hz);
        let x = if p.wave.as_deref() == Some("square") {
            self.osc.run(hz, 0.5, OSC_PULSE, sr);
            self.osc.pulse
        } else {
            self.osc.run(hz, 0.5, 1, sr)
        };
        let y = self
            .f
            .run(self.hp_in.hp(x) * 0.7, 1.0 + p.drive.unwrap_or(0.6), 1);
        // VCA: ~3 ms attack, slow droop while the gate is held, 8 ms release.
        let tgt = if self.gate { 1.0 + acc_amt * 0.7 } else { 0.0 };
        let k = if self.gate {
            if self.amp < tgt {
                1.0 - (-1.0 / (0.003 * sr)).exp()
            } else {
                0.00003
            }
        } else {
            1.0 - (-1.0 / (0.008 * sr / 4.0)).exp()
        };
        self.amp += (tgt - self.amp) * k;
        let mut s = y * self.amp * p.gain.unwrap_or(0.3) * (0.75 + 0.25 * self.vel);
        s = tanh(s * 1.4) / 1.4;
        s -= self.dc.lp(s);
        out[0] += s;
        out[1] += s;
    }

    pub fn active(&self) -> bool {
        self.gate || self.amp > 1e-5
    }
}

// ── Juno-style poly voice ────────────────────────────────────────
#[derive(Clone, Debug)]
struct JunoVoice {
    r: Rng,
    osc: [Osc; 7],
    drift: [Drift; 7],
    f: Ladder,
    hp: OnePole,
    env: Adsr,
    fenv: Adsr,
    left: i32,
    wait: i64,
    age: u64,
    midi: f64,
    on: bool,
    /// Per-voice component spread.
    cut_var: f64,
    inc: [f64; 7],
    k: u32,
    pw: f64,
    vel: f64,
    hz: f64,
    hz0: f64,
    glide_k: f64,
    cur: f64,
    vib_t: f64,
    sr: f64,
}

impl JunoVoice {
    fn new(seed: u32, sr: f64) -> JunoVoice {
        let mut r = Rng::new(seed);
        let mut osc = [Osc::default(); 7];
        for o in &mut osc {
            *o = Osc::new(r.next());
        }
        let mut drift = [Drift::new(&mut Rng::new(0), 0.0, 0.6, sr); 7];
        for d in &mut drift {
            *d = Drift::new(&mut r, 3.5, 0.6, sr);
        }
        let cut_var = 1.0 + (r.next() * 2.0 - 1.0) * 0.06;
        JunoVoice {
            r,
            osc,
            drift,
            f: Ladder::new(),
            hp: OnePole::new(20.0, sr),
            env: Adsr::new(sr),
            fenv: Adsr::new(sr),
            left: 0,
            wait: 0,
            age: 0,
            midi: -1.0,
            on: false,
            cut_var,
            inc: [0.0; 7],
            k: 0,
            pw: 0.5,
            vel: 0.0,
            hz: 0.0,
            hz0: 0.0,
            glide_k: 0.0,
            cur: 0.0,
            vib_t: 0.0,
            sr,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn start(
        &mut self,
        p: &Lab,
        midi: f64,
        vel: f64,
        dur_s: f64,
        glide_from: Option<f64>,
        t: u64,
        wait: i64,
    ) {
        let sr = self.sr;
        self.midi = midi;
        self.vel = vel;
        self.left = to_i32(dur_s).max(1);
        self.wait = wait;
        self.age = t;
        self.on = true;
        self.hz = mtof(midi + 12.0 * p.oct.unwrap_or(0.0));
        let has_glide = glide_from.is_some() && tru(p.glide).is_some();
        self.hz0 = if let Some(g) = glide_from.filter(|_| has_glide) {
            mtof(g + 12.0 * p.oct.unwrap_or(0.0))
        } else if let Some(b) = tru(p.bend) {
            self.hz * 2f64.powf(-b / 12.0)
        } else {
            self.hz
        };
        let gt = if has_glide { p.glide } else { p.bend_t };
        self.glide_k = 1.0 - (-1.0 / (gt.unwrap_or(0.06) * sr / 3.0)).exp();
        self.cur = self.hz0;
        self.env.set_all(
            p.a.unwrap_or(0.005),
            p.d.unwrap_or(0.3),
            p.s.unwrap_or(0.7),
            p.r.unwrap_or(0.2),
        );
        self.env.on();
        self.fenv.set_all(
            p.fa.or(p.a).unwrap_or(0.005),
            p.fd.or(p.d).unwrap_or(0.3),
            p.fs.or(p.s).unwrap_or(0.7),
            p.fr.or(p.r).unwrap_or(0.2),
        );
        self.fenv.on();
        let hpf_hz = p.hpf.unwrap_or(20.0);
        // Fundamental-tracking HPF on JP-8000 supersaws (unison >= 5) removes
        // sub-fundamental beating mud on higher notes (sound-design §2.3).
        let tracked_hpf = if p.unison.unwrap_or(1.0) >= 5.0 && hpf_hz >= 120.0 {
            hpf_hz.max((self.hz * 0.75).min(420.0))
        } else {
            hpf_hz
        };
        self.hp.set_hz(tracked_hpf);
        self.vib_t = 0.0;
        self.k = 0;
    }

    fn done(&self) -> bool {
        !self.on
    }

    fn run(&mut self, p: &Lab, lfo: f64, vib: f64) -> f64 {
        if self.wait > 0 {
            self.wait -= 1;
            return 0.0;
        }
        let sr = self.sr;
        if self.left > 0 {
            self.left -= 1;
            if self.left == 0 {
                self.env.off();
                self.fenv.off();
            }
        }
        let a = self.env.run();
        if self.env.done() {
            self.on = false;
            return 0.0;
        }
        // `n` stays a double: the JS loops `i < n` and divides by `n - 1`.
        let n = p.unison.unwrap_or(1.0).min(7.0);
        let fe = self.fenv.run();
        self.k = (self.k + 1) & 15;
        if self.k == 1 {
            self.cur += (self.hz - self.cur) * (1.0 - (1.0 - self.glide_k).powf(16.0));
            self.vib_t += 16.0 / sr;
            let vd = p.vib_delay.unwrap_or(0.3);
            let vib_amt = if vib != 0.0 && !vib.is_nan() && self.vib_t > vd {
                ((self.vib_t - vd) / 0.25).min(1.0) * vib
            } else {
                0.0
            };
            // Measured JP-8000 / Serum asymmetric unison spread (Szabo,
            // sound-design#13) so positive and negative pairs do not beat in
            // phase lock.
            const JP_SPREAD: [f64; 7] = [-1.0, -0.554, -0.168, 0.0, 0.172, 0.515, 0.876];
            let det = p.detune.unwrap_or(0.0);
            let mut i = 0usize;
            while (i as f64) < n {
                let sp = if (n - 7.0).abs() < 1e-6 {
                    JP_SPREAD[i]
                } else if n > 1.0 {
                    let u = (i as f64 / (n - 1.0)) * 2.0 - 1.0;
                    let asym = if u > 0.0 { 0.89 } else { 1.0 };
                    js_sign(u) * u.abs().powf(1.3) * asym
                } else {
                    0.0
                };
                let c = sp * det * 0.5 + self.drift[i].run(&mut self.r, 16) + vib_amt;
                self.inc[i] = self.cur * cents(c);
                i += 1;
            }
            let kt = 2f64.powf(((self.midi - 60.0) / 12.0) * p.keytrack.unwrap_or(0.5));
            let lfo_oct = tru(p.lfo_cut).map_or(0.0, |lc| lc * (0.5 + 0.5 * lfo));
            let cut = p.cutoff.unwrap_or(2000.0)
                * self.cut_var
                * kt
                * 2f64.powf(p.fenv.unwrap_or(0.0) * fe * (0.5 + 0.5 * self.vel) + lfo_oct);
            self.f.set(cut.min(18000.0), p.res.unwrap_or(0.1), sr);
            self.pw = clamp(
                p.pw.unwrap_or(0.5) + p.pwm.unwrap_or(0.0) * lfo * 0.45,
                0.05,
                0.95,
            );
        }
        let mut x = 0.0;
        let pw = self.pw;
        let saw = p.saw.unwrap_or(1.0);
        let m = (if saw != 0.0 && !saw.is_nan() {
            OSC_SAW
        } else {
            0
        }) | (if truthy(p.pulse) { OSC_PULSE } else { 0 });
        let sub = truthy(p.sub);
        let mid = (n as usize) / 2;
        let mut w_sq = 0.0;
        let mut i = 0usize;
        while (i as f64) < n {
            let w = if n >= 3.0 && i == mid {
                1.25
            } else if n >= 3.0 {
                0.85
            } else {
                1.0
            };
            w_sq += w * w;
            let o = &mut self.osc[i];
            o.run(
                self.inc[i],
                pw,
                if i == 0 && sub { m | OSC_SUB } else { m },
                sr,
            );
            x += (o.saw * saw + o.pulse * p.pulse.unwrap_or(0.0)) * w
                + (if i == 0 {
                    o.sub * p.sub.unwrap_or(0.0)
                } else {
                    0.0
                });
            i += 1;
        }
        x /= w_sq.sqrt().max(1.0);
        if let Some(noise) = tru(p.noise) {
            x += (self.r.next() * 2.0 - 1.0) * noise;
        }
        x = self.hp.hp(x);
        let fmode = if p.slope == Some(12.0) { 2 } else { 0 };
        let y = self.f.run(x * 0.5, 1.0 + p.drive.unwrap_or(0.2), fmode);
        y * a * self.vel
    }
}

// ── Moog-style mono voice ────────────────────────────────────────
#[derive(Clone, Debug)]
struct MonoVoice {
    r: Rng,
    osc: [Osc; 3],
    sine: Sine,
    drift: [Drift; 3],
    f: Ladder,
    env: Adsr,
    fenv: Adsr,
    on: bool,
    left: i32,
    age: u64,
    cur: f64,
    hz: f64,
    vib_t: f64,
    breath: OnePole,
    inc: [f64; 3],
    k: u32,
    midi: f64,
    vel: f64,
    glide_k: f64,
    sr: f64,
}

/// `p.osc ?? [{ w: 'saw' }]`.
fn default_oscs() -> &'static [OscSpec] {
    static D: OnceLock<Vec<OscSpec>> = OnceLock::new();
    D.get_or_init(|| {
        vec![OscSpec {
            w: "saw".into(),
            ..Default::default()
        }]
    })
}

impl MonoVoice {
    fn new(seed: u32, sr: f64) -> MonoVoice {
        let mut r = Rng::new(seed);
        let mut osc = [Osc::default(); 3];
        for o in &mut osc {
            *o = Osc::new(r.next());
        }
        let mut drift = [Drift::new(&mut Rng::new(0), 0.0, 0.6, sr); 3];
        for d in &mut drift {
            *d = Drift::new(&mut r, 2.5, 0.6, sr);
        }
        MonoVoice {
            r,
            osc,
            sine: Sine::new(0.0),
            drift,
            f: Ladder::new(),
            env: Adsr::new(sr),
            fenv: Adsr::new(sr),
            on: false,
            left: 0,
            age: 0,
            cur: 0.0,
            hz: 0.0,
            vib_t: 0.0,
            breath: OnePole::new(2500.0, sr),
            inc: [0.0; 3],
            k: 0,
            midi: 0.0,
            vel: 0.0,
            glide_k: 0.0,
            sr,
        }
    }

    fn start(&mut self, p: &Lab, midi: f64, vel: f64, dur_s: f64, glide_from: Option<f64>) {
        let sr = self.sr;
        let legato = glide_from.is_some() && self.on && !self.env.done();
        self.midi = midi;
        self.vel = vel;
        self.left = to_i32(dur_s).max(1);
        self.on = true;
        self.hz = mtof(midi + 12.0 * p.oct.unwrap_or(0.0));
        if !legato {
            self.cur = if let Some(b) = tru(p.bend) {
                self.hz * 2f64.powf(-b / 12.0)
            } else {
                self.hz
            };
            self.glide_k = 1.0 - (-1.0 / (p.bend_t.unwrap_or(0.06) * sr / 3.0)).exp();
            self.env.set_all(
                p.a.unwrap_or(0.005),
                p.d.unwrap_or(0.3),
                p.s.unwrap_or(0.8),
                p.r.unwrap_or(0.15),
            );
            self.env.on();
            self.fenv.set_all(
                p.fa.unwrap_or(0.003),
                p.fd.unwrap_or(0.3),
                p.fs.unwrap_or(0.3),
                p.fr.or(p.r).unwrap_or(0.15),
            );
            self.fenv.on();
            self.vib_t = 0.0;
            self.k = 0;
        } else {
            if tru(p.glide).is_none() {
                let lo_hz = self.hz * 2f64.powf(-3.5 / 12.0);
                let hi_hz = self.hz * 2f64.powf(3.5 / 12.0);
                self.cur = self.cur.clamp(lo_hz, hi_hz);
            }
            self.glide_k = 1.0 - (-1.0 / (tru(p.glide).unwrap_or(0.028) * sr / 3.0)).exp();
            if self.env.st == 4 {
                self.env.st = 2;
                self.fenv.st = 2;
            }
        }
    }

    fn done(&self) -> bool {
        !self.on
    }

    fn run(&mut self, p: &Lab, lfo: f64) -> f64 {
        let sr = self.sr;
        if self.left > 0 {
            self.left -= 1;
            if self.left == 0 {
                self.env.off();
                self.fenv.off();
            }
        }
        let a = self.env.run();
        if self.env.done() {
            self.on = false;
            return 0.0;
        }
        let oscs: &[OscSpec] = match &p.osc {
            Some(o) => o,
            None => default_oscs(),
        };
        let fe = self.fenv.run();
        self.k = (self.k + 1) & 15;
        if self.k == 1 {
            self.cur += (self.hz - self.cur) * (1.0 - (1.0 - self.glide_k).powf(16.0));
            self.vib_t += 16.0 / sr;
            let vd = p.vib_delay.unwrap_or(0.3);
            let vib = match tru(p.vib) {
                Some(v) if self.vib_t > vd => {
                    ((self.vib_t - vd) / 0.3).min(1.0)
                        * v
                        * (TAU * p.vib_rate.unwrap_or(5.5) * self.vib_t).sin()
                }
                _ => 0.0,
            };
            let sync_oct = tru(p.sync).unwrap_or(0.0);
            for i in 0..oscs.len() {
                let sync_mul = if i == 1 && sync_oct != 0.0 {
                    2f64.powf(sync_oct * fe)
                } else {
                    1.0
                };
                self.inc[i] = self.cur
                    * cents(oscs[i].det.unwrap_or(0.0) + self.drift[i].run(&mut self.r, 16) + vib)
                    * 2f64.powf(oscs[i].oct.unwrap_or(0.0))
                    * sync_mul;
            }
            let kt = 2f64.powf(((self.midi - 60.0) / 12.0) * p.keytrack.unwrap_or(0.4));
            let lfo_oct = tru(p.lfo_cut).map_or(0.0, |lc| lc * (0.5 + 0.5 * lfo));
            let cut = p.cutoff.unwrap_or(1500.0)
                * kt
                * 2f64.powf(p.fenv.unwrap_or(1.0) * fe * (0.6 + 0.4 * self.vel) + lfo_oct);
            self.f.set(cut.min(18000.0), p.res.unwrap_or(0.15), sr);
        }
        let mut x = 0.0;
        let sub = truthy(p.sub);
        let pwm = tru(p.pwm);
        let has_sync = truthy(p.sync) && oscs.len() >= 2;
        let fm_mod = tru(p.fm_mod).unwrap_or(0.0);
        // Minimoog Osc 3 cross-modulation signal (from previous sample of osc[2]).
        let mod3 = if fm_mod != 0.0 && oscs.len() >= 3 {
            self.osc[2].tri * fm_mod
        } else {
            0.0
        };
        let mut master_wrapped = false;
        let mut master_ph = 0.0;
        for i in 0..oscs.len() {
            let spec = &oscs[i];
            let hz = if i < 2 && mod3 != 0.0 {
                self.inc[i] * (1.0 + mod3 * 0.08)
            } else {
                self.inc[i]
            };
            if spec.w == "sine" {
                x += self.sine.run(hz, sr) * spec.lvl.unwrap_or(1.0);
                continue;
            }
            let o = &mut self.osc[i];
            let prev_ph = o.ph;
            let wave = if spec.w == "pulse" {
                OSC_PULSE
            } else if spec.w == "tri" {
                OSC_TRI
            } else {
                OSC_SAW
            };
            let pw = match pwm {
                Some(m) => clamp(spec.pw.or(p.pw).unwrap_or(0.5) + m * lfo * 0.45, 0.05, 0.95),
                None => spec.pw.unwrap_or(0.5),
            };
            o.run(hz, pw, wave | (if i == 0 && sub { OSC_SUB } else { 0 }), sr);
            if i == 0 {
                master_ph = o.ph;
                if has_sync && o.ph < prev_ph {
                    master_wrapped = true;
                }
            }
            if i == 1 && master_wrapped {
                let ratio = (self.inc[1] / self.inc[0].max(1.0)).clamp(1.0, 16.0);
                o.ph = (master_ph * ratio) % 1.0;
            }
            x += (if spec.w == "pulse" {
                o.pulse
            } else if spec.w == "tri" {
                o.tri
            } else {
                o.saw
            }) * spec.lvl.unwrap_or(1.0);
        }
        if let Some(s) = tru(p.sub) {
            x += self.osc[0].sub * s;
        }
        if let Some(nz) = tru(p.noise) {
            let w = self.r.next() * 2.0 - 1.0;
            x += self.breath.lp(w) * nz * (0.4 + a);
        }
        let fmode = if p.slope == Some(12.0) { 2 } else { 0 };
        self.f.run(x * 0.45, 1.0 + p.drive.unwrap_or(0.5), fmode) * a * self.vel
    }
}

// ── DX-style 4-op FM voice ───────────────────────────────────────
/// Algorithms: `mods[i]` lists the operators that modulate operator i (ops
/// are 0-based here; the DX names are 1-based), `car` the carriers that are
/// heard. Operators run from 3 down to 0, so a modulator's sample is ready
/// for the operator below it.
struct Algo {
    mods: [&'static [usize]; 4],
    car: &'static [usize],
}

const ALGO_EP: Algo = Algo {
    mods: [&[1], &[], &[3], &[]],
    car: &[0, 2],
}; // 2→1, 4→3
const ALGO_PAIR: Algo = Algo {
    mods: [&[1], &[], &[], &[]],
    car: &[0],
}; // 2→1
const ALGO_BELL: Algo = Algo {
    mods: [&[1], &[], &[3], &[]],
    car: &[0, 2],
};
const ALGO_STACK: Algo = Algo {
    mods: [&[1], &[2], &[3], &[]],
    car: &[0],
}; // 4→3→2→1
const ALGO_ORGAN: Algo = Algo {
    mods: [&[], &[], &[], &[]],
    car: &[0, 1, 2, 3],
};
const ALGO_BRASS: Algo = Algo {
    mods: [&[3], &[3], &[3], &[]],
    car: &[0, 1, 2],
}; // 4→(1,2,3)
const ALGO_PAD: Algo = Algo {
    mods: [&[1, 2, 3], &[], &[], &[]],
    car: &[0],
}; // (2,3,4)→1

/// `ALGOS[p.algo ?? 'ep']`. An unknown name would throw in the JS; it is
/// the EP here.
fn algo(name: Option<&str>) -> &'static Algo {
    match name.unwrap_or("ep") {
        "pair" => &ALGO_PAIR,
        "bell" => &ALGO_BELL,
        "stack" => &ALGO_STACK,
        "organ" => &ALGO_ORGAN,
        "brass" => &ALGO_BRASS,
        "pad" => &ALGO_PAD,
        _ => &ALGO_EP,
    }
}

#[derive(Clone, Debug)]
struct FmVoice {
    r: Rng,
    ph: [f64; 4],
    out: [f64; 4],
    env: [Adsr; 4],
    lp: OnePole,
    on: bool,
    left: i32,
    wait: i64,
    fb: f64,
    age: u64,
    k: u32,
    base: f64,
    vib_t: f64,
    drift: Drift,
    midi: f64,
    vel: f64,
    hz: f64,
    cur: f64,
    glide_k: f64,
    sr: f64,
}

impl FmVoice {
    fn new(seed: u32, sr: f64) -> FmVoice {
        let mut r = Rng::new(seed);
        let drift = Drift::new(&mut r, 1.5, 0.6, sr);
        FmVoice {
            r,
            ph: [0.0; 4],
            out: [0.0; 4],
            env: [Adsr::new(sr); 4],
            lp: OnePole::new(16000.0, sr),
            on: false,
            left: 0,
            wait: 0,
            fb: 0.0,
            age: 0,
            k: 0,
            base: 0.0,
            vib_t: 0.0,
            drift,
            midi: 0.0,
            vel: 0.0,
            hz: 0.0,
            cur: 0.0,
            glide_k: 0.0,
            sr,
        }
    }

    fn start(
        &mut self,
        p: &Lab,
        midi: f64,
        vel: f64,
        dur_s: f64,
        glide_from: Option<f64>,
        wait: i64,
    ) {
        let sr = self.sr;
        self.midi = midi;
        self.vel = vel;
        self.left = to_i32(dur_s).max(1);
        self.wait = wait;
        self.on = true;
        self.hz = mtof(midi + 12.0 * p.oct.unwrap_or(0.0));
        let has_glide = glide_from.is_some() && tru(p.glide).is_some();
        self.cur = if let Some(g) = glide_from.filter(|_| has_glide) {
            mtof(g + 12.0 * p.oct.unwrap_or(0.0))
        } else if let Some(b) = tru(p.bend) {
            self.hz * 2f64.powf(-b / 12.0)
        } else {
            self.hz
        };
        let gt = if has_glide { p.glide } else { p.bend_t };
        self.glide_k = 1.0 - (-1.0 / (gt.unwrap_or(0.06) * sr / 3.0)).exp();
        self.vib_t = 0.0;
        self.k = 0;
        if let Some(cut) = tru(p.cutoff) {
            let kt = 2f64.powf(((midi - 60.0) / 12.0) * p.keytrack.unwrap_or(0.35));
            self.lp
                .set_hz((cut * kt * (0.75 + 0.35 * vel)).min(sr * 0.45));
        }
        if let Some(ops) = &p.ops {
            for i in 0..4 {
                let Some(Some(o)) = ops.get(i) else { continue };
                // Higher notes decay faster (rate scaling).
                let rs = 2f64.powf(-((midi - 60.0) / 12.0) * o.rs.unwrap_or(0.3));
                let was_silent = self.env[i].v < 1e-3;
                self.env[i].set_all(
                    o.a.unwrap_or(0.002),
                    o.d.unwrap_or(0.5) * rs,
                    o.s.unwrap_or(0.2),
                    o.rel.or(p.r).unwrap_or(0.3),
                );
                self.env[i].on();
                if was_silent {
                    self.ph[i] = 0.0;
                }
            }
        }
    }

    fn done(&self) -> bool {
        !self.on
    }

    fn run(&mut self, p: &Lab) -> f64 {
        if self.wait > 0 {
            self.wait -= 1;
            return 0.0;
        }
        let sr = self.sr;
        if self.left > 0 {
            self.left -= 1;
            if self.left == 0 {
                for e in &mut self.env {
                    e.off();
                }
            }
        }
        let al = algo(p.algo.as_deref());
        self.k = (self.k + 1) & 15;
        if self.k == 1 {
            self.cur += (self.hz - self.cur) * (1.0 - (1.0 - self.glide_k).powf(16.0));
            self.vib_t += 16.0 / sr;
            let vib = match tru(p.vib) {
                Some(v) => {
                    let vd = p.vib_delay.unwrap_or(0.28);
                    if self.vib_t > vd {
                        ((self.vib_t - vd) / 0.25).min(1.0)
                            * v
                            * (TAU * p.vib_rate.unwrap_or(5.4) * self.vib_t).sin()
                    } else {
                        0.0
                    }
                }
                None => 0.0,
            };
            self.base = self.cur * cents(self.drift.run(&mut self.r, 16) + vib);
        }
        let base = self.base;
        let mut y = 0.0;
        let mut live = false;
        for i in (0..4).rev() {
            let o = match &p.ops {
                Some(ops) => ops.get(i).and_then(|o| o.as_ref()),
                None => None,
            };
            let Some(o) = o else {
                self.out[i] = 0.0;
                continue;
            };
            let e = self.env[i].run();
            if !self.env[i].done() {
                live = true;
            }
            let mut pm = 0.0;
            for &m in al.mods[i] {
                pm += self.out[m];
            }
            if i == 3 {
                pm += self.fb * p.fbk.unwrap_or(0.0);
            }
            self.ph[i] += (base * o.r.unwrap_or(1.0) * cents(o.det.unwrap_or(0.0))
                + o.fix.unwrap_or(0.0))
                / sr;
            if self.ph[i] > 1.0 {
                self.ph[i] -= self.ph[i].floor();
            }
            let s = sin1(self.ph[i] + pm / TAU);
            let is_car = al.car.contains(&i);
            let lvl = if is_car {
                o.l.unwrap_or(1.0)
            } else {
                o.l.unwrap_or(1.0) * (1.0 - o.v.unwrap_or(0.6) + o.v.unwrap_or(0.6) * self.vel)
            };
            self.out[i] = s * e * lvl;
            if i == 3 {
                self.fb = self.out[i];
            }
            if is_car {
                y += self.out[i];
            }
        }
        if !live {
            self.on = false;
            return 0.0;
        }
        let mut out = (y / (al.car.len() as f64).sqrt()) * self.vel;
        if truthy(p.cutoff) {
            out = self.lp.lp(out);
        }
        out
    }
}

// ── Plucked string ───────────────────────────────────────────────
/// A noise burst one period long goes into a delay loop whose length is the
/// period; a one-zero average in the loop damps the upper partials faster
/// than the lower (`damp`), and a loss per period sets the decay time. The
/// string is read through a resonance (`body`: the pickup's peak on an
/// electric, the top on an acoustic) and a tone control. What a note does:
/// `pick` is how hard the pick is (brighter burst), `decay` the ring time
/// in seconds, `r` how fast it is muted when the note ends, `bend` /
/// `bendT` a slide up into the note, `glide` a slide from the last note
/// when legato, `strum` seconds between the notes of a chord; `pickPos`
/// where along the string it is plucked (a fraction of the length from the
/// bridge: the comb that gives a pluck its twang, 0 for none). The amp
/// (drive, wah, tremolo) is the instrument's, in [`Poly`].
#[derive(Clone, Debug)]
struct StringVoice {
    r: Rng,
    /// A `Float32Array`: stores round to `f32`.
    buf: Vec<f32>,
    /// The pluck, made at the note's start (a `Float32Array` too).
    burst: Vec<f32>,
    w: usize,
    d: f64,
    g: f64,
    g_rel: f64,
    damp: f64,
    lp: f64,
    ap_x1: f64,
    ap_y1: f64,
    jack_fired: bool,
    on: bool,
    left: i32,
    age: u64,
    wait: i64,
    rel: bool,
    exc: i64,
    exc_n: i64,
    exc_d: i64,
    exc_lp: OnePole,
    exc_lp2: OnePole,
    body: Svf,
    body2: Svf,
    body3: Svf,
    tone: OnePole,
    thump: f64,
    thump_d: f64,
    fret_nz: f64,
    bloom_c: f64,
    midi: f64,
    cur: f64,
    hz: f64,
    glide_k: f64,
    k: u32,
    amp: f64,
    vel: f64,
    /// The swell (the volume pedal): the level and its rise per sample.
    sw: f64,
    sw_k: f64,
    /// The bar's vibrato: seconds since the pluck, the offset in cents.
    vib_t: f64,
    vib_c: f64,
    sr: f64,
}

impl StringVoice {
    fn new(seed: u32, sr: f64) -> StringVoice {
        StringVoice {
            r: Rng::new(seed),
            buf: vec![0.0; (sr / 20.0).ceil() as usize + 8], // down to 20 Hz
            burst: vec![0.0; (sr / 20.0).ceil() as usize + 8],
            w: 0,
            d: 2.0,
            g: 1.0,
            g_rel: 1.0,
            damp: 0.4,
            lp: 0.0,
            ap_x1: 0.0,
            ap_y1: 0.0,
            jack_fired: false,
            on: false,
            left: 0,
            age: 0,
            wait: 0,
            rel: false,
            exc: 0,
            exc_n: 0,
            exc_d: 0,
            exc_lp: OnePole::new(4000.0, sr),
            exc_lp2: OnePole::new(4000.0, sr),
            body: Svf::new(),
            body2: Svf::new(),
            body3: Svf::new(),
            tone: OnePole::new(6000.0, sr),
            thump: 0.0,
            thump_d: 0.996,
            fret_nz: 0.0,
            bloom_c: 0.0,
            midi: -1.0,
            cur: 110.0,
            hz: 110.0,
            glide_k: 0.0,
            k: 0,
            amp: 0.0,
            vel: 0.0,
            sw: 1.0,
            sw_k: 0.0,
            vib_t: 0.0,
            vib_c: 0.0,
            sr,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn start(
        &mut self,
        p: &Lab,
        midi: f64,
        vel: f64,
        dur_s: f64,
        glide_from: Option<f64>,
        t: u64,
        wait: i64,
    ) {
        let sr = self.sr;
        self.midi = midi;
        // Subtle human velocity micro-variation per string pluck.
        let v_var = 1.0 + (self.r.next() - 0.5) * 0.08;
        self.vel = (vel * v_var).clamp(0.05, 1.15);
        self.left = to_i32(dur_s).max(1);
        self.on = true;
        self.age = t;
        self.wait = wait;
        // Tiny organic per-note tuning variation (±1.6 cents on acoustic instruments,
        // tighter ±0.8 cents on tuned keyboard strings).
        let is_acoustic = truthy(p.body2);
        let hammer = tru(p.hammer);
        let jack = tru(p.jack);
        let det_c = if hammer.is_some() || jack.is_some() {
            (self.r.next() - 0.5) * 1.6
        } else if is_acoustic {
            (self.r.next() - 0.5) * 3.2
        } else {
            (self.r.next() - 0.5) * 1.2
        };
        self.hz = mtof(midi + 12.0 * p.oct.unwrap_or(0.0)) * cents(det_c);
        // On a plucked string, only slide when `glide` is explicitly set to a
        // slide-guitar time (>= 0.05 s, like pedalSteel) or the interval is a
        // 1–2 semitone hammer-on/slide on the same string; keyboard strings never slur pitch.
        let same_string_slur = hammer.is_none()
            && jack.is_none()
            && glide_from
                .is_some_and(|g| (midi - g).abs() <= 2.2 || p.glide.unwrap_or(0.0) >= 0.05);
        self.cur = if let Some(g) = glide_from.filter(|_| same_string_slur) {
            let clamped_g = g.clamp(midi - 3.5, midi + 3.5);
            mtof(clamped_g + 12.0 * p.oct.unwrap_or(0.0))
        } else if let Some(b) = tru(p.bend) {
            self.hz * 2f64.powf(-b / 12.0)
        } else {
            self.hz
        };
        let gt = if same_string_slur {
            tru(p.glide).or(Some(0.024))
        } else {
            p.bend_t
        };
        self.glide_k = 1.0 - (-1.0 / (gt.unwrap_or(0.04) * sr / 3.0)).exp();

        // Human player variation in pick brightness / felt hammer hardness and strike position.
        let base_pick = p.pick.unwrap_or(0.5);
        let pick_var =
            (base_pick * (0.68 + 0.42 * self.vel) + (self.r.next() - 0.5) * 0.15).clamp(0.08, 0.98);
        let n = js_round(sr / self.cur.min(self.hz)).max(2.0) as i64;
        let pick_hz = if let Some(hm) = hammer {
            let hard = (hm * (0.50 + 0.65 * self.vel)).clamp(0.08, 0.98);
            (550.0 + self.cur * (1.8 + hard * 6.5) + hard * 4200.0)
                .min(sr * 0.44)
                .max(650.0)
        } else if let Some(jk) = jack {
            (1800.0 + self.cur * 4.5 + jk * 6500.0).min(sr * 0.46)
        } else if is_acoustic {
            (950.0 + self.cur * (1.6 + pick_var * 3.8) + pick_var * 3200.0)
                .min(sr * 0.44)
                .max(900.0)
        } else {
            (1100.0 + pick_var * 8500.0)
                .min(sr * 0.45)
                .max(self.cur * 3.5)
        };
        self.exc_lp.set_hz(pick_hz);
        self.exc_lp.reset();
        self.exc_lp2.set_hz((pick_hz * 1.45).min(sr * 0.46));
        self.exc_lp2.reset();

        let pos_frac = match tru(p.pick_pos) {
            Some(pos) => (pos * (1.0 + (self.r.next() - 0.5) * 0.28)).clamp(0.06, 0.46),
            None => 0.0,
        };
        let peak_idx = (pos_frac.max(0.18) * n as f64).clamp(1.0, (n - 1).max(1) as f64);
        let mut mean = 0.0;
        for i in 0..n as usize {
            let fi = i as f64;
            let fn_ = n as f64;
            let edge = (fi / (fn_ * 0.12).max(1.0))
                .min((fn_ - 1.0 - fi) / (fn_ * 0.12).max(1.0))
                .clamp(0.0, 1.0);
            let tri = if fi < peak_idx {
                fi / peak_idx
            } else {
                (fn_ - fi) / (fn_ - peak_idx).max(1.0)
            };
            let arch = (tri * 2.0 - 1.0) * edge;
            let w = self.r.next() * 2.0 - 1.0;
            let v = if let Some(hm) = hammer {
                // Felt piano hammer: smooth raised-cosine velocity pulse whose contact
                // width narrows with hammer hardness and treble register, plus soft felt knock.
                let hard = (hm * (0.50 + 0.65 * self.vel)).clamp(0.08, 0.98);
                let width = (fn_ * (0.42 - 0.24 * hard)).max(2.0);
                let u = (fi / width).clamp(0.0, 1.0);
                let pulse = (std::f64::consts::PI * u).sin().powf(1.35 - 0.45 * hard);
                let felt_nz = self.exc_lp2.lp(self.exc_lp.lp(w)) * edge * (0.16 + 0.34 * hard);
                pulse * 0.95 + arch * 0.22 + felt_nz
            } else if let Some(jk) = jack {
                // Harpsichord crow-quill / Delrin plectrum: sharp asymmetric release ramp.
                let ramp = (1.0 - 2.0 * (fi / fn_.max(1.0))) * edge;
                let nz = self.exc_lp.lp(w) * (0.45 + 0.55 * edge);
                ramp * (0.58 + 0.22 * jk) + nz * (0.52 + 0.38 * jk)
            } else if is_acoustic {
                let nz = self.exc_lp2.lp(self.exc_lp.lp(w)) * (0.4 + 0.6 * edge);
                arch * (0.56 - 0.22 * pick_var) + nz * (0.74 + 0.38 * pick_var)
            } else {
                let nz = self.exc_lp.lp(w) * (0.35 + 0.65 * edge);
                arch * 0.18 + nz * 0.95
            };
            self.burst[i] = v as f32;
            mean += v;
        }
        if n > 0 {
            let dc = (mean / n as f64) as f32;
            for i in 0..n as usize {
                self.burst[i] -= dc;
            }
        }
        self.exc_d = if pos_frac > 0.0 {
            (js_round(pos_frac * n as f64) as i64).max(1)
        } else {
            0
        };
        self.exc_n = n + self.exc_d;
        self.exc = self.exc_n;
        let b1_hz = p.body.unwrap_or(2500.0);
        self.body.set(b1_hz, p.body_q.unwrap_or(1.2), sr);
        if let Some(b2) = tru(p.body2) {
            self.body2.set(b2, p.body2_q.unwrap_or(1.5), sr);
            if let Some(b3) = tru(p.body3) {
                self.body3.set(b3, p.body3_q.unwrap_or(1.4), sr);
            } else {
                // Soundboard presence mode: warm ~460 Hz wood on nylon, crisp ~1850 Hz top shimmer on steel.
                let b3_hz = if base_pick > 0.45 {
                    (b1_hz * 8.8).clamp(1600.0, 2600.0)
                } else {
                    (b1_hz * 2.05).min(3200.0)
                };
                self.body3.set(b3_hz, 1.35, sr);
            }
        }
        let tone_hz = p.tone.unwrap_or(6000.0) * (0.80 + 0.28 * self.vel);
        self.tone.set_hz(tone_hz);
        self.exc_lp2.set_hz((tone_hz * 1.15).min(sr * 0.46));
        self.exc_lp2.reset();
        self.rel = false;
        self.jack_fired = false;
        self.k = 0;
        self.amp = 1.0;
        self.lp = 0.0;
        self.ap_x1 = 0.0;
        self.ap_y1 = 0.0;
        // Acoustic wood-body knock + realistic pick/nail attack transient + tension pitch bloom.
        if let Some(hm) = hammer {
            self.thump = self.vel * (0.10 + 0.14 * hm);
            self.thump_d = (-1.0 / (0.008 * sr)).exp();
            self.fret_nz = 0.0;
            self.bloom_c = 0.0;
        } else if let Some(jk) = jack {
            self.thump = self.vel * (0.07 + 0.08 * jk);
            self.thump_d = (-1.0 / (0.005 * sr)).exp();
            self.fret_nz = 0.0;
            self.bloom_c = 0.0;
        } else if is_acoustic {
            self.thump = self.vel
                * (0.22 + 0.10 * self.r.next())
                * if same_string_slur { 0.45 } else { 1.0 };
            self.thump_d = (-1.0 / (0.012 * sr)).exp();
            self.fret_nz = self.vel
                * (0.04 + 0.08 * pick_var + 0.03 * self.r.next())
                * if same_string_slur { 0.65 } else { 1.0 };
            self.bloom_c = self.vel * self.vel * (3.5 + 3.0 * self.r.next());
        } else {
            self.thump = 0.0;
            self.thump_d = 0.99;
            self.fret_nz = 0.0;
            self.bloom_c = 0.0;
        }
        // The swell: from silence to full over `swell` seconds, a linear
        // ramp per sample (0 or missing: at once).
        match tru(p.swell) {
            Some(sw) => {
                self.sw = 0.0;
                self.sw_k = 1.0 / (sw * sr);
            }
            None => {
                self.sw = 1.0;
                self.sw_k = 0.0;
            }
        }
        self.vib_t = 0.0;
        self.vib_c = 0.0;
        self.buf.fill(0.0);
        let d_var = (p.damp.unwrap_or(0.4) + (self.r.next() - 0.5) * 0.04).clamp(0.0, 0.5);
        self.damp = d_var;
        self.tune(p);
    }

    /// Loop delay: the period less the damping filter's own low-frequency
    /// phase delay, read fractionally. Non-acoustic strings run a one-zero
    /// FIR (`damp` samples of delay); acoustic `body2` strings run a one-pole
    /// IIR (`damp / (1 - damp)` samples) blended with `d2 = damp * 0.38`,
    /// plus the allpass dispersion delay when `inharm` is set. Loss per
    /// period comes from the decay time (RT60), and the release's extra loss
    /// once the note has ended. `damp` is capped at 0.5 so the filter stays
    /// stable and bounded.
    fn tune(&mut self, p: &Lab) {
        let sr = self.sr;
        let pitch_c = self.vib_c + self.bloom_c;
        let hz = if pitch_c != 0.0 {
            self.cur * cents(pitch_c)
        } else {
            self.cur
        };
        let damp = self.damp;
        let d1 = if truthy(p.body2) {
            damp / (1.0 - damp)
        } else {
            damp
        };
        let d2 = if truthy(p.body2) { damp * 0.38 } else { 0.0 };
        let ap_d = match tru(p.inharm) {
            Some(inh) => {
                let a = -(inh * (0.12 + 0.28 * ((self.midi - 36.0) / 48.0).clamp(0.0, 1.2)))
                    .clamp(0.01, 0.42);
                (1.0 - a) / (1.0 + a)
            }
            None => 0.0,
        };
        let filt_d = d1 + d2 + ap_d;
        self.d = (sr / hz - filt_d).max(2.0);
        let dec_s = match tru(p.decay_key) {
            Some(dk) => p.decay.unwrap_or(1.5) * 2f64.powf(-((self.midi - 60.0) / 12.0) * dk),
            None => p.decay.unwrap_or(1.5),
        };
        self.g = 10f64.powf(-3.0 / (dec_s.max(0.02) * hz));
        self.g_rel = 10f64.powf(-3.0 / (p.r.unwrap_or(0.3).max(0.01) * hz));
    }

    fn done(&self) -> bool {
        !self.on
    }

    fn run(&mut self, p: &Lab) -> f64 {
        if self.wait > 0 {
            self.wait -= 1;
            return 0.0;
        }
        if self.left > 0 {
            self.left -= 1;
            if self.left == 0 {
                self.rel = true;
                if let Some(jk) = tru(p.jack)
                    && !self.jack_fired
                {
                    self.thump += self.vel * jk * 0.09;
                    self.thump_d = (-1.0 / (0.005 * self.sr)).exp();
                    self.jack_fired = true;
                }
            }
        }
        self.k = (self.k + 1) & 15;
        if self.k == 1 {
            let mut retune = false;
            if self.cur != self.hz {
                self.cur += (self.hz - self.cur) * (1.0 - (1.0 - self.glide_k).powf(16.0));
                if (self.cur - self.hz).abs() < 1e-3 {
                    self.cur = self.hz;
                }
                retune = true;
            }
            if self.bloom_c > 0.02 {
                self.bloom_c *= 0.982;
                retune = true;
            } else if self.bloom_c > 0.0 {
                self.bloom_c = 0.0;
                retune = true;
            }
            // The bar's vibrato, after a delay, fading in over a quarter
            // second.
            let sr = self.sr;
            self.vib_t += 16.0 / sr;
            if let Some(vib) = tru(p.vib) {
                let vd = p.vib_delay.unwrap_or(0.3);
                self.vib_c = if self.vib_t > vd {
                    ((self.vib_t - vd) / 0.25).min(1.0)
                        * vib
                        * (TAU * p.vib_rate.unwrap_or(4.5) * self.vib_t).sin()
                } else {
                    0.0
                };
                retune = true;
            }
            if retune {
                self.tune(p);
            }
        }
        let n = self.buf.len();
        let is_acoustic = truthy(p.body2);
        // Subtle dual-polarization string shimmer on acoustic strings.
        let pol_mod = if is_acoustic {
            (TAU * 1.45 * self.vib_t).sin() * 0.035
        } else {
            0.0
        };
        let mut rp = self.w as f64 - (self.d + pol_mod);
        while rp < 0.0 {
            rp += n as f64;
        }
        let i1 = rp as usize;
        let f = rp - i1 as f64;
        // 4-point Hermite interpolation prevents fractional-delay HF loss across frets.
        let i0 = if i1 == 0 { n - 1 } else { i1 - 1 };
        let i2 = (i1 + 1) % n;
        let i3 = (i1 + 2) % n;
        let y0 = self.buf[i0] as f64;
        let y1 = self.buf[i1] as f64;
        let y2 = self.buf[i2] as f64;
        let y3 = self.buf[i3] as f64;
        let c0 = y1;
        let c1 = 0.5 * (y2 - y0);
        let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
        let y = ((c3 * f + c2) * f + c1) * f + c0;

        let mut avg = if is_acoustic {
            let d2 = self.damp * 0.38;
            let a1 = y * (1.0 - self.damp) + self.lp * self.damp;
            let a2 = a1 * (1.0 - d2) + self.lp * d2;
            self.lp = a1;
            a2
        } else {
            let a1 = y * (1.0 - self.damp) + self.lp * self.damp;
            self.lp = y;
            a1
        };
        if let Some(inh) = tru(p.inharm) {
            let a = -(inh * (0.12 + 0.28 * ((self.midi - 36.0) / 48.0).clamp(0.0, 1.2)))
                .clamp(0.01, 0.42);
            let ap = a * avg + self.ap_x1 - a * self.ap_y1;
            self.ap_x1 = avg;
            self.ap_y1 = ap;
            avg = ap;
        }
        let mut x = avg
            * (if self.rel {
                self.g * self.g_rel
            } else {
                self.g
            });
        if self.exc > 0 {
            let i = self.exc_n - self.exc;
            self.exc -= 1;
            let n_exc = self.exc_n - self.exc_d;
            let mut e = if i < n_exc {
                self.burst[i as usize] as f64
            } else {
                0.0
            };
            if self.exc_d > 0 && i >= self.exc_d {
                e = (e - self.burst[(i - self.exc_d) as usize] as f64) * 0.72;
            }
            x += e * self.vel * 0.96;
        }
        self.buf[self.w] = x as f32;
        self.w = (self.w + 1) % n;

        // Excite body resonators with both string vibration and bridge wood knock.
        let body_in = x + self.thump;
        self.body.run(body_in);
        let mut out = if is_acoustic {
            self.body2.run(body_in);
            self.body3.run(body_in);
            let b1 = (self.body.bp + self.body.lp * 0.28) * p.body_mix.unwrap_or(0.6);
            let b2 = (self.body2.bp + self.body2.lp * 0.35) * p.body2_mix.unwrap_or(0.4);
            let b3_mix = p
                .body3_mix
                .unwrap_or_else(|| p.body_mix.unwrap_or(0.6) * 0.42);
            let b3 = self.body3.bp * b3_mix;
            let mut acc = x * 0.56 + (b1 + b2 + b3) * 1.42;
            if self.thump > 1e-4 {
                self.thump *= self.thump_d;
            } else {
                self.thump = 0.0;
            }
            if self.fret_nz > 1e-4 {
                let fnz = self.exc_lp.lp(self.r.next() * 2.0 - 1.0) * self.fret_nz;
                self.fret_nz *= 0.991;
                acc += fnz;
            }
            acc
        } else {
            x + self.body.bp * p.body_mix.unwrap_or(0.6)
        };
        out = self.exc_lp2.lp(self.tone.lp(out));
        if self.sw < 1.0 {
            self.sw = (self.sw + self.sw_k).min(1.0);
            out *= self.sw;
        }
        // Quiet for a while after the pluck: the voice is free.
        let a = out.abs();
        self.amp = if a > self.amp { a } else { self.amp * 0.9995 };
        if self.exc == 0 && self.amp < 2e-4 {
            self.on = false;
        }
        out
    }
}

// ── Bowed string ─────────────────────────────────────────────────
/// The fiddle (sound.md 3.5.1): a saw is the bow (its spectrum is a bowed
/// string's, every partial falling 6 dB an octave), with bow noise under
/// it (`noise`, low-passed), a slow attack and release (`a`, `d`, `s`,
/// `r`), vibrato after a delay (`vib` cents at `vibRate`, from
/// `vibDelay`), and a glide from the last note when legato (`glide`) or a
/// slide up into the note (`bend`, `bendT`). The tone is a ladder
/// (`cutoff`, `res`, `drive`) and then the body: two resonances (`body`,
/// `body2`: a violin's air mode near 280 Hz and its top near 450) mixed
/// over the dry string. [`Poly`] holds several for double stops.
#[derive(Clone, Debug)]
struct BowedVoice {
    r: Rng,
    osc: Osc,
    drift: Drift,
    f: Ladder,
    env: Adsr,
    fenv: Adsr,
    breath: OnePole,
    body: Svf,
    body2: Svf,
    body3: Svf,
    hp: OnePole,
    comb: [f32; 256],
    cw: usize,
    on: bool,
    left: i32,
    wait: i64,
    age: u64,
    cur: f64,
    hz: f64,
    vib_t: f64,
    k: u32,
    inc: f64,
    midi: f64,
    vel: f64,
    glide_k: f64,
    sr: f64,
}

impl BowedVoice {
    fn new(seed: u32, sr: f64) -> BowedVoice {
        let mut r = Rng::new(seed);
        let osc = Osc::new(r.next());
        let drift = Drift::new(&mut r, 3.0, 0.6, sr);
        BowedVoice {
            r,
            osc,
            drift,
            f: Ladder::new(),
            env: Adsr::new(sr),
            fenv: Adsr::new(sr),
            breath: OnePole::new(3000.0, sr),
            body: Svf::new(),
            body2: Svf::new(),
            body3: Svf::new(),
            hp: OnePole::new(180.0, sr),
            comb: [0.0; 256],
            cw: 0,
            on: false,
            left: 0,
            wait: 0,
            age: 0,
            cur: 0.0,
            hz: 0.0,
            vib_t: 0.0,
            k: 0,
            inc: 0.0,
            midi: -1.0,
            vel: 0.0,
            glide_k: 0.0,
            sr,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn start(
        &mut self,
        p: &Lab,
        midi: f64,
        vel: f64,
        dur_s: f64,
        glide_from: Option<f64>,
        t: u64,
        wait: i64,
    ) {
        let sr = self.sr;
        let rich = truthy(p.body3) || truthy(p.pick_pos) || truthy(p.fenv);
        let legato = rich && wait == 0 && glide_from.is_some() && self.on && !self.env.done();
        self.midi = midi;
        self.vel = vel;
        self.left = to_i32(dur_s).max(1);
        self.wait = wait;
        self.on = true;
        self.age = t;
        self.hz = mtof(midi + 12.0 * p.oct.unwrap_or(0.0));
        let bow_slur =
            glide_from.is_some_and(|g| (midi - g).abs() <= 3.5 || tru(p.glide).is_some());
        self.cur = if legato {
            self.cur.clamp(self.hz * 0.75, self.hz * 1.35)
        } else if let Some(g) = glide_from.filter(|_| bow_slur) {
            let clamped_g = g.clamp(midi - 4.0, midi + 4.0);
            mtof(clamped_g + 12.0 * p.oct.unwrap_or(0.0))
        } else if let Some(b) = tru(p.bend) {
            self.hz * 2f64.powf(-b / 12.0)
        } else {
            self.hz
        };
        let gt = if bow_slur || legato {
            tru(p.glide).or(Some(0.032))
        } else {
            p.bend_t
        };
        self.glide_k = 1.0 - (-1.0 / (gt.unwrap_or(0.045) * sr / 3.0)).exp();
        self.env.set_all(
            p.a.unwrap_or(0.08),
            p.d.unwrap_or(0.3),
            p.s.unwrap_or(0.85),
            p.r.unwrap_or(0.15),
        );
        if legato {
            if self.env.st == 4 {
                self.env.st = 2;
            }
        } else {
            self.env.on();
            if rich {
                self.comb.fill(0.0);
                self.cw = 0;
            }
        }
        if rich {
            self.fenv.set_all(
                p.fa.unwrap_or(0.008),
                p.fd.unwrap_or(0.18),
                p.fs.unwrap_or(0.25),
                p.fr.or(p.r).unwrap_or(0.15),
            );
            self.fenv.on();
            if let Some(b3) = tru(p.body3) {
                self.body3.set(b3, p.body3_q.unwrap_or(2.2), sr);
            }
        }
        self.body
            .set(p.body.unwrap_or(280.0), p.body_q.unwrap_or(3.0), sr);
        self.body2
            .set(p.body2.unwrap_or(450.0), p.body2_q.unwrap_or(2.5), sr);
        self.hp.set_hz(p.hpf.unwrap_or(180.0));
        if !legato {
            self.vib_t = 0.0;
            self.k = 0;
        }
        self.inc = self.cur;
    }

    fn done(&self) -> bool {
        !self.on
    }

    fn run(&mut self, p: &Lab) -> f64 {
        if self.wait > 0 {
            self.wait -= 1;
            return 0.0;
        }
        let sr = self.sr;
        if self.left > 0 {
            self.left -= 1;
            if self.left == 0 {
                self.env.off();
                self.fenv.off();
            }
        }
        let a = self.env.run();
        if self.env.done() {
            self.on = false;
            return 0.0;
        }
        let rich = truthy(p.body3) || truthy(p.pick_pos) || truthy(p.fenv);
        let fe = if rich { self.fenv.run() } else { 0.0 };
        self.k = (self.k + 1) & 15;
        if self.k == 1 {
            self.cur += (self.hz - self.cur) * (1.0 - (1.0 - self.glide_k).powf(16.0));
            self.vib_t += 16.0 / sr;
            let vd = p.vib_delay.unwrap_or(0.25);
            let vib = match tru(p.vib) {
                Some(v) if self.vib_t > vd => {
                    ((self.vib_t - vd) / 0.3).min(1.0)
                        * v
                        * (TAU * p.vib_rate.unwrap_or(5.5) * self.vib_t).sin()
                }
                _ => 0.0,
            };
            self.inc = self.cur * cents(self.drift.run(&mut self.r, 16) + vib);
            let kt = 2f64.powf(((self.midi - 60.0) / 12.0) * p.keytrack.unwrap_or(0.5));
            let bite = if rich {
                2f64.powf(p.fenv.unwrap_or(0.0) * fe * (0.5 + 0.5 * self.vel))
            } else {
                1.0
            };
            self.f.set(
                (p.cutoff.unwrap_or(2500.0) * kt * (0.7 + 0.3 * self.vel) * bite).min(18000.0),
                p.res.unwrap_or(0.1),
                sr,
            );
        }
        let mut x = self.osc.run(self.inc, 0.5, OSC_SAW, sr);
        if let Some(pos) = tru(p.pick_pos) {
            // Bow-position comb filter (sul tasto vs sul ponticello): attenuates
            // harmonics whose node sits under the bow hair.
            let d_samp =
                ((sr / self.inc.max(30.0)) * pos.clamp(0.05, 0.35)).clamp(1.0, 250.0) as usize;
            let ri = (self.cw + 256 - d_samp) & 255;
            let delayed = self.comb[ri] as f64;
            self.comb[self.cw] = x as f32;
            self.cw = (self.cw + 1) & 255;
            x = (x - 0.44 * delayed) * 1.12;
        }
        // The bow's noise rides the envelope: loud in the rosin bite, under the
        // tone after.
        if let Some(nz) = tru(p.noise) {
            let w = self.r.next() * 2.0 - 1.0;
            let rosin = if rich {
                0.45 + 0.85 * fe + 0.55 * a
            } else {
                0.5 + a
            };
            x += self.breath.lp(w) * nz * rosin;
        }
        x = self.f.run(x * 0.5, 1.0 + p.drive.unwrap_or(0.5), 0) * a * self.vel;
        self.body.run(x);
        self.body2.run(x);
        let mut mixed = x * p.dry.unwrap_or(0.5)
            + self.body.bp * p.body_mix.unwrap_or(0.6)
            + self.body2.bp * p.body2_mix.unwrap_or(0.5);
        if truthy(p.body3) {
            self.body3.run(x);
            mixed += self.body3.bp * p.body3_mix.unwrap_or(0.35);
        }
        self.hp.hp(mixed)
    }
}

// ── Acoustic woodwind & concert flute voice ──────────────────────
/// Air-jet concert flute (`reed` unset/0) and reed woodwinds (`reed > 0`:
/// cylindrical odd-harmonic clarinet when `wave == "square"`, conical
/// double-reed oboe/bassoon otherwise) through three fixed vocalic woodwind
/// formants (`body`, `body2`, `body3`), tonguing chiff, and delayed vibrato.
#[derive(Clone, Debug)]
struct WindVoice {
    r: Rng,
    osc: Osc,
    drift: Drift,
    f: Ladder,
    env: Adsr,
    chiff: Decay,
    jet_bp: Svf,
    body: Svf,
    body2: Svf,
    body3: Svf,
    hp: OnePole,
    on: bool,
    left: i32,
    wait: i64,
    age: u64,
    cur: f64,
    hz: f64,
    ph: f64,
    vib_t: f64,
    k: u32,
    inc: f64,
    midi: f64,
    vel: f64,
    glide_k: f64,
    sr: f64,
}

impl WindVoice {
    fn new(seed: u32, sr: f64) -> WindVoice {
        let mut r = Rng::new(seed);
        let osc = Osc::new(r.next());
        let drift = Drift::new(&mut r, 2.2, 0.6, sr);
        WindVoice {
            r,
            osc,
            drift,
            f: Ladder::new(),
            env: Adsr::new(sr),
            chiff: Decay::new(0.024, sr),
            jet_bp: Svf::new(),
            body: Svf::new(),
            body2: Svf::new(),
            body3: Svf::new(),
            hp: OnePole::new(110.0, sr),
            on: false,
            left: 0,
            wait: 0,
            age: 0,
            cur: 0.0,
            hz: 0.0,
            ph: 0.0,
            vib_t: 0.0,
            k: 0,
            inc: 0.0,
            midi: -1.0,
            vel: 0.0,
            glide_k: 0.0,
            sr,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn start(
        &mut self,
        p: &Lab,
        midi: f64,
        vel: f64,
        dur_s: f64,
        glide_from: Option<f64>,
        t: u64,
        wait: i64,
    ) {
        let sr = self.sr;
        let legato = wait == 0 && glide_from.is_some() && self.on && !self.env.done();
        self.midi = midi;
        self.vel = vel;
        self.left = to_i32(dur_s).max(1);
        self.wait = wait;
        self.on = true;
        self.age = t;
        self.hz = mtof(midi + 12.0 * p.oct.unwrap_or(0.0));
        self.cur = if legato {
            self.cur.clamp(self.hz * 0.75, self.hz * 1.35)
        } else if let Some(g) = glide_from.filter(|g| (midi - *g).abs() <= 2.5) {
            mtof(g + 12.0 * p.oct.unwrap_or(0.0))
        } else {
            self.hz
        };
        let gt = tru(p.glide).unwrap_or(0.026);
        self.glide_k = 1.0 - (-1.0 / (gt * sr / 3.0)).exp();
        self.env.set_all(
            p.a.unwrap_or(0.035),
            p.d.unwrap_or(0.25),
            p.s.unwrap_or(0.86),
            p.r.unwrap_or(0.16),
        );
        if legato {
            if self.env.st == 4 {
                self.env.st = 2;
            }
            self.chiff.hit(0.28);
        } else {
            self.env.on();
            self.chiff.set(0.024);
            self.chiff.hit(1.0);
            self.vib_t = 0.0;
            self.k = 0;
        }
        self.body
            .set(p.body.unwrap_or(950.0), p.body_q.unwrap_or(2.4), sr);
        if let Some(b2) = tru(p.body2) {
            self.body2.set(b2, p.body2_q.unwrap_or(2.6), sr);
        }
        if let Some(b3) = tru(p.body3) {
            self.body3.set(b3, p.body3_q.unwrap_or(2.8), sr);
        }
        self.hp.set_hz(p.hpf.unwrap_or(90.0));
        self.inc = self.cur;
    }

    fn done(&self) -> bool {
        !self.on
    }

    fn run(&mut self, p: &Lab) -> f64 {
        if self.wait > 0 {
            self.wait -= 1;
            return 0.0;
        }
        let sr = self.sr;
        if self.left > 0 {
            self.left -= 1;
            if self.left == 0 {
                self.env.off();
            }
        }
        let a = self.env.run();
        if self.env.done() {
            self.on = false;
            return 0.0;
        }
        let ch = self.chiff.run();
        self.k = (self.k + 1) & 15;
        if self.k == 1 {
            self.cur += (self.hz - self.cur) * (1.0 - (1.0 - self.glide_k).powf(16.0));
            self.vib_t += 16.0 / sr;
            let vd = p.vib_delay.unwrap_or(0.24);
            let vib = match tru(p.vib) {
                Some(v) if self.vib_t > vd => {
                    ((self.vib_t - vd) / 0.25).min(1.0)
                        * v
                        * (TAU * p.vib_rate.unwrap_or(5.2) * self.vib_t).sin()
                }
                _ => 0.0,
            };
            // Breath tremolo coupled to vibrato on flute & woodwinds.
            self.inc = self.cur * cents(self.drift.run(&mut self.r, 16) + vib);
            self.jet_bp
                .set((self.inc * 2.3).clamp(350.0, 9500.0), 2.2, sr);
            let kt = 2f64.powf(((self.midi - 60.0) / 12.0) * p.keytrack.unwrap_or(0.55));
            let cut = p.cutoff.unwrap_or(3200.0)
                * kt
                * (0.72 + 0.28 * self.vel)
                * 2f64.powf(p.fenv.unwrap_or(0.35) * ch);
            self.f.set(cut.min(18000.0), p.res.unwrap_or(0.10), sr);
        }
        let breath_amt = p.breath.or(p.noise).unwrap_or(0.06);
        let w = self.r.next() * 2.0 - 1.0;
        self.jet_bp.run(w);
        let jet = self.jet_bp.bp * breath_amt * (0.30 + 0.70 * a + 1.35 * ch);
        let x = if let Some(reed) = tru(p.reed) {
            if p.wave.as_deref() == Some("square") {
                // Cylindrical closed-pipe clarinet: predominantly odd harmonics (hollow chalumeau).
                self.osc.run(self.inc, 0.485, OSC_PULSE | OSC_TRI, sr);
                let raw = self.osc.pulse * 0.72 + self.osc.tri * 0.34 + jet;
                tanh(raw * (1.0 + reed * 1.15))
            } else {
                // Conical double-reed (oboe, English horn, bassoon): narrow reed pulse + saw.
                let pw = (0.24 - 0.08 * reed).clamp(0.11, 0.32);
                self.osc.run(self.inc, pw, OSC_PULSE | OSC_SAW, sr);
                let raw = self.osc.pulse * 0.62 + self.osc.saw * 0.44 + jet * 0.85;
                tanh(raw * (1.1 + reed * 1.35))
            }
        } else {
            // Air-jet concert flute: fundamental + octave + soft jet saturation.
            self.ph += self.inc / sr;
            if self.ph >= 1.0 {
                self.ph -= self.ph.floor();
            }
            let f1 = sin1(self.ph);
            let f2 = sin1(self.ph * 2.0) * (0.26 + 0.14 * self.vel);
            let f3 = sin1(self.ph * 3.0) * 0.09;
            tanh((f1 + f2 + f3 + jet) * (1.15 + p.drive.unwrap_or(0.25) * 0.45))
        };
        let trem_am = if tru(p.vib).is_some() && self.vib_t > p.vib_delay.unwrap_or(0.24) {
            1.0 + 0.06 * (TAU * p.vib_rate.unwrap_or(5.2) * self.vib_t).sin()
        } else {
            1.0
        };
        let y = self.f.run(x * 0.55, 1.0 + p.drive.unwrap_or(0.25), 2) * a * self.vel * trem_am;
        self.body.run(y);
        let mut mixed = y * p.dry.unwrap_or(0.55) + self.body.bp * p.body_mix.unwrap_or(0.55);
        if truthy(p.body2) {
            self.body2.run(y);
            mixed += self.body2.bp * p.body2_mix.unwrap_or(0.45);
        }
        if truthy(p.body3) {
            self.body3.run(y);
            mixed += self.body3.bp * p.body3_mix.unwrap_or(0.32);
        }
        self.hp.hp(mixed)
    }
}

// ── Struck modal resonator & morphing harmonic wavetable voice ───
/// Two expressive engines in one voice (`kind: "modal"`):
/// 1. When `wave != Some("wt")`: 5-mode struck bar/tube resonator (`celesta`,
///    `vibraphone`, `marimba`, `tubularBells` chosen by `morph` `0..=3`).
/// 2. When `wave == Some("wt")`: 2-oscillator morphing harmonic wavetable /
///    CS-80 synthesizer scanning smoothly across 4 band-limited spectral
///    frames under envelope + LFO modulation.
#[derive(Clone, Debug)]
struct ModalVoice {
    r: Rng,
    drift: [Drift; 2],
    f: Ladder,
    env: Adsr,
    fenv: Adsr,
    hp: OnePole,
    strike_lp: OnePole,
    ph: [f64; 5],
    m_hz: [f64; 5],
    m_amp: [f64; 5],
    m_dec: [f64; 5],
    m_rel: [f64; 5],
    strike: f64,
    strike_d: f64,
    on: bool,
    rel: bool,
    left: i32,
    wait: i64,
    age: u64,
    cur: f64,
    hz: f64,
    vib_t: f64,
    k: u32,
    midi: f64,
    vel: f64,
    glide_k: f64,
    sr: f64,
}

fn wt_sample(ph: f64, pos: f64, max_h: usize) -> f64 {
    // Four band-limited spectral frames:
    // 0: warm sine-fold / hollow flute-pad
    // 1: CS-80 bright saw + sub-pulse shimmer
    // 2: PPG vocalic formant table (strong 3rd, 5th, 6th harmonics)
    // 3: glassy metallic bell-saw (strong 1, 2, 4, 7, 9)
    const W: [[f64; 10]; 4] = [
        [1.00, 0.32, 0.14, 0.04, 0.02, 0.00, 0.00, 0.00, 0.00, 0.00],
        [1.00, 0.58, 0.42, 0.30, 0.24, 0.18, 0.14, 0.11, 0.08, 0.06],
        [0.85, 0.25, 0.72, 0.18, 0.56, 0.44, 0.15, 0.12, 0.08, 0.04],
        [0.92, 0.60, 0.15, 0.52, 0.12, 0.10, 0.38, 0.08, 0.26, 0.14],
    ];
    let sc = pos.clamp(0.0, 1.0) * 3.0;
    let idx = (sc as usize).min(2);
    let frac = sc - idx as f64;
    let nh = max_h.min(10);
    let mut s = 0.0;
    for h in 0..nh {
        let w = W[idx][h] * (1.0 - frac) + W[idx + 1][h] * frac;
        if w > 1e-4 {
            let p = (ph * (h + 1) as f64).fract();
            s += sin1(p) * w;
        }
    }
    s * 0.52
}

impl ModalVoice {
    fn new(seed: u32, sr: f64) -> ModalVoice {
        let mut r = Rng::new(seed);
        let d0 = Drift::new(&mut r, 2.5, 0.6, sr);
        let d1 = Drift::new(&mut r, 2.8, 0.6, sr);
        ModalVoice {
            r,
            drift: [d0, d1],
            f: Ladder::new(),
            env: Adsr::new(sr),
            fenv: Adsr::new(sr),
            hp: OnePole::new(80.0, sr),
            strike_lp: OnePole::new(3500.0, sr),
            ph: [0.0; 5],
            m_hz: [220.0; 5],
            m_amp: [0.0; 5],
            m_dec: [0.999; 5],
            m_rel: [0.995; 5],
            strike: 0.0,
            strike_d: 0.99,
            on: false,
            rel: false,
            left: 0,
            wait: 0,
            age: 0,
            cur: 220.0,
            hz: 220.0,
            vib_t: 0.0,
            k: 0,
            midi: -1.0,
            vel: 0.0,
            glide_k: 0.0,
            sr,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn start(
        &mut self,
        p: &Lab,
        midi: f64,
        vel: f64,
        dur_s: f64,
        glide_from: Option<f64>,
        t: u64,
        wait: i64,
    ) {
        let sr = self.sr;
        self.midi = midi;
        self.vel = vel;
        self.left = to_i32(dur_s).max(1);
        self.wait = wait;
        self.on = true;
        self.rel = false;
        self.age = t;
        self.hz = mtof(midi + 12.0 * p.oct.unwrap_or(0.0));
        let has_glide = glide_from.is_some() && tru(p.glide).is_some();
        self.cur = if let Some(g) = glide_from.filter(|_| has_glide) {
            mtof(g + 12.0 * p.oct.unwrap_or(0.0))
        } else if let Some(b) = tru(p.bend) {
            self.hz * 2f64.powf(-b / 12.0)
        } else {
            self.hz
        };
        let gt = if has_glide { p.glide } else { p.bend_t };
        self.glide_k = 1.0 - (-1.0 / (gt.unwrap_or(0.05) * sr / 3.0)).exp();
        self.vib_t = 0.0;
        self.k = 0;

        if p.wave.as_deref() == Some("wt") {
            self.env.set_all(
                p.a.unwrap_or(0.015),
                p.d.unwrap_or(0.5),
                p.s.unwrap_or(0.75),
                p.r.unwrap_or(0.28),
            );
            self.env.on();
            self.fenv.set_all(
                p.fa.or(p.a).unwrap_or(0.015),
                p.fd.or(p.d).unwrap_or(0.55),
                p.fs.or(p.s).unwrap_or(0.45),
                p.fr.or(p.r).unwrap_or(0.28),
            );
            self.fenv.on();
            self.hp.set_hz(p.hpf.unwrap_or(90.0));
        } else {
            // Struck bar / bell modal ratios & relative gains.
            let m_sel = p.morph.unwrap_or(0.0);
            let (ratios, gains): ([f64; 5], [f64; 5]) = if m_sel < 0.5 {
                // 0: Celesta / Glockenspiel steel bar over wooden resonator box.
                (
                    [1.0, 2.756, 5.404, 8.933, 13.34],
                    [1.0, 0.34, 0.16, 0.08, 0.04],
                )
            } else if m_sel < 1.5 {
                // 1: Vibraphone undercut aluminum bar (tuned 1 : 4 : 10).
                ([1.0, 4.0, 10.0, 15.8, 22.4], [1.0, 0.28, 0.11, 0.04, 0.02])
            } else if m_sel < 2.5 {
                // 2: Concert rosewood marimba (1 : 4 : 9.92, warm woody fundamental).
                ([1.0, 4.0, 9.92, 16.6, 24.2], [1.0, 0.36, 0.16, 0.05, 0.02])
            } else {
                // 3: Orchestral tubular bells / chimes (hum, prime, minor 3rd, fifth, octave+).
                ([0.5, 1.0, 1.506, 2.0, 2.98], [0.32, 0.95, 0.52, 0.64, 0.36])
            };
            let hard = (p.hammer.unwrap_or(0.5) * (0.65 + 0.45 * vel)).clamp(0.1, 1.0);
            let base_dec = p.decay.unwrap_or(1.8)
                * 2f64.powf(-((midi - 60.0) / 12.0) * p.decay_key.unwrap_or(0.22));
            let damp = p.damp.unwrap_or(0.35);
            let rel_s = p.r.unwrap_or(0.25).max(0.02);
            for i in 0..5 {
                let f_m = self.hz * ratios[i] * cents((self.r.next() - 0.5) * 1.4);
                self.m_hz[i] = f_m;
                if f_m < sr * 0.45 {
                    let bright = hard.powf(i as f64 * 0.55);
                    self.m_amp[i] = gains[i] * bright * vel;
                    self.ph[i] = if i == 0 { 0.0 } else { self.r.next() * 0.25 };
                } else {
                    self.m_amp[i] = 0.0;
                }
                let t_m = (base_dec / (1.0 + damp * (i * i) as f64 * 2.6)).max(0.025);
                self.m_dec[i] = 10f64.powf(-3.0 / (t_m * sr));
                self.m_rel[i] = 10f64.powf(-3.0 / (rel_s * sr));
            }
            self.strike_lp
                .set_hz((900.0 + hard * 5800.0 + self.hz * 1.5).min(sr * 0.44));
            self.strike_lp.reset();
            self.strike = vel * (0.14 + 0.24 * hard);
            self.strike_d = (-1.0 / ((0.004 + 0.005 * (1.0 - hard)) * sr)).exp();
            self.hp.set_hz(p.hpf.unwrap_or(60.0));
        }
    }

    fn done(&self) -> bool {
        !self.on
    }

    fn run(&mut self, p: &Lab, lfo: f64) -> f64 {
        if self.wait > 0 {
            self.wait -= 1;
            return 0.0;
        }
        let sr = self.sr;
        if p.wave.as_deref() == Some("wt") {
            if self.left > 0 {
                self.left -= 1;
                if self.left == 0 {
                    self.env.off();
                    self.fenv.off();
                }
            }
            let a = self.env.run();
            if self.env.done() {
                self.on = false;
                return 0.0;
            }
            let fe = self.fenv.run();
            self.k = (self.k + 1) & 15;
            if self.k == 1 {
                self.cur += (self.hz - self.cur) * (1.0 - (1.0 - self.glide_k).powf(16.0));
                self.vib_t += 16.0 / sr;
                let vd = p.vib_delay.unwrap_or(0.26);
                let vib = match tru(p.vib) {
                    Some(v) if self.vib_t > vd => {
                        ((self.vib_t - vd) / 0.25).min(1.0)
                            * v
                            * (TAU * p.vib_rate.unwrap_or(5.4) * self.vib_t).sin()
                    }
                    _ => 0.0,
                };
                let det = p.detune.unwrap_or(8.0) * 0.5;
                self.m_hz[0] = self.cur * cents(-det + self.drift[0].run(&mut self.r, 16) + vib);
                self.m_hz[1] = self.cur * cents(det + self.drift[1].run(&mut self.r, 16) + vib);
                let kt = 2f64.powf(((self.midi - 60.0) / 12.0) * p.keytrack.unwrap_or(0.55));
                let lfo_oct = tru(p.lfo_cut).map_or(0.0, |lc| lc * (0.5 + 0.5 * lfo));
                let cut = p.cutoff.unwrap_or(2200.0)
                    * kt
                    * 2f64.powf(p.fenv.unwrap_or(1.1) * fe * (0.5 + 0.5 * self.vel) + lfo_oct);
                self.f.set(cut.min(18000.0), p.res.unwrap_or(0.16), sr);
            }
            let pos = (p.morph.unwrap_or(0.35) + fe * 0.32 + lfo * 0.14).clamp(0.0, 1.0);
            let max_h = ((sr * 0.42) / self.m_hz[0].max(30.0)) as usize;
            self.ph[0] = (self.ph[0] + self.m_hz[0] / sr).fract();
            self.ph[1] = (self.ph[1] + self.m_hz[1] / sr).fract();
            let mut x = wt_sample(self.ph[0], pos, max_h)
                + wt_sample(self.ph[1], (pos + 0.08).min(1.0), max_h);
            if let Some(sub) = tru(p.sub) {
                self.ph[2] = (self.ph[2] + self.m_hz[0] * 0.5 / sr).fract();
                x += sin1(self.ph[2]) * sub * 0.45;
            }
            x = self.hp.hp(x);
            let fmode = if p.slope == Some(12.0) { 2 } else { 0 };
            return self.f.run(x * 0.52, 1.0 + p.drive.unwrap_or(0.35), fmode) * a * self.vel;
        }

        // Struck modal mallet / bell resonator.
        if self.left > 0 {
            self.left -= 1;
            if self.left == 0 {
                self.rel = true;
            }
        }
        let mut s = 0.0;
        let mut max_a = 0.0f64;
        for i in 0..5 {
            let amp = self.m_amp[i];
            if amp > 1e-5 {
                self.ph[i] += self.m_hz[i] / sr;
                if self.ph[i] >= 1.0 {
                    self.ph[i] -= 1.0;
                }
                s += sin1(self.ph[i]) * amp;
                let g = if self.rel {
                    self.m_dec[i] * self.m_rel[i]
                } else {
                    self.m_dec[i]
                };
                self.m_amp[i] = amp * g;
                max_a = max_a.max(self.m_amp[i]);
            }
        }
        if self.strike > 1e-4 {
            let nz = self.strike_lp.lp(self.r.next() * 2.0 - 1.0) * self.strike;
            self.strike *= self.strike_d;
            s += nz;
            max_a = max_a.max(self.strike);
        }
        if max_a < 1.5e-4 {
            self.on = false;
            return 0.0;
        }
        self.hp.hp(s * 0.62)
    }
}

/// Vowel formants (a tenor's first three), for the choir: centre
/// frequencies and relative levels of three band-passes on the summed
/// voices.
fn vowel(name: &str) -> Option<&'static [[f64; 2]; 3]> {
    const A: [[f64; 2]; 3] = [[650.0, 1.0], [1080.0, 0.5], [2650.0, 0.25]];
    const E: [[f64; 2]; 3] = [[400.0, 1.0], [1700.0, 0.4], [2600.0, 0.25]];
    const I: [[f64; 2]; 3] = [[290.0, 1.0], [1870.0, 0.3], [2800.0, 0.25]];
    const O: [[f64; 2]; 3] = [[400.0, 1.0], [800.0, 0.6], [2600.0, 0.15]];
    const U: [[f64; 2]; 3] = [[350.0, 1.0], [600.0, 0.5], [2700.0, 0.1]];
    match name {
        "a" => Some(&A),
        "e" => Some(&E),
        "i" => Some(&I),
        "o" => Some(&O),
        "u" => Some(&U),
        _ => None,
    }
}

/// The voice a [`Poly`] of a kind holds (the JS picks the class by `kind`).
/// The variants differ in size (the Juno's seven oscillators, the string's
/// buffer); voices are allocated once per instrument, so no boxing.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug)]
enum Voice {
    Juno(JunoVoice),
    Mono(MonoVoice),
    Fm(FmVoice),
    Str(StringVoice),
    Bowed(BowedVoice),
    Wind(WindVoice),
    Modal(ModalVoice),
}

impl Voice {
    fn done(&self) -> bool {
        match self {
            Voice::Juno(v) => v.done(),
            Voice::Mono(v) => v.done(),
            Voice::Fm(v) => v.done(),
            Voice::Str(v) => v.done(),
            Voice::Bowed(v) => v.done(),
            Voice::Wind(v) => v.done(),
            Voice::Modal(v) => v.done(),
        }
    }

    fn age(&self) -> u64 {
        match self {
            Voice::Juno(v) => v.age,
            Voice::Mono(v) => v.age,
            Voice::Fm(v) => v.age,
            Voice::Str(v) => v.age,
            Voice::Bowed(v) => v.age,
            Voice::Wind(v) => v.age,
            Voice::Modal(v) => v.age,
        }
    }

    /// The lab keyboard's `noteOff`: a voice holding `midi` ends its note
    /// on the next sample (`if (v.midi === midi && v.left > 1) v.left = 1`).
    fn release(&mut self, midi: f64) {
        let (m, left) = match self {
            Voice::Juno(v) => (v.midi, &mut v.left),
            Voice::Mono(v) => (v.midi, &mut v.left),
            Voice::Fm(v) => (v.midi, &mut v.left),
            Voice::Str(v) => (v.midi, &mut v.left),
            Voice::Bowed(v) => (v.midi, &mut v.left),
            Voice::Wind(v) => (v.midi, &mut v.left),
            Voice::Modal(v) => (v.midi, &mut v.left),
        };
        if m == midi && *left > 1 {
            *left = 1;
        }
    }

    fn set_age(&mut self, t: u64) {
        match self {
            Voice::Juno(v) => v.age = t,
            Voice::Mono(v) => v.age = t,
            Voice::Fm(v) => v.age = t,
            Voice::Str(v) => v.age = t,
            Voice::Bowed(v) => v.age = t,
            Voice::Wind(v) => v.age = t,
            Voice::Modal(v) => v.age = t,
        }
    }

    /// `v.start(p, midi, vel, durS, glideFrom, t, wait)`: each class takes
    /// the arguments it declares.
    #[allow(clippy::too_many_arguments)]
    fn start(
        &mut self,
        p: &Lab,
        midi: f64,
        vel: f64,
        dur_s: f64,
        glide_from: Option<f64>,
        t: u64,
        wait: i64,
    ) {
        match self {
            Voice::Juno(v) => v.start(p, midi, vel, dur_s, glide_from, t, wait),
            Voice::Mono(v) => v.start(p, midi, vel, dur_s, glide_from),
            Voice::Fm(v) => v.start(p, midi, vel, dur_s, glide_from, wait),
            Voice::Str(v) => v.start(p, midi, vel, dur_s, glide_from, t, wait),
            Voice::Bowed(v) => v.start(p, midi, vel, dur_s, glide_from, t, wait),
            Voice::Wind(v) => v.start(p, midi, vel, dur_s, glide_from, t, wait),
            Voice::Modal(v) => v.start(p, midi, vel, dur_s, glide_from, t, wait),
        }
    }
}

/// The poly kinds; a `kind` that is none of these gets Juno voices, as in
/// the JS.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Juno,
    Mono,
    Fm,
    Str,
    Bowed,
    Wind,
    Modal,
}

/// A polyphonic instrument around any of the poly voices, with an LFO, the
/// chorus and voice stealing. (The JS's unused `this.out` is not kept.)
#[derive(Clone, Debug)]
pub struct Poly {
    p: Lab,
    kind: Kind,
    voices: Vec<Voice>,
    ch: Chorus,
    lfo_ph: f64,
    vib_ph: f64,
    t: u64,
    formant: [Svf; 3],
    /// The string's amp: a pedal wah and the tremolo.
    wah_f: Svf,
    wah_ph: f64,
    trem_ph: f64,
    sr: f64,
}

impl Poly {
    /// The JS defaults are `seed = 1, nVoices = 8`; the mono kind has one
    /// voice whatever `n_voices`.
    pub fn new(kind: &str, patch: Lab, seed: u32, n_voices: usize, sr: f64) -> Poly {
        let k = match kind {
            "fm" => Kind::Fm,
            "mono" => Kind::Mono,
            "string" => Kind::Str,
            "bowed" => Kind::Bowed,
            "wind" => Kind::Wind,
            "modal" => Kind::Modal,
            _ => Kind::Juno,
        };
        let n = if k == Kind::Mono {
            1
        } else if k == Kind::Str {
            if truthy(patch.hammer) || truthy(patch.jack) {
                n_voices.max(24)
            } else {
                n_voices.max(12)
            }
        } else if k == Kind::Bowed && patch.strings.unwrap_or(1.0) >= 2.0 {
            n_voices.max(18)
        } else if k == Kind::Modal {
            n_voices.max(12)
        } else {
            n_voices
        };
        let voices = (0..n)
            .map(|i| {
                let s = to_u32(seed as f64 * 101.0 + i as f64 * 7919.0);
                match k {
                    Kind::Fm => Voice::Fm(FmVoice::new(s, sr)),
                    Kind::Mono => Voice::Mono(MonoVoice::new(s, sr)),
                    Kind::Str => Voice::Str(StringVoice::new(s, sr)),
                    Kind::Bowed => Voice::Bowed(BowedVoice::new(s, sr)),
                    Kind::Wind => Voice::Wind(WindVoice::new(s, sr)),
                    Kind::Modal => Voice::Modal(ModalVoice::new(s, sr)),
                    Kind::Juno => Voice::Juno(JunoVoice::new(s, sr)),
                }
            })
            .collect();
        let mut ch = Chorus::new(sr);
        ch.set(patch.chorus.unwrap_or(0.0));
        ch.model(patch.chorus_ms, patch.chorus_lp);
        ch.set_hp(patch.chorus_hp);
        Poly {
            p: patch,
            kind: k,
            voices,
            ch,
            lfo_ph: 0.0,
            vib_ph: 0.0,
            t: 0,
            formant: [Svf::new(); 3],
            wah_f: Svf::new(),
            wah_ph: 0.0,
            trem_ph: 0.0,
            sr,
        }
    }

    pub fn set_patch(&mut self, p: Lab) {
        self.ch.set(p.chorus.unwrap_or(0.0));
        self.ch.model(p.chorus_ms, p.chorus_lp);
        self.ch.set_hp(p.chorus_hp);
        self.p = p;
    }

    /// The guitar amp: drive (a soft clip), a wah pedal rocked by its own
    /// slow LFO (`wahRate` Hz, a sweep over `wah` octaves from `wahHz`),
    /// then the amp's tremolo (depth `trem`, `tremRate` Hz).
    fn amp(&mut self, mut x: f64) -> f64 {
        let sr = self.sr;
        let p = &self.p;
        if let Some(drive) = tru(p.drive) {
            x = tanh(x * (1.0 + drive)) / (1.0 + drive * 0.35);
        }
        if let Some(wah) = tru(p.wah) {
            self.wah_ph += p.wah_rate.unwrap_or(1.5) / sr;
            if self.wah_ph > 1.0 {
                self.wah_ph -= 1.0;
            }
            if (self.t & 15) == 0 || self.wah_f.hz < 0.0 {
                self.wah_f.set(
                    p.wah_hz.unwrap_or(450.0)
                        * 2f64.powf(wah * (0.5 - 0.5 * (TAU * self.wah_ph).cos())),
                    p.wah_q.unwrap_or(4.0),
                    sr,
                );
            }
            self.wah_f.run(x);
            x = x * 0.3 + self.wah_f.bp * 0.9;
        }
        if let Some(trem) = tru(p.trem) {
            self.trem_ph += p.trem_rate.unwrap_or(5.5) / sr;
            if self.trem_ph > 1.0 {
                self.trem_ph -= 1.0;
            }
            x *= 1.0 - trem * (0.5 - 0.5 * (TAU * self.trem_ph).cos());
        }
        x
    }

    /// The vowel bank: the LFO drifts the formants a little, as a mouth
    /// does.
    fn vowel(&mut self, x: f64, lfo: f64) -> f64 {
        let sr = self.sr;
        let Some(v) = self.p.vowel.as_deref().and_then(vowel) else {
            return x;
        };
        let mut y = 0.0;
        for i in 0..3 {
            let f = &mut self.formant[i];
            if (self.t & 7) == i as u64 || f.hz < 0.0 {
                f.set(
                    v[i][0] * (1.0 + lfo * 0.04),
                    self.p.vowel_q.unwrap_or(9.0),
                    sr,
                );
            }
            f.run(x);
            y += f.bp * v[i][1];
        }
        let mix = self.p.vowel_mix.unwrap_or(0.8);
        x * (1.0 - mix) + y * mix * 2.2
    }

    pub fn trigger(&mut self, midis: &[f64], vel: f64, dur_s: f64, opt: &TriggerOpt) {
        self.t += 1;
        if self.kind == Kind::Mono {
            let Some(&m) = midis.last() else { return };
            self.voices[0].start(&self.p, m, vel, dur_s, opt.glide_from, 0, 0);
            return;
        }
        // A course of `strings` per note a few cents apart (`spread`, in
        // all): the mandolin's pairs, the piano's trichord, chamber string desks.
        let n_s = if matches!(self.kind, Kind::Str | Kind::Bowed) {
            to_i32(self.p.strings.unwrap_or(0.0)).max(1) as usize
        } else {
            1
        };
        let gain = 1.0 / ((midis.len() * n_s) as f64).sqrt();
        // A strummed or finger-rolled chord: each note a little after the one
        // below it (`p.strum` seconds per voice).
        let strum = if matches!(self.kind, Kind::Str | Kind::Juno | Kind::Fm | Kind::Modal) {
            js_round(self.p.strum.unwrap_or(0.0) * self.sr) as i64
        } else {
            0
        };
        let upstroke = self.kind == Kind::Str
            && strum > 0
            && midis.len() >= 3
            && self.t > 1
            && (self.t.is_multiple_of(2) && vel < 0.80);
        for (i, &m0) in midis.iter().enumerate() {
            let order_i = if upstroke { midis.len() - 1 - i } else { i };
            let h_u32 = to_u32((self.t as f64) * 131.0 + (i as f64) * 977.0);
            let h_norm = (h_u32 & 0xffff) as f64 / 65535.0 - 0.5;
            let finger = if strum > 0 && midis.len() > 1 {
                let base_w = if order_i == 0 {
                    1.08
                } else if i + 1 == midis.len() {
                    1.03
                } else if order_i + 1 == midis.len() && upstroke {
                    0.82
                } else {
                    0.93
                };
                if self.kind == Kind::Str {
                    (base_w + h_norm * 0.10).clamp(0.75, 1.15)
                } else if i == 0 {
                    1.05
                } else if i + 1 == midis.len() {
                    1.00
                } else {
                    0.95
                }
            } else {
                1.0
            };
            let wait_s = if order_i == 0 || strum <= 0 {
                0
            } else if self.kind == Kind::Str {
                let curve = (order_i as f64).powf(0.90);
                let jitter = if order_i == 1 {
                    h_norm.max(0.0) * 0.14
                } else {
                    h_norm * 0.16
                };
                ((strum as f64 * (curve + jitter)).round() as i64).max(strum)
            } else {
                strum * order_i as i64
            };
            for j in 0..n_s {
                let m = if n_s > 1 {
                    m0 + (j as f64 / (n_s - 1) as f64 - 0.5) * self.p.spread.unwrap_or(6.0) / 100.0
                } else {
                    m0
                };
                // A free voice, else the oldest (the first of the oldest).
                let vi = match self.voices.iter().position(|x| x.done()) {
                    Some(vi) => vi,
                    None => {
                        let mut best = 0;
                        for j in 1..self.voices.len() {
                            if self.voices[best].age() > self.voices[j].age() {
                                best = j;
                            }
                        }
                        best
                    }
                };
                let v = &mut self.voices[vi];
                let course_wait = if j > 0 {
                    let dt = if self.kind == Kind::Bowed {
                        0.0045
                    } else {
                        0.0018
                    };
                    (dt * self.sr * j as f64) as i64
                } else {
                    0
                };
                v.start(
                    &self.p,
                    m,
                    vel * gain * finger,
                    dur_s,
                    opt.glide_from,
                    self.t,
                    wait_s + course_wait,
                );
                v.set_age(self.t);
            }
        }
    }

    pub fn active(&self) -> bool {
        self.voices.iter().any(|v| !v.done())
    }

    /// Adds into `out`.
    pub fn run(&mut self, out: &mut [f64; 2]) {
        let sr = self.sr;
        self.lfo_ph += self.p.lfo_rate.unwrap_or(0.6) / sr;
        if self.lfo_ph > 1.0 {
            self.lfo_ph -= 1.0;
        }
        let lfo = if self.lfo_ph < 0.5 {
            self.lfo_ph * 4.0 - 1.0
        } else {
            3.0 - self.lfo_ph * 4.0
        };
        let mut x = 0.0;
        match self.kind {
            Kind::Juno => {
                self.vib_ph += self.p.vib_rate.unwrap_or(5.5) / sr;
                if self.vib_ph > 1.0 {
                    self.vib_ph -= 1.0;
                }
                let vib = match tru(self.p.vib) {
                    Some(v) => v * (TAU * self.vib_ph).sin(),
                    None => 0.0,
                };
                for v in &mut self.voices {
                    if let Voice::Juno(j) = v
                        && !j.done()
                    {
                        x += j.run(&self.p, lfo, vib);
                    }
                }
                if self.p.vowel.as_deref().is_some_and(|s| !s.is_empty()) {
                    self.t += 1;
                    x = self.vowel(x, lfo);
                }
            }
            Kind::Str => {
                for v in &mut self.voices {
                    if let Voice::Str(s) = v
                        && !s.done()
                    {
                        x += s.run(&self.p);
                    }
                }
                self.t += 1;
                x = self.amp(x);
            }
            Kind::Bowed => {
                for v in &mut self.voices {
                    if let Voice::Bowed(b) = v
                        && !b.done()
                    {
                        x += b.run(&self.p);
                    }
                }
                self.t += 1;
            }
            Kind::Wind => {
                for v in &mut self.voices {
                    if let Voice::Wind(w) = v
                        && !w.done()
                    {
                        x += w.run(&self.p);
                    }
                }
                self.t += 1;
            }
            Kind::Modal => {
                for v in &mut self.voices {
                    if let Voice::Modal(m) = v
                        && !m.done()
                    {
                        x += m.run(&self.p, lfo);
                    }
                }
                self.t += 1;
                x = self.amp(x);
            }
            Kind::Mono | Kind::Fm => {
                for v in &mut self.voices {
                    match v {
                        Voice::Mono(m) if !m.done() => x += m.run(&self.p, lfo),
                        Voice::Fm(f) if !f.done() => x += f.run(&self.p),
                        _ => {}
                    }
                }
            }
        }
        self.ch.run(x * self.p.gain.unwrap_or(0.2), out, 1.0);
    }
}

// ── Drums ────────────────────────────────────────────────────────
/// 808 metallic oscillator frequencies (six squares), shared by hats,
/// cymbal and (two of them) the cowbell.
const METAL: [f64; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];
const COWBELL: [f64; 2] = [540.0, 800.0];

/// A kit voice's type (`k.t`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitType {
    Kick808,
    Kick909,
    Tom,
    Boom,
    Snare808,
    Snare909,
    Clap,
    Metal,
    Cymbal,
    Cowbell,
    Rim,
    Shaker,
    Snap,
    Swell,
    Conga,
    Guiro,
    Brush,
}

impl HitType {
    /// The JS name.
    pub fn name(self) -> &'static str {
        match self {
            HitType::Kick808 => "kick808",
            HitType::Kick909 => "kick909",
            HitType::Tom => "tom",
            HitType::Boom => "boom",
            HitType::Snare808 => "snare808",
            HitType::Snare909 => "snare909",
            HitType::Clap => "clap",
            HitType::Metal => "metal",
            HitType::Cymbal => "cymbal",
            HitType::Cowbell => "cowbell",
            HitType::Rim => "rim",
            HitType::Shaker => "shaker",
            HitType::Snap => "snap",
            HitType::Swell => "swell",
            HitType::Conga => "conga",
            HitType::Guiro => "guiro",
            HitType::Brush => "brush",
        }
    }

    pub fn from_name(s: &str) -> Option<HitType> {
        Some(match s {
            "kick808" => HitType::Kick808,
            "kick909" => HitType::Kick909,
            "tom" => HitType::Tom,
            "boom" => HitType::Boom,
            "snare808" => HitType::Snare808,
            "snare909" => HitType::Snare909,
            "clap" => HitType::Clap,
            "metal" => HitType::Metal,
            "cymbal" => HitType::Cymbal,
            "cowbell" => HitType::Cowbell,
            "rim" => HitType::Rim,
            "shaker" => HitType::Shaker,
            "snap" => HitType::Snap,
            "swell" => HitType::Swell,
            "conga" => HitType::Conga,
            "guiro" => HitType::Guiro,
            "brush" => HitType::Brush,
            _ => return None,
        })
    }
}

/// Declares `KitVoice`'s numeric fields with their JS names, and `get` /
/// `set` / `to_val` over them.
macro_rules! kit_nums {
    ($( $field:ident : $js:literal ),* $(,)?) => {
        /// A kit voice (`KITS[kit][lane]`): its type and the parameters
        /// the hit reads; `None` is a missing key. `rev` is not in the
        /// table: the engine fills it in from the track's kit tweaks.
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct KitVoice {
            pub t: HitType,
            $( pub $field: Option<f64>, )*
            pub rev: Option<f64>,
        }

        impl KitVoice {
            /// Every parameter missing (the generated table spreads over it).
            pub const NONE: KitVoice = KitVoice {
                t: HitType::Kick808,
                $( $field: None, )*
                rev: None,
            };

            /// A numeric parameter by its JS name.
            pub fn get(&self, name: &str) -> Option<f64> {
                match name {
                    $( $js => self.$field, )*
                    _ => None,
                }
            }

            /// Sets a numeric parameter by its JS name.
            pub fn set(&mut self, name: &str, v: f64) {
                match name {
                    $( $js => self.$field = Some(v), )*
                    _ => {}
                }
            }

            /// The lab's object, for the canonical JSON (`rev` omitted: it
            /// is not in the table).
            pub fn to_val(&self) -> Val {
                let mut pairs: Vec<(&str, Option<Val>)> = vec![("t", Val::str(self.t.name()))];
                $( pairs.push(($js, Val::onum(self.$field))); )*
                Val::obj(pairs)
            }
        }
    };
}

kit_nums! {
    tune: "tune", pitch: "pitch", pt: "pt", decay: "decay", click: "click",
    click_hz: "clickHz", drive: "drive", lvl: "lvl", tone: "tone", snappy: "snappy",
    nhp: "nhp", nlp: "nlp", bp: "bp", tail: "tail", bursts: "bursts", spacing: "spacing",
    q: "q", hp: "hp", noise: "noise", bp2: "bp2", decay2: "decay2", f1: "f1", f2: "f2",
    attack: "attack", pan: "pan", gate: "gate", len: "len", rate0: "rate0", rate1: "rate1",
    slap: "slap", bits: "bits", clock: "clock", dac_lp: "dacLp",
}

/// The tweak keys that replace the base value instead of scaling it.
const ABSOLUTE: &[&str] = &["gate"];

/// `kitVoice(kitName, lane, sample)`: the kit's voice for a lane, tweaked
/// by the game's sample name (`SAMPLE_TWEAK`): a tweak multiplies the base
/// value (1 for `lvl`, 0 for anything else when the base lacks the key);
/// `gate` is absolute. An unknown sample gives the base.
pub fn kit_voice(kit_name: &str, lane: &str, sample: Option<&str>) -> Option<KitVoice> {
    let base = crate::kits::kit(kit_name)?
        .iter()
        .find(|(l, _)| *l == lane)
        .map(|(_, v)| *v)?;
    let Some(tw) = sample.and_then(crate::kits::sample_tweak) else {
        return Some(base);
    };
    let mut out = base;
    for &(k, v) in tw {
        if ABSOLUTE.contains(&k) {
            out.set(k, v);
        } else {
            let cur = out.get(k).unwrap_or(if k == "lvl" { 1.0 } else { 0.0 });
            out.set(k, cur * v);
        }
    }
    Some(out)
}

/// One drum hit. The JS class holds the fields its type needs; here every
/// part is present and only the type's are set up and run.
#[derive(Clone, Debug)]
pub struct Hit {
    pub lane: String,
    /// The JS `type`.
    pub ty: HitType,
    pub k: KitVoice,
    pub vel: f64,
    /// Samples run.
    pub t: u64,
    pub done: bool,
    pub rate: f64,
    pub amp: Decay,
    pub pan: f64,
    sine: Sine,
    click: Svf,
    nz: Decay,
    s1: Sine,
    s2: Sine,
    ndec: Decay,
    nlp: Svf,
    nhp: Svf,
    bp: Svf,
    tail: Decay,
    ph: [f64; 6],
    hp: Svf,
    lo: Svf,
    amp2: Decay,
    att: f64,
    a: Svf,
    b: Svf,
    len: f64,
    nbp: Svf,
    /// The güiro's scalar `this.ph`.
    ph1: f64,
    ex: i64,
    /// The sample stage's low-pass after the VCA (`bits`).
    dac: Svf,
    sr: f64,
}

impl Hit {
    /// The JS defaults are `rate = 1, durS = 0`. Draws from `r` for the
    /// metallic voices' six phases.
    fn new(
        ty: HitType,
        k: KitVoice,
        vel: f64,
        r: &mut Rng,
        rate: f64,
        dur_s: usize,
        sr: f64,
    ) -> Hit {
        let mut h = Hit {
            lane: String::new(),
            ty,
            k,
            vel,
            t: 0,
            done: false,
            rate,
            amp: Decay::new(k.decay.unwrap_or(0.3), sr),
            pan: k.pan.unwrap_or(0.0),
            sine: Sine::new(0.0),
            click: Svf::new(),
            nz: Decay::new(0.004, sr),
            s1: Sine::new(0.0),
            s2: Sine::new(0.0),
            ndec: Decay::new(0.15, sr),
            nlp: Svf::new(),
            nhp: Svf::new(),
            bp: Svf::new(),
            tail: Decay::new(0.2, sr),
            ph: [0.0; 6],
            hp: Svf::new(),
            lo: Svf::new(),
            amp2: Decay::new(0.15, sr),
            att: 0.0,
            a: Svf::new(),
            b: Svf::new(),
            len: 0.0,
            nbp: Svf::new(),
            ph1: 0.0,
            ex: 0,
            dac: Svf::new(),
            sr,
        };
        h.amp.hit(1.0);
        match ty {
            HitType::Kick808 | HitType::Kick909 | HitType::Tom | HitType::Boom => {
                h.sine = Sine::new(0.25);
                h.click = Svf::with(k.click_hz.unwrap_or(3000.0), 0.7, sr);
                h.nz = Decay::new(0.004, sr);
                h.nz.hit(1.0);
            }
            HitType::Snare808 | HitType::Snare909 => {
                h.s1 = Sine::new(0.25);
                h.s2 = Sine::new(0.1);
                h.ndec = Decay::new(k.snappy.unwrap_or(0.15), sr);
                h.ndec.hit(1.0);
                h.nlp = Svf::with(k.nlp.unwrap_or(7000.0), 0.6, sr);
                h.nhp = Svf::with(k.nhp.unwrap_or(1200.0), 0.6, sr);
            }
            HitType::Clap => {
                h.bp = Svf::with(k.bp.unwrap_or(1100.0), 1.6, sr);
                h.tail = Decay::new(k.tail.unwrap_or(0.2), sr);
            }
            HitType::Metal | HitType::Cymbal | HitType::Cowbell => {
                for p in &mut h.ph {
                    *p = r.next();
                }
                h.bp = Svf::with(k.bp.unwrap_or(10000.0), k.q.unwrap_or(0.9), sr);
                h.hp = Svf::with(k.hp.unwrap_or(7000.0), 0.7, sr);
                if ty == HitType::Cymbal {
                    h.lo = Svf::with(k.bp2.unwrap_or(4000.0), 1.2, sr);
                    h.amp2 = Decay::new(k.decay2.unwrap_or(0.15), sr);
                    h.amp2.hit(1.0);
                }
                if truthy(k.attack) {
                    h.att = 0.0;
                }
                if truthy(k.bits) {
                    let hz = k
                        .dac_lp
                        .unwrap_or(12000.0)
                        .min(k.clock.unwrap_or(30000.0) * rate * 0.5);
                    h.dac = Svf::with(hz.min(sr * 0.45), 0.7, sr);
                }
            }
            HitType::Rim => {
                h.a = Svf::with(k.f1.unwrap_or(455.0), 12.0, sr);
                h.b = Svf::with(k.f2.unwrap_or(1667.0), 14.0, sr);
                h.hp = Svf::with(300.0, 0.7, sr);
            }
            HitType::Shaker | HitType::Snap => {
                h.bp = Svf::with(k.bp.unwrap_or(6000.0), k.q.unwrap_or(1.4), sr);
                h.att = 0.0;
            }
            HitType::Swell => {
                h.len = (dur_s as f64).max(1.0);
                h.bp = Svf::with(8000.0, 0.8, sr);
                h.hp = Svf::with(2500.0, 0.7, sr);
            }
            HitType::Conga => {
                // The head's tone and a second partial, the open tone
                // ringing; a slap is a bright burst that chokes the tone
                // (k.slap).
                let slap = truthy(k.slap);
                h.s1 = Sine::new(0.25);
                h.s2 = Sine::new(0.1);
                h.nz = Decay::new(if slap { 0.02 } else { 0.004 }, sr);
                h.nz.hit(1.0);
                h.nbp = Svf::with(if slap { 2200.0 } else { 900.0 }, 1.2, sr);
            }
            HitType::Guiro => {
                // Scraped ridges: band-passed noise, a rasp per ridge as the
                // stick passes it, the stroke speeding up over its length.
                h.len = js_round(k.len.unwrap_or(0.15) * sr).max(1.0);
                h.bp = Svf::with(k.bp.unwrap_or(3000.0), k.q.unwrap_or(1.5), sr);
                h.ph1 = 0.0;
            }
            HitType::Brush => {
                // The brushes' swish on a snare head: band-passed noise
                // swelling over the stroke and dying with it.
                h.len = js_round(k.len.unwrap_or(0.1) * sr).max(1.0);
                h.bp = Svf::with(k.bp.unwrap_or(3500.0), k.q.unwrap_or(0.7), sr);
            }
        }
        h.ex = match tru(k.gate) {
            Some(g) => to_i32(g * sr) as i64,
            None => 0,
        };
        h
    }

    /// One sample; draws the hit's noise from `r`.
    fn run(&mut self, r: &mut Rng) -> f64 {
        let k = self.k;
        let sr = self.sr;
        let t = self.t as f64 / sr;
        self.t += 1;
        let noise = r.next() * 2.0 - 1.0;
        let mut y;
        match self.ty {
            HitType::Kick808 | HitType::Kick909 | HitType::Tom | HitType::Boom => {
                // A pitch that starts high and falls quickly onto the tuned
                // note.
                let f0 = k.tune.unwrap_or(50.0) * self.rate;
                let sweep = k.pitch.unwrap_or(2.0);
                let hz = f0 * (1.0 + (sweep - 1.0) * (-t / k.pt.unwrap_or(0.012)).exp());
                let mut s = self.sine.run(hz, sr);
                if self.ty == HitType::Kick909 {
                    s = tanh(s * 1.8) / 0.95; // the 909's shaped triangle
                }
                y = s * self.amp.run();
                // Click: a short filtered noise burst (909) or a tiny pulse
                // (808).
                let c = self.nz.run();
                if let Some(click) = tru(k.click) {
                    self.click.run(noise);
                    y += self.click.bp * c * click * 3.0;
                }
                if let Some(nz) = tru(k.noise) {
                    y += noise * nz * self.amp.v;
                }
                y = tanh(y * k.drive.unwrap_or(1.0)) / k.drive.unwrap_or(1.0).min(1.5);
            }
            HitType::Snare808 | HitType::Snare909 => {
                let f = k.tune.unwrap_or(180.0) * self.rate;
                let bend = if self.ty == HitType::Snare909 {
                    1.0 + 0.5 * (-t / 0.01).exp()
                } else {
                    1.0
                };
                let tone =
                    self.s1.run(f * bend, sr) * 0.65 + self.s2.run(f * 1.85 * bend, sr) * 0.35;
                let mut nenv = self.ndec.run();
                if self.ex != 0 {
                    nenv = if (self.t as i64) < self.ex {
                        nenv.max(0.35)
                    } else {
                        nenv * (-(self.t as f64 - self.ex as f64) / (0.004 * sr)).exp()
                    };
                }
                self.nhp.run(self.nlp.run(noise));
                let tn = k.tone.unwrap_or(0.5);
                y = tone * self.amp.run() * (1.0 - tn) + self.nhp.hp * nenv * tn * 2.2;
            }
            HitType::Clap => {
                // Three or four quick bursts, then the diffuse tail.
                let sp = k.spacing.unwrap_or(0.011);
                let nb = k.bursts.unwrap_or(3.0);
                let e = if t < sp * nb {
                    let u = (t % sp) / sp;
                    (-u * 6.0).exp()
                } else {
                    self.tail.run() * 0.8
                };
                if t < sp * nb {
                    self.tail.hit(1.0);
                }
                y = self.bp.run(noise) * e * 2.2;
                self.amp.v = e;
            }
            HitType::Metal | HitType::Cymbal | HitType::Cowbell => {
                let tune = k.tune.unwrap_or(1.0) * self.rate;
                let mut s = 0.0;
                let freqs: &[f64] = if self.ty == HitType::Cowbell {
                    &COWBELL
                } else {
                    &METAL
                };
                for i in 0..freqs.len() {
                    self.ph[i] += (freqs[i] * tune) / sr;
                    if self.ph[i] > 1.0 {
                        self.ph[i] -= 1.0;
                    }
                    s += if self.ph[i] < 0.5 { 1.0 } else { -1.0 };
                }
                s /= freqs.len() as f64;
                if let Some(nz) = tru(k.noise) {
                    s = s * (1.0 - nz) + noise * nz;
                }
                let mut e = self.amp.run();
                if let Some(att) = tru(k.attack) {
                    self.att = (self.att + 1.0 / (att * sr)).min(1.0);
                    e *= self.att;
                }
                self.bp.run(s);
                if let Some(bits) = tru(k.bits) {
                    // A sampled cymbal (the 909's, the 707's): the source
                    // stands for the recording, stored at `bits`; the VCA
                    // comes after the DAC, then a low-pass, which the
                    // playback `clock` (Hz) also bounds (sound-design.md
                    // §1.2). The quantising runs at the output rate: a
                    // 30 kHz hold inside 48 kHz would fold its images down
                    // to a few kHz, which the machine's analogue output
                    // never did.
                    self.hp.run(self.bp.bp);
                    // The recording filled the converter's range: about 3×
                    // the synthesised level.
                    let steps = 2f64.powf(bits - 1.0);
                    let q = |x: f64| ((x * 3.0).clamp(-1.0, 1.0) * steps).round() / steps / 3.0;
                    y = q(self.hp.hp * 2.5) * e;
                    if self.ty == HitType::Cymbal {
                        y += q(self.lo.run(s) * 0.6) * self.amp2.run();
                    }
                    y = self.dac.run(y);
                } else if self.ty == HitType::Cowbell {
                    y = self.bp.bp * e * 3.0;
                } else {
                    self.hp.run(self.bp.bp);
                    y = self.hp.hp * e * 2.5;
                    if self.ty == HitType::Cymbal {
                        y += self.lo.run(s) * self.amp2.run() * 0.6;
                    }
                }
            }
            HitType::Rim => {
                let ex = if self.t < 8 { 1.0 } else { 0.0 };
                self.a.run(ex);
                self.b.run(ex);
                self.hp.run(self.a.bp + self.b.bp);
                y = self.hp.hp * 4.0 * self.amp.run();
            }
            HitType::Shaker | HitType::Snap => {
                self.att = (self.att + 1.0 / (k.attack.unwrap_or(0.008) * sr)).min(1.0);
                self.bp.run(noise);
                y = (if self.ty == HitType::Snap {
                    self.bp.hp
                } else {
                    self.bp.bp
                }) * self.amp.run()
                    * self.att
                    * 1.6;
            }
            HitType::Swell => {
                // A reverse cymbal: noise that swells over its length, then
                // stops dead.
                let u = self.t as f64 / self.len;
                if u >= 1.0 {
                    self.done = true;
                    return 0.0;
                }
                self.bp.run(noise);
                self.hp.run(self.bp.bp + noise * 0.3);
                y = self.hp.hp * u * u * u * 1.4;
                self.amp.v = 1.0;
            }
            HitType::Conga => {
                let f0 = k.tune.unwrap_or(190.0) * self.rate;
                let hz = f0 * (1.0 + 0.35 * (-t / 0.008).exp());
                let tone = self.s1.run(hz, sr) * 0.8
                    + self.s2.run(hz * 1.51, sr) * 0.35 * (-t / 0.06).exp();
                self.nbp.run(noise);
                y = tone * self.amp.run()
                    + self.nbp.bp * self.nz.run() * (if truthy(k.slap) { 2.5 } else { 0.6 });
                y = tanh(y * 1.3) / 1.3;
            }
            HitType::Guiro => {
                let u = self.t as f64 / self.len;
                if u >= 1.0 {
                    self.done = true;
                    return 0.0;
                }
                let r0 = k.rate0.unwrap_or(70.0);
                self.ph1 += (r0 * (k.rate1.unwrap_or(160.0) / r0).powf(u)) / sr;
                if self.ph1 >= 1.0 {
                    self.ph1 -= 1.0;
                }
                let ridge = (1.0 - self.ph1) * (1.0 - self.ph1) * (1.0 - self.ph1);
                self.bp.run(noise);
                let env = (self.t as f64 / (0.003 * sr)).min(1.0)
                    * (if u > 0.85 { (1.0 - u) / 0.15 } else { 1.0 });
                y = self.bp.bp * ridge * env * 2.4;
                self.amp.v = 1.0;
            }
            HitType::Brush => {
                let u = self.t as f64 / self.len;
                if u >= 1.0 {
                    self.done = true;
                    return 0.0;
                }
                let env = if u < 0.6 {
                    (u / 0.6) * (u / 0.6)
                } else {
                    (1.0 - u) / 0.4
                };
                self.bp.run(noise);
                y = self.bp.bp * env * 2.6;
                self.amp.v = 1.0;
            }
        }
        if self.amp.v < 1e-4 && self.t > 64 {
            self.done = true;
        }
        y * self.vel * k.lvl.unwrap_or(1.0)
    }
}

/// A drum machine: any number of overlapping hits; the open hat is choked
/// by the closed one, as on both machines.
#[derive(Clone, Debug)]
pub struct Drums {
    r: Rng,
    hits: Vec<Hit>,
    sr: f64,
}

impl Drums {
    /// The JS default is `seed = 3`.
    pub fn new(seed: u32, sr: f64) -> Drums {
        Drums {
            r: Rng::new(seed),
            hits: Vec::new(),
            sr,
        }
    }

    /// Starts a hit (the JS defaults are `rate = 1, durS = 0`) and returns
    /// its index in [`Drums::hits`]. The JS returns nothing for a missing
    /// voice; the caller resolves the `Option` here.
    pub fn hit(&mut self, lane: &str, k: &KitVoice, vel: f64, rate: f64, dur_s: usize) -> usize {
        if lane == "hat" {
            for h in &mut self.hits {
                if h.lane == "ohat" {
                    h.amp.k = (-1.0 / (0.01 * self.sr / 4.6)).exp();
                }
            }
        }
        let mut h = Hit::new(k.t, *k, vel, &mut self.r, rate, dur_s, self.sr);
        h.lane = lane.to_owned();
        self.hits.push(h);
        self.hits.len() - 1
    }

    /// The live and finished hits, in trigger order (until pruned).
    pub fn hits(&self) -> &[Hit] {
        &self.hits
    }

    /// Runs every live hit; `each(hit, y)` lets the engine route lanes.
    pub fn run(&mut self, mut each: impl FnMut(&Hit, f64)) {
        let mut alive = 0usize;
        for i in 0..self.hits.len() {
            if self.hits[i].done {
                continue;
            }
            let y = self.hits[i].run(&mut self.r);
            each(&self.hits[i], y);
            alive += 1;
        }
        if self.hits.len() > 32 && (alive as f64) < self.hits.len() as f64 / 2.0 {
            self.hits.retain(|h| !h.done);
        }
    }
}

// ── Instruments ──────────────────────────────────────────────────
/// A lab instrument: `makeInstrument(lab, seed)`.
#[derive(Clone, Debug)]
pub enum Instrument {
    Tb303(Tb303),
    Poly(Poly),
}

/// Builds the instrument for a lab patch.
pub fn make_instrument(lab: Lab, seed: u32, sr: f64) -> Instrument {
    if lab.kind == "tb303" {
        Instrument::Tb303(Tb303::new(lab, seed, sr))
    } else {
        let kind = lab.kind.clone();
        Instrument::Poly(Poly::new(&kind, lab, seed, 8, sr))
    }
}

impl Instrument {
    /// `dur_s` is the note's length in samples (the engine passes
    /// `Math.round(e.dur * SR)`; it is `| 0`'d here).
    pub fn trigger(&mut self, midis: &[f64], vel: f64, dur_s: f64, opt: &TriggerOpt) {
        match self {
            Instrument::Tb303(i) => i.trigger(midis, vel, dur_s, opt),
            Instrument::Poly(i) => i.trigger(midis, vel, dur_s, opt),
        }
    }

    /// Adds into `out`.
    pub fn run(&mut self, out: &mut [f64; 2]) {
        match self {
            Instrument::Tb303(i) => i.run(out),
            Instrument::Poly(i) => i.run(out),
        }
    }

    pub fn active(&self) -> bool {
        match self {
            Instrument::Tb303(i) => i.active(),
            Instrument::Poly(i) => i.active(),
        }
    }

    /// Ends a held note early (the lab keyboard's key up): a poly's voices
    /// on `midi`, or the 303's note whatever its pitch.
    pub fn release(&mut self, midi: f64) {
        match self {
            Instrument::Tb303(i) => {
                if i.left > 1 {
                    i.left = 1;
                }
            }
            Instrument::Poly(i) => {
                for v in &mut i.voices {
                    v.release(midi);
                }
            }
        }
    }

    /// The patch the instrument reads live.
    pub fn lab(&self) -> &Lab {
        match self {
            Instrument::Tb303(i) => &i.p,
            Instrument::Poly(i) => &i.p,
        }
    }

    /// Section automation's `lab[param] = v` goes through here.
    pub fn lab_mut(&mut self) -> &mut Lab {
        match self {
            Instrument::Tb303(i) => &mut i.p,
            Instrument::Poly(i) => &mut i.p,
        }
    }

    /// `setPatch`: replaces the patch (and re-applies the chorus mode on a
    /// `Poly`).
    pub fn set_patch(&mut self, lab: Lab) {
        match self {
            Instrument::Tb303(i) => i.p = lab,
            Instrument::Poly(i) => i.set_patch(lab),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::patches::bpatch;

    #[test]
    fn string_voice_thump_zeroes_below_threshold() {
        let p = bpatch("feltPiano").expect("feltPiano");
        let sr = 48000.0;
        let mut v = StringVoice::new(7, sr);
        v.start(&p, 60.0, 0.9, 2.0 * sr, None, 0, 0);
        assert!(v.thump > 0.1, "initial hammer thump should be set");
        for _ in 0..(sr as usize) {
            v.run(&p);
        }
        assert!(v.on, "feltPiano should still be ringing at 1.0 s");
        assert_eq!(
            v.thump, 0.0,
            "thump must decay to 0.0 instead of freezing at ~1e-4 (got {:e})",
            v.thump
        );
    }
}
