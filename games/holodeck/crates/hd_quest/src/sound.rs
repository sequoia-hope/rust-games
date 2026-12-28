//! Holodeck's own sounds: what the story sounds like (the shuttle
//! touching down, its hatch, the stamp at the desk, the watch's strap,
//! Deck 7's door and the range's gate, the bell, the program going out,
//! lunch landing everywhere), the land's loops (the river, the range's
//! wind, the shuttle's engines, the atrium's air), and the recorded
//! lines. The hands' and props' sounds are the playground's
//! (`vp_quest::play::event_sfx`).
//!
//! Level 1's sounds are stand-ins from what `vp_audio` already has
//! (DECISIONS H30 lists which event got which); none was made for it.
//!
//! `play` calls these every frame and sends what they return to the
//! mixer; `holodeck-quest-audio` renders the same commands to a WAV to
//! listen to without a headset.

use glam::Vec3;
use hd_sim::lines::{LINES, Speaker};
use hd_sim::{Game, GameEvent, level};
use vp_audio::{AudioCommand, ClipBank, LoopKind, SoundId, load_clips_for};
use vp_sim::Pose;

/// The loop slots this game uses (the mixer has a few).
pub const SLOT_WIND: u8 = 0;
pub const SLOT_RIVER: u8 = 1;
pub const SLOT_RAIN: u8 = 2;
pub const SLOT_THRESHOLD: u8 = 3;
pub const SLOT_POUR: u8 = 4;
/// The shuttle's engines, heard in the cabin on the way down.
pub const SLOT_ENGINE: u8 = 5;
/// The atrium's air: a big room with machines in it.
pub const SLOT_ROOM: u8 = 6;

/// The river is heard this far from its bank at full strength, and not at
/// all from this far, m.
const RIVER_NEAR: f32 = 16.0;
const RIVER_FAR: f32 = 34.0;
/// The intercom in the cabin: over the hatch, where the pilot's voice
/// comes from, from the cabin's floor.
const INTERCOM: Vec3 = Vec3::new(0.0, 2.15, level::CABIN_HALF.y - 0.05);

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

/// Where a line's speaker is heard from: Tamsin from where she stands
/// when she is there to see (in the range, in the room after), else from
/// the player's wrist; the pilot from the intercom over the cabin's
/// hatch; the clerk from behind the desk; the cook from behind the
/// counter.
pub fn speaker_pos(game: &Game, speaker: Speaker, head: Pose) -> Vec3 {
    match speaker {
        Speaker::Guide => {
            let g = game.guide();
            if g.presence > 0.1 && (g.at - head.position).length() < 25.0 {
                g.at + Vec3::Y * 1.55
            } else {
                head.position + head.rotation * Vec3::new(-0.22, -0.28, -0.32)
            }
        }
        Speaker::Pilot => level::CABIN + INTERCOM,
        Speaker::Clerk => level::CLERK + Vec3::Y * 1.5,
        Speaker::Cook => level::COOK + Vec3::Y * 1.5,
    }
}

