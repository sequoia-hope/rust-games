//! Fast headless WAV renderer and deterministic FNV-1a sample hasher for
//! isolated `vp_audio` one-shot [`SoundId`]s and continuous [`LoopKind`]s.
//!
//! Usage:
//! - `cargo run -p vp_audio --example render_sfx -- <out.wav> sound=<SoundIdName>`
//! - `cargo run -p vp_audio --example render_sfx -- <out.wav> loop=<LoopKindName> secs=<f>`
//! - `cargo run -p vp_audio --example render_sfx -- hashes`

use std::path::PathBuf;
use std::sync::Arc;

use glam::Vec3;
use vp_audio::sfx::SfxVoice;
use vp_audio::{
    ALL_SOUNDS, AudioCommand, LoopKind, Mixer, OfflineMixer, SAMPLE_RATE, SoundId, TrackBank,
    measure_dbfs, write_wav,
};

const ALL_LOOPS: &[LoopKind] = &[
    LoopKind::Fire,
    LoopKind::DroneHum,
    LoopKind::MountainWind,
    LoopKind::DepotHum,
    LoopKind::GliderDrone,
    LoopKind::JungleRiver,
    LoopKind::Rain,
    LoopKind::ThresholdHum,
    LoopKind::WaterPour,
    LoopKind::ShuttleCabin,
    LoopKind::CrowdMurmur,
];

fn usage() -> &'static str {
    "usage: render_sfx hashes | render_sfx <out.wav> sound=<SoundIdName> | render_sfx <out.wav> loop=<LoopKindName> secs=<f>"
}

fn new_offline_mixer() -> OfflineMixer {
    let bank = Arc::new(TrackBank::new());
    let mixer = Mixer::with_track_bank(SAMPLE_RATE, bank);
    OfflineMixer::with_mixer(mixer)
}

fn sound_frames(id: SoundId) -> usize {
    let mut v = SfxVoice::new();
    v.trigger(id, None, 1.0, SAMPLE_RATE as f32, 0);
    v.duration as usize
}

