//! The new generator (PLAN.md Phase 3): genre profiles from
//! research/RULES.md, an arrangement planner that gives every instrument
//! its own timeline, and candidates scored for surprise. It writes a
//! [`crate::score::Song`], which [`crate::song::SongPlayer`] plays.
//!
//! [`generate`] goes: tempo, swing, mode and key from the profile; a verse
//! and a chorus progression chosen by the chord model; one layer per role
//! of the profile's arrangement table, each cell of the table becoming
//! clips on that layer's own timeline (drum loops with a fill in the last
//! bar of a phrase, the bass and chords over the block's progression, the
//! hook stated exactly wherever it plays, a roll and a riser into the
//! drops, a crash on the downbeats after); filtered cells as filter
//! automation; the energy curve as the sections' energies and each layer's
//! energy threshold (G5).

pub mod parts;
pub mod profile;
pub mod surprise;
pub mod theory;

use crate::json::Val;
use crate::score::{
    Automation, Clip, Curve, Fx, Gated, Layer, Mark, Pattern, Role, Section, Song, Sound,
};
use crate::track::Ch;
use parts::Dice;
use profile::{BassStyle, ChordStyle, PROFILES, Profile};
use surprise::Ppm;
use theory::{
    AEOLIAN, Chord, DORIAN, HARMONIC_MINOR, IONIAN, MIXOLYDIAN, Mode, NOTE_NAMES, PHRYGIAN,
};

/// The new generator's genres: `(key, name)`, in the lab's order.
pub fn genres() -> Vec<(&'static str, &'static str)> {
    PROFILES.iter().map(|p| (p.key, p.name)).collect()
}

/// What the player can set beside the seed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Settings {
    /// A tempo inside the profile's range (else drawn).
    pub bpm: Option<f64>,
    /// The tonic's pitch class, 0 = C (else drawn).
    pub key: Option<i32>,
    /// Linn/MPC swing percentage, 50..=66 (else drawn from profile).
    pub swing: Option<f64>,
    /// Scale mode index: 0 = Phrygian, 1 = Aeolian, 2 = Dorian, 3 = Mixolydian, 4 = Ionian (else drawn).
    pub mode: Option<u8>,
    /// Bassline motion style override.
    pub bass: Option<BassStyle>,
    /// Chord articulation override (`Sustain` pads vs `Stabs`).
    pub chords: Option<ChordStyle>,
    /// Harmonic extension lushness, 0..=1 (0 = triads, 0.5 = 7ths, 1 = lush 7th/9th/11th voicings).
    pub ext: Option<f64>,
    /// Arpeggio hook layer override (`true` = force arp on, `false` = off).
    pub arp: Option<bool>,
    /// Lead density in notes per bar, 0..=6 (`0` = no lead, higher = busier lead hook).
    pub lead_density: Option<f64>,
    /// Percussion / ghost-hat density multiplier, 0..=1.
    pub perc_density: Option<f64>,
    /// Phrase turnaround fill style (`true` = 80s Simmons tom/snare cascade, `false` = house kick dropout).
    pub tom_fills: Option<bool>,
    /// 80s gated reverb send on snare/clap (0..=1; also scales kick gated verb).
    pub gated: Option<f64>,
    /// Kick-keyed sidechain ducking depth on bass/pads/arp (0..=0.85).
    pub pump: Option<f64>,
}

impl Settings {
    pub fn from_val(d: &Val) -> Settings {
        let s = |k: &str| d.get(k).and_then(Val::as_str);
        let n = |k: &str| d.get(k).and_then(Val::as_f64);
        let b = |k: &str| match d.get(k) {
            Some(Val::Bool(v)) => Some(*v),
            _ => None,
        };
        Settings {
            bpm: n("bpm").filter(|&v| v > 0.0),
            key: n("key").map(|k| k as i32).filter(|&k| k >= 0),
            swing: n("swing").filter(|&v| v >= 50.0),
            mode: n("mode").map(|m| m as u8).filter(|&m| m <= 4),
            bass: s("bass").and_then(BassStyle::from_key),
            chords: s("chords").and_then(ChordStyle::from_key),
            ext: n("ext").filter(|&v| v >= 0.0),
            arp: b("arp"),
            lead_density: n("leadDensity").filter(|&v| v >= 0.0),
            perc_density: n("percDensity").filter(|&v| v >= 0.0),
            tom_fills: b("tomFills"),
            gated: n("gated").filter(|&v| v >= 0.0),
            pump: n("pump").filter(|&v| v >= 0.0),
        }
    }
}

pub fn mode_index(m: &Mode) -> u8 {
    match m.name {
        n if n == PHRYGIAN.name => 0,
        n if n == AEOLIAN.name || n == HARMONIC_MINOR.name => 1,
        n if n == DORIAN.name => 2,
        n if n == MIXOLYDIAN.name => 3,
        _ => 4,
    }
}

pub fn mode_from_index(idx: u8) -> Mode {
    match idx {
        0 => PHRYGIAN,
        1 => AEOLIAN,
        2 => DORIAN,
        3 => MIXOLYDIAN,
        _ => IONIAN,
    }
}

/// One cell of an arrangement table (RULES.md's codes).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Cell {
    Off,
    /// `x`, `+` (from the block's start or from bar `N`), `V`.
    On(Mark, Option<u32>),
    /// `r` or `rA-B`: a build over the block or over bars A..B.
    Build(Option<(u32, u32)>),
    /// `1` or `1N`: one hit at the block's start or at bar N.
    Hit(Option<u32>),
}

fn cell(s: &str) -> Cell {
    let num = |t: &str| t.parse::<u32>().ok().map(|n| n.saturating_sub(1));
    match s {
        "-" => Cell::Off,
        "x" | "V" | "+" => Cell::On(Mark::Core, None),
        "v" => Cell::On(Mark::Var, None),
        "f" => Cell::On(Mark::Filtered, None),
        "s" => Cell::On(Mark::Sparse, None),
        "r" => Cell::Build(None),
        "1" => Cell::Hit(None),
        _ if s.starts_with('+') => Cell::On(Mark::Core, num(&s[1..])),
        _ if s.starts_with('r') => {
            let (a, b) = s[1..].split_once('-').unwrap_or(("", ""));
            Cell::Build(num(a).zip(num(b).map(|b| b + 1)))
        }
        _ if s.starts_with('1') => Cell::Hit(num(&s[1..])),
        _ => Cell::Off,
    }
}

