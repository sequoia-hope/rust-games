//! Offline scripted playthrough & isolated SFX/loop audio renderer:
//! `holodeck-quest-audio <out.wav> [scene=deck|incident|river|saved|lost] [sound=<name>] [loop=<name>] [secs=<f32>] [reps=<n>] [assets=<dir>]`
//!
//! Runs `hd_sim::Game` headless at 72 Hz through [`vp_audio::OfflineMixer`],
//! forwarding `vp_quest::play::event_sfx`, `hd_quest::sound::story_sounds`,
//! `hd_quest::sound::ambience`, and `SayLine` (falling back to babble only
//! when a clip is absent), then writes a 48 kHz stereo WAV and prints
//! duration, RMS dBFS, and peak dBFS.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use glam::Vec3;
use hd_quest::sound;
use hd_sim::lines::{LINES, Speaker};
use hd_sim::{Beat, Chapter, Game, GameEvent, level};
use vp_audio::clips::read_from;
use vp_audio::{
    AreaMusic, AudioCommand, CharacterVoice, ClipBank, LoopKind, Mixer, MusicMood, OfflineMixer,
    SAMPLE_RATE, SoundId, TrackBank, measure_dbfs, write_wav,
};
use vp_quest::play::{babble_secs, event_sfx};
use vp_sim::{GRAB_POINT, HandInput, HitKind, Input, LEFT, Pose, RIGHT, Tuning, facing};

const SIM_HZ: usize = 72;
const DT: f32 = 1.0 / SIM_HZ as f32;
const MIN_RMS_DBFS: f32 = -45.0;
const MAX_PEAK_DBFS: f32 = -1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scene {
    Deck,
    Incident,
    River,
    Saved,
    Lost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Scene(Scene),
    Sound(SoundId),
    Loop(LoopKind),
}

struct CliArgs {
    out_path: PathBuf,
    target: Target,
    secs: Option<f32>,
    reps: Option<usize>,
    assets: Option<PathBuf>,
}

fn usage() -> &'static str {
    "usage: holodeck-quest-audio <out.wav> [scene=deck|incident|river|saved|lost | sound=<name> | loop=<name>] [secs=N] [reps=N] [assets=DIR]"
}

fn parse_sound(name: &str) -> Result<SoundId, String> {
    Ok(match name {
        "dissolve" => SoundId::DeckDissolve,
        "make" => SoundId::DeckMake,
        "power_lost" => SoundId::PowerLost,
        "lodged" => SoundId::LogLodged,
        "reconstituted" => SoundId::Reconstituted,
        "saved" => SoundId::SavedRelief,
        "form_stamp" => SoundId::FormStamp,
        _ => return Err(format!("unknown sound='{name}'; {}", usage())),
    })
}

fn parse_loop(name: &str) -> Result<LoopKind, String> {
    Ok(match name {
        "river" => LoopKind::JungleRiver,
        "rain" => LoopKind::Rain,
        "threshold" => LoopKind::ThresholdHum,
        "pour" => LoopKind::WaterPour,
        _ => return Err(format!("unknown loop='{name}'; {}", usage())),
    })
}

fn parse_scene(name: &str) -> Result<Scene, String> {
    Ok(match name {
        "deck" => Scene::Deck,
        "incident" => Scene::Incident,
        "river" => Scene::River,
        "saved" => Scene::Saved,
        "lost" => Scene::Lost,
        _ => return Err(format!("unknown scene='{name}'; {}", usage())),
    })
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
    let mut target: Option<Target> = None;
    let mut secs: Option<f32> = None;
    let mut reps: Option<usize> = None;
    let mut assets: Option<PathBuf> = None;

    for arg in it {
        let Some((k, v)) = arg.split_once('=') else {
            return Err(format!("unexpected argument '{arg}'; {}", usage()));
        };
        match k {
            "scene" => target = Some(Target::Scene(parse_scene(v)?)),
            "sound" => target = Some(Target::Sound(parse_sound(v)?)),
            "loop" => target = Some(Target::Loop(parse_loop(v)?)),
            "secs" => {
                secs = Some(
                    v.parse::<f32>()
                        .map_err(|_| format!("invalid secs='{v}'"))?,
                );
            }
            "reps" => {
                reps = Some(
                    v.parse::<usize>()
                        .map_err(|_| format!("invalid reps='{v}'"))?,
                );
            }
            "assets" => assets = Some(PathBuf::from(v)),
            _ => return Err(format!("unknown option '{k}'; {}", usage())),
        }
    }

    Ok(CliArgs {
        out_path: PathBuf::from(out),
        target: target.unwrap_or(Target::Scene(Scene::Deck)),
        secs,
        reps,
        assets,
    })
}