fn fnv1a_samples(samples: &[f32]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &s in samples {
        for b in s.to_bits().to_le_bytes() {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    hash
}

fn find_sound(name: &str) -> Result<SoundId, String> {
    ALL_SOUNDS
        .iter()
        .copied()
        .find(|id| format!("{id:?}") == name)
        .ok_or_else(|| format!("unknown SoundId '{name}'"))
}

fn find_loop(name: &str) -> Result<LoopKind, String> {
    ALL_LOOPS
        .iter()
        .copied()
        .find(|kind| format!("{kind:?}") == name)
        .ok_or_else(|| format!("unknown LoopKind '{name}'"))
}

enum Command {
    Hashes,
    Sound {
        out: PathBuf,
        id: SoundId,
    },
    Loop {
        out: PathBuf,
        kind: LoopKind,
        secs: f32,
    },
}

fn parse_args<I>(args: I) -> Result<Command, String>
where
    I: IntoIterator<Item = String>,
{
    let args: Vec<String> = args.into_iter().collect();
    if args.is_empty() {
        return Err(usage().to_owned());
    }
    if args[0] == "hashes" {
        if args.len() != 1 {
            return Err(format!("'hashes' takes no extra arguments; {}", usage()));
        }
        return Ok(Command::Hashes);
    }

    let first = &args[0];
    if first.is_empty() || first.contains('=') {
        return Err(format!(
            "expected 'hashes' or <out.wav> first, got '{first}'; {}",
            usage()
        ));
    }
    let out = PathBuf::from(first);

    let mut sound: Option<SoundId> = None;
    let mut loop_kind: Option<LoopKind> = None;
    let mut secs: Option<f32> = None;

    for arg in &args[1..] {
        let Some((k, v)) = arg.split_once('=') else {
            return Err(format!("unexpected argument '{arg}'; {}", usage()));
        };
        match k {
            "sound" => {
                if sound.is_some() {
                    return Err("duplicate 'sound=' argument".to_owned());
                }
                sound = Some(find_sound(v)?);
            }
            "loop" => {
                if loop_kind.is_some() {
                    return Err("duplicate 'loop=' argument".to_owned());
                }
                loop_kind = Some(find_loop(v)?);
            }
            "secs" => {
                if secs.is_some() {
                    return Err("duplicate 'secs=' argument".to_owned());
                }
                let parsed: f32 = v.parse().map_err(|_| format!("invalid float secs='{v}'"))?;
                if !parsed.is_finite() || parsed <= 0.0 {
                    return Err(format!("secs must be finite and > 0, got '{v}'"));
                }
                secs = Some(parsed);
            }
            _ => return Err(format!("unknown option '{k}'; {}", usage())),
        }
    }

    match (sound, loop_kind, secs) {
        (Some(id), None, None) => Ok(Command::Sound { out, id }),
        (None, Some(kind), Some(secs)) => Ok(Command::Loop { out, kind, secs }),
        (None, Some(_), None) => Err(format!(
            "loop=<LoopKindName> requires secs=<f>; {}",
            usage()
        )),
        (Some(_), None, Some(_)) => Err(format!(
            "secs=<f> is only valid with loop=<LoopKindName>; {}",
            usage()
        )),
        (Some(_), Some(_), _) => Err(format!("cannot combine sound= and loop=; {}", usage())),
        (None, None, _) => Err(format!(
            "missing sound=<SoundIdName> or loop=<LoopKindName> secs=<f>; {}",
            usage()
        )),
    }
}

fn render_sound_samples(id: SoundId) -> Vec<f32> {
    let mut offline = new_offline_mixer();
    offline.push(AudioCommand::TriggerSfx {
        id,
        pos: None,
        gain: 1.0,
    });
    offline.render_frames(sound_frames(id))
}

fn render_loop_samples(kind: LoopKind, frames: usize) -> Vec<f32> {
    let mut offline = new_offline_mixer();
    offline.push(AudioCommand::SetLoop {
        slot: 0,
        kind,
        pos: Vec3::ZERO,
        vel: Vec3::ZERO,
        gain: 1.0,
    });
    offline.render_frames(frames)
}

fn run() -> Result<(), String> {
    let cmd = parse_args(std::env::args().skip(1))?;
    match cmd {
        Command::Hashes => {
            for &id in ALL_SOUNDS {
                let samples = render_sound_samples(id);
                let hash = fnv1a_samples(&samples);
                println!("{id:?} {hash:016x}");
            }
            let loop_frames = 2 * SAMPLE_RATE as usize;
            for &kind in ALL_LOOPS {
                let samples = render_loop_samples(kind, loop_frames);
                let hash = fnv1a_samples(&samples);
                println!("{kind:?} {hash:016x}");
            }
        }
        Command::Sound { out, id } => {
            let samples = render_sound_samples(id);
            write_wav(&out, SAMPLE_RATE, &samples)?;
            let secs = (samples.len() / 2) as f64 / f64::from(SAMPLE_RATE);
            let (rms_dbfs, peak_dbfs) = measure_dbfs(&samples);
            println!("{secs:.4} {rms_dbfs:.2} {peak_dbfs:.2}");
        }
        Command::Loop { out, kind, secs } => {
            let frames = (secs * SAMPLE_RATE as f32).round() as usize;
            if frames == 0 {
                return Err(format!("secs={secs} rounds to 0 frames"));
            }
            let samples = render_loop_samples(kind, frames);
            write_wav(&out, SAMPLE_RATE, &samples)?;
            let actual_secs = frames as f64 / f64::from(SAMPLE_RATE);
            let (rms_dbfs, peak_dbfs) = measure_dbfs(&samples);
            println!("{actual_secs:.4} {rms_dbfs:.2} {peak_dbfs:.2}");
        }
    }
    Ok(())
}

fn main() {
    if let Err(err) = run() {
        eprintln!("render_sfx: {err}");
        std::process::exit(1);
    }
}