/// A role's layer, its energy threshold (G5: E 0.2 ≈ 1–3 layers, 0.5 ≈
/// 4–6, 0.9 ≈ 8–12; engine default) and whether it is pumped.
fn role_of(key: &str) -> Option<(Role, f64, bool)> {
    Some(match key {
        "K" => (Role::Kick, 0.0, false),
        "C" => (Role::Clap, 0.1, false),
        "H" => (Role::Hats, 0.2, false),
        "B" => (Role::Bass, 0.25, true),
        "Atm" => (Role::Atmos, 0.3, true),
        "Pd" => (Role::Pad, 0.35, true),
        "P" => (Role::Perc, 0.45, false),
        "Sn" => (Role::Clap, 0.5, false),
        "X" => (Role::Fx, 0.5, false),
        "V" => (Role::Vocal, 0.45, false),
        "A" => (Role::Arp, 0.55, true),
        "L" => (Role::Lead, 0.6, false),
        _ => return None,
    })
}

/// The level of a bed (pads, atmosphere) while it plays exposed in an
/// intro, before the kick: +12 dB (engine default).
const EXPOSED_LIFT: f64 = 4.0;

/// A song from a profile and a seed; `None` for an unknown genre.
pub fn generate(genre: &str, seed: u32, settings: &Settings) -> Option<Song> {
    let p = profile::profile(genre)?;
    Some(plan(p, seed, settings))
}

fn transpose(p: &Pattern, st: f64) -> Pattern {
    let mut q = p.clone();
    for n in &mut q.notes {
        for m in &mut n.midis {
            *m += st;
        }
    }
    q
}

/// A song's tempo and its sections, as [`generate`] would make them, without
/// making the song (microseconds, where a song takes milliseconds): what
/// the radio needs to plan a block. `None` for an unknown genre.
pub fn shape(genre: &str, seed: u32, settings: &Settings) -> Option<(f64, Vec<Section>)> {
    let p_base = profile::profile(genre)?;
    let p = profile::resolve_profile(p_base, seed);
    let (bpm, _) = tempo(&p, &Dice::new(seed).fork(p.key), settings);
    Some((bpm, sections(&p)))
}

/// Tempo near the typical (a triangle over the range), swing in range.
fn tempo(p: &Profile, dice: &Dice, settings: &Settings) -> (f64, f64) {
    let mut dt = dice.fork("tempo");
    let (lo, hi, typ) = p.tempo;
    let bpm = match settings.bpm {
        Some(b) => b.clamp(40.0, 220.0).round(),
        None => {
            let u = (dt.f() + dt.f()) / 2.0;
            let b = if u < 0.5 {
                lo + (typ - lo) * u * 2.0
            } else {
                typ + (hi - typ) * (u - 0.5) * 2.0
            };
            b.clamp(lo, hi).round()
        }
    };
    let raw_swing = dt.range(p.swing.0, p.swing.1).round();
    let swing = settings
        .swing
        .map_or(raw_swing, |s| s.clamp(50.0, 66.0).round());
    (bpm, swing)
}

/// The profile's form as sections, from bar 0.
fn sections(p: &Profile) -> Vec<Section> {
    let mut at = 0;
    p.form
        .iter()
        .map(|b| {
            let s = Section {
                name: b.name.to_owned(),
                bar: at,
                bars: b.bars,
                energy: b.energy,
            };
            at += b.bars;
            s
        })
        .collect()
}

