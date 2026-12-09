//! Holodeck's own sounds: what the story sounds like (the deck making and
//! unmaking things, the power going, the log going home, the form), the
//! land's loops (the river, the rain, the wind, the threshold's hum), and
//! the recorded lines. The hands' and props' sounds are the playground's
//! (`vp_quest::play::event_sfx`).
//!
//! `play` calls these every frame and sends what they return to the
//! mixer; `holodeck-quest-audio` renders the same commands to a WAV to
//! listen to without a headset.

use glam::Vec3;
use hd_sim::lines::{LINES, Speaker};
use hd_sim::{Beat, Game, GameEvent, level};
use vp_audio::{AudioCommand, ClipBank, LoopKind, SoundId, load_clips_for};
use vp_sim::Pose;

/// The loop slots this game uses (the mixer has a few).
pub const SLOT_WIND: u8 = 0;
pub const SLOT_RIVER: u8 = 1;
pub const SLOT_RAIN: u8 = 2;
pub const SLOT_THRESHOLD: u8 = 3;
pub const SLOT_POUR: u8 = 4;

/// Index of script line `id` in [`LINES`], for [`AudioCommand::SayLine`].
pub fn line_index(id: &str) -> Option<u16> {
    LINES.iter().position(|l| l.id == id).map(|i| i as u16)
}

/// Loads Holodeck's recorded voice clips (`voices/index.json` +
/// `voices/<id>.wav`) into `bank`, returning how many matched [`LINES`].
pub fn load_voice_clips(bank: &ClipBank, read: &dyn Fn(&str) -> Option<Vec<u8>>) -> usize {
    let script: Vec<(&str, &str)> = LINES.iter().map(|l| (l.id, l.text)).collect();
    load_clips_for(bank, &script, read)
}

/// Where a line's speaker is heard from: Tamsin stands at her projection
/// spot while inside an active deck, or speaks from the player's wrist
/// outside it; the surveyor calls from where she is, the hut's porch or its roof.
pub fn speaker_pos(game: &Game, speaker: Speaker, head: Pose) -> Vec3 {
    match speaker {
        Speaker::Guide => {
            if level::in_deck(head.position) && game.guide().presence > 0.1 {
                level::GUIDE_SPOT + Vec3::Y * 1.55
            } else {
                head.position + head.rotation * Vec3::new(-0.22, -0.28, -0.32)
            }
        }
        Speaker::Surveyor => game.surveyor().at + Vec3::Y * 1.6,
    }
}

/// The sound of signing the Dissolution Incident Form: a rubber stamp on paper.
pub fn form_signed(pos: Option<Vec3>) -> AudioCommand {
    AudioCommand::TriggerSfx {
        id: SoundId::FormStamp,
        pos,
        gain: 0.9,
    }
}

/// The one-shot sounds of this frame's story events (`game.events`), with
/// the ears at `head`.
pub fn story_sounds(game: &Game, head: Pose) -> Vec<AudioCommand> {
    let mut cmds = Vec::new();
    for &ev in &game.events {
        match ev {
            GameEvent::Dissolved { at, .. } => cmds.push(AudioCommand::TriggerSfx {
                id: SoundId::DeckDissolve,
                pos: Some(at),
                gain: 0.85,
            }),
            GameEvent::Made { at, .. } => cmds.push(AudioCommand::TriggerSfx {
                id: SoundId::DeckMake,
                pos: Some(at),
                gain: 0.75,
            }),
            GameEvent::PowerLost => cmds.push(AudioCommand::TriggerSfx {
                id: SoundId::PowerLost,
                pos: None,
                gain: 0.95,
            }),
            GameEvent::Lodged => cmds.push(AudioCommand::TriggerSfx {
                id: SoundId::LogLodged,
                pos: Some(level::MOUTH),
                gain: 1.0,
            }),
            GameEvent::Reconstituted => cmds.push(AudioCommand::TriggerSfx {
                id: SoundId::Reconstituted,
                pos: Some(head.position),
                gain: 0.85,
            }),
            GameEvent::Beat(Beat::Saved) => cmds.push(AudioCommand::TriggerSfx {
                id: SoundId::SavedRelief,
                pos: None,
                gain: 0.80,
            }),
            GameEvent::Beat(_) | GameEvent::Said(_) | GameEvent::Freed => {}
        }
    }
    cmds
}

