//! Offline scripted playthrough audio renderer:
//! `playground-quest-audio <out.wav> game=bow|gun`
//!
//! Drives a 12-second scripted session at 72 Hz through [`vp_sim::Sim`] and
//! [`vp_audio::OfflineMixer`], transitioning `Intro -> Gameplay -> Victory`,
//! exercising character speech ducking, ambient and dynamic 3D loops
//! (`MountainWind`/`Fire` or `DepotHum`/`DroneHum` with Doppler), and
//! positional SFX mapped via [`vp_audio::event_to_sound`].

use std::path::PathBuf;

use glam::Vec3;
use vp_audio::{
    AreaMusic, AudioCommand, CharacterVoice, LoopKind, MusicMood, OfflineMixer, SAMPLE_RATE,
    event_to_sound, measure_dbfs, write_wav,
};
use vp_sim::area::{BOW_ORIGIN, BOW_START_SPOT, GUN_ORIGIN, GUN_START_SPOT};
use vp_sim::minigame::{CharacterId, MinigameId};
use vp_sim::{Event, Input, Pose, Sim, Tuning, facing};

const DURATION_SECS: f32 = 12.0;
const SIM_HZ: usize = 72;
const TOTAL_TICKS: usize = (DURATION_SECS as usize) * SIM_HZ;
const DT: f32 = 1.0 / SIM_HZ as f32;
const TOTAL_AUDIO_FRAMES: usize = (DURATION_SECS as usize) * (SAMPLE_RATE as usize);
const MIN_RMS_DBFS: f32 = -45.0;
const MAX_PEAK_DBFS: f32 = -1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GameMode {
    Bow,
    Gun,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct CliArgs {
    out_path: PathBuf,
    game: GameMode,
}

fn usage() -> &'static str {
    "usage: playground-quest-audio <out.wav> game=bow|gun"
}

fn parse_args<I>(args: I) -> Result<CliArgs, String>
where
    I: IntoIterator<Item = String>,
{
    let mut it = args.into_iter();
    let out = it.next().ok_or_else(|| usage().to_owned())?;
    if out.is_empty() || out.contains('=') {
        return Err(format!("expected <out.wav> first; {}", usage()));
    }
    let mut game: Option<GameMode> = None;
    for arg in it {
        let Some((k, v)) = arg.split_once('=') else {
            return Err(format!("unexpected argument '{arg}'; {}", usage()));
        };
        match k {
            "game" => {
                game = Some(match v {
                    "bow" => GameMode::Bow,
                    "gun" => GameMode::Gun,
                    _ => {
                        return Err(format!(
                            "invalid game='{v}' (expected bow|gun); {}",
                            usage()
                        ));
                    }
                });
            }
            _ => return Err(format!("unknown option '{k}'; {}", usage())),
        }
    }
    let game = game.ok_or_else(|| format!("missing game=bow|gun; {}", usage()))?;
    Ok(CliArgs {
        out_path: PathBuf::from(out),
        game,
    })
}

struct ScriptCue {
    tick: usize,
    event: Event,
    pos: Option<Vec3>,
    gain: f32,
}

fn sec_to_tick(secs: f32) -> usize {
    (secs * SIM_HZ as f32).round() as usize
}