fn default_assets_dir() -> Option<PathBuf> {
    let manifest_rel = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../audio");
    [
        manifest_rel,
        PathBuf::from("games/holodeck/audio"),
        PathBuf::from("audio"),
    ]
    .into_iter()
    .find(|candidate| candidate.join("voices/index.json").exists())
}

fn load_bank(assets: Option<&Path>) -> Arc<ClipBank> {
    let bank = Arc::new(ClipBank::new(LINES.len()));
    let dir = assets.map(PathBuf::from).or_else(default_assets_dir);
    if let Some(d) = dir {
        let count = sound::load_voice_clips(&bank, &read_from(d));
        eprintln!("loaded {count}/{} voice clips", LINES.len());
    }
    bank
}

fn render_isolated_sound(id: SoundId) -> Vec<f32> {
    let mixer_inner = Mixer::with_track_bank(SAMPLE_RATE, Arc::new(TrackBank::new()));
    let mut mixer = OfflineMixer::with_mixer(mixer_inner);
    let head = Pose::at(Vec3::Y * 1.6);
    mixer.push(AudioCommand::SetListener(head));

    let lead_frames = (SAMPLE_RATE as f32 * 0.08) as usize;
    let mut out = mixer.render_frames(lead_frames);
    mixer.push(AudioCommand::TriggerSfx {
        id,
        pos: None,
        gain: 1.0,
    });
    let body_frames = (SAMPLE_RATE as f32 * 1.40) as usize;
    out.extend_from_slice(&mixer.render_frames(body_frames));
    out
}

fn render_isolated_loop(kind: LoopKind, secs: Option<f32>, reps: Option<usize>) -> Vec<f32> {
    let mixer_inner = Mixer::with_track_bank(SAMPLE_RATE, Arc::new(TrackBank::new()));
    let mut mixer = OfflineMixer::with_mixer(mixer_inner);
    let head = Pose::at(Vec3::Y * 1.6);
    let pos = head.position + Vec3::new(0.0, 0.0, -1.6);
    mixer.push(AudioCommand::SetListener(head));

    let total_secs = if let Some(s) = secs {
        s.max(1.0)
    } else {
        (reps.unwrap_or(3).max(1) as f32) * 4.0
    };
    let total_ticks = (total_secs * SIM_HZ as f32).round() as usize;
    let total_frames = (total_secs * SAMPLE_RATE as f32).round() as usize;

    let mut out = Vec::with_capacity(total_frames * 2);
    let mut rendered = 0usize;
    for tick in 0..total_ticks {
        mixer.push(AudioCommand::SetLoop {
            slot: 0,
            kind,
            pos,
            vel: Vec3::ZERO,
            gain: 0.75,
        });
        let target = ((tick + 1) * total_frames) / total_ticks;
        let step = target - rendered;
        out.extend_from_slice(&mixer.render_frames(step));
        rendered = target;
    }
    out
}

struct Rig {
    feet: Vec3,
    yaw: f32,
    pose: [Pose; 2],
    grip: [f32; 2],
    button: [bool; 2],
}

impl Rig {
    fn at(feet: Vec3, yaw: f32) -> Self {
        let mut r = Self {
            feet,
            yaw,
            pose: [Pose::IDENTITY; 2],
            grip: [0.0; 2],
            button: [false; 2],
        };
        r.pose = [r.hand(-0.25, 1.0, 0.2), r.hand(0.25, 1.0, 0.2)];
        r
    }

    fn head(&self) -> Pose {
        Pose::new(self.feet + Vec3::Y * 1.6, facing(self.yaw))
    }

    fn hand(&self, right: f32, up: f32, ahead: f32) -> Pose {
        Pose::new(
            self.feet + facing(self.yaw) * Vec3::new(right, up, -ahead),
            facing(self.yaw),
        )
    }

    fn grabbing(&self, at: Vec3) -> Pose {
        let r = facing(self.yaw);
        Pose::new(at - r * GRAB_POINT, r)
    }

