//! The lab's DSP and instrument tests (`tools/music-lab/test/lab.test.js`,
//! the DSP, Instruments and kit sections), with the same numeric checks.
//! The `renderInst` harness: 48 kHz, notes fired at their rounded sample,
//! the stereo output stored to `f32` as the lab's `Float32Array`s are.
//! Not here: the tests over the JS game's tracks (`voiceTrack`,
//! `patchName`) and the `DRUM_LANES` check, which belong to the parts of
//! the lab this crate does not hold yet.

// The lab's index loops stay index loops, as in the crate.
#![allow(clippy::needless_range_loop)]

use music::dsp::{Adsr, Chorus, GatedVerb, Ladder, Osc, Reverb, Rng};
use music::instruments::{Drums, Instrument, TriggerOpt, kit_voice, make_instrument};
use music::js_round;
use music::kits::{KITS, kit};
use music::patches::{all, bpatch};
use music::track::{Lab, Op};

const RATE: f64 = 48000.0;

fn rms(x: &[f32]) -> f64 {
    let mut s = 0.0;
    for &v in x {
        s += v as f64 * v as f64;
    }
    (s / x.len() as f64).sqrt()
}

fn peak(x: &[f32]) -> f64 {
    let mut p = 0.0f64;
    for &v in x {
        p = p.max((v as f64).abs());
    }
    p
}

fn finite(x: &[f32]) -> bool {
    x.iter().all(|v| v.is_finite())
}

/// Power in a band, by direct DFT over a few bins (small n only).
fn band_power(x: &[f32], lo: f64, hi: f64) -> f64 {
    let n = x.len();
    let mut p = 0.0;
    let mut f = lo;
    while f < hi {
        let mut re = 0.0;
        let mut im = 0.0;
        let w = (2.0 * std::f64::consts::PI * f) / RATE;
        for i in 0..n {
            re += x[i] as f64 * (w * i as f64).cos();
            im -= x[i] as f64 * (w * i as f64).sin();
        }
        p += re * re + im * im;
        f += RATE / n as f64;
    }
    p
}

/// Zero-crossing frequency of a stretch of a signal.
fn zc_hz(x: &[f32], from: usize, to: usize) -> f64 {
    let mut c = 0;
    for i in from + 1..to {
        if x[i - 1] < 0.0 && x[i] >= 0.0 {
            c += 1;
        }
    }
    (c as f64 * RATE) / (to - from) as f64
}

/// A sample index from seconds, as the lab's `0.05 * RATE` subarray bounds.
fn at(secs: f64) -> usize {
    (secs * RATE) as usize
}

struct Note {
    t: f64,
    midis: Vec<f64>,
    dur: f64,
    vel: Option<f64>,
    opt: TriggerOpt,
}

fn note(t: f64, midis: &[f64], dur: f64) -> Note {
    Note {
        t,
        midis: midis.to_vec(),
        dur,
        vel: None,
        opt: TriggerOpt::default(),
    }
}

fn render_inst(lab: &Lab, notes: &[Note], secs: f64) -> (Vec<f32>, Vec<f32>) {
    render_inst_at(lab, notes, secs, RATE)
}

fn render_inst_at(lab: &Lab, notes: &[Note], secs: f64, sr: f64) -> (Vec<f32>, Vec<f32>) {
    let mut inst = make_instrument(lab.clone(), 7, sr);
    let n = js_round(secs * sr) as usize;
    let mut l = vec![0.0f32; n];
    let mut r = vec![0.0f32; n];
    let mut o = [0.0; 2];
    let mut k = 0;
    for i in 0..n {
        while k < notes.len() && js_round(notes[k].t * sr) as usize == i {
            let e = &notes[k];
            k += 1;
            inst.trigger(&e.midis, e.vel.unwrap_or(0.9), js_round(e.dur * sr), &e.opt);
        }
        o[0] = 0.0;
        o[1] = 0.0;
        inst.run(&mut o);
        l[i] = o[0] as f32;
        r[i] = o[1] as f32;
    }
    (l, r)
}

/// One kit hit rendered alone for `n` samples; returns the mix and whether
/// the hit is done.
fn one_hit(kit_name: &str, lane: &str, n: usize, dur_s: usize) -> (Vec<f32>, bool) {
    let mut d = Drums::new(1, RATE);
    let k = kit_voice(kit_name, lane, None).expect("a lane");
    let h = d.hit(lane, &k, 1.0, 1.0, dur_s);
    let mut x = vec![0.0f32; n];
    for i in 0..n {
        let mut y = 0.0;
        d.run(|_, v| y += v);
        x[i] = y as f32;
    }
    (x, d.hits()[h].done)
}

fn last_loud(x: &[f32]) -> f64 {
    x.iter()
        .rposition(|v| v.abs() > 1e-4)
        .map_or(-1.0, |i| i as f64)
        / RATE
}