fn bow_cues() -> Vec<ScriptCue> {
    let o = BOW_ORIGIN;
    vec![
        ScriptCue {
            tick: sec_to_tick(0.4),
            event: Event::DialogueNext {
                speaker: CharacterId::Maren,
            },
            pos: Some(o + Vec3::new(-1.8, 1.5, -2.6)),
            gain: 0.85,
        },
        ScriptCue {
            tick: sec_to_tick(3.5),
            event: Event::MinigameStart {
                id: MinigameId::Bow,
            },
            pos: None,
            gain: 0.95,
        },
        ScriptCue {
            tick: sec_to_tick(3.9),
            event: Event::Quiver { hand: 1, arrow: 0 },
            pos: Some(o + Vec3::new(0.25, 1.45, 0.1)),
            gain: 0.85,
        },
        ScriptCue {
            tick: sec_to_tick(4.15),
            event: Event::Nock { arrow: 0, bow: 0 },
            pos: Some(o + Vec3::new(0.0, 1.35, -0.35)),
            gain: 0.90,
        },
        ScriptCue {
            tick: sec_to_tick(4.45),
            event: Event::ArrowIgnite { arrow: 0 },
            pos: Some(vp_sim::bow_area::BRAZIER_FIRE_POS),
            gain: 0.95,
        },
        ScriptCue {
            tick: sec_to_tick(4.8),
            event: Event::Loose {
                arrow: 0,
                draw: 0.58,
                speed: 44.0,
            },
            pos: Some(o + Vec3::new(0.0, 1.45, -0.4)),
            gain: 1.0,
        },
        ScriptCue {
            tick: sec_to_tick(5.05),
            event: Event::ArrowHit {
                arrow: 0,
                hit: Some(1),
            },
            pos: Some(o + Vec3::new(-3.2, 1.1, -4.4)),
            gain: 0.95,
        },
        ScriptCue {
            tick: sec_to_tick(5.15),
            event: Event::BeaconLit { beacon: 0 },
            pos: Some(o + Vec3::new(-3.2, 1.2, -4.4)),
            gain: 1.0,
        },
        ScriptCue {
            tick: sec_to_tick(5.75),
            event: Event::RopeAttach {
                arrow: 1,
                target: Some(2),
            },
            pos: Some(o + Vec3::new(0.4, 0.9, -6.5)),
            gain: 0.95,
        },
        ScriptCue {
            tick: sec_to_tick(6.05),
            event: Event::RopePull {
                rope: 0,
                length: 2.2,
            },
            pos: Some(o + Vec3::new(0.1, 1.2, -2.5)),
            gain: 0.90,
        },
        ScriptCue {
            tick: sec_to_tick(6.35),
            event: Event::DrawbridgeDown { prop: 2 },
            pos: Some(o + Vec3::new(0.0, 0.2, -7.2)),
            gain: 1.0,
        },
        ScriptCue {
            tick: sec_to_tick(6.85),
            event: Event::Pull {
                hand: 1,
                prop: 3,
                distance: 4.5,
            },
            pos: Some(o + Vec3::new(4.2, 1.4, -4.0)),
            gain: 0.90,
        },
        ScriptCue {
            tick: sec_to_tick(7.15),
            event: Event::Catch {
                hand: 1,
                prop: 3,
                distance: 4.5,
            },
            pos: Some(o + Vec3::new(0.3, 1.3, -0.3)),
            gain: 0.90,
        },
        ScriptCue {
            tick: sec_to_tick(7.55),
            event: Event::Ignite { prop: 4 },
            pos: Some(o + Vec3::new(2.0, 0.9, -6.0)),
            gain: 0.95,
        },
        ScriptCue {
            tick: sec_to_tick(7.9),
            event: Event::BurnCollapse { prop: 4 },
            pos: Some(o + Vec3::new(2.0, 0.9, -6.0)),
            gain: 0.95,
        },
        ScriptCue {
            tick: sec_to_tick(8.25),
            event: Event::ZiplineRigged { zipline: 0 },
            pos: Some(o + Vec3::new(0.0, 1.8, -5.0)),
            gain: 0.95,
        },
        ScriptCue {
            tick: sec_to_tick(8.55),
            event: Event::ZiplineStart {
                from: o + Vec3::new(0.0, 1.6, -4.0),
                to: o + Vec3::new(0.0, 3.2, -16.0),
            },
            pos: Some(o + Vec3::new(0.0, 1.6, -4.0)),
            gain: 0.95,
        },
        ScriptCue {
            tick: sec_to_tick(8.95),
            event: Event::Loose {
                arrow: 2,
                draw: 0.60,
                speed: 45.0,
            },
            pos: Some(o + Vec3::new(0.0, 1.45, -0.4)),
            gain: 1.0,
        },
        ScriptCue {
            tick: sec_to_tick(9.2),
            event: Event::BeaconLit { beacon: 2 },
            pos: Some(o + Vec3::new(0.6, 2.5, -8.5)),
            gain: 1.0,
        },
        ScriptCue {
            tick: sec_to_tick(9.5),
            event: Event::MinigameWin {
                id: MinigameId::Bow,
                score: 1200,
            },
            pos: None,
            gain: 1.0,
        },
    ]
}