    fn stand(&mut self, g: &mut Game, feet: Vec3, yaw: f32) {
        let from = Pose::new(self.feet, facing(self.yaw));
        let to = Pose::new(feet, facing(yaw));
        let delta = to.then(from.inverse());
        g.sim.shift(delta);
        for p in &mut self.pose {
            *p = delta.then(*p);
        }
        self.feet = feet;
        self.yaw = yaw;
    }

    fn input(&self) -> Input {
        let mut i = Input {
            head: self.head(),
            ..Input::default()
        };
        for h in [LEFT, RIGHT] {
            i.hands[h] = HandInput::from_hand(h, self.pose[h], self.grip[h]);
            i.hands[h].button = self.button[h];
        }
        i
    }
}

fn aim_arc(from: Vec3, target: Vec3) -> Vec3 {
    let flight = (target - from).length() / vp_sim::model::ARROW_SPEED;
    (target + Vec3::Y * 0.5 * 9.81 * flight * flight - from).normalize()
}

fn voice_of(s: Speaker) -> CharacterVoice {
    match s {
        Speaker::Guide | Speaker::Pilot => CharacterVoice::Tinker7,
        Speaker::Surveyor | Speaker::Clerk => CharacterVoice::Maren,
    }
}

struct AudioDriver {
    mixer: OfflineMixer,
    bank: Arc<ClipBank>,
    babble: Option<(Speaker, f32, bool)>,
    music: Option<(AreaMusic, MusicMood)>,
    storm: f32,
    pending_lines: std::collections::VecDeque<(&'static hd_sim::lines::Line, Vec3)>,
}

impl AudioDriver {
    fn new(bank: Arc<ClipBank>, storm: f32) -> Self {
        Self {
            mixer: OfflineMixer::with_clips(Arc::clone(&bank)),
            bank,
            babble: None,
            music: None,
            storm,
            pending_lines: std::collections::VecDeque::new(),
        }
    }