/// The one-shot sounds of this frame's story events (`game.events`), with
/// the ears at `head`.
pub fn story_sounds(game: &Game, head: Pose) -> Vec<AudioCommand> {
    let mut cmds = Vec::new();
    let mut sfx =
        |id, pos: Option<Vec3>, gain| cmds.push(AudioCommand::TriggerSfx { id, pos, gain });
    for &ev in &game.events {
        match ev {
            // What goes with the program has the program's own sound, all
            // round (below); and nothing is made with a sound: the range
            // is a place, not a trick, until it ends.
            GameEvent::Dissolved { .. } | GameEvent::Made { .. } => {}
            // DECISIONS H30: stand-ins, each where it happens.
            // The pad comes up under the cabin's floor.
            GameEvent::Touchdown => sfx(
                SoundId::ShuttleTouchdown,
                Some(Vec3::new(head.position.x, level::CABIN.y, head.position.z)),
                1.0,
            ),
            // The hatch: its seal, then the slab swinging up and out.
            GameEvent::HatchOpened => sfx(
                SoundId::HatchOpen,
                Some(level::hatch_pose(0.0).position),
                0.9,
            ),
            // The clerk's stamp on the sheet, and the desk taking it.
            GameEvent::Signed { .. } => {
                sfx(SoundId::FormStamp, Some(level::SHEET.center), 0.7);
                sfx(SoundId::SignedChime, Some(level::SHEET.center), 0.8);
            }
            // The watch set down on the desk.
            GameEvent::WatchOut { at } => sfx(SoundId::Seat, Some(at), 0.7),
            // Its strap closing on the wrist, and the watch waking.
            GameEvent::WatchOn { hand } => sfx(
                SoundId::WatchOn,
                game.sim.hand_views()[hand]
                    .pose
                    .map(|p| p.apply(level::WRIST)),
                0.9,
            ),
            // Deck 7's door, sliding into the wall or out of it; the
            // range's gate, as like it as one door is to another.
            GameEvent::Door { .. } => {
                sfx(SoundId::DeckDoor, Some(level::door_pose(0.5).position), 0.8)
            }
            GameEvent::Gate { .. } => {
                sfx(SoundId::DeckDoor, Some(level::gate_pose(0.5).position), 0.8)
            }
            // The bell: a clang and its ring, from the ridge.
            GameEvent::BellRung { at } => {
                sfx(SoundId::ArrowHit, Some(at), 1.0);
                sfx(SoundId::SignedChime, Some(at), 1.0);
            }
            // The case bursting open at the feet.
            GameEvent::BirdsOut { at } => sfx(SoundId::Unstash, Some(at), 0.9),
            // The program going out, all round: the one sound of the deck
            // the day has.
            GameEvent::ProgramEnding => sfx(SoundId::ProgramEnd, None, 0.85),
            // Lunch: a handful scooped up, softly; one landing, harder
            // when thrown; a mouthful.
            GameEvent::Scoop { at, .. } => sfx(SoundId::Crush, Some(at), 0.25),
            GameEvent::Splat { at, hard, .. } => {
                sfx(SoundId::Crush, Some(at), if hard { 0.8 } else { 0.5 })
            }
            GameEvent::Bite { at, .. } => sfx(SoundId::Crush, Some(at), 0.3),
            // A thing set back where it belongs, quietly.
            GameEvent::PutBack { at, .. } => sfx(SoundId::Stash, Some(at), 0.5),
            // The belt: the suckers where the tentacle is, the rocks where
            // they land.
            GameEvent::Mine(m) => {
                use hd_sim::mine::MineEvent as M;
                let tip = |h: usize| game.tentacles()[h].as_ref().map(|t| t.tip());
                match m {
                    M::Fired { hand } => sfx(SoundId::Click, tip(hand), 0.4),
                    M::Bit { hand, .. } => sfx(SoundId::Grab, tip(hand), 0.9),
                    M::LetGo { hand, .. } => sfx(SoundId::Release, tip(hand), 0.6),
                    M::Binned {
                        right: true, at, ..
                    } => sfx(SoundId::Catch, Some(at), 0.9),
                    M::Binned {
                        right: false, at, ..
                    }
                    | M::Lost { at, .. } => sfx(SoundId::Bump, Some(at), 0.6),
                    M::Started | M::Ended | M::Quickened => sfx(SoundId::ButtonOn, None, 0.6),
                    M::Whiffed { .. } => {}
                }
            }
            GameEvent::Climb(c) => {
                use hd_sim::climb::ClimbEvent as C;
                let palm = |h: usize| Some(game.sim.palm(h));
                match c {
                    C::Gripped { hand } => sfx(SoundId::Grab, palm(hand), 0.8),
                    C::LetGo => sfx(SoundId::Release, None, 0.5),
                    C::Fell { fell, at } => {
                        sfx(SoundId::Bump, Some(at), (0.4 + 0.1 * fell).min(1.0))
                    }
                    C::ToppedOut { at } => sfx(SoundId::Catch, Some(at), 0.6),
                    C::PullBegan { .. } => sfx(SoundId::ButtonOn, None, 0.5),
                    C::PullEnded { .. } => sfx(SoundId::Bump, None, 0.4),
                    C::Flagged { hand } => sfx(SoundId::ButtonOn, palm(hand), 0.8),
                    C::Stage(_) => {}
                }
            }
            GameEvent::Beat(_)
            | GameEvent::Said(_)
            | GameEvent::Moved { .. }
            | GameEvent::ProgramStarted
            | GameEvent::ProgramEnded => {}
        }
    }
    cmds
}