fn gun_cues() -> Vec<ScriptCue> {
    let o = GUN_ORIGIN;
    vec![
        ScriptCue {
            tick: sec_to_tick(0.4),
            event: Event::DialogueNext {
                speaker: CharacterId::Tinker7,
            },
            pos: Some(o + Vec3::new(1.8, 1.3, -2.6)),
            gain: 0.85,
        },
        ScriptCue {
            tick: sec_to_tick(3.5),
            event: Event::MinigameStart {
                id: MinigameId::Gun,
            },
            pos: None,
            gain: 0.95,
        },
        ScriptCue {
            tick: sec_to_tick(3.85),
            event: Event::Unstash {
                prop: 0,
                rounds: 10,
                left: 30,
            },
            pos: Some(o + Vec3::new(-0.3, 1.2, 0.1)),
            gain: 0.85,
        },
        ScriptCue {
            tick: sec_to_tick(4.1),
            event: Event::Seat { gun: 0, mag: 1 },
            pos: Some(o + Vec3::new(0.15, 1.25, -0.35)),
            gain: 0.95,
        },
        ScriptCue {
            tick: sec_to_tick(4.35),
            event: Event::Chamber {
                gun: 0,
                chambered: true,
            },
            pos: Some(o + Vec3::new(0.15, 1.28, -0.38)),
            gain: 0.95,
        },
        ScriptCue {
            tick: sec_to_tick(4.65),
            event: Event::Shot {
                hand: 1,
                gun: 0,
                hit: Some(2),
                distance: 3.8,
            },
            pos: Some(o + Vec3::new(0.18, 1.35, -0.45)),
            gain: 0.95,
        },
        ScriptCue {
            tick: sec_to_tick(4.78),
            event: Event::PadlockBreak {
                padlock: 2,
                door: 3,
            },
            pos: Some(o + Vec3::new(2.8, 1.2, -2.5)),
            gain: 0.95,
        },
        ScriptCue {
            tick: sec_to_tick(5.15),
            event: Event::Shot {
                hand: 1,
                gun: 0,
                hit: Some(4),
                distance: 5.0,
            },
            pos: Some(o + Vec3::new(0.18, 1.35, -0.45)),
            gain: 0.90,
        },
        ScriptCue {
            tick: sec_to_tick(5.26),
            event: Event::Shatter { prop: 4 },
            pos: Some(o + Vec3::new(-2.8, 1.1, -4.5)),
            gain: 0.95,
        },
        ScriptCue {
            tick: sec_to_tick(5.65),
            event: Event::DroneTelegraph {
                drone: 0,
                at: o + Vec3::new(-4.5, 2.2, -7.0),
            },
            pos: Some(o + Vec3::new(-4.5, 2.2, -7.0)),
            gain: 0.95,
        },
        ScriptCue {
            tick: sec_to_tick(6.0),
            event: Event::DroneShot {
                drone: 0,
                at: o + Vec3::new(-4.0, 2.1, -6.5),
            },
            pos: Some(o + Vec3::new(-4.0, 2.1, -6.5)),
            gain: 0.95,
        },
        ScriptCue {
            tick: sec_to_tick(6.25),
            event: Event::OrbShot {
                at: o + Vec3::new(-1.5, 1.7, -3.0),
            },
            pos: Some(o + Vec3::new(-1.5, 1.7, -3.0)),
            gain: 0.95,
        },
        ScriptCue {
            tick: sec_to_tick(6.55),
            event: Event::Shot {
                hand: 1,
                gun: 0,
                hit: None,
                distance: 7.0,
            },
            pos: Some(o + Vec3::new(0.18, 1.35, -0.45)),
            gain: 0.90,
        },
        ScriptCue {
            tick: sec_to_tick(6.65),
            event: Event::DroneHit { drone: 0, hp: 1 },
            pos: Some(o + Vec3::new(-3.2, 2.0, -6.0)),
            gain: 0.95,
        },
        ScriptCue {
            tick: sec_to_tick(6.95),
            event: Event::DroneDestroyed {
                drone: 0,
                at: o + Vec3::new(-2.8, 2.0, -5.8),
            },
            pos: Some(o + Vec3::new(-2.8, 2.0, -5.8)),
            gain: 1.0,
        },
        ScriptCue {
            tick: sec_to_tick(7.35),
            event: Event::ShieldHit { remaining: 2 },
            pos: None,
            gain: 0.85,
        },
        ScriptCue {
            tick: sec_to_tick(7.7),
            event: Event::Eject { gun: 0, mag: 1 },
            pos: Some(o + Vec3::new(0.12, 1.2, -0.35)),
            gain: 0.85,
        },
        ScriptCue {
            tick: sec_to_tick(7.95),
            event: Event::Seat { gun: 0, mag: 2 },
            pos: Some(o + Vec3::new(0.15, 1.25, -0.35)),
            gain: 0.95,
        },
        ScriptCue {
            tick: sec_to_tick(8.18),
            event: Event::Chamber {
                gun: 0,
                chambered: true,
            },
            pos: Some(o + Vec3::new(0.15, 1.28, -0.38)),
            gain: 0.95,
        },
        ScriptCue {
            tick: sec_to_tick(8.5),
            event: Event::Shot {
                hand: 1,
                gun: 0,
                hit: None,
                distance: 9.0,
            },
            pos: Some(o + Vec3::new(0.18, 1.35, -0.45)),
            gain: 0.95,
        },
        ScriptCue {
            tick: sec_to_tick(8.62),
            event: Event::CarrierWeakPoint {
                remaining: 1,
                at: o + Vec3::new(3.2, 2.8, -8.5),
            },
            pos: Some(o + Vec3::new(3.2, 2.8, -8.5)),
            gain: 1.0,
        },
        ScriptCue {
            tick: sec_to_tick(9.05),
            event: Event::Shot {
                hand: 1,
                gun: 0,
                hit: None,
                distance: 9.0,
            },
            pos: Some(o + Vec3::new(0.18, 1.35, -0.45)),
            gain: 0.95,
        },
        ScriptCue {
            tick: sec_to_tick(9.18),
            event: Event::CarrierDestroyed {
                at: o + Vec3::new(2.6, 2.9, -8.2),
            },
            pos: Some(o + Vec3::new(2.6, 2.9, -8.2)),
            gain: 1.0,
        },
        ScriptCue {
            tick: sec_to_tick(9.5),
            event: Event::MinigameWin {
                id: MinigameId::Gun,
                score: 1500,
            },
            pos: None,
            gain: 1.0,
        },
    ]
}