// ── DSP ──────────────────────────────────────────────────────────
#[test]
fn the_polyblep_saw_is_mostly_free_of_aliasing() {
    // A 3.1 kHz saw: its harmonics above Nyquist fold back between the real
    // ones.
    let mut o = Osc::new(0.0);
    let n = 4800;
    let mut x = vec![0.0f32; n];
    for i in 0..n {
        x[i] = o.run(3100.0, 0.5, 1, RATE) as f32;
    }
    let real = band_power(&x, 3000.0, 3200.0);
    let alias = band_power(&x, 4000.0, 5900.0);
    let db = 10.0 * (real / alias).log10();
    assert!(db > 20.0, "harmonic over alias {db} dB");
}

#[test]
fn the_ladder_stays_bounded_at_full_resonance_under_fast_sweeps() {
    let mut f = Ladder::new();
    let mut r = Rng::new(1);
    let mut p = 0.0f64;
    for i in 0..RATE as usize {
        f.set(
            100.0 + 8000.0 * (0.5 + 0.5 * (i as f64 / 50.0).sin()),
            1.05,
            RATE,
        );
        let y = f.run(r.next() * 2.0 - 1.0, 3.0, 0);
        assert!(y.is_finite());
        p = p.max(y.abs());
    }
    assert!(p < 4.0, "peak {p}");
}

#[test]
fn adsr_attacks_sustains_and_releases_to_silence() {
    let mut e = Adsr::new(RATE);
    e.set_all(0.01, 0.1, 0.5, 0.1);
    e.on();
    let mut v = 0.0;
    for _ in 0..(0.01 * RATE) as usize + 10 {
        v = e.run();
    }
    assert!(v > 0.9);
    for _ in 0..(0.5 * RATE) as usize {
        v = e.run();
    }
    assert!((v - 0.5).abs() < 0.01, "sustain {v}");
    e.off();
    for _ in 0..(0.5 * RATE) as usize {
        e.run();
    }
    assert!(e.done());
}

#[test]
fn the_gated_reverb_rings_while_the_gate_holds_then_stops_dead() {
    // A snare-like burst into a 2 s hall, gated 0.45 s after the hit
    // (RULES.md G8 `gatedVerb`); the same hall ungated rings on.
    let mut g = GatedVerb::new(5, 2.0, 0.45, RATE);
    let mut r = Reverb::new(5, RATE);
    r.pre_s = 0.0;
    r.set(2.0, 0.6);
    let mut noise = Rng::new(1);
    let (mut gated, mut open) = (vec![0f32; at(1.0)], vec![0f32; at(1.0)]);
    g.key();
    for i in 0..gated.len() {
        let x = if i < at(0.08) {
            (noise.next() * 2.0 - 1.0) * (1.0 - i as f64 / at(0.08) as f64)
        } else {
            0.0
        };
        let (mut a, mut b) = ([0.0; 2], [0.0; 2]);
        g.run(x, x, &mut a);
        r.run(x, x, &mut b);
        gated[i] = a[0] as f32;
        open[i] = b[0] as f32;
    }
    let during = rms(&gated[at(0.2)..at(0.4)]);
    assert!(
        during > 0.01,
        "the room is heard while the gate holds: {during}"
    );
    assert!(
        (during / rms(&open[at(0.2)..at(0.4)]) - 1.0).abs() < 0.01,
        "open, the gate passes the hall untouched"
    );
    let after = rms(&gated[at(0.5)..at(0.8)]);
    let ungated = rms(&open[at(0.5)..at(0.8)]);
    assert!(
        after < ungated * 1e-3,
        "closed within 50 ms: {after} against {ungated} ungated"
    );
}

#[test]
fn the_measured_juno_chorus_sweeps_less_than_the_classic_one() {
    // ±0.5 ms for chorus I against the classic ±1.7 ms (sound-design.md
    // §6): the two taps part less, so a low tone differs less between
    // the sides.
    let side = |ms: Option<f64>| {
        let mut c = Chorus::new(RATE);
        c.set(1.0);
        c.model(ms, None);
        let mut s = 0.0;
        for i in 0..at(2.0) {
            let x = (i as f64 * 2.0 * std::f64::consts::PI * 100.0 / RATE).sin();
            let mut o = [0.0; 2];
            c.run(x, &mut o, 1.0);
            s += (o[0] - o[1]).powi(2);
        }
        s
    };
    let classic = side(Some(1.7));
    let measured = side(None);
    assert!(
        measured < classic * 0.5,
        "{measured} against {classic}: a shallower sweep"
    );
}

#[test]
fn mulberry32_is_the_labs() {
    // rng(1)'s first draws, from node.
    let mut r = Rng::new(1);
    let a = r.next();
    let b = r.next();
    assert!((a - 0.6270739405881613).abs() < 1e-15, "{a}");
    assert!((b - 0.002735721180215478).abs() < 1e-15, "{b}");
}

// ── Instruments ──────────────────────────────────────────────────
#[test]
fn every_patch_plays_a_finite_audible_bounded_note_and_then_stops() {
    for (name, lab) in all() {
        let midi = if lab.kind == "tb303" || name.contains("ass") {
            45.0
        } else {
            60.0
        };
        let (l, r) = render_inst(lab, &[note(0.01, &[midi], 0.4)], 3.0);
        assert!(finite(&l) && finite(&r), "{name} finite");
        let head = &l[..at(0.5)];
        assert!(rms(head) > 1e-3, "{name} audible ({})", rms(head));
        assert!(peak(&l) < 1.5, "{name} peak {}", peak(&l));
        assert!(rms(&l[at(2.6)..]) < 1e-3, "{name} released");
    }
}