/// The loops as they should be now: the river from the water, where it
/// can be heard (not in the shuttle, faintly through the pavilion's
/// glass, not from far off); the wind over the range while the player is
/// in it; the shuttle's engines on the way down; the atrium's air.
/// `head` is the head in the simulation: on the way down the land's
/// sounds are placed from where the cabin is shown ([`Game::descent`]).
pub fn ambience(game: &Game, head: Pose) -> Vec<AudioCommand> {
    let at = head.position;
    let inside = level::in_deck(at);
    // How much of the outdoors is heard: nothing in the shuttle until its
    // hatch opens, little behind the atrium's glass, less in the deck.
    let cabin = level::in_cabin(at);
    let open_air = if game.descent().is_some() {
        0.0
    } else if cabin {
        game.hatch()
    } else if level::in_atrium(at) || level::in_cafe(at) {
        0.3
    } else if inside {
        0.45
    } else {
        1.0
    };

    let river_pos = Vec3::new(
        at.x.clamp(level::RIVER_X.0, level::RIVER_X.1),
        level::WATER_Y,
        at.z.clamp(level::LAND.0.y, level::LAND.1.y),
    );
    let away = (river_pos - at).length();
    let near = 1.0 - ((away - RIVER_NEAR) / (RIVER_FAR - RIVER_NEAR)).clamp(0.0, 1.0);
    let river = 0.50 * open_air * near;
    let mut cmds = Vec::new();
    if river > 0.005 {
        cmds.push(AudioCommand::SetLoop {
            slot: SLOT_RIVER,
            kind: LoopKind::JungleRiver,
            pos: river_pos,
            vel: Vec3::ZERO,
            gain: river,
        });
    } else {
        cmds.push(AudioCommand::ClearLoop { slot: SLOT_RIVER });
    }
    // The engines: in the cabin on the way down, running down after the
    // pad comes up, gone by the time the hatch is open.
    let engine = match game.descent() {
        Some(off) => 0.5 + 0.3 * (off.length() / level::DESCENT_FROM.length()).min(1.0),
        None if cabin => 0.5 * (1.0 - game.hatch()),
        None => 0.0,
    };
    if engine > 0.005 {
        cmds.push(AudioCommand::SetLoop {
            slot: SLOT_ENGINE,
            kind: LoopKind::ShuttleCabin,
            pos: level::CABIN + Vec3::new(0.0, 0.2, -level::CABIN_HALF.y),
            vel: Vec3::ZERO,
            gain: engine,
        });
    } else {
        cmds.push(AudioCommand::ClearLoop { slot: SLOT_ENGINE });
    }
    // The atrium and the cafeteria: the murmur of the people in it, from
    // the middle of the hall overhead.
    if level::in_atrium(at) || level::in_cafe(at) {
        let (lo, hi) = level::ATRIUM;
        cmds.push(AudioCommand::SetLoop {
            slot: SLOT_ROOM,
            kind: LoopKind::CrowdMurmur,
            pos: Vec3::new(
                0.5 * (lo.x + hi.x),
                level::ATRIUM_HEIGHT - 1.0,
                0.5 * (lo.y + hi.y),
            ),
            vel: Vec3::ZERO,
            gain: if level::in_cafe(at) { 0.2 } else { 0.35 },
        });
    } else {
        cmds.push(AudioCommand::ClearLoop { slot: SLOT_ROOM });
    }
    // The range: wind across open country, from upwind, going quiet as
    // the program goes out.
    if level::in_program(at) {
        cmds.push(AudioCommand::SetLoop {
            slot: SLOT_WIND,
            kind: LoopKind::MountainWind,
            pos: at + Vec3::new(-8.0, 5.0, -6.0),
            vel: Vec3::ZERO,
            gain: 0.22 * (1.0 - game.program_fade()),
        });
    } else {
        cmds.push(AudioCommand::ClearLoop { slot: SLOT_WIND });
    }
    for slot in [SLOT_RAIN, SLOT_THRESHOLD, SLOT_POUR] {
        cmds.push(AudioCommand::ClearLoop { slot });
    }
    cmds
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;

    use hd_sim::Beat;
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
    fn every_event_of_level_one_makes_a_sound_where_it_happens() {
        let g = {
            let mut g = Game::new(Tuning::default());
            g.events = vec![
                GameEvent::Touchdown,
                GameEvent::HatchOpened,
                GameEvent::Signed { tidy: true },
                GameEvent::WatchOut {
                    at: level::WATCH_SPOT,
                },
                GameEvent::WatchOn { hand: vp_sim::LEFT },
                GameEvent::Door { open: true },
                GameEvent::Gate { open: false },
                GameEvent::ProgramStarted,
                GameEvent::BirdsOut {
                    at: level::CASE_SPOT,
                },
                GameEvent::BellRung { at: level::BELL },
                GameEvent::ProgramEnding,
                GameEvent::ProgramEnded,
                GameEvent::Dissolved {
                    prop: 0,
                    at: level::START,
                },
                GameEvent::Scoop {
                    food: hd_sim::level::Food::Carrots,
                    n: 5,
                    at: level::pan_spot(hd_sim::level::Food::Carrots),
                },
                GameEvent::Splat {
                    food: hd_sim::level::Food::Tofu,
                    at: level::pan_spot(hd_sim::level::Food::Tofu),
                    hard: true,
                },
                GameEvent::Bite {
                    food: hd_sim::level::Food::Salad,
                    at: level::seat(0) + Vec3::Y * 1.5,
                },
                GameEvent::PutBack {
                    prop: 0,
                    at: level::PEN_SPOT,
                },
            ];
            g
        };
        let head = Pose::at(level::CABIN_START + Vec3::Y * 1.6);
        let heard: Vec<(SoundId, Option<Vec3>)> = story_sounds(&g, head)
            .into_iter()
            .filter_map(|c| match c {
                AudioCommand::TriggerSfx { id, pos, gain } => {
                    assert!(gain > 0.0 && gain <= 1.0, "{id:?} at {gain}");
                    Some((id, pos))
                }
                _ => None,
            })
            .collect();
        let ids: Vec<SoundId> = heard.iter().map(|h| h.0).collect();
        assert_eq!(
            ids,
            vec![
                SoundId::ShuttleTouchdown,
                SoundId::HatchOpen,
                SoundId::FormStamp,
                SoundId::SignedChime,
                SoundId::Seat,
                SoundId::WatchOn,
                SoundId::DeckDoor,
                SoundId::DeckDoor,
                // Nothing as the program starts: the range is a place.
                SoundId::Unstash,
                SoundId::ArrowHit,
                SoundId::SignedChime,
                // The things the deck takes back make no sound of their
                // own: the program going out is the one sound.
                SoundId::ProgramEnd,
                // Lunch: a scoop, a handful let go of, a mouthful.
                SoundId::Crush,
                SoundId::Crush,
                SoundId::Crush,
                SoundId::Stash,
            ]
        );
        let at = |id: SoundId| heard.iter().find(|h| h.0 == id).and_then(|h| h.1);
        // The pad comes up under the feet; the hatch is the hatch; the
        // stamp is on the sheet; the door is the door.
        let floor = at(SoundId::ShuttleTouchdown).expect("placed");
        assert!((floor.y - level::CABIN.y).abs() < 1e-4 && level::in_cabin(floor + Vec3::Y));
        let hatch = at(SoundId::HatchOpen).expect("placed");
        assert!((hatch - level::hatch_pose(0.0).position).length() < 1e-4);
        assert_eq!(at(SoundId::FormStamp), Some(level::SHEET.center));
        assert_eq!(at(SoundId::Seat), Some(level::WATCH_SPOT));
        assert_eq!(at(SoundId::Stash), Some(level::PEN_SPOT));
        let door = at(SoundId::DeckDoor).expect("placed");
        assert!((door.x - level::THRESHOLD_X).abs() < 0.1);
        assert_eq!(at(SoundId::ArrowHit), Some(level::BELL));
        assert_eq!(at(SoundId::ProgramEnd), None, "the deck, all round");
    }

    #[test]
    fn the_pilot_speaks_from_the_intercom_the_clerk_from_the_desk_the_cook_from_the_counter() {
        let g = Game::new(Tuning::default());
        let head = Pose::at(level::CABIN_START + Vec3::Y * 1.6);
        let pilot = speaker_pos(&g, Speaker::Pilot, head);
        assert!(level::in_cabin(pilot), "{pilot}");
        assert!(pilot.y > level::CABIN.y + 1.9, "over the hatch: {pilot}");
        assert!((pilot - head.position).length() > 1.0, "not in the head");
        let clerk = speaker_pos(&g, Speaker::Clerk, head);
        assert!((clerk - (level::CLERK + Vec3::Y * 1.5)).length() < 1e-4);
        let cook = speaker_pos(&g, Speaker::Cook, head);
        assert!(level::in_cafe(cook));
    }

    #[test]
    fn the_river_and_the_wind_are_heard_only_where_they_make_sense() {
        let gain = |cmds: &[AudioCommand], slot: u8| {
            cmds.iter()
                .find_map(|c| match *c {
                    AudioCommand::SetLoop { slot: s, gain, .. } if s == slot => Some(gain),
                    AudioCommand::ClearLoop { slot: s } if s == slot => Some(0.0),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("slot {slot} is neither set nor cleared"))
        };
        let up = |at: Vec3| Pose::at(at + Vec3::Y * 1.6);
        // On the way down: the engines, and nothing of the land.
        let mut g = Game::new(Tuning::default());
        let air = ambience(&g, up(level::CABIN_START));
        assert_eq!(gain(&air, SLOT_RIVER), 0.0);
        assert_eq!(gain(&air, SLOT_THRESHOLD), 0.0);
        assert_eq!(gain(&air, SLOT_ROOM), 0.0);
        assert!(gain(&air, SLOT_ENGINE) > 0.2);
        // Landed, the hatch open: the engines are off, the river is
        // there (the pad is fourteen metres from the bank).
        g.skip_to(Beat::Disembark);
        let landed = ambience(&g, up(level::CABIN_START));
        assert_eq!(gain(&landed, SLOT_ENGINE), 0.0);
        assert!(gain(&landed, SLOT_RIVER) > 0.3);
        // Behind the atrium's glass it is faint, under the room's own air.
        g.skip_to(Beat::SignIn);
        let desk = ambience(&g, up(level::SIGN_SPOT));
        let (outside, inside) = (gain(&landed, SLOT_RIVER), gain(&desk, SLOT_RIVER));
        assert!(
            inside > 0.0 && inside < 0.5 * outside,
            "{inside} of {outside}"
        );
        assert!(gain(&desk, SLOT_ROOM) > 0.0);
        // Far from the water there is none.
        let west = ambience(&g, up(Vec3::new(-30.0, 0.0, -30.0)));
        assert_eq!(gain(&west, SLOT_RIVER), 0.0);
        assert_eq!(gain(&west, SLOT_ROOM), 0.0);
        // In the range: its wind, and no river (it is the program's
        // country, not the land's).
        g.skip_to(Beat::Drift);
        let range = ambience(&g, up(level::DRIFT_SPOT));
        assert_eq!(gain(&range, SLOT_RIVER), 0.0);
        assert!(gain(&range, SLOT_WIND) > 0.0);
        assert_eq!(gain(&air, SLOT_WIND), 0.0);
        // Nothing hums at the threshold: nothing gives the deck away.
        for c in [&air, &landed, &desk, &range] {
            assert_eq!(gain(c, SLOT_THRESHOLD), 0.0);
        }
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

    #[test]
    fn dump_all_sound_hashes_when_requested() {
        let track_bank = Arc::new(vp_audio::TrackBank::new());
        let lead_frames = (SAMPLE_RATE as f32 * 0.08) as usize;
        let body_frames = (SAMPLE_RATE as f32 * 2.30) as usize;
        let head = Pose::at(Vec3::Y * 1.6);

        let mut entries: Vec<(String, String)> = Vec::with_capacity(vp_audio::ALL_SOUNDS.len());
        for &id in vp_audio::ALL_SOUNDS {
            let mixer_inner =
                vp_audio::Mixer::with_track_bank(SAMPLE_RATE, Arc::clone(&track_bank));
            let mut mixer = OfflineMixer::with_mixer(mixer_inner);
            mixer.push(AudioCommand::SetListener(head));
            let mut buf = mixer.render_frames(lead_frames);
            mixer.push(AudioCommand::TriggerSfx {
                id,
                pos: None,
                gain: 1.0,
            });
            buf.extend_from_slice(&mixer.render_frames(body_frames));

            let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
            for &s in &buf {
                for b in s.to_le_bytes() {
                    hash ^= u64::from(b);
                    hash = hash.wrapping_mul(0x0100_0000_01b3);
                }
            }
            entries.push((format!("{id:?}"), format!("{hash:016x}")));
        }
        entries.sort_by(|a, b| a.0.cmp(&b.0));

        if let Ok(out_path) = std::env::var("HOLODECK_DUMP_SOUND_HASHES") {
            let mut json = String::from("{\n");
            for (idx, (k, v)) in entries.iter().enumerate() {
                let comma = if idx + 1 < entries.len() { "," } else { "" };
                json.push_str(&format!("  \"{k}\": \"{v}\"{comma}\n"));
            }
            json.push_str("}\n");
            if let Some(parent) = PathBuf::from(&out_path).parent()
                && !parent.as_os_str().is_empty()
            {
                std::fs::create_dir_all(parent).expect("create hash output parent dir");
            }
            std::fs::write(&out_path, json).expect("write sound hashes json");
        }
        assert_eq!(entries.len(), vp_audio::ALL_SOUNDS.len());
    }
}