fn live_event_pos(ev: &Event) -> Option<Vec3> {
    match *ev {
        Event::HookRefused { at, .. }
        | Event::DroneTelegraph { at, .. }
        | Event::DroneShot { at, .. }
        | Event::DroneDestroyed { at, .. }
        | Event::CarrierWeakPoint { at, .. }
        | Event::CarrierDestroyed { at }
        | Event::OrbShot { at } => Some(at),
        Event::ZiplineStart { from, .. } => Some(from),
        _ => None,
    }
}

fn render_session(game: GameMode) -> Vec<f32> {
    let mut sim = Sim::new(Tuning::default());
    let mut mixer = OfflineMixer::new();

    let (area_music, voice, ambient_loop, start_spot, cues) = match game {
        GameMode::Bow => (
            AreaMusic::Bow,
            CharacterVoice::Maren,
            LoopKind::MountainWind,
            BOW_START_SPOT,
            bow_cues(),
        ),
        GameMode::Gun => (
            AreaMusic::Gun,
            CharacterVoice::Tinker7,
            LoopKind::DepotHum,
            GUN_START_SPOT,
            gun_cues(),
        ),
    };

    let head_base = start_spot + Vec3::Y * 1.6;
    let initial_head = Pose::at(head_base);
    mixer.push(AudioCommand::SetListener(initial_head));
    mixer.push(AudioCommand::SetMusic {
        area: area_music,
        mood: MusicMood::Intro,
    });
    // Slot 0: continuous area ambient bed anchored at listener height.
    mixer.push(AudioCommand::SetLoop {
        slot: 0,
        kind: ambient_loop,
        pos: head_base,
        vel: Vec3::ZERO,
        gain: 0.42,
    });

    if game == GameMode::Bow {
        // Slot 1: crackling watchtower brazier fire loop.
        mixer.push(AudioCommand::SetLoop {
            slot: 1,
            kind: LoopKind::Fire,
            pos: vp_sim::bow_area::BRAZIER_FIRE_POS,
            vel: Vec3::ZERO,
            gain: 0.55,
        });
    }

    let mut cue_idx = 0usize;
    let mut speech_on = false;
    let mut rendered_frames = 0usize;
    let mut samples = Vec::with_capacity(TOTAL_AUDIO_FRAMES * 2);

    let intro_end_tick = sec_to_tick(3.5);
    let win_tick = sec_to_tick(9.5);

    for tick in 0..TOTAL_TICKS {
        let t = tick as f32 * DT;

        // Subtle realistic head look-around during the session.
        let look_yaw = (t * 0.65).sin() * 0.28;
        let head = Pose::new(head_base, facing(look_yaw));
        mixer.push(AudioCommand::SetListener(head));

        // Keep ambient bed centered on player.
        mixer.push(AudioCommand::SetLoop {
            slot: 0,
            kind: ambient_loop,
            pos: head.position,
            vel: Vec3::ZERO,
            gain: 0.42,
        });

        // Music mood transitions: Intro -> Gameplay -> Victory.
        if tick == intro_end_tick {
            mixer.push(AudioCommand::SetMusic {
                area: area_music,
                mood: MusicMood::Gameplay,
            });
        } else if tick == win_tick {
            mixer.push(AudioCommand::SetMusic {
                area: area_music,
                mood: MusicMood::Victory,
            });
        }

        // Character speech windows (activates voice babble + -9 dB music ducking).
        let want_speech =
            (0.6..2.5).contains(&t) || (6.1..7.0).contains(&t) || (9.8..11.2).contains(&t);
        if want_speech != speech_on {
            speech_on = want_speech;
            mixer.push(AudioCommand::Speak {
                voice,
                active: speech_on,
            });
        }

        // Dynamic localized loops during gameplay.
        match game {
            GameMode::Bow => {
                if tick == sec_to_tick(5.2) {
                    // Beacon 1 roaring fire loop on the watchtower spur.
                    mixer.push(AudioCommand::SetLoop {
                        slot: 2,
                        kind: LoopKind::Fire,
                        pos: BOW_ORIGIN + Vec3::new(-3.2, 1.0, -4.4),
                        vel: Vec3::ZERO,
                        gain: 0.50,
                    });
                }
            }
            GameMode::Gun => {
                if (3.6..9.18).contains(&t) {
                    // Sweeping security drone hum with radial velocity for Doppler shift.
                    let phase = (t - 3.6) * 1.45;
                    let drone_pos =
                        GUN_ORIGIN + Vec3::new(phase.sin() * 5.5, 2.2, -7.5 + phase.cos() * 3.5);
                    let drone_vel =
                        Vec3::new(phase.cos() * 5.5 * 1.45, 0.0, -phase.sin() * 3.5 * 1.45);
                    mixer.push(AudioCommand::SetLoop {
                        slot: 1,
                        kind: LoopKind::DroneHum,
                        pos: drone_pos,
                        vel: drone_vel,
                        gain: 0.55,
                    });
                } else if tick == sec_to_tick(9.18) {
                    mixer.push(AudioCommand::ClearLoop { slot: 1 });
                }
            }
        }

        // Step vp_sim at 72 Hz and forward any live simulation events.
        let input = Input {
            head,
            ..Input::default()
        };
        sim.advance(DT, &input);
        for ev in &sim.events {
            mixer.push(AudioCommand::TriggerSfx {
                id: event_to_sound(ev),
                pos: live_event_pos(ev),
                gain: 0.85,
            });
        }

        // Fire scripted showcase events at their scheduled ticks via event_to_sound.
        while cue_idx < cues.len() && cues[cue_idx].tick == tick {
            let cue = &cues[cue_idx];
            mixer.push(AudioCommand::TriggerSfx {
                id: event_to_sound(&cue.event),
                pos: cue.pos,
                gain: cue.gain,
            });
            cue_idx += 1;
        }

        // Render the exact integer slice of 48 kHz frames for this 72 Hz tick.
        let target_frames = ((tick + 1) * TOTAL_AUDIO_FRAMES) / TOTAL_TICKS;
        let step_frames = target_frames - rendered_frames;
        let block = mixer.render_frames(step_frames);
        samples.extend_from_slice(&block);
        rendered_frames = target_frames;
    }

    samples
}