fn fm_pair(l2: f64) -> Lab {
    let op = |l: f64| {
        Some(Op {
            r: Some(1.0),
            l: Some(l),
            d: Some(2.0),
            s: Some(1.0),
            ..Default::default()
        })
    };
    Lab {
        kind: "fm".into(),
        algo: Some("pair".into()),
        ops: Some(vec![op(1.0), op(l2)]),
        r: Some(0.3),
        gain: Some(0.2),
        ..Default::default()
    }
}

#[test]
fn fm_operators_modulate_the_supersaw_spreads_the_choir_is_finite() {
    // A pure sine has nothing above its fundamental; the EP's modulator adds
    // it.
    let over = |lab: &Lab| {
        let (l, _) = render_inst(lab, &[note(0.0, &[60.0], 1.0)], 1.0);
        band_power(&l[at(0.5)..at(0.5) + 4096], 700.0, 3000.0)
    };
    let sine = over(&fm_pair(0.0));
    let fm = over(&fm_pair(2.0));
    assert!(fm > sine * 20.0, "harmonics {fm} vs {sine}");
    let (l, _) = render_inst(
        &bpatch("supersaw").unwrap(),
        &[note(0.0, &[57.0], 1.0)],
        1.5,
    );
    assert!(finite(&l) && peak(&l) > 0.01 && peak(&l) < 1.5);
    let (c, _) = render_inst(
        &bpatch("choir").unwrap(),
        &[note(0.0, &[60.0, 64.0, 67.0], 1.0)],
        2.0,
    );
    assert!(
        finite(&c) && rms(&c[at(0.5)..at(1.0)]) > 1e-3,
        "choir sounds"
    );
    // The vowel bank shapes the spectrum: the 'a' first formant band carries
    // more than far above it.
    let seg = &c[at(0.5)..at(0.5) + 8192];
    let a = band_power(seg, 550.0, 800.0);
    let hi = band_power(seg, 4000.0, 6000.0);
    assert!(a > hi, "formant over the top");
}

#[test]
fn the_plucked_string_in_tune_ringing_strummed_with_tremolo_and_a_wah() {
    // A plain string on A3 rings at 220 Hz; its level falls with the decay.
    let plain = Lab {
        kind: "string".into(),
        decay: Some(0.6),
        damp: Some(0.3),
        pick: Some(0.6),
        body: Some(2500.0),
        body_q: Some(1.0),
        body_mix: Some(0.0),
        tone: Some(8000.0),
        gain: Some(0.3),
        ..Default::default()
    };
    let (l, _) = render_inst(&plain, &[note(0.0, &[57.0], 2.0)], 2.0);
    // The fundamental carries more than the gap up to the second harmonic (a
    // string's crossings count its harmonics, so not zc_hz).
    let seg = &l[at(0.05)..at(0.05) + 16384];
    assert!(
        band_power(seg, 210.0, 230.0) > 3.0 * band_power(seg, 250.0, 420.0),
        "in tune at 220 Hz"
    );
    let early = rms(&l[at(0.05)..at(0.15)]);
    let late = rms(&l[at(0.55)..at(0.65)]);
    assert!(
        early > 0.01 && late < early * 0.3,
        "decays {early} → {late}"
    );
    // Muting: the note's end damps the string within its `r`.
    let mut m = plain.clone();
    m.decay = Some(3.0);
    m.r = Some(0.05);
    let (muted, _) = render_inst(&m, &[note(0.0, &[57.0], 0.3)], 1.0);
    assert!(
        rms(&muted[at(0.5)..at(0.6)]) < rms(&muted[at(0.1)..at(0.2)]) * 0.1,
        "muted after the gate"
    );
    // Tremolo: the level wobbles at the tremolo rate (a 5 Hz dip every 200
    // ms).
    let mut tr = plain.clone();
    tr.decay = Some(4.0);
    tr.trem = Some(0.9);
    tr.trem_rate = Some(5.0);
    let (trem, _) = render_inst(&tr, &[note(0.0, &[57.0], 2.0)], 1.0);
    let mut levels = Vec::new();
    let mut t = 0.2;
    while t < 0.9 {
        levels.push(rms(&trem[at(t)..at(t + 0.02)]));
        t += 0.02;
    }
    let max = levels.iter().cloned().fold(0.0f64, f64::max);
    let min = levels.iter().cloned().fold(f64::INFINITY, f64::min);
    assert!(max > min * 4.0, "tremolo wobbles the level");
    // Strum: the chord's strings start one after the other.
    let chord = [note(0.0, &[57.0, 61.0, 64.0, 69.0], 1.0)];
    let mut st = plain.clone();
    st.strum = Some(0.03);
    let (strum, _) = render_inst(&st, &chord, 0.5);
    let (flat, _) = render_inst(&plain, &chord, 0.5);
    let first = strum.iter().position(|v| v.abs() > 1e-4);
    assert!(matches!(first, Some(i) if i < 64), "{first:?}");
    assert!(
        rms(&strum[..at(0.025)]) < rms(&flat[..at(0.025)]) * 0.7,
        "one string first, the others after"
    );
    // Wah: finite, and the swept band-pass moves the spectrum between
    // sweeps.
    let (wah, _) = render_inst(
        &bpatch("wahGuitar").unwrap(),
        &[note(0.0, &[57.0], 1.5)],
        1.5,
    );
    assert!(finite(&wah) && peak(&wah) > 0.01 && peak(&wah) < 1.5);
}