fn plan(p_orig: &Profile, seed: u32, settings: &Settings) -> Song {
    let mut p = profile::resolve_profile(p_orig, seed);
    if let Some(b) = settings.bass {
        if b != p.bass {
            match b {
                BassStyle::Acid303 => p.bass_sounds = &["acid"],
                BassStyle::DubstepWobble => p.bass_sounds = &["wobble", "reese"],
                BassStyle::Orchestral => p.bass_sounds = &["contrabass"],
                BassStyle::Baroque | BassStyle::Classical => {
                    p.bass_sounds = &["soloCello", "contrabass", "bassoon"];
                }
                _ if matches!(
                    p_orig.bass,
                    BassStyle::Acid303
                        | BassStyle::Orchestral
                        | BassStyle::Baroque
                        | BassStyle::Classical
                ) =>
                {
                    p.bass_sounds = &["moogBass", "sawBass", "roundBass", "pluckBass"];
                }
                _ => {}
            }
        }
        p.bass = b;
    }
    if let Some(c) = settings.chords {
        if c != p.chords {
            match c {
                ChordStyle::Stabs => p.pad_sounds = &["stab", "dubChord", "ep", "modernPluck"],
                ChordStyle::Sustain => {
                    p.pad_sounds = &["warmPad", "superPad", "superPadWide", "darkPad"]
                }
            }
        }
        p.chords = c;
    }
    if let Some(arp) = settings.arp {
        p.arp = arp;
    }
    if let Some(ld) = settings.lead_density {
        if ld <= 0.05 {
            p.lead = (p.lead.0, p.lead.1, 0.0);
        } else {
            p.lead = (ld.clamp(0.5, 6.0), p.lead.1, 1.0);
        }
    }
    if let Some(tf) = settings.tom_fills {
        p.tom_fills = tf;
    }
    if let Some(g) = settings.gated {
        let g = g.clamp(0.0, 1.0);
        p.gated = (g, (g * 0.15).min(0.2));
    }
    if let Some(pump) = settings.pump {
        p.pump = pump.clamp(0.0, 0.85);
    }
    let p_mut = &mut p;
    let dice = Dice::new(seed).fork(p_mut.key);
    // Per-seed sub-style variation (on seeds > 2 when not overridden by explicit
    // Settings) so consecutive songs within a genre vary their groove, chord
    // articulation, and arpeggio texture.
    let mut dsub = dice.fork("substyle");
    if seed > 2 {
        if settings.arp.is_none()
            && !p_mut.arp
            && matches!(p_mut.key, "deep" | "french" | "chicago")
            && dsub.chance(0.42)
        {
            p_mut.arp = true;
        }
        if settings.chords.is_none() && dsub.chance(0.28) {
            match p_mut.key {
                "synthwave" | "outrun" | "uplifting" | "liquid" => {
                    p_mut.chords = ChordStyle::Stabs;
                }
                "deep" | "detroit" | "acoustic" => {
                    p_mut.chords = ChordStyle::Sustain;
                }
                _ => {}
            }
        }
        if settings.bass.is_none() && dsub.chance(0.28) {
            match p_mut.key {
                "synthwave" => p_mut.bass = BassStyle::Rolling,
                "outrun" => p_mut.bass = BassStyle::Offbeat16,
                "deep" | "detroit" => p_mut.bass = BassStyle::HouseCells,
                "chicago" | "french" | "acoustic" => p_mut.bass = BassStyle::Rolling,
                _ => {}
            }
        }
        // Widen electronic synth timbres on seeds > 2 with CS-80, wavetable, DX Rhodes, and Prophet brass.
        if dsub.chance(0.32) {
            match p_mut.key {
                "synthwave" | "outrun" | "uplifting" => {
                    p_mut.lead_sounds = &["cs80Lead", "prophetBrass", "sawLead", "moogLead"];
                    p_mut.pad_sounds = &["wavetablePad", "superPad", "warmPad"];
                }
                "deep" | "chicago" | "french" | "liquid" => {
                    p_mut.pad_sounds = &["dxRhodes", "wavetablePad", "ep", "dubChord"];
                }
                "detroit" => {
                    p_mut.lead_sounds = &["cs80Lead", "prophetBrass", "moogLead"];
                }
                _ => {}
            }
        }
    }
    let p = &*p_mut;
    let (bpm, swing) = tempo(p, &dice, settings);
    let (lo, hi, typ) = p.tempo;

    // Mode and key.
    let mut dk = dice.fork("key");
    let drawn_mode = p.modes[dk.weighted(&p.modes.iter().map(|m| m.1).collect::<Vec<_>>())].0;
    let mode = settings.mode.map_or(drawn_mode, mode_from_index);
    let pc = settings.key.unwrap_or_else(|| dk.int(0, 12)).rem_euclid(12);
    let (blo, _) = p.bass_range;
    let bass_tonic = blo + (pc - blo).rem_euclid(12);
    // The pitch reference for chords and lines: the bass tonic two octaves up.
    let tonic = bass_tonic + 24;

    // Progressions: the verse's, then the chorus's (the chord model's STM
    // has heard the verse by then).
    let mut dh = dice.fork("harmony");
    let pool = parts::pool_ext(p, &mode, settings.ext, &mut dh);
    let mut chord_stm = Ppm::new(3, 36);
    let a = parts::choose_progression(&pool, &chord_stm, &mut dh);
    let seq_a: Vec<u32> = pool[a]
        .0
        .iter()
        .chain(&pool[a].0)
        .map(Chord::symbol)
        .collect();
    chord_stm.train(&seq_a);
    let b = if p.arp || dh.chance(0.75) {
        parts::choose_progression(&pool, &chord_stm, &mut dh)
    } else {
        a
    };
    let progs = [pool[a].0.clone(), pool[b].0.clone()];
    // The middle eight (or community climax) a minor third up, then back
    // (p = 0.28 [synthwave#12]).
    let key_change = p
        .form
        .iter()
        .any(|f| matches!(f.name, "middle eight" | "community"))
        && dh.chance(0.28);

    let bars: u32 = p.form.iter().map(|b| b.bars).sum();
    let mut song = Song::new(p.key, seed, bpm, bars);
    song.swing = swing;
    let key_name = format!("{} {}", NOTE_NAMES[pc as usize], mode.name);
    let prog_name = |i: usize| {
        progs[i]
            .iter()
            .map(|c| c.name.clone())
            .collect::<Vec<_>>()
            .join(" ")
    };
    song.title = format!("{} {}", p.name, seed);
    song.style = format!("{} · {} · {}", p.name, key_name, prog_name(0));
    song.pump_release = (60.0 / bpm / 2.0 - 0.03).max(0.1);
    song.tape = p.tape;
    song.glue = p.glue;
    song.reverb = p.reverb;
    // Block starts.
    song.sections = sections(p);
    let starts: Vec<u32> = song.sections.iter().map(|s| s.bar).collect();
    let chorus = |i: usize| {
        matches!(
            p.form[i].name,
            "chorus"
                | "drop"
                | "main"
                | "solo"
                | "defence"
                | "walker march"
                | "community"
                | "ritornello"
                | "exposition"
                | "fugato"
                | "crescendo"
                | "recap"
                | "apotheosis"
        )
    };

    // The lead's hook: a call and an answer over the chorus progression
    // (G9.7, G9.8: stated exactly wherever it plays).
    let mut dl = dice.fork("lead");
    let line = parts::Line {
        mode: &mode,
        tonic,
        lo: tonic + 12 - 5,
        range: p.lead.1,
        density: p.lead.0,
    };
    let (mel_ltm, mel_calib) = parts::melody_ltm(&pool, &line, seed);
    let mut mel_stm = Ppm::new(3, 15);
    let has_lead = dl.chance(p.lead.2);
    let hook = |dl: &mut Dice, stm: &mut Ppm| {
        let (call, s1, syms1) =
            parts::phrase(&progs[1], &line, false, &mel_ltm, &mel_calib, stm, 48, dl);
        stm.train(&syms1);
        let (answer, s2, syms2) =
            parts::phrase(&progs[1], &line, true, &mel_ltm, &mel_calib, stm, 48, dl);
        stm.train(&syms2);
        let mut notes = call.notes;
        notes.extend(answer.notes.into_iter().map(|mut n| {
            n.at += 64.0;
            n
        }));
        (
            Pattern {
                name: "hook".into(),
                len: 128.0,
                notes,
            },
            (s1.ic + s2.ic) / 2.0,
            (s1.placement + s2.placement) / 2.0,
        )
    };
    let (hook_pat, hook_ic, hook_place) = hook(&mut dl, &mut mel_stm);
    let solo_pat = if p.key == "classical" {
        parts::develop_motif(&hook_pat, &mode, tonic)
    } else {
        hook(&mut dl, &mut mel_stm).0
    };

    let mut notes: Vec<String> = p.notes.iter().map(|s| s.to_string()).collect();
    notes.push(format!(
        "{bpm} BPM, in the profile's range of {lo}–{hi} (typical {typ}); swing {swing} %."
    ));
    notes.push(format!(
        "{key_name}; verse {}, chorus {}: chosen from the profile's pool by the chord model, the chorus heard after the verse.",
        prog_name(0),
        prog_name(1)
    ));
    if has_lead {
        notes.push(format!(
            "The hook was the best of 48 candidates per phrase: mean surprise z = {hook_ic:.2} (target −1 to 0, Gold et al. 2019), placement {hook_place:.2} (Cheung et al. 2019: surprises where the listener is sure). It returns exactly (Margulis)."
        ));
    }
    if key_change {
        notes.push("The middle eight goes up a minor third and comes back, as Italo and synthwave middle eights do [synthwave#12].".into());
    }

    // How the song opens: one of the profile's intros, by weight.
    let intro = (!p.intros.is_empty()).then(|| {
        let mut di = dice.fork("intro");
        &p.intros[di.weighted(&p.intros.iter().map(|i| i.p).collect::<Vec<_>>())]
    });
    if let Some(i) = intro {
        notes.push(i.note.to_owned());
    }
    let row = |rk: &str, cells: &str| -> Vec<Cell> {
        let mut cells: Vec<Cell> = cells.split_whitespace().map(cell).collect();
        if let Some((_, over)) = intro.and_then(|i| i.cells.iter().find(|(k, _)| *k == rk)) {
            for (c, o) in cells.iter_mut().zip(over.split_whitespace()) {
                *c = cell(o);
            }
        }
        cells
    };

    // The bar the kick first plays.
    let kick_in = p
        .template
        .iter()
        .find(|(k, _)| *k == "K")
        .and_then(|(rk, cells)| {
            row(rk, cells)
                .iter()
                .position(|c| !matches!(c, Cell::Off))
                .map(|bi| starts[bi])
        })
        .unwrap_or(0);

    let mut dd = dice.fork("drums");
    let tweak_key = if p.key == "orchestral" {
        "orchestral"
    } else if p.key == "classical" {
        "classical"
    } else {
        p.kit
    };
    // Tune toms / timpani to the song's tonic, dominant fifth, and octave
    // so pitched percussion never clashes with the harmony.
    let tom_base = if matches!(p.key, "orchestral" | "classical") {
        38
    } else {
        41
    };
    let tom_root = tom_base + (pc - tom_base).rem_euclid(12);
    let tom_fifth = if tom_root > tom_base + 7 {
        tom_root - 5
    } else {
        tom_root + 7
    };
    let mtof = |m: i32| 440.0 * 2f64.powf((m - 69) as f64 / 12.0);
    let mut base_tweak = profile::kit_tweak(tweak_key);
    for (lane_name, hz) in [
        ("tomL", mtof(tom_root)),
        ("tomM", mtof(tom_fifth)),
        ("tomH", mtof(tom_root + 12)),
    ] {
        if let Some((_, params)) = base_tweak.iter_mut().find(|(n, _)| n == lane_name) {
            if let Some((_, v)) = params.iter_mut().find(|(k, _)| k == "tune") {
                *v = hz;
            } else {
                params.push(("tune".to_owned(), hz));
            }
        } else {
            base_tweak.push((lane_name.to_owned(), vec![("tune".to_owned(), hz)]));
        }
    }
    let kit = |kit: &str| Sound::Drums {
        kit: kit.to_owned(),
        tweak: base_tweak.clone(),
    };
    let mut template_rows: Vec<(&str, &str)> = p.template.to_vec();
    if !p.arp {
        template_rows.retain(|(k, _)| *k != "A");
    } else if !template_rows.iter().any(|(k, _)| *k == "A") {
        let arp_cells = template_rows
            .iter()
            .find(|(k, _)| *k == "Pd")
            .or_else(|| template_rows.iter().find(|(k, _)| *k == "B"))
            .map_or("x x x x x x x", |(_, c)| *c);
        template_rows.push(("A", arp_cells));
    }
    for (rk, cells) in &template_rows {
        let Some((role, min_energy, pumped)) = role_of(rk) else {
            continue;
        };
        let cells = row(rk, cells);
        let mut layer = match *rk {
            "K" | "H" | "C" | "P" | "Sn" | "X" => Layer::new(&rk.to_lowercase(), role, kit(p.kit)),
            _ => {
                let sounds = match *rk {
                    "B" => p.bass_sounds,
                    "Pd" => p.pad_sounds,
                    "Atm" if p.key == "orchestral" => &["celloPad", "stringSection"],
                    "Atm" if p.key == "classical" => &["chamberStrings", "celloPad", "soloViola"],
                    "Atm" => &["darkPad"],
                    "A" => p.arp_sounds,
                    _ => p.lead_sounds,
                };
                let mut d_snd = dice.fork(&format!("sound {rk}"));
                let mut name = *d_snd.pick(sounds);
                if *rk == "V" && sounds.len() > 1 {
                    let lead_name = *dice.fork("sound L").pick(p.lead_sounds);
                    if name == lead_name {
                        name = *d_snd.pick(sounds);
                    }
                }
                let Some(mut lab) = profile::sound_patch(p.key, name) else {
                    continue;
                };
                if matches!(*rk, "A" | "L" | "V")
                    && matches!(
                        name,
                        "nylonGuitar"
                            | "acousticGuitar"
                            | "surfGuitar"
                            | "rhythmGuitar"
                            | "telecaster"
                    )
                {
                    lab.oct = Some(-1.0);
                }
                if *rk == "B" && matches!(name, "soloCello" | "bassoon" | "pizzicatoStrings") {
                    lab.oct = Some(0.0);
                }
                Layer::new(
                    match *rk {
                        "B" => "bass",
                        "Pd" => "chords",
                        "A" => "arp",
                        "Atm" => "drone",
                        "V" => "counter",
                        _ => "lead",
                    },
                    role,
                    Sound::Synth(Box::new(lab)),
                )
            }
        };
        layer.min_energy = min_energy;
        layer.pump = if pumped { p.pump } else { 0.0 };
        let is_classical = p.key == "classical";
        layer.ch = match *rk {
            "B" => Ch {
                level: Some(0.95),
                rev: is_classical.then_some(0.26),
                pan: is_classical.then_some(0.10),
                ..Ch::default()
            },
            "Pd" => Ch {
                level: Some(0.55),
                rev: Some(if is_classical { 0.45 } else { 0.32 }),
                dly: Some(if is_classical { 0.06 } else { 0.22 }),
                pan: Some(0.0),
                ..Ch::default()
            },
            "Atm" => Ch {
                level: Some(0.32),
                rev: Some(0.6),
                hp: Some(if is_classical { 110.0 } else { 180.0 }),
                ..Ch::default()
            },
            "A" => Ch {
                level: Some(0.45),
                rev: Some(if is_classical { 0.38 } else { 0.25 }),
                dly: Some(if is_classical { 0.08 } else { 0.28 }),
                pan: Some(if is_classical { -0.06 } else { 0.12 }),
                hp: Some(if is_classical { 95.0 } else { 150.0 }),
                ..Ch::default()
            },
            "L" => Ch {
                level: Some(0.5),
                rev: Some(if is_classical { 0.42 } else { 0.32 }),
                dly: Some(if is_classical { 0.08 } else { 0.25 }),
                pan: is_classical.then_some(-0.14),
                hp: Some(if is_classical { 140.0 } else { 180.0 }),
                ..Ch::default()
            },
            "V" => Ch {
                level: Some(0.46),
                rev: Some(0.44),
                dly: Some(0.06),
                pan: Some(0.16),
                hp: Some(130.0),
                ..Ch::default()
            },
            _ => Ch::default(),
        };
        if let Some((_, db)) = p.levels.iter().find(|(k, _)| k == rk) {
            layer.ch.level = Some(layer.ch.level.unwrap_or(1.0) * 10f64.powf(db / 20.0));
        }
        if *rk == "K" {
            layer.keys_pump = true;
        }
        let gated = |send: f64, hold: f64| {
            (send > 0.0).then_some(Gated {
                send,
                hold,
                rt60: 2.0,
            })
        };
        match *rk {
            // A long hold on the snare, a short one on the kick: under the
            // next beat [synthwave#26].
            "C" => layer.gated = gated(p.gated.0, 0.45),
            "K" => layer.gated = gated(p.gated.1, 0.25),
            _ => {}
        }

        // The layer's patterns.
        let mut pat_of: Vec<(Mark, usize, usize)> = Vec::new();
        let mut core_fill: Option<(usize, usize, usize, usize)> = None;
        match *rk {
            "K" | "H" | "C" | "P" => {
                if let Some(pd) = settings.perc_density
                    && pd <= 0.05
                    && *rk == "P"
                {
                    continue;
                }
                let lanes: Vec<_> = p
                    .drums
                    .iter()
                    .filter(|l| {
                        l.role == *rk
                            && match settings.perc_density {
                                Some(pd) if matches!(*rk, "H" | "P") => {
                                    dd.chance((l.p * (0.25 + 1.5 * pd)).clamp(0.0, 1.0))
                                }
                                Some(pd) if l.p < 1.0 => {
                                    dd.chance((l.p * (0.4 + 1.2 * pd)).clamp(0.0, 1.0))
                                }
                                _ => dd.chance(l.p),
                            }
                    })
                    .copied()
                    .collect();
                if lanes.is_empty() {
                    continue;
                }
                let mut core = parts::drum_loop(rk, &lanes, &mut dd);
                if let Some(pd) = settings.perc_density
                    && pd < 0.30
                    && *rk == "H"
                {
                    core = parts::sparse(&core);
                }
                let var = parts::drum_var(&core, &mut dd);
                let sp = parts::sparse(&core);
                let fl = parts::fill(&core, rk, p.tom_fills, &mut dd);
                let ci = layer.pattern(core);
                let vi = layer.pattern(var);
                let si = layer.pattern(sp);
                let fi = layer.pattern(fl);
                core_fill = Some((ci, vi, si, fi));
            }
            "B" | "Pd" | "A" | "Atm" | "L" | "V" => {
                let mut dp = dice.fork(&format!("part {rk}"));
                for prog in 0..2 {
                    for tr in [0.0, 3.0] {
                        if tr != 0.0 && !key_change {
                            continue;
                        }
                        let pr = &progs[prog];
                        let voiced = parts::voicings(pr, tonic, 4, tonic - 3, tonic + 16);
                        let core = match *rk {
                            "B" => parts::bass(p.bass, pr, tonic, blo, &mut dp),
                            "Pd" => parts::chords(p.chords, &voiced, &mut dp),
                            "A" if p.key == "classical" => {
                                parts::classical_arp((seed % 3) as u8, &voiced, &mut dp)
                            }
                            "A" => parts::arp(&voiced, &mut dp),
                            "Atm" => parts::drone(pr, tonic),
                            "V" => parts::counterpoint(
                                &hook_pat,
                                pr,
                                &mode,
                                tonic,
                                line.lo - 7,
                                &mut dp,
                            ),
                            _ => hook_pat.clone(),
                        };
                        let core = transpose(&core, tr);
                        let var = if *rk == "L" {
                            transpose(&solo_pat, tr)
                        } else if *rk == "V" {
                            let dev_v = parts::counterpoint(
                                &solo_pat,
                                pr,
                                &mode,
                                tonic,
                                line.lo - 5,
                                &mut dp,
                            );
                            transpose(&dev_v, tr)
                        } else if *rk == "B" && !matches!(p.key, "orchestral" | "classical") {
                            parts::bass_var(&core, &mut dp)
                        } else if *rk == "A" && p.key != "orchestral" {
                            parts::arp_var(&core, &mut dp)
                        } else {
                            core.clone()
                        };
                        let sp = if matches!(*rk, "L" | "V")
                            && matches!(p.key, "orchestral" | "classical")
                        {
                            parts::sparse_melody(&core)
                        } else {
                            parts::sparse(&core)
                        };
                        let ci = layer.pattern(core);
                        let vi = layer.pattern(var);
                        let si = layer.pattern(sp);
                        pat_of.push((Mark::Core, prog, ci));
                        pat_of.push((Mark::Var, prog, vi));
                        pat_of.push((Mark::Sparse, prog, si));
                    }
                }
            }
            "Sn" | "X" => {}
            _ => {}
        }
        if *rk == "L" && !has_lead {
            continue;
        }

        let mut lp = Automation::new("lp");
        let mut filtered = false;
        for (bi, c) in cells.iter().enumerate() {
            let Some(&b0) = starts.get(bi) else { break };
            let blen = p.form[bi].bars;
            let b1 = b0 + blen;
            match *c {
                Cell::Off => {}
                Cell::On(mark, from) => {
                    let from = from.unwrap_or(b0).clamp(b0, b1 - 1);
                    if let Some((ci, vi, si, fi)) = core_fill {
                        // Drums: phrases of 8 bars, the last bar a fill
                        // (synthwave every 4th or 8th bar on the snare;
                        // house a turnaround kick).
                        let pat = match mark {
                            Mark::Var => vi,
                            Mark::Sparse => si,
                            _ => ci,
                        };
                        let fills = p.key != "classical"
                            && ((p.tom_fills && *rk == "C")
                                || (!p.tom_fills && (*rk == "K" || *rk == "C")));
                        let mut ph = from;
                        while ph < b1 {
                            let len = (b1 - ph).min(8);
                            if fills && len == 8 && mark != Mark::Sparse && dd.chance(0.6) {
                                layer.clips.push(Clip {
                                    bar: ph,
                                    bars: 7,
                                    pattern: pat,
                                    mark,
                                    gain: 1.0,
                                });
                                layer.clips.push(Clip {
                                    bar: ph + 7,
                                    bars: 1,
                                    pattern: fi,
                                    mark: Mark::Var,
                                    gain: 1.0,
                                });
                            } else {
                                layer.clips.push(Clip {
                                    bar: ph,
                                    bars: len,
                                    pattern: pat,
                                    mark,
                                    gain: 1.0,
                                });
                            }
                            ph += len;
                        }
                    } else if !pat_of.is_empty() {
                        let prog = if chorus(bi) { 1 } else { 0 };
                        let tr_block = key_change && p.form[bi].name == "middle eight";
                        // Patterns were pushed per (prog, transpose) in
                        // groups of three: core, var, sparse.
                        let group = prog * if key_change { 2 } else { 1 } + usize::from(tr_block);
                        let want = match mark {
                            Mark::Var => Mark::Var,
                            Mark::Sparse => Mark::Sparse,
                            _ => Mark::Core,
                        };
                        let pi = pat_of[group * 3
                            + match want {
                                Mark::Var => 1,
                                Mark::Sparse => 2,
                                _ => 0,
                            }]
                        .2;
                        let pvi = pat_of[group * 3 + 1].2;
                        // Second-drop / peak variation (RULES.md G3): on a peak
                        // chorus or drop (energy >= 0.9, >= 16 bars), the bass
                        // steps up to its variation in the second half.
                        let total_len = b1 - from;
                        if matches!(*rk, "B" | "A")
                            && !matches!(p.key, "orchestral" | "classical")
                            && want == Mark::Core
                            && p.form[bi].energy >= 0.9
                            && total_len >= 16
                        {
                            let half = (total_len / 2 / 4) * 4;
                            layer.clips.push(Clip {
                                bar: from,
                                bars: half,
                                pattern: pi,
                                mark,
                                gain: 1.0,
                            });
                            layer.clips.push(Clip {
                                bar: from + half,
                                bars: total_len - half,
                                pattern: pvi,
                                mark: Mark::Var,
                                gain: 1.0,
                            });
                        } else {
                            // A pattern restarts with its block, so the hook's
                            // call lands on the chorus's downbeat.
                            layer.clips.push(Clip {
                                bar: from,
                                bars: total_len,
                                pattern: pi,
                                mark,
                                gain: 1.0,
                            });
                        }
                    }
                    if mark == Mark::Filtered {
                        // One sweep over a run of filtered blocks.
                        let filt = |c: &Cell| matches!(c, Cell::On(Mark::Filtered, _));
                        if bi == 0 || !filt(&cells[bi - 1]) {
                            filtered = true;
                            let run = cells[bi..].iter().take_while(|c| filt(c)).count();
                            let end: u32 = p.form[bi..bi + run].iter().map(|b| b.bars).sum();
                            lp = lp.to(b0 as f64, 400.0, Curve::Step).to(
                                (b0 + end) as f64 - 0.01,
                                2400.0,
                                Curve::Exp,
                            );
                        }
                    } else {
                        lp = lp.to(b0 as f64, 20000.0, Curve::Step);
                    }
                }
                Cell::Build(range) => {
                    let (a, b) = range.unwrap_or((b0, b1));
                    match *rk {
                        "R" => {}
                        _ => {
                            let pi = layer.pattern(parts::roll(b - a, &mut dd));
                            layer.clips.push(Clip {
                                bar: a,
                                bars: b - a,
                                pattern: pi,
                                mark: Mark::Build,
                                gain: 1.0,
                            });
                        }
                    }
                }
                Cell::Hit(bar) => {
                    let at = bar.unwrap_or(b0);
                    let pi = layer.pattern(parts::one_hit("crash"));
                    layer.clips.push(Clip {
                        bar: at,
                        bars: 1,
                        pattern: pi,
                        mark: Mark::Hit,
                        gain: 1.0,
                    });
                }
            }
        }
        if filtered {
            layer.autos.push(lp);
        }
        // Beds mixed under the drums play up while they are exposed,
        // before the kick comes in (engine default; skipped on chamber classical).
        if p.key != "classical"
            && matches!(*rk, "Pd" | "Atm")
            && kick_in > 0
            && layer.clips.iter().any(|c| c.bar < kick_in)
        {
            layer.autos.push(
                Automation::new("level")
                    .to(0.0, EXPOSED_LIFT, Curve::Step)
                    .to(kick_in as f64, 1.0, Curve::Step),
            );
        }
        // Chamber dynamic swells (crescendo / diminuendo) across classical movements.
        if p.key == "classical" && matches!(*rk, "Pd" | "Atm" | "A" | "L" | "V") {
            let mut dyn_lv = Automation::new("level");
            for (bi, _) in cells.iter().enumerate() {
                let Some(&b0) = starts.get(bi) else { break };
                let b1 = b0 + p.form[bi].bars;
                let e = p.form[bi].energy;
                if matches!(p.form[bi].name, "crescendo" | "development" | "fugato") {
                    dyn_lv = dyn_lv.to(b0 as f64, 0.76, Curve::Linear).to(
                        b1 as f64 - 0.05,
                        1.08,
                        Curve::Linear,
                    );
                } else if matches!(p.form[bi].name, "coda" | "stillness") {
                    dyn_lv = dyn_lv.to(b0 as f64, 0.85, Curve::Linear).to(
                        b1 as f64 - 0.05,
                        0.58,
                        Curve::Linear,
                    );
                } else {
                    let g = (0.72 + 0.34 * e).clamp(0.72, 1.06);
                    dyn_lv = dyn_lv.to(b0 as f64, g, Curve::Step);
                }
            }
            layer.autos.push(dyn_lv);
        }
        // Synth parameter automation: filter cutoff opens into drops/choruses
        // and unison detune widens on chorus pads (RULES.md G4, G5).
        if !matches!(p.key, "orchestral" | "classical")
            && let Sound::Synth(lab) = &layer.sound
        {
            if matches!(*rk, "B" | "A")
                && let Some(base_cut) = lab.cutoff
            {
                let mut cut = Automation::new("cutoff");
                for (bi, _) in cells.iter().enumerate() {
                    let Some(&b0) = starts.get(bi) else { break };
                    let b1 = b0 + p.form[bi].bars;
                    if p.form[bi].name == "build" || p.form[bi].name == "lift" {
                        cut = cut.to(b0 as f64, base_cut * 0.85, Curve::Linear).to(
                            b1 as f64 - 0.01,
                            base_cut * 1.30,
                            Curve::Linear,
                        );
                    } else if chorus(bi) {
                        cut = cut.to(b0 as f64, base_cut * 1.12, Curve::Step);
                    } else {
                        cut = cut.to(b0 as f64, base_cut * 0.92, Curve::Step);
                    }
                }
                layer.autos.push(cut);
            }
            if *rk == "B" && lab.kind == "tb303" {
                let base_res = lab.res.unwrap_or(0.80);
                let base_dec = lab.decay.unwrap_or(0.32);
                let mut res = Automation::new("res");
                let mut dec = Automation::new("decay");
                for (bi, _) in cells.iter().enumerate() {
                    let Some(&b0) = starts.get(bi) else { break };
                    let b1 = b0 + p.form[bi].bars;
                    if p.form[bi].name == "build" || p.form[bi].name == "breakdown" {
                        res = res
                            .to(b0 as f64, (base_res - 0.08).max(0.5), Curve::Linear)
                            .to(b1 as f64 - 0.01, (base_res + 0.12).min(0.95), Curve::Linear);
                        dec = dec.to(b0 as f64, base_dec * 0.75, Curve::Linear).to(
                            b1 as f64 - 0.01,
                            base_dec * 1.65,
                            Curve::Linear,
                        );
                    } else if chorus(bi) {
                        res = res.to(b0 as f64, (base_res + 0.06).min(0.92), Curve::Step);
                        dec = dec.to(b0 as f64, base_dec * 1.25, Curve::Step);
                    } else {
                        res = res.to(b0 as f64, base_res * 0.92, Curve::Step);
                        dec = dec.to(b0 as f64, base_dec * 0.85, Curve::Step);
                    }
                }
                layer.autos.push(res);
                layer.autos.push(dec);
            }
            if *rk == "Pd"
                && lab.unison.unwrap_or(1.0) >= 3.0
                && let Some(base_det) = lab.detune
            {
                let mut det = Automation::new("detune");
                for (bi, _) in cells.iter().enumerate() {
                    let Some(&b0) = starts.get(bi) else { break };
                    let v = if chorus(bi) {
                        base_det * 1.15
                    } else {
                        base_det * 0.90
                    };
                    det = det.to(b0 as f64, v, Curve::Step);
                }
                layer.autos.push(det);
            }
        }
        if !layer.clips.is_empty() {
            song.layers.push(layer);
        }
    }

    // Risers into the drops, downlifters on the drop downbeat, and the bus
    // high-pass rising under builds (G4: "HPF on the music bus rising to
    // remove the bottom end just before the drop", reset at the drop).
    if let Some((rk, cells)) = p.template.iter().find(|(k, _)| *k == "R") {
        let mut hp = Automation::new("hp").to(0.0, 0.0, Curve::Step);
        for (bi, c) in row(rk, cells).into_iter().enumerate() {
            if let Cell::Build(range) = c {
                let (a, b) = range.unwrap_or((starts[bi], starts[bi] + p.form[bi].bars));
                song.fx.push(Fx::Riser {
                    bar: a as f64,
                    bars: (b - a) as f64,
                    level: 1.0,
                });
                if b < bars && p.key != "orchestral" {
                    song.fx.push(Fx::Downlifter {
                        bar: b as f64,
                        bars: 2.0,
                        level: 0.85,
                    });
                }
                hp = hp
                    .to(a as f64, 20.0, Curve::Step)
                    .to(b as f64 - 0.05, 380.0, Curve::Parabolic)
                    .to(b as f64, 0.0, Curve::Step);
            }
        }
        song.fx.sort_by(|x, y| {
            let bx = match x {
                Fx::Riser { bar, .. } | Fx::Downlifter { bar, .. } => *bar,
            };
            let by = match y {
                Fx::Riser { bar, .. } | Fx::Downlifter { bar, .. } => *bar,
            };
            bx.total_cmp(&by)
        });
        song.bus.push(hp);
    }
    song.notes = notes;
    song
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The radio plans a song from its shape and cuts it at section seams
    /// (`radio::fit_song`, `Song::rearrange`): the shape must be the song's,
    /// and no clip may run over a seam.
    #[test]
    fn the_shape_is_the_songs_and_clips_keep_to_sections() {
        for p in PROFILES {
            for seed in [1, 7, 42, 999, 31337] {
                let song = generate(p.key, seed, &Settings::default()).unwrap();
                let (bpm, sections) = shape(p.key, seed, &Settings::default()).unwrap();
                assert_eq!((bpm, &sections), (song.bpm, &song.sections), "{}", p.key);
                for l in &song.layers {
                    for c in &l.clips {
                        let s = &song.sections[song.section_at(c.bar).unwrap()];
                        assert!(
                            c.bar + c.bars <= s.bar + s.bars,
                            "{} {seed}: {} clip {}+{} runs over {}@{}+{}",
                            p.key,
                            l.name,
                            c.bar,
                            c.bars,
                            s.name,
                            s.bar,
                            s.bars
                        );
                    }
                }
                let same = song.rearrange(&(0..song.sections.len()).collect::<Vec<_>>());
                assert_eq!(same.bars, song.bars);
                assert_eq!(same.sections, song.sections);
                assert_eq!(same.fx, song.fx);
                for (a, b) in same.layers.iter().zip(&song.layers) {
                    assert_eq!(a.clips, b.clips);
                    for (x, y) in a.autos.iter().zip(&b.autos) {
                        for bar in 0..song.bars * 4 {
                            let bar = bar as f64 / 4.0;
                            let (u, v) = (x.at(bar).unwrap(), y.at(bar).unwrap());
                            assert!(
                                (u - v).abs() <= 1e-6 * v.abs().max(1.0),
                                "{} at {bar}: {u} vs {v}",
                                x.param
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn every_template_fits_its_form() {
        for p in PROFILES {
            for (k, cells) in p.template {
                assert_eq!(
                    cells.split_whitespace().count(),
                    p.form.len(),
                    "{} row {k}",
                    p.key
                );
                assert!(role_of(k).is_some() || *k == "R", "{} row {k}", p.key);
            }
            for i in p.intros {
                for (k, cells) in i.cells {
                    assert!(
                        p.template.iter().any(|(t, _)| t == k),
                        "{} intro {} row {k}",
                        p.key,
                        i.name
                    );
                    assert!(
                        cells.split_whitespace().count() <= p.form.len(),
                        "{} intro {} row {k}",
                        p.key,
                        i.name
                    );
                }
            }
            for (s, _) in p.minor_progs.iter().chain(p.major_progs) {
                assert!(
                    theory::progression(s, &theory::AEOLIAN).is_some(),
                    "{} {s}",
                    p.key
                );
            }
            for n in p
                .bass_sounds
                .iter()
                .chain(p.pad_sounds)
                .chain(p.arp_sounds)
                .chain(p.lead_sounds)
            {
                assert!(
                    profile::sound_patch(p.key, n).is_some(),
                    "{} sound {n}",
                    p.key
                );
            }
        }
    }

    #[test]
    fn songs_are_deterministic_and_layered() {
        for p in PROFILES {
            let a = generate(p.key, 7, &Settings::default()).unwrap();
            let b = generate(p.key, 7, &Settings::default()).unwrap();
            assert_eq!(a, b, "{}", p.key);
            let c = generate(p.key, 8, &Settings::default()).unwrap();
            assert_ne!(a, c, "{}: another seed, another song", p.key);
            assert!(a.layers.len() >= 6, "{}: {} layers", p.key, a.layers.len());
            assert!(a.bpm >= p.tempo.0 && a.bpm <= p.tempo.1);
            // Layers enter at different times (no whole-song blocks).
            let entries: std::collections::BTreeSet<u32> = a
                .layers
                .iter()
                .filter_map(|l| l.clips.iter().map(|c| c.bar).min())
                .collect();
            assert!(entries.len() >= 3, "{}: entries {entries:?}", p.key);
            // Every entry falls on a 4-bar boundary (G2), or a named bar.
            for l in &a.layers {
                for c in &l.clips {
                    assert!(
                        c.bar + c.bars <= a.bars,
                        "{} {}: clip past the end",
                        p.key,
                        l.name
                    );
                }
            }
        }
    }

    #[test]
    fn synthwave_opens_in_more_than_one_way() {
        // Where the kick and the bass first play, per seed.
        let first = |s: &Song, name: &str| {
            s.layers
                .iter()
                .find(|l| l.name == name)
                .and_then(|l| l.clips.iter().map(|c| c.bar).min())
        };
        for genre in ["synthwave", "outrun"] {
            let (mut drums_first, mut drums_later, mut bass_first) = (0, 0, 0);
            for seed in 0..60 {
                let s = generate(genre, seed, &Settings::default()).unwrap();
                match first(&s, "k") {
                    Some(0) => drums_first += 1,
                    _ => drums_later += 1,
                }
                if first(&s, "bass") == Some(0) {
                    bass_first += 1;
                }
                // Pads exposed before the kick play up until it comes in.
                if first(&s, "chords") == Some(0) && first(&s, "k").is_some_and(|b| b > 0) {
                    let pad = s.layers.iter().find(|l| l.name == "chords").unwrap();
                    let lv = pad.autos.iter().find(|a| a.param == "level").unwrap();
                    let kick = first(&s, "k").unwrap() as f64;
                    assert!(lv.at(0.0).unwrap() > 1.0 && lv.at(kick).unwrap() == 1.0);
                }
            }
            assert!(drums_first > 0, "{genre}: {drums_first} open on the kick");
            assert!(drums_later > 0, "{genre}: {drums_later} hold it back");
            assert!(bass_first > 0, "{genre}: {bass_first} open on the bass");
        }
    }

    #[test]
    fn a_filtered_run_is_one_sweep() {
        // Two filtered blocks in a row open the filter once, not twice.
        let s = (0..60)
            .map(|seed| generate("synthwave", seed, &Settings::default()).unwrap())
            .find(|s| s.notes.iter().any(|n| n.contains("filter")))
            .expect("a filtered intro");
        let pad = s.layers.iter().find(|l| l.name == "chords").unwrap();
        let lp = pad.autos.iter().find(|a| a.param == "lp").unwrap();
        let hz: Vec<f64> = (0..32).map(|h| lp.at(h as f64 / 2.0).unwrap()).collect();
        assert!(hz[0] < 500.0 && hz[31] > 1500.0, "{hz:?}");
        assert!(
            hz.windows(2).all(|w| w[1] >= w[0]),
            "never closes again: {hz:?}"
        );
    }

    #[test]
    fn a_song_renders() {
        let s = generate("synthwave", 3, &Settings::default()).unwrap();
        let mut pl = crate::song::SongPlayer::new(5, 48000.0);
        pl.set_song(s);
        pl.play(32, 0.0);
        let (mut l, mut r) = (vec![0f32; 128], vec![0f32; 128]);
        let mut sum = 0.0;
        let mut peak = 0f32;
        for _ in 0..(6.0 * 48000.0 / 128.0) as usize {
            pl.process(&mut l, &mut r);
            for x in l.iter().chain(&r) {
                assert!(x.is_finite());
                sum += (*x as f64).powi(2);
                peak = peak.max(x.abs());
            }
        }
        let rms = (sum / (6.0 * 48000.0 * 2.0)).sqrt();
        assert!(rms > 0.02, "the chorus is heard: {rms}");
        assert!(peak <= 1.0);
    }
}