fn run(cli: CliArgs) -> Result<(), String> {
    let samples = render_session(cli.game);
    write_wav(&cli.out_path, SAMPLE_RATE, &samples)?;
    let (rms_dbfs, peak_dbfs) = measure_dbfs(&samples);
    let duration = (samples.len() / 2) as f32 / SAMPLE_RATE as f32;
    println!(
        "wrote {}: duration={duration:.2} s, rms_dbfs={rms_dbfs:.2}, peak_dbfs={peak_dbfs:.2}",
        cli.out_path.display()
    );
    if rms_dbfs < MIN_RMS_DBFS {
        return Err(format!(
            "output too quiet: rms_dbfs={rms_dbfs:.2} < {MIN_RMS_DBFS:.1}"
        ));
    }
    if peak_dbfs > MAX_PEAK_DBFS {
        return Err(format!(
            "output clipped/too hot: peak_dbfs={peak_dbfs:.2} > {MAX_PEAK_DBFS:.1}"
        ));
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let cli = parse_args(std::env::args().skip(1))?;
    run(cli)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_args_valid_and_invalid() {
        let bow = parse_args(["shots/bow.wav".into(), "game=bow".into()]).expect("valid bow args");
        assert_eq!(bow.out_path, PathBuf::from("shots/bow.wav"));
        assert_eq!(bow.game, GameMode::Bow);

        let gun = parse_args(["shots/gun.wav".into(), "game=gun".into()]).expect("valid gun args");
        assert_eq!(gun.out_path, PathBuf::from("shots/gun.wav"));
        assert_eq!(gun.game, GameMode::Gun);

        assert!(parse_args([]).is_err());
        assert!(parse_args(["out.wav".into()]).is_err());
        assert!(parse_args(["out.wav".into(), "game=hub".into()]).is_err());
        assert!(parse_args(["game=bow".into(), "out.wav".into()]).is_err());
        assert!(parse_args(["out.wav".into(), "game=bow".into(), "foo=bar".into()]).is_err());
    }
}