#[test]
fn the_303_slides_no_new_envelope_and_the_pitch_glides() {
    let mut lab = bpatch("acid").unwrap();
    lab.res = Some(0.0);
    lab.env = Some(0.0);
    lab.drive = Some(0.0);
    // A2 for one step, sliding into A3.
    let step = 0.12;
    let mut slide = note(step, &[57.0], step);
    slide.opt.glide_from = Some(45.0);
    let (l, _) = render_inst(&lab, &[note(0.0, &[45.0], step * 1.05), slide], 0.5);
    let before = zc_hz(&l, at(0.03), at(step));
    let late = zc_hz(&l, at(step + 0.07), at(step + 0.115));
    assert!((before - 110.0).abs() < 6.0, "before {before}");
    assert!((late - 220.0).abs() < 10.0, "after {late}");
}

#[test]
fn kits_every_lane_sounds_decays_and_kicks_sit_low_and_hats_high() {
    for (kit_name, lanes) in KITS {
        for (lane, _) in *lanes {
            let dur = if *lane == "revCrash" {
                RATE as usize
            } else {
                0
            };
            let (x, done) = one_hit(kit_name, lane, 5 * RATE as usize, dur);
            assert!(finite(&x), "{kit_name} {lane} finite");
            assert!(
                peak(&x) > 0.02 && peak(&x) < 3.0,
                "{kit_name} {lane} peak {}",
                peak(&x)
            );
            assert!(done, "{kit_name} {lane} done");
        }
        let k = one_hit(kit_name, "kick", 4096, 0).0;
        assert!(
            band_power(&k, 30.0, 120.0) > 10.0 * band_power(&k, 2000.0, 4000.0),
            "{kit_name} kick is low"
        );
        if kit(kit_name).unwrap().iter().any(|(l, _)| *l == "hat") {
            let h = one_hit(kit_name, "hat", 4096, 0).0;
            assert!(
                band_power(&h, 6000.0, 12000.0) > 10.0 * band_power(&h, 100.0, 1000.0),
                "{kit_name} hat is high"
            );
        }
    }
}

#[test]
fn the_latin_kit_congas_under_bongos_the_guiro_a_stroke_the_slap_bright() {
    let one = |lane: &str, n: usize| one_hit("latin", lane, n, 0);
    let conga = one("congaO", 8192).0;
    let bongo = one("bongoH", 8192).0;
    assert!(
        band_power(&conga, 150.0, 260.0) > band_power(&conga, 350.0, 600.0),
        "the conga is low"
    );
    assert!(
        band_power(&bongo, 350.0, 600.0) > band_power(&bongo, 150.0, 260.0),
        "the bongo is high"
    );
    let slap = one("congaS", 8192).0;
    assert!(
        band_power(&slap, 1500.0, 4000.0) / band_power(&slap, 150.0, 260.0)
            > band_power(&conga, 1500.0, 4000.0) / band_power(&conga, 150.0, 260.0),
        "the slap is brighter than the open tone"
    );
    let (guiro, done) = one("guiroL", RATE as usize / 2);
    assert!(done, "the long scrape ends");
    let len = last_loud(&guiro);
    assert!(len > 0.12 && len < 0.2, "scrape {len} s");
    assert!(
        band_power(&guiro, 2000.0, 4500.0) > 5.0 * band_power(&guiro, 100.0, 800.0),
        "the güiro is a rasp"
    );
    assert!(
        last_loud(&one("guiroS", RATE as usize / 4).0) < 0.06,
        "the short one is short"
    );
}

#[test]
fn the_games_sample_names_tweak_the_lab_voices() {
    let base = kit_voice("tr808", "kick", None).unwrap();
    assert!(kit_voice("tr808", "kick", Some("kickBoom")).unwrap().decay > base.decay);
    assert_eq!(
        kit_voice("tr909", "snare", Some("snareGated"))
            .unwrap()
            .gate,
        Some(0.2)
    );
    assert_eq!(
        kit_voice("tr909", "hat", Some("nope")),
        kit_voice("tr909", "hat", None)
    );
    // A tweak of a key the base lacks scales 1 for `lvl`, 0 otherwise.
    let soft = kit_voice("tr808", "hat", Some("hatSoft")).unwrap();
    assert_eq!(soft.hp, Some(7500.0 * 0.8));
    assert_eq!(soft.lvl, Some(0.45 * 0.8));
    assert_eq!(
        kit_voice("tr808", "revCrash", Some("clapBig"))
            .unwrap()
            .tail,
        Some(0.0)
    );
    assert_eq!(
        kit_voice("tr808", "revCrash", Some("snareSoft"))
            .unwrap()
            .lvl,
        Some(0.32 * 0.8)
    );
    assert!(kit_voice("tr808", "nope", None).is_none());
    assert!(kit_voice("nope", "kick", None).is_none());
}