    fn step(&mut self, game: &Game, head: Pose, storm_target: f32, extra_cmds: &[AudioCommand]) {
        self.storm += (storm_target - self.storm).clamp(-0.18 * DT, 0.18 * DT);
        self.mixer.push(AudioCommand::SetListener(head));

        for cmd in event_sfx(&game.sim) {
            self.mixer.push(cmd);
        }
        for cmd in sound::story_sounds(game, head) {
            self.mixer.push(cmd);
        }
        for cmd in sound::ambience(game, self.storm, head) {
            self.mixer.push(cmd);
        }
        for &cmd in extra_cmds {
            self.mixer.push(cmd);
        }

        let music = match game.beat() {
            Beat::River | Beat::Hauling => (AreaMusic::Bow, MusicMood::Gameplay),
            Beat::Saved => (AreaMusic::Bow, MusicMood::Victory),
            _ => (AreaMusic::Hub, MusicMood::Intro),
        };
        if self.music != Some(music) {
            self.music = Some(music);
            self.mixer.push(AudioCommand::SetMusic {
                area: music.0,
                mood: music.1,
            });
        }

        for ev in &game.events {
            if let GameEvent::Said(line) = *ev {
                let pos = sound::speaker_pos(game, line.speaker, head);
                if let Some(idx) = sound::line_index(line.id)
                    && self.bank.has(idx as usize)
                {
                    self.pending_lines.push_back((line, pos));
                } else {
                    if let Some((who, _, true)) = self.babble {
                        self.mixer.push(AudioCommand::Speak {
                            voice: voice_of(who),
                            active: false,
                        });
                    }
                    self.babble = Some((line.speaker, babble_secs(line.text), false));
                }
            }
        }

        if !self.mixer.mixer().line_playing()
            && let Some((line, pos)) = self.pending_lines.pop_front()
            && let Some(idx) = sound::line_index(line.id)
        {
            self.mixer.push(AudioCommand::SayLine { line: idx, pos });
        }

        if let Some((who, left, begun)) = &mut self.babble {
            let voice = voice_of(*who);
            if !*begun {
                *begun = true;
                self.mixer.push(AudioCommand::Speak {
                    voice,
                    active: true,
                });
            }
            *left -= DT;
            if *left <= 0.0 || game.saying().is_none() {
                self.mixer.push(AudioCommand::Speak {
                    voice,
                    active: false,
                });
                self.babble = None;
            }
        }
    }
}

fn step_scene<F>(
    game: &mut Game,
    rig: &mut Rig,
    driver: &mut AudioDriver,
    duration_secs: f32,
    mut on_tick: F,
) -> Vec<f32>
where
    F: FnMut(usize, f32, &mut Game, &mut Rig, &mut Vec<AudioCommand>),
{
    let total_ticks = (duration_secs * SIM_HZ as f32).round() as usize;
    let total_frames = (duration_secs * SAMPLE_RATE as f32).round() as usize;
    let mut rendered = 0usize;
    let mut samples = Vec::with_capacity(total_frames * 2);
    let mut extra = Vec::new();

    for tick in 0..total_ticks {
        let t = tick as f32 * DT;
        extra.clear();
        on_tick(tick, t, game, rig, &mut extra);
        let head = rig.head();
        game.advance(DT, &rig.input());
        let storm_target = if game.power() {
            0.0
        } else if game.lodged() {
            0.25 + 0.4 * game.flood()
        } else {
            0.65 + 0.35 * game.flood()
        };
        driver.step(game, head, storm_target, &extra);

        let target = ((tick + 1) * total_frames) / total_ticks;
        let step_frames = target - rendered;
        samples.extend_from_slice(&driver.mixer.render_frames(step_frames));
        rendered = target;
    }
    samples
}

fn render_deck(bank: Arc<ClipBank>) -> Vec<f32> {
    let mut game = Game::chapter(Tuning::default(), Chapter::Deck7);
    let mut rig = Rig::at(level::START, 0.0);
    let mut driver = AudioDriver::new(bank, 0.0);
    let mut phase = 0u8;
    let mut phase_t = 0.0f32;
    let mut bow_pos_set = false;
    let mut canister_taken = false;

    step_scene(
        &mut game,
        &mut rig,
        &mut driver,
        34.0,
        |_tick, t, g, r, _extra| {
            // Gentle head turn toward bench/balloons/arch
            r.yaw = (t * 0.35).sin() * 0.22;
            if phase == 0 && t > 18.5 && g.saying().is_none() {
                phase = 1;
                phase_t = t;
            }
            match phase {
                1 => {
                    // Reach right hand to bow on bench and grab it
                    if !bow_pos_set {
                        let bow_at = g.sim.prop_pose(g.props.bow).position;
                        r.pose[RIGHT] = r.grabbing(bow_at);
                        r.grip[RIGHT] = 1.0;
                        bow_pos_set = true;
                    }
                    if g.has_bow() && t - phase_t > 6.5 {
                        // Shoot first balloon once bow.1 finishes
                        let target = g.sim.prop_pose(g.props.balloons[0]).position;
                        let from = r.head().position + Vec3::new(0.0, -0.05, -0.4);
                        g.sim.shoot(HitKind::Arrow, from, aim_arc(from, target));
                        phase = 2;
                        phase_t = t;
                    }
                }
                2 => {
                    // After pop.1 settles, jump to Rule and carry the canister through the arch
                    if t - phase_t > 3.2 {
                        g.skip_to(Beat::Rule);
                        let stand_at = level::STAND + Vec3::new(-0.4, 0.0, -0.3);
                        r.stand(g, stand_at, std::f32::consts::FRAC_PI_2);
                        phase = 3;
                        phase_t = t;
                    }
                }
                3 => {
                    if !canister_taken {
                        let can_at = g.sim.prop_pose(g.props.canister).position;
                        r.pose[RIGHT] = r.grabbing(can_at);
                        r.grip[RIGHT] = 1.0;
                        if g.sim.holding(RIGHT) == Some(g.props.canister) {
                            canister_taken = true;
                        }
                    } else if g.beat() == Beat::Rule && t - phase_t > 0.6 {
                        // Carry canister east across THRESHOLD_X to trigger Dissolved
                        let step_x = (r.feet.x + 1.8 * DT).min(4.4);
                        r.stand(g, Vec3::new(step_x, 0.0, 1.0), std::f32::consts::FRAC_PI_2);
                    }
                }
                _ => {}
            }
        },
    )
}

fn render_incident(bank: Arc<ClipBank>) -> Vec<f32> {
    let mut game = Game::chapter(Tuning::default(), Chapter::Deck7);
    game.skip_to(Beat::Return);
    let mut rig = Rig::at(level::START, std::f32::consts::FRAC_PI_2);
    let mut driver = AudioDriver::new(bank, 0.0);
    let mut armed_bow = false;
    let mut walked_out = false;

    step_scene(
        &mut game,
        &mut rig,
        &mut driver,
        33.0,
        |_tick, t, g, r, _extra| {
            if !armed_bow && t > 1.8 {
                // Take the bow while inside Deck 7 right as power goes out
                let bow_at = g.sim.prop_pose(g.props.bow).position;
                r.pose[LEFT] = r.grabbing(bow_at);
                r.grip[LEFT] = 1.0;
                armed_bow = true;
            }
            // Once incident lines finish around t = 25 s, walk through the arch with the bow
            if !walked_out && !g.power() && t > 25.0 && g.saying().is_none() {
                let x = (r.feet.x + 2.2 * DT).min(5.2);
                r.stand(g, Vec3::new(x, 0.0, 1.0), std::f32::consts::FRAC_PI_2);
                if x >= 5.0 {
                    walked_out = true;
                }
            }
        },
    )
}

fn render_river(bank: Arc<ClipBank>) -> Vec<f32> {
    let mut game = Game::chapter(Tuning::default(), Chapter::Deck7);
    game.skip_to(Beat::River);
    let mut rig = Rig::at(level::HAUL_SPOT, std::f32::consts::FRAC_PI_2);
    let mut driver = AudioDriver::new(bank, 0.65);
    let mut shot_rope = false;
    let mut haul_phase = 0usize;
    let mut phase_t = 0.0f32;
    let mut repeated = false;

    step_scene(
        &mut game,
        &mut rig,
        &mut driver,
        24.0,
        |_tick, t, g, r, _extra| {
            if !shot_rope && t >= 2.2 {
                let from = r.head().position + Vec3::new(0.5, -0.1, 0.0);
                let target = g.sim.prop_pose(g.props.log).position + Vec3::Y * 0.1;
                g.sim.shoot(HitKind::RopeArrow, from, aim_arc(from, target));
                shot_rope = true;
                phase_t = t;
            }
            if shot_rope && haul_phase < 4 && t - phase_t > 4.5 {
                let local_t = t - (phase_t + 4.5 + haul_phase as f32 * 0.9);
                if let Some(tail) = g.sim.rope_views().into_iter().find_map(|rv| rv.tail) {
                    let at_log = g.sim.prop_pose(g.props.log).position;
                    let back = (r.head().position - at_log).normalize() * 0.45;
                    if (0.0..0.2).contains(&local_t) {
                        r.grip[RIGHT] = 0.0;
                        r.pose[RIGHT] = r.grabbing(tail);
                    } else if (0.2..0.65).contains(&local_t) {
                        r.grip[RIGHT] = 1.0;
                        let u = (local_t - 0.2) / 0.45;
                        r.pose[RIGHT] = r.grabbing(tail + back * u);
                    } else if local_t >= 0.65 {
                        r.grip[RIGHT] = 0.0;
                        haul_phase += 1;
                    }
                }
            }
            if !repeated && t >= 15.8 && g.saying().is_none() {
                g.repeat();
                repeated = true;
            }
        },
    )
}

fn render_saved(bank: Arc<ClipBank>) -> Vec<f32> {
    let mut game = Game::chapter(Tuning::default(), Chapter::Deck7);
    game.skip_to(Beat::River);
    let mut rig = Rig::at(level::HAUL_SPOT, std::f32::consts::FRAC_PI_2);
    let mut driver = AudioDriver::new(bank, 0.65);
    let mut shot_rope = false;
    let mut haul_timer = 0.0f32;
    let mut hauling = false;

    step_scene(
        &mut game,
        &mut rig,
        &mut driver,
        28.0,
        |_tick, t, g, r, _extra| {
            if !shot_rope && t >= 0.6 {
                let from = r.head().position + Vec3::new(0.5, -0.1, 0.0);
                let target = g.sim.prop_pose(g.props.log).position + Vec3::Y * 0.1;
                g.sim.shoot(HitKind::RopeArrow, from, aim_arc(from, target));
                shot_rope = true;
                haul_timer = 0.0;
                hauling = true;
            }
            if hauling && !g.lodged() {
                if let Some(tail) = g.sim.rope_views().into_iter().find_map(|rv| rv.tail) {
                    haul_timer += DT;
                    let cycle = haul_timer % 0.55;
                    let at_log = g.sim.prop_pose(g.props.log).position;
                    let back = (r.head().position - at_log).normalize() * 0.50;
                    if cycle < 0.12 {
                        r.grip[RIGHT] = 0.0;
                        r.pose[RIGHT] = r.grabbing(tail);
                    } else if cycle < 0.45 {
                        r.grip[RIGHT] = 1.0;
                        let u = (cycle - 0.12) / 0.33;
                        r.pose[RIGHT] = r.grabbing(tail + back * u);
                    } else {
                        r.grip[RIGHT] = 0.0;
                    }
                } else {
                    r.grip[RIGHT] = 0.0;
                }
            }
            if g.lodged() {
                r.grip[RIGHT] = 0.0;
                // Turn subtly south-east toward the hut when the surveyor calls out
                if t > 18.0 {
                    r.yaw = std::f32::consts::FRAC_PI_2 + 0.55;
                }
            }
        },
    )
}

fn render_lost(bank: Arc<ClipBank>) -> Vec<f32> {
    let mut game = Game::chapter(Tuning::default(), Chapter::Deck7);
    game.skip_to(Beat::Incident);
    let mut rig = Rig::at(level::CHECKPOINT, level::CHECKPOINT_YAW);
    // Advance silently until just before the hollow hits 1.0
    while game.flood() < 0.985 {
        game.advance(DT, &rig.input());
    }
    let mut driver = AudioDriver::new(bank, 0.95);
    let mut stamped = false;
    let mut reconstituted = false;

    step_scene(
        &mut game,
        &mut rig,
        &mut driver,
        25.0,
        |_tick, t, g, r, extra| {
            if !stamped && g.beat() == Beat::Lost && t > 16.5 && g.saying().is_none() {
                let stamp_pos = r.head().position + r.head().rotation * Vec3::new(0.0, -0.1, -0.45);
                extra.push(sound::form_signed(Some(stamp_pos)));
                stamped = true;
            }
            if stamped && !reconstituted && t > 17.2 {
                g.reconstitute();
                r.stand(g, level::CHECKPOINT, level::CHECKPOINT_YAW);
                reconstituted = true;
            }
        },
    )
}

fn run(cli: CliArgs) -> Result<(), String> {
    let samples = match cli.target {
        Target::Sound(id) => render_isolated_sound(id),
        Target::Loop(kind) => render_isolated_loop(kind, cli.secs, cli.reps),
        Target::Scene(scene) => {
            let bank = load_bank(cli.assets.as_deref());
            match scene {
                Scene::Deck => render_deck(bank),
                Scene::Incident => render_incident(bank),
                Scene::River => render_river(bank),
                Scene::Saved => render_saved(bank),
                Scene::Lost => render_lost(bank),
            }
        }
    };

    write_wav(&cli.out_path, SAMPLE_RATE, &samples)?;
    let (rms_dbfs, peak_dbfs) = measure_dbfs(&samples);
    let duration = (samples.len() / 2) as f32 / SAMPLE_RATE as f32;
    println!(
        "wrote {}: duration={duration:.2} s, rms_dbfs={rms_dbfs:.2}, peak_dbfs={peak_dbfs:.2}",
        cli.out_path.display()
    );
    if matches!(cli.target, Target::Scene(_)) {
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
    fn parse_args_covers_scenes_sounds_loops_and_rejects_bad_input() {
        let s = parse_args(["out.wav".into(), "scene=river".into()]).unwrap();
        assert_eq!(s.target, Target::Scene(Scene::River));

        let fx = parse_args(["fx.wav".into(), "sound=power_lost".into()]).unwrap();
        assert_eq!(fx.target, Target::Sound(SoundId::PowerLost));

        let lp = parse_args([
            "lp.wav".into(),
            "loop=rain".into(),
            "secs=60".into(),
            "reps=3".into(),
        ])
        .unwrap();
        assert_eq!(lp.target, Target::Loop(LoopKind::Rain));
        assert_eq!(lp.secs, Some(60.0));
        assert_eq!(lp.reps, Some(3));

        assert!(parse_args([]).is_err());
        assert!(parse_args(["scene=deck".into()]).is_err());
        assert!(parse_args(["out.wav".into(), "scene=mars".into()]).is_err());
        assert!(parse_args(["out.wav".into(), "foo=bar".into()]).is_err());
    }
}