/// The loops as they should be now: the river from the water, rain and
/// wind with the storm (`storm` 0..1, `play::Play::storm`), the
/// threshold's hum while the deck has power, and water pouring down the
/// cut into the hollow until the log lodges.
pub fn ambience(game: &Game, storm: f32, head: Pose) -> Vec<AudioCommand> {
    let storm = storm.clamp(0.0, 1.0);
    let inside = level::in_deck(head.position);
    let indoor_muffle = if inside { 0.45 } else { 1.0 };

    let river_pos = Vec3::new(
        head.position.x.clamp(level::RIVER_X.0, level::RIVER_X.1),
        level::WATER_Y,
        head.position.z.clamp(level::GROUND.0.y, level::GROUND.1.y),
    );
    let mut cmds = vec![AudioCommand::SetLoop {
        slot: SLOT_RIVER,
        kind: LoopKind::JungleRiver,
        pos: river_pos,
        vel: Vec3::ZERO,
        gain: 0.50 * indoor_muffle,
    }];

    if storm > 0.02 {
        cmds.push(AudioCommand::SetLoop {
            slot: SLOT_RAIN,
            kind: LoopKind::Rain,
            pos: head.position + Vec3::Y * 2.5,
            vel: Vec3::ZERO,
            gain: (0.07 + 0.21 * storm) * indoor_muffle,
        });
        cmds.push(AudioCommand::SetLoop {
            slot: SLOT_WIND,
            kind: LoopKind::MountainWind,
            pos: head.position + Vec3::new(6.0, 4.0, 0.0),
            vel: Vec3::ZERO,
            gain: (0.14 + 0.50 * storm) * indoor_muffle,
        });
    } else {
        cmds.push(AudioCommand::ClearLoop { slot: SLOT_RAIN });
        cmds.push(AudioCommand::ClearLoop { slot: SLOT_WIND });
    }

    if game.power() {
        let threshold_pos = Vec3::new(
            level::THRESHOLD_X,
            1.1,
            0.5 * (level::ARCH_Z.0 + level::ARCH_Z.1),
        );
        cmds.push(AudioCommand::SetLoop {
            slot: SLOT_THRESHOLD,
            kind: LoopKind::ThresholdHum,
            pos: threshold_pos,
            vel: Vec3::ZERO,
            gain: 0.48,
        });
    } else {
        cmds.push(AudioCommand::ClearLoop {
            slot: SLOT_THRESHOLD,
        });
    }

    if !game.power() && !game.lodged() {
        let pour_pos = Vec3::new(
            0.5 * (level::CUT_A.0.x + level::CUT_A.1.x),
            level::BED_Y,
            head.position.z.clamp(level::CUT_A.0.y, level::CUT_B.1.y),
        );
        cmds.push(AudioCommand::SetLoop {
            slot: SLOT_POUR,
            kind: LoopKind::WaterPour,
            pos: pour_pos,
            vel: Vec3::ZERO,
            gain: 0.38 * indoor_muffle,
        });
    } else {
        cmds.push(AudioCommand::ClearLoop { slot: SLOT_POUR });
    }

    cmds
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;

    use vp_audio::{OfflineMixer, SAMPLE_RATE, measure_dbfs};
    use vp_sim::Tuning;

    use super::*;

    #[test]
    fn line_index_covers_every_line() {
        for (idx, l) in LINES.iter().enumerate() {
            assert_eq!(line_index(l.id), Some(idx as u16));
        }
        assert_eq!(line_index("no.such.line"), None);
    }

    #[test]
    fn story_sounds_maps_all_story_events() {
        let mut g = Game::new(Tuning::default());
        let head = Pose::at(level::START + Vec3::Y * 1.6);
        g.events = vec![
            GameEvent::Dissolved {
                prop: 0,
                at: Vec3::new(3.6, 1.0, 1.0),
            },
            GameEvent::Made {
                prop: 1,
                at: Vec3::new(0.0, 1.5, -1.0),
            },
            GameEvent::PowerLost,
            GameEvent::Lodged,
            GameEvent::Reconstituted,
            GameEvent::Beat(Beat::Saved),
        ];
        let cmds = story_sounds(&g, head);
        let ids: Vec<SoundId> = cmds
            .into_iter()
            .filter_map(|c| match c {
                AudioCommand::TriggerSfx { id, .. } => Some(id),
                _ => None,
            })
            .collect();
        assert_eq!(
            ids,
            vec![
                SoundId::DeckDissolve,
                SoundId::DeckMake,
                SoundId::PowerLost,
                SoundId::LogLodged,
                SoundId::Reconstituted,
                SoundId::SavedRelief,
            ]
        );
    }

    #[test]
    fn ambience_tracks_power_storm_and_lodged() {
        let mut g = Game::new(Tuning::default());
        let head = Pose::at(level::HAUL_SPOT + Vec3::Y * 1.6);
        let has_loop = |cmds: &[AudioCommand], slot: u8, kind: LoopKind| {
            cmds.iter().any(
                |c| matches!(*c, AudioCommand::SetLoop { slot: s, kind: k, .. } if s == slot && k == kind),
            )
        };
        let cleared = |cmds: &[AudioCommand], slot: u8| {
            cmds.iter()
                .any(|c| matches!(*c, AudioCommand::ClearLoop { slot: s } if s == slot))
        };

        // Power on, no storm: river + threshold active; rain, wind, pour cleared.
        let c1 = ambience(&g, 0.0, head);
        assert!(has_loop(&c1, SLOT_RIVER, LoopKind::JungleRiver));
        assert!(has_loop(&c1, SLOT_THRESHOLD, LoopKind::ThresholdHum));
        assert!(cleared(&c1, SLOT_RAIN));
        assert!(cleared(&c1, SLOT_WIND));
        assert!(cleared(&c1, SLOT_POUR));

        // Incident: power off, storm 0.8 -> threshold cleared; rain, wind, pour active.
        g.skip_to(Beat::River);
        let c2 = ambience(&g, 0.8, head);
        assert!(has_loop(&c2, SLOT_RIVER, LoopKind::JungleRiver));
        assert!(has_loop(&c2, SLOT_RAIN, LoopKind::Rain));
        assert!(has_loop(&c2, SLOT_WIND, LoopKind::MountainWind));
        assert!(has_loop(&c2, SLOT_POUR, LoopKind::WaterPour));
        assert!(cleared(&c2, SLOT_THRESHOLD));

        // Saved: lodged -> pour cleared.
        g.skip_to(Beat::Saved);
        let c3 = ambience(&g, 0.4, head);
        assert!(has_loop(&c3, SLOT_RIVER, LoopKind::JungleRiver));
        assert!(cleared(&c3, SLOT_POUR));
    }

    #[test]
    fn load_voice_clips_loads_holodeck_audio() {
        let audio_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../audio");
        let bank = Arc::new(ClipBank::new(LINES.len()));
        let loaded = load_voice_clips(&bank, &vp_audio::clips::read_from(audio_dir));
        assert_eq!(
            loaded,
            LINES.len(),
            "expected all {} Holodeck voice clips loaded",
            LINES.len()
        );

        let mut mixer = OfflineMixer::with_clips(Arc::clone(&bank));
        let head = Pose::at(level::START + Vec3::Y * 1.6);
        mixer.push(AudioCommand::SetListener(head));
        mixer.push(AudioCommand::SayLine {
            line: line_index("arrive.1").unwrap(),
            pos: level::GUIDE_SPOT + Vec3::Y * 1.55,
        });
        let samples = mixer.render_frames(SAMPLE_RATE as usize);
        let (rms, peak) = measure_dbfs(&samples);
        assert!(rms > -45.0, "arrive.1 voice too quiet: {rms:.2} dBFS");
        assert!(peak <= -1.0, "arrive.1 voice clipped: {peak:.2} dBFS");
    }
}