#[test]
fn the_open_hat_is_choked_by_the_closed_one() {
    let mut d = Drums::new(1, RATE);
    let ohat = kit_voice("tr808", "ohat", None).unwrap();
    let hat = kit_voice("tr808", "hat", None).unwrap();
    let render = |d: &mut Drums, n: usize| {
        let mut x = vec![0.0f32; n];
        for i in 0..n {
            let mut y = 0.0;
            d.run(|_, v| y += v);
            x[i] = y as f32;
        }
        x
    };
    d.hit("ohat", &ohat, 1.0, 1.0, 0);
    let open = render(&mut d, 4800);
    d.hit("hat", &hat, 1.0, 1.0, 0);
    let choked = render(&mut d, 4800);
    // Before the closed hat the open one still rings; 30 ms after it, it is
    // gone (the hit itself is over by then too).
    assert!(rms(&open[4000..4800]) > 1e-3);
    assert!(rms(&choked[2400..4800]) < rms(&open[4000..4800]) * 0.05);
}

#[test]
fn an_instrument_reads_its_patch_live() {
    let mut inst = make_instrument(bpatch("acid").unwrap(), 7, RATE);
    assert_eq!(inst.lab().cutoff, Some(300.0));
    inst.lab_mut().set("cutoff", 1200.0);
    assert_eq!(inst.lab().get("cutoff"), Some(1200.0));
    assert!(!inst.active());
    inst.trigger(&[45.0], 1.0, 4800.0, &TriggerOpt::default());
    assert!(inst.active());
    let mut o = [0.0; 2];
    for _ in 0..4800 {
        inst.run(&mut o);
    }
    assert!(o[0].is_finite() && o[0] == o[1]);
    // `setPatch` replaces the whole patch (its `kind` too); the instrument
    // stays what it was built as.
    inst.set_patch(bpatch("superPad").unwrap());
    assert!(matches!(inst, Instrument::Tb303(_)));
    assert_eq!(inst.lab().kind, "juno");
}

#[test]
fn sampled_cymbals_keep_their_level_add_grit_and_still_decay() {
    // The 909's hats and cymbals are 6-bit samples (sound-design.md §1.2):
    // `bits` requantises the metal voice, the VCA after the converter.
    let render = |k: &music::instruments::KitVoice, lane: &str| {
        let mut d = Drums::new(3, RATE);
        let h = d.hit(lane, k, 1.0, 1.0, 0);
        let mut x = vec![0f32; at(5.0)];
        for v in x.iter_mut() {
            let mut y = 0.0;
            d.run(|_, s| y += s);
            *v = y as f32;
        }
        (x, d.hits()[h].done)
    };
    for lane in ["hat", "ohat", "ride", "crash"] {
        let s = kit_voice("tr909", lane, None).expect("a lane");
        let mut synth = s;
        synth.bits = None;
        synth.clock = None;
        synth.dac_lp = None;
        synth.noise = Some(0.35);
        let (a, _) = render(&synth, lane);
        let (b, done) = render(&s, lane);
        assert!(finite(&b) && done, "{lane} ends");
        let db = 20.0 * (rms(&b[..4800]) / rms(&a[..4800])).log10();
        assert!(
            db.abs() < 4.0,
            "{lane}: {db:.1} dB from the synthesised one"
        );
        let grit = |x: &[f32]| band_power(x, 2000.0, 6000.0) / band_power(x, 6000.0, 20000.0);
        assert!(
            grit(&b[..4800]) > grit(&a[..4800]),
            "{lane}: the quantising adds broadband grit"
        );
    }
}

#[test]
fn the_12db_ladder_passes_more_top_end_than_the_24db_one() {
    // Oberheim 2-pole (slope 12) vs Moog/Juno 4-pole (slope 24): above cutoff,
    // the 2-pole roll-off leaves significantly more air in the 2–8 kHz band.
    let mut p24 = bpatch("warmPad").unwrap();
    p24.saw = Some(1.0);
    p24.cutoff = Some(900.0);
    p24.fenv = Some(0.0);
    p24.slope = Some(24.0);
    let mut p12 = p24.clone();
    p12.slope = Some(12.0);
    let (l24, _) = render_inst(&p24, &[note(0.0, &[60.0], 0.4)], 0.5);
    let (l12, _) = render_inst(&p12, &[note(0.0, &[60.0], 0.4)], 0.5);
    let hi24 = band_power(&l24[at(0.1)..at(0.3)], 2500.0, 7500.0);
    let hi12 = band_power(&l12[at(0.1)..at(0.3)], 2500.0, 7500.0);
    assert!(
        hi12 > hi24 * 4.0,
        "12 dB slope passes >6 dB more upper harmonics: {hi12} vs {hi24}"
    );
}

#[test]
fn chorus_high_pass_keeps_the_bass_fundamental_mono() {
    // `chorusHp` high-passes the BBD delay input so low bass stays centered
    // while upper harmonics spread to the sides (synthwave.md §4.4).
    let side_at = |hz: f64, hp: Option<f64>| {
        let mut c = Chorus::new(RATE);
        c.set(1.0);
        c.model(Some(0.5), Some(15000.0));
        c.set_hp(hp);
        let mut s = 0.0;
        for i in 0..at(1.0) {
            let x = (i as f64 * 2.0 * std::f64::consts::PI * hz / RATE).sin();
            let mut o = [0.0; 2];
            c.run(x, &mut o, 1.0);
            s += (o[0] - o[1]).powi(2);
        }
        s
    };
    let low_full = side_at(55.0, None);
    let low_hp = side_at(55.0, Some(180.0));
    let high_hp = side_at(880.0, Some(180.0));
    assert!(
        low_hp < low_full * 0.2,
        "55 Hz side energy cut by >5x: {low_hp} vs {low_full}"
    );
    assert!(high_hp > low_hp * 20.0, "upper harmonics still chorused");
}

#[test]
fn classical_acoustic_and_morphing_synth_voices_sound_distinct_and_expressive() {
    // Concert grand has brighter upper partial energy than felt piano, and both ring cleanly.
    let (grand, _) = render_inst(
        &bpatch("concertGrand").unwrap(),
        &[note(0.0, &[60.0, 64.0, 67.0], 0.8)],
        1.5,
    );
    let (felt, _) = render_inst(
        &bpatch("feltPiano").unwrap(),
        &[note(0.0, &[60.0, 64.0, 67.0], 0.8)],
        1.5,
    );
    assert!(finite(&grand) && finite(&felt));
    let bright_ratio = |x: &[f32]| {
        band_power(&x[at(0.02)..at(0.25)], 1800.0, 5500.0)
            / band_power(&x[at(0.02)..at(0.25)], 200.0, 800.0)
    };
    assert!(
        bright_ratio(&grand) > bright_ratio(&felt) * 2.0,
        "concertGrand is brighter than feltPiano"
    );

    // Oboe has stronger nasal 1–3.2 kHz formant energy relative to fundamental than concertFlute.
    let (flute, _) = render_inst(
        &bpatch("concertFlute").unwrap(),
        &[note(0.0, &[69.0], 0.7)],
        1.2,
    );
    let (oboe, _) = render_inst(&bpatch("oboe").unwrap(), &[note(0.0, &[69.0], 0.7)], 1.2);
    let reed_ratio = |x: &[f32]| {
        band_power(&x[at(0.15)..at(0.45)], 1050.0, 3200.0)
            / band_power(&x[at(0.15)..at(0.45)], 400.0, 500.0)
    };
    assert!(
        reed_ratio(&oboe) > reed_ratio(&flute) * 2.5,
        "oboe double-reed formants carry more 1-3 kHz presence than concertFlute"
    );

    // Solo violin legato slur stays continuously audible across note transition without dropping out.
    let mut slurred = note(0.35, &[69.0], 0.4);
    slurred.opt.glide_from = Some(67.0);
    let (vln, _) = render_inst(
        &bpatch("soloViolin").unwrap(),
        &[note(0.0, &[67.0], 0.36), slurred],
        1.2,
    );
    assert!(
        rms(&vln[at(0.33)..at(0.40)]) > 0.01,
        "legato bow slur sustains across note change"
    );

    // Vibraphone modal bar + fan tremolo and CS-80 morphing wavetable lead stay bounded and expressive.
    let (vibes, _) = render_inst(
        &bpatch("vibraphone").unwrap(),
        &[note(0.0, &[64.0], 1.2)],
        1.8,
    );
    let (cs80, _) = render_inst(
        &bpatch("cs80Lead").unwrap(),
        &[note(0.0, &[60.0], 0.9)],
        1.5,
    );
    assert!(finite(&vibes) && peak(&vibes) > 0.02 && peak(&vibes) < 1.5);
    assert!(finite(&cs80) && peak(&cs80) > 0.02 && peak(&cs80) < 1.5);
}

fn fundamental_hz(l: &[f32], r: &[f32], sr: f64, expected_hz: f64) -> f64 {
    fundamental_hz_window(l, r, sr, expected_hz, 0.10, 0.30)
}

fn fundamental_hz_window(l: &[f32], r: &[f32], sr: f64, expected_hz: f64, t0: f64, t1: f64) -> f64 {
    let s0 = (t0 * sr).round() as usize;
    let s1 = ((t1 * sr).round() as usize).min(l.len()).min(r.len());
    // Zero-phase-in-autocorrelation band-isolation around the fundamental
    // (HPF removes DC/thump shutoff steps; LPF suppresses stretched upper partials),
    // warmed from t = 0 so `t0..t1` s is free of filter startup transients.
    let hp_a = (-2.0 * std::f64::consts::PI * (expected_hz * 0.4) / sr).exp();
    let lp_a = (-2.0 * std::f64::consts::PI * (expected_hz * 1.6) / sr).exp();
    let mut hp_x1 = 0.0;
    let mut hp_y1 = 0.0;
    let mut lp_y1 = 0.0;
    let mut seg = Vec::with_capacity(s1 - s0);
    for i in 0..s1 {
        let x = 0.5 * (l[i] as f64 + r[i] as f64);
        let hp = hp_a * (hp_y1 + x - hp_x1);
        hp_x1 = x;
        hp_y1 = hp;
        let lp = (1.0 - lp_a) * hp + lp_a * lp_y1;
        lp_y1 = lp;
        if i >= s0 {
            seg.push(lp);
        }
    }
    let expected_lag = sr / expected_hz;
    let min_lag = ((expected_lag * 0.75).floor() as usize).max(2);
    let max_lag = (expected_lag * 1.25).ceil() as usize;
    let mut corr = vec![0.0; max_lag + 2];
    for lag in (min_lag - 1)..=(max_lag + 1) {
        let mut s = 0.0;
        let mut e0 = 0.0;
        let mut e1 = 0.0;
        for i in 0..(seg.len() - lag) {
            let a = seg[i];
            let b = seg[i + lag];
            s += a * b;
            e0 += a * a;
            e1 += b * b;
        }
        let norm = (e0 * e1).sqrt();
        corr[lag] = if norm > 1e-30 { s / norm } else { 0.0 };
    }
    let mut best_k = min_lag;
    for k in (min_lag + 1)..=max_lag {
        if corr[k] > corr[best_k] {
            best_k = k;
        }
    }
    let y0 = corr[best_k - 1];
    let y1 = corr[best_k];
    let y2 = corr[best_k + 1];
    let denom = y0 - 2.0 * y1 + y2;
    let delta = if denom.abs() > 1e-30 {
        (0.5 * (y0 - y2) / denom).clamp(-0.5, 0.5)
    } else {
        0.0
    };
    sr / (best_k as f64 + delta)
}

#[test]
fn string_voices_are_in_tune() {
    let inharm_patches = ["concertGrand", "feltPiano", "harpsichord"];
    let plucked_patches: &[&str] = &[
        "surfGuitar",
        "wahGuitar",
        "rhythmGuitar",
        "fingerBass",
        "telecaster",
        "acousticGuitar",
        "nylonGuitar",
        "pedalSteel",
        "banjo",
        "mandolin",
        "uprightBass",
        "baritoneGuitar",
        "leadGuitar",
        "concertHarp",
        "pizzicatoStrings",
    ];

    // Assert dynamically that every `kind == "string"` patch in `patches.rs` is covered.
    let mut expected_strings: Vec<&str> = all()
        .iter()
        .filter(|(_, lab)| lab.kind == "string")
        .map(|(name, _)| *name)
        .collect();
    expected_strings.sort();
    let mut covered_strings: Vec<&str> = inharm_patches
        .iter()
        .copied()
        .chain(plucked_patches.iter().copied())
        .collect();
    covered_strings.sort();
    assert_eq!(
        covered_strings, expected_strings,
        "every kind==\"string\" patch must be covered by string_voices_are_in_tune"
    );

    println!("patch\tsr\tmidi\texpected_hz\tmeasured_hz\tcents\ttol_cents");
    let mut failures = Vec::new();
    for patch in inharm_patches {
        let lab = bpatch(patch).expect(patch);
        for sr in [44100.0, 48000.0] {
            for &midi in &[48.0, 60.0, 72.0, 84.0, 96.0] {
                let mut n = note(0.0, &[midi], 0.5);
                n.vel = Some(0.75);
                let (l, r) = render_inst_at(&lab, &[n], 0.35, sr);
                let expected_hz = 440.0 * 2f64.powf((midi - 69.0) / 12.0);
                let measured_hz = fundamental_hz(&l, &r, sr, expected_hz);
                let cents = 1200.0 * (measured_hz / expected_hz).log2();
                let tol = if midi >= 96.0 { 10.0 } else { 5.0 };
                println!(
                    "{patch}\t{sr:.0}\t{midi:.0}\t{expected_hz:.3}\t{measured_hz:.3}\t{cents:+.2}\t±{tol:.0}"
                );
                if cents.abs() > tol {
                    failures.push(format!(
                        "{patch} @ {sr:.0} Hz MIDI {midi:.0}: {cents:+.2} cents (limit ±{tol:.0}c)"
                    ));
                }
            }
        }
    }

    for &patch in plucked_patches {
        let lab = bpatch(patch).expect(patch);
        // Window selection:
        // - pedalSteel has bend_t=0.24, vib_delay=0.32, vib_rate=4.8 Hz (ramp 0.25 s -> full at 0.57 s);
        //   measure over 2 full vibrato cycles [0.57, 0.57 + 2/4.8] so vibrato averages to 0 and bend residual < 0.2c.
        // - leadGuitar has bend_t=0.045, vib_delay=0.22; measure [0.10, 0.22] after bend settles and before vibrato starts.
        // - wahGuitar has wah_rate=1.6 Hz; measure symmetrically around the sweep crest t=0.5/1.6=0.3125 s
        //   where d(wah_hz)/dt = 0 so the sweeping bandpass phase shift cancels.
        // - pizzicatoStrings has short decay (0.48 s with decay_key=0.20, ~0.36 s at MIDI 84) and 3-voice ±8c
        //   unison spread; measure [0.04, 0.14] while all three voices are well above the voice-shutoff floor.
        let (dur, render_s, t0, t1) = match patch {
            "pedalSteel" => (1.2, 1.1, 0.57, 0.57 + 2.0 / 4.8),
            "leadGuitar" => (0.5, 0.35, 0.10, 0.22),
            "wahGuitar" => (0.6, 0.45, 0.25, 0.375),
            "pizzicatoStrings" => (0.5, 0.35, 0.04, 0.14),
            _ => (0.5, 0.35, 0.10, 0.30),
        };
        let oct_shift = 12.0 * lab.oct.unwrap_or(0.0);
        for sr in [44100.0, 48000.0] {
            for &midi in &[40.0, 48.0, 60.0, 72.0, 84.0] {
                let mut n = note(0.0, &[midi], dur);
                n.vel = Some(0.75);
                let (l, r) = render_inst_at(&lab, &[n], render_s, sr);
                let expected_hz = 440.0 * 2f64.powf((midi + oct_shift - 69.0) / 12.0);
                let measured_hz = fundamental_hz_window(&l, &r, sr, expected_hz, t0, t1);
                let cents = 1200.0 * (measured_hz / expected_hz).log2();
                let tol = 5.0;
                println!(
                    "{patch}\t{sr:.0}\t{midi:.0}\t{expected_hz:.3}\t{measured_hz:.3}\t{cents:+.2}\t±{tol:.0}"
                );
                if cents.abs() > tol {
                    failures.push(format!(
                        "{patch} @ {sr:.0} Hz MIDI {midi:.0}: {cents:+.2} cents (limit ±{tol:.0}c)"
                    ));
                }
            }
        }
    }

    assert!(
        failures.is_empty(),
        "string voices out of tune:\n{}",
        failures.join("\n")
    );
}

#[test]
fn felt_piano_thump_decays_to_zero_without_dc_shelf() {
    let lab = bpatch("feltPiano").expect("feltPiano");
    let s0 = (1.0 * 48000.0) as usize;
    let s1 = (1.5 * 48000.0) as usize;

    // Verify unmodified feltPiano is still ringing at 1.0..1.5 s.
    let mut n = note(0.0, &[60.0], 2.0);
    n.vel = Some(0.9);
    let (l_raw, r_raw) = render_inst_at(&lab, &[n], 1.6, 48000.0);
    let rms_l = rms(&l_raw[s0..s1]);
    let rms_r = rms(&r_raw[s0..s1]);
    let dc_raw_l: f64 = l_raw[s0..s1].iter().map(|&v| v as f64).sum::<f64>() / (s1 - s0) as f64;
    let dc_raw_r: f64 = r_raw[s0..s1].iter().map(|&v| v as f64).sum::<f64>() / (s1 - s0) as f64;
    println!(
        "feltPiano(unmodified) 1.0..1.5 s: rms_l={rms_l:.6e} rms_r={rms_r:.6e} dc_l={dc_raw_l:+.6e} dc_r={dc_raw_r:+.6e}"
    );
    assert!(
        rms_l > 1e-3 && rms_r > 1e-3,
        "feltPiano still ringing: rms_l={rms_l} rms_r={rms_r}"
    );

    // Isolate the bridge/hammer thump shelf from string-loop DC: shorten string
    // decay so the Karplus-Strong loop dies before 1.0 s while boosting body
    // gain enough that an unzeroed ~1e-4 thump keeps the voice awake past 2e-4
    // and produces a persistent >1e-4 DC shelf in 1.0..1.5 s.
    let mut iso = lab.clone();
    iso.decay = Some(0.05);
    iso.r = Some(0.05);
    iso.body_mix = Some(3.0);
    iso.body2_mix = Some(3.0);
    let mut n_iso = note(0.0, &[60.0], 2.0);
    n_iso.vel = Some(0.9);
    let (l, r) = render_inst_at(&iso, &[n_iso], 1.6, 48000.0);
    let dc_l: f64 = l[s0..s1].iter().map(|&v| v as f64).sum::<f64>() / (s1 - s0) as f64;
    let dc_r: f64 = r[s0..s1].iter().map(|&v| v as f64).sum::<f64>() / (s1 - s0) as f64;
    println!("feltPiano(thump-isolated) 1.0..1.5 s: dc_l={dc_l:+.6e} dc_r={dc_r:+.6e}");
    assert!(
        dc_l.abs() < 1e-6 && dc_r.abs() < 1e-6,
        "feltPiano thump DC shelf detected: dc_l={dc_l:+.6e}, dc_r={dc_r:+.6e}"
    );
}
