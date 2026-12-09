//! The game in the headset, without the headset: the controllers to the
//! simulation's hands, where the player stands (the "rig": the tracking
//! space's pose in the world), the panels, what is heard and what is felt.
//!
//! Getting about is the playground's: push either stick forward to throw a
//! teleport arc from that hand (the stick's way turns where you will face;
//! let go to go, if the arc is blue), and the right stick flicks a 30°
//! turn. The menu button opens the menu. The face buttons are the game's
//! (X or A at the quiver is a rope arrow).

use glam::Vec3;
use hd_sim::lines::Speaker;
use hd_sim::{Beat, FLOOD_SECS, Game, GameEvent, level};
use pk_xr::touch::{LEFT, RIGHT, Touch, button};
use vp_audio::{AreaMusic, AudioCommand, CharacterVoice, MusicMood, SoundId};
use vp_quest::play::{Aim, Controls, babble_secs, event_sfx, to_sim};
use vp_sim::{HandInput, Input, Pose, Tuning, facing};

use crate::hud::{Follow, Panel, Pick, Wrist};

/// How far forward a stick goes to start a teleport arc, and how near the
/// middle it comes back to let it go.
const AIM_START: f32 = 0.7;
const AIM_RELEASE: f32 = 0.25;
/// The blink of a teleport: dark out, then back in, s.
const BLINK_OUT: f32 = 0.07;
const BLINK_IN: f32 = 0.12;
/// Being put back together at the arch: dark for this long, s.
const RECONSTITUTE: f32 = 0.9;
/// How long after the hut is lost the form comes up, s.
const FORM_AFTER: f32 = 5.0;
/// A panel left this far behind closes (the menu) or comes along (the
/// form), m.
const PANEL_LEFT: f32 = 1.5;

/// The rig that puts a head now at `head` (in the tracking space) over
/// `at` on the floor, facing `yaw`.
fn rig_putting(head: Pose, at: Vec3, yaw: f32) -> Pose {
    let turn = facing(yaw - head.yaw());
    let flat = Vec3::new(head.position.x, 0.0, head.position.z);
    Pose::new(at - turn * flat, turn)
}

/// How each speaker babbles until they have recorded lines: the guide
/// chirps (she is the deck's), the surveyor speaks.
fn voice_of(s: Speaker) -> CharacterVoice {
    match s {
        Speaker::Guide => CharacterVoice::Tinker7,
        Speaker::Surveyor => CharacterVoice::Maren,
    }
}

/// The game.
pub struct Play {
    pub game: Game,
    tuning: Tuning,
    /// The tracking space in the world.
    pub rig: Pose,
    pub time: f32,
    /// The head in the world this frame.
    pub head: Pose,
    /// A teleport being aimed.
    pub aim: Option<Aim>,
    /// A teleport under way: where to, facing, and how long ago it began.
    going: Option<(Vec3, f32, f32)>,
    pub menu: Option<Panel>,
    /// The Dissolution Incident Form, once the hut is lost.
    pub form: Option<Panel>,
    pub subtitle: Follow,
    pub wrist: Wrist,
    /// How stormy the light is, 0 (the deck's fair day) to 1.
    pub storm: f32,
    /// How full the cut runs, 1 (the river's level) to 0 (drained).
    pub cut: f32,
    /// The dark of being put back together, s left.
    dark: f32,
    /// Jolts added to the hands' own haptics, fading.
    jolt: [f32; 2],
    /// The babble of the line being said: whose, s left, and whether it
    /// has begun.
    babble: Option<(Speaker, f32, bool)>,
    /// The recorded lines, once the client has some (`set_clips`), and
    /// whether the line being said is playing from its recording.
    clips: Option<std::sync::Arc<vp_audio::ClipBank>>,
    recorded: bool,
    /// The day's report has been shown.
    reported: bool,
    /// The last frame's length, s.
    dt: f32,
    music: Option<(AreaMusic, MusicMood)>,
    /// What happened, for the log.
    pub notices: Vec<String>,
    /// This frame's sounds from the story (the hands' own are the sim's).
    sounds: Vec<AudioCommand>,
}

impl Play {
    pub fn new(tuning: Tuning) -> Self {
        let mut p = Play {
            game: Game::new(tuning.clone()),
            tuning,
            rig: Pose::IDENTITY,
            time: 0.0,
            head: Pose::IDENTITY,
            aim: None,
            going: None,
            menu: None,
            form: None,
            subtitle: Follow::default(),
            wrist: Wrist::default(),
            storm: 0.0,
            cut: 1.0,
            dark: 0.0,
            jolt: [0.0; 2],
            babble: None,
            clips: None,
            recorded: false,
            reported: false,
            dt: 0.0,
            music: None,
            notices: Vec::new(),
            sounds: Vec::new(),
        };
        p.stand(level::START, 0.0, Pose::new(Vec3::Y * 1.6, facing(0.0)));
        p
    }

    /// Stands the player at `at` facing `yaw`, with the head now at `head`
    /// in the tracking space. The hands and what they hold come along.
    pub fn stand(&mut self, at: Vec3, yaw: f32, head: Pose) {
        self.move_rig(rig_putting(head, at, yaw));
        self.head = self.rig.then(head);
    }

    /// Starts the story at `beat` (a test run, a picture), standing where
    /// it happens.
    pub fn skip_to(&mut self, beat: Beat, head: Pose) {
        // The first beat is where a new game is: its welcome stays.
        if beat != Beat::Arrive {
            self.game.skip_to(beat);
        }
        let (at, yaw) = beat.spot();
        self.stand(at, yaw, head);
        self.storm = self.storm_wanted();
        self.cut = if self.game.lodged() { 0.0 } else { 1.0 };
    }

    fn move_rig(&mut self, rig: Pose) {
        let delta = rig.then(self.rig.inverse());
        self.game.sim.shift(delta);
        self.rig = rig;
    }

    /// Aims, lets go and carries out teleports, with the head at `head` in
    /// the tracking space.
    fn teleport(&mut self, dt: f32, c: &Controls, head: Pose) {
        if let Some((at, yaw, t)) = &mut self.going {
            let before = *t;
            *t += dt;
            let (at, yaw, t) = (*at, *yaw, *t);
            // At the darkest, move.
            if before < BLINK_OUT && t >= BLINK_OUT {
                self.move_rig(rig_putting(head, at, yaw));
                self.notices.push(format!(
                    "teleported to ({:.1}, {:.1}, {:.1})",
                    at.x, at.y, at.z
                ));
            }
            if t >= BLINK_OUT + BLINK_IN {
                self.going = None;
            }
            return;
        }
        let hand = match &self.aim {
            Some(a) => Some(a.hand),
            None => [LEFT, RIGHT]
                .into_iter()
                .find(|&h| c.sticks[h].y > AIM_START && c.sticks[h].x.abs() < 0.5),
        };
        let Some(h) = hand else { return };
        let stick = c.sticks[h];
        // Let go: go, if the arc came down somewhere good.
        if stick.length() < AIM_RELEASE {
            if let Some(a) = self.aim.take()
                && let Some(l) = a.arc.landing.filter(|l| l.ok())
            {
                self.going = Some((l.at, a.yaw, 0.0));
            }
            return;
        }
        let Some(hand_pose) = self.game.sim.hand_views()[h].target else {
            self.aim = None;
            return;
        };
        let dir = hand_pose.rotation * Vec3::NEG_Z;
        let from = hand_pose.apply(Vec3::new(0.0, 0.0, -0.08));
        // Not from a hand pushed through a wall.
        let arc = self
            .game
            .sim
            .teleport_arc_seen(self.head.position, from, dir);
        // The stick turns the landing from the way the hand throws.
        let along = Vec3::new(dir.x, 0.0, dir.z);
        let heading = if along.length() > 1e-3 {
            along.x.atan2(-along.z)
        } else {
            self.head.yaw()
        };
        let yaw = heading + stick.x.atan2(stick.y);
        self.aim = Some(Aim { hand: h, arc, yaw });
    }

    /// A frame: `head` and `touch` in the tracking space.
    pub fn update(&mut self, dt: f32, c: &Controls, touch: &Touch, head: Pose) {
        self.time += dt;
        self.dt = dt;
        self.dark = (self.dark - dt).max(0.0);
        for j in &mut self.jolt {
            *j = (*j - 3.0 * dt).max(0.0);
        }
        if c.turn != 0 {
            // About the head, so it stays where it is.
            let pivot = self.rig.apply(head.position);
            let turn = facing(c.turn as f32 * 30f32.to_radians());
            self.move_rig(Pose::new(
                pivot + turn * (self.rig.position - pivot),
                (turn * self.rig.rotation).normalize(),
            ));
        }
        self.teleport(dt, c, head);
        self.head = self.rig.then(head);
        if c.menu && self.form.is_none() {
            self.menu = match self.menu {
                Some(_) => None,
                None => Some(Panel::menu(self.head)),
            };
        }
        let left = |p: &Panel| (p.pose.position - self.head.position).length() > PANEL_LEFT;
        if self.menu.as_ref().is_some_and(left) {
            self.menu = None;
        }
        if self.form.as_ref().is_some_and(left) {
            self.form = Some(Panel::form(self.head));
        }

        let mut input = Input {
            head: self.head,
            ..Input::default()
        };
        // While a panel is up the triggers point and pick: none of them
        // looses an arrow, and no face button reaches the game.
        let pointing = self.menu.is_some() || self.form.is_some();
        for h in [LEFT, RIGHT] {
            let hand = &touch.hands[h];
            input.hands[h] = HandInput {
                pose: hand.pose.map(|p| self.rig.then(to_sim(p))),
                grip: hand.squeeze,
                trigger: if pointing { 0.0 } else { hand.trigger },
                button: !pointing && touch.held(if h == LEFT { button::X } else { button::A }),
            };
        }
        self.game.advance(dt, &input);

        let triggers = [touch.hands[LEFT].trigger, touch.hands[RIGHT].trigger];
        let picked = match (&mut self.form, &mut self.menu) {
            (Some(p), _) | (None, Some(p)) => p.step(&self.game.sim, triggers),
            (None, None) => None,
        };
        if let Some(pick) = picked {
            self.pick(pick, head);
        }
        self.story(head);
        // The day's report, once, when everyone has said their piece.
        if !self.reported
            && self.menu.is_none()
            && let Some(report) = self.game.report()
        {
            self.reported = true;
            self.menu = Some(Panel::report(self.head, &report));
        }
        if self.game.beat() == Beat::Lost && self.form.is_none() && self.lost_for() > FORM_AFTER {
            self.menu = None;
            self.form = Some(Panel::form(self.head));
        }
        self.subtitle
            .step(self.game.saying().is_some(), self.head, dt);
        self.wrist.step(&self.game.sim, dt);
        let ease = |x: &mut f32, to: f32, rate: f32| *x += (to - *x).clamp(-rate * dt, rate * dt);
        let storm = self.storm_wanted();
        ease(&mut self.storm, storm, 0.12);
        let cut = if self.game.lodged() { 0.0 } else { 1.0 };
        ease(&mut self.cut, cut, 0.15);
    }

    /// How long the hut has been lost, s (0 before).
    fn lost_for(&self) -> f32 {
        if self.game.beat() == Beat::Lost {
            self.game.beat_time()
        } else {
            0.0
        }
    }

    /// The storm the light should show: none while the deck has power,
    /// then worse as the water rises, clearing once the hollow drains.
    fn storm_wanted(&self) -> f32 {
        if self.game.power() {
            0.0
        } else if self.game.lodged() {
            0.25 + 0.4 * self.game.flood()
        } else {
            0.45 + 0.55 * self.game.flood()
        }
    }

    fn pick(&mut self, pick: Pick, head: Pose) {
        match pick {
            Pick::Repeat => {
                self.game.repeat();
                self.menu = None;
            }
            Pick::Checkpoint => {
                self.stand(level::CHECKPOINT, level::CHECKPOINT_YAW, head);
                self.menu = None;
                self.notices.push("back to the arch".into());
            }
            Pick::StartOver => {
                self.game = Game::new(self.tuning.clone());
                self.rig = Pose::IDENTITY;
                self.stand(level::START, 0.0, head);
                self.menu = None;
                self.form = None;
                self.storm = 0.0;
                self.cut = 1.0;
                self.reported = false;
                self.notices.push("started over".into());
            }
            Pick::Close => self.menu = None,
            // The boxes change nothing but the form, like any form.
            Pick::Tick(k) => {
                if let Some(form) = &mut self.form {
                    form.tick(k);
                }
            }
            Pick::Sign => {
                self.sounds
                    .push(crate::sound::form_signed(Some(self.head.position)));
                self.game.reconstitute();
                self.form = None;
            }
        }
    }

    /// This frame of the story: what is heard and felt of it, and where it
    /// puts the player.
    fn story(&mut self, head: Pose) {
        let sfx = |sounds: &mut Vec<AudioCommand>, id, pos: Option<Vec3>, gain| {
            sounds.push(AudioCommand::TriggerSfx { id, pos, gain });
        };
        // The story's own sounds: the deck making and unmaking, the power
        // going, the log going home.
        self.sounds
            .extend(crate::sound::story_sounds(&self.game, self.head));
        for e in self.game.events.clone() {
            match e {
                GameEvent::Said(line) => {
                    self.notices
                        .push(format!("{}: {}", line.speaker.name(), line.text));
                    // A line that cuts in on another hushes it.
                    if let Some((who, _, true)) = self.babble.take() {
                        self.sounds.push(AudioCommand::Speak {
                            voice: voice_of(who),
                            active: false,
                        });
                    }
                    // Said from its recording where there is one, from
                    // where its speaker is; else babbled, with a chirp.
                    let clip = crate::sound::line_index(line.id)
                        .filter(|&k| self.clips.as_ref().is_some_and(|c| c.has(usize::from(k))));
                    if let Some(k) = clip {
                        self.sounds.push(AudioCommand::SayLine {
                            line: k,
                            pos: crate::sound::speaker_pos(&self.game, line.speaker, self.head),
                        });
                    } else {
                        if self.recorded {
                            self.sounds.push(AudioCommand::StopLine);
                        }
                        self.babble = Some((line.speaker, babble_secs(line.text), false));
                        sfx(&mut self.sounds, SoundId::DialogueNext, None, 0.5);
                    }
                    self.recorded = clip.is_some();
                }
                GameEvent::Beat(b) => {
                    self.notices.push(format!("beat: {b:?}"));
                }
                GameEvent::Dissolved { prop, at } => {
                    for h in [LEFT, RIGHT] {
                        if (self.game.sim.palm(h) - at).length() < 0.4 {
                            self.jolt[h] = 0.7;
                        }
                    }
                    self.notices.push(format!("unmade: prop {prop}"));
                }
                GameEvent::Made { .. } => {}
                GameEvent::PowerLost => {
                    self.jolt = [0.6; 2];
                }
                GameEvent::Freed => {
                    let at = self.game.sim.prop_pose(self.game.props.log).position;
                    sfx(&mut self.sounds, SoundId::Impact, Some(at), 1.0);
                    self.jolt = [0.8; 2];
                }
                GameEvent::Lodged => {
                    self.jolt = [1.0; 2];
                }
                GameEvent::Reconstituted => {
                    self.stand(level::CHECKPOINT, level::CHECKPOINT_YAW, head);
                    self.dark = RECONSTITUTE;
                    self.storm = self.storm_wanted();
                    self.cut = 1.0;
                    self.notices.push("reconstituted at the arch".into());
                }
            }
        }
    }

    /// How dark the whole view is, 0..1: a teleport's blink, the lights
    /// going, being put back together.
    pub fn blink(&self) -> f32 {
        let going = match self.going {
            Some((_, _, t)) if t < BLINK_OUT => t / BLINK_OUT,
            Some((_, _, t)) => (1.0 - (t - BLINK_OUT) / BLINK_IN).clamp(0.0, 1.0),
            None => 0.0,
        };
        // The power going: three hard flickers in the first second.
        let t = self.game.dark_for();
        let outage = if !self.game.power() && t < 1.1 {
            0.9 * (0.5 + 0.5 * (t * 17.0).cos()) * (1.0 - t / 1.1)
        } else {
            0.0
        };
        let remade = (self.dark / RECONSTITUTE).clamp(0.0, 1.0).powf(0.5);
        going.max(outage).max(remade)
    }

    /// The haptics this frame: amplitude a hand.
    pub fn rumble(&self) -> [f32; 2] {
        // The line's pull is a steady tremor under the bumps and jolts.
        let strain = self.game.strain();
        [LEFT, RIGHT].map(|h| {
            let tremor = strain[h] * (0.75 + 0.25 * (self.time * 31.0).sin());
            self.game.sim.buzz(h).max(self.jolt[h]).max(tremor)
        })
    }

    /// What the wrist panel says: the objective, and the water's clock
    /// while it is rising.
    pub fn wrist_text(&self) -> (&'static str, String) {
        let g = &self.game;
        let footer = if g.power() || g.beat() == Beat::Lost {
            String::new()
        } else if g.lodged() {
            "The water is going down.".into()
        } else {
            format!(
                "Hut floods in {}",
                crate::hud::clock((1.0 - g.flood()) * FLOOD_SECS)
            )
        };
        (g.objective(), footer)
    }

    /// Where the objective's marker stands, if the objective is a place.
    pub fn marker(&self) -> Option<Vec3> {
        let g = &self.game;
        let arch = Vec3::new(
            level::THRESHOLD_X,
            0.0,
            0.5 * (level::ARCH_Z.0 + level::ARCH_Z.1),
        );
        let inside = level::in_deck(self.head.position);
        match g.beat() {
            Beat::Arrive => Some(level::BENCH + Vec3::Y * level::BENCH_HALF.y),
            Beat::Haul => Some(level::PAD),
            Beat::Rule if !g.sim.is_stashed(g.props.canister) => {
                let can = g.sim.prop_pose(g.props.canister).position;
                let held = [LEFT, RIGHT]
                    .iter()
                    .any(|&h| g.sim.holding(h) == Some(g.props.canister));
                Some(if held { arch + Vec3::X * 1.2 } else { can })
            }
            // Somewhere to come back to, for someone still outside.
            Beat::Return if !inside => Some(level::START - Vec3::Z * 1.0),
            Beat::Incident if !g.has_bow() && !g.sim.is_stashed(g.props.bow) => {
                Some(g.sim.prop_pose(g.props.bow).position)
            }
            Beat::Incident if inside => Some(arch + Vec3::X * 1.2),
            Beat::Incident | Beat::River => Some(level::HAUL_SPOT),
            Beat::Hauling => Some(level::MOUTH + Vec3::Y * 0.6),
            _ => None,
        }
    }

    /// This frame's sounds: where the ears are, the hands' and props' own
    /// sounds, the story's, the babble of whoever speaks, the storm.
    pub fn collect_audio_commands(&mut self) -> Vec<AudioCommand> {
        let mut cmds = vec![AudioCommand::SetListener(self.head)];
        cmds.extend(event_sfx(&self.game.sim));
        cmds.append(&mut self.sounds);
        if let Some((who, left, begun)) = &mut self.babble {
            let voice = voice_of(*who);
            if !*begun {
                *begun = true;
                cmds.push(AudioCommand::Speak {
                    voice,
                    active: true,
                });
            }
            *left -= self.dt;
            if *left <= 0.0 || self.game.saying().is_none() {
                cmds.push(AudioCommand::Speak {
                    voice,
                    active: false,
                });
                self.babble = None;
            }
        }
        let g = &self.game;
        let music = match g.beat() {
            Beat::River | Beat::Hauling => (AreaMusic::Bow, MusicMood::Gameplay),
            Beat::Saved => (AreaMusic::Bow, MusicMood::Victory),
            _ => (AreaMusic::Hub, MusicMood::Intro),
        };
        if self.music != Some(music) {
            self.music = Some(music);
            cmds.push(AudioCommand::SetMusic {
                area: music.0,
                mood: music.1,
            });
        }
        // The land: the river, the rain and wind of the storm, the
        // threshold's hum, the water pouring down the cut.
        cmds.extend(crate::sound::ambience(&self.game, self.storm, self.head));
        cmds
    }

    /// The bank of recorded lines the mixer plays from: a line with a
    /// clip in it is said, one without is babbled.
    pub fn set_clips(&mut self, clips: std::sync::Arc<vp_audio::ClipBank>) {
        self.clips = Some(clips);
    }

    pub fn pump_audio(&mut self, audio: &mut vp_audio::AudioEngine) {
        for cmd in self.collect_audio_commands() {
            let _ = audio.push(cmd);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pk_xr::view::Pose as XrPose;
    use vp_quest::play::to_xr;

    const DT: f32 = 1.0 / 72.0;

    fn head() -> Pose {
        Pose::new(Vec3::new(0.1, 1.6, 0.2), facing(0.3))
    }

    fn frames(p: &mut Play, n: usize, c: &Controls, t: &Touch) {
        for _ in 0..n {
            p.update(DT, c, t, head());
        }
    }

    /// The right controller at `from`, pointing at `to` (both in the
    /// world).
    fn point(p: &Play, from: Vec3, to: Vec3, trigger: f32) -> Touch {
        let aim = glam::Quat::from_rotation_arc(Vec3::NEG_Z, (to - from).normalize());
        let mut t = Touch::default();
        let world = HandInput::from_hand(RIGHT, Pose::new(from, aim), 0.0)
            .pose
            .expect("posed");
        t.hands[RIGHT].pose = Some(to_xr(p.rig.inverse().then(world)));
        t.hands[RIGHT].trigger = trigger;
        t
    }

    #[test]
    fn the_player_starts_in_the_deck_facing_the_balloons_wall() {
        let mut p = Play::new(Tuning::default());
        p.stand(level::START, 0.0, head());
        frames(&mut p, 2, &Controls::default(), &Touch::default());
        let at = p.head.position;
        assert!((Vec3::new(at.x, 0.0, at.z) - level::START).length() < 1e-3);
        assert!(p.head.yaw().abs() < 1e-3);
        assert!(level::in_deck(at));
        assert_eq!(p.game.beat(), Beat::Arrive);
        assert_eq!(p.blink(), 0.0);
    }

    #[test]
    fn the_menu_button_opens_the_menu_and_its_rows_work() {
        let mut p = Play::new(Tuning::default());
        p.skip_to(Beat::River, head());
        let menu = Controls {
            menu: true,
            ..Controls::default()
        };
        frames(&mut p, 1, &menu, &Touch::default());
        let m = p.menu.clone().expect("the menu");
        let row = |pick| m.rows.iter().position(|r| r.pick == Some(pick)).unwrap();
        // Back to the arch.
        let from = p.head.position + Vec3::new(0.2, -0.4, 0.0);
        let to = m.row_point(row(Pick::Checkpoint));
        let t = point(&p, from, to, 0.0);
        frames(&mut p, 2, &Controls::default(), &t);
        let t = point(&p, from, to, 1.0);
        frames(&mut p, 1, &Controls::default(), &t);
        assert!(p.menu.is_none());
        let at = p.head.position;
        assert!((Vec3::new(at.x, 0.0, at.z) - level::CHECKPOINT).length() < 1e-3);
        assert_eq!(p.game.beat(), Beat::River, "the story stays where it was");
        // The button again shuts it.
        frames(&mut p, 1, &menu, &Touch::default());
        assert!(p.menu.is_some());
        frames(&mut p, 1, &menu, &Touch::default());
        assert!(p.menu.is_none());
    }

    #[test]
    fn a_trigger_on_a_panel_never_looses_an_arrow() {
        let mut p = Play::new(Tuning::default());
        let menu = Controls {
            menu: true,
            ..Controls::default()
        };
        frames(&mut p, 1, &menu, &Touch::default());
        let mut t = Touch::default();
        t.hands[RIGHT].pose = Some(XrPose::new(Vec3::new(0.2, 1.2, -0.2), glam::Quat::IDENTITY));
        t.hands[RIGHT].trigger = 1.0;
        t.buttons = button::A;
        frames(&mut p, 3, &Controls::default(), &t);
        let v = p.game.sim.hand_views()[RIGHT];
        assert_eq!(v.trigger, 0.0);
    }

    #[test]
    fn the_lost_hut_brings_the_form_and_signing_it_puts_you_at_the_arch() {
        let mut p = Play::new(Tuning::default());
        p.skip_to(Beat::Lost, head());
        frames(
            &mut p,
            (FORM_AFTER / DT) as usize + 20,
            &Controls::default(),
            &Touch::default(),
        );
        let form = p.form.clone().expect("the form");
        // The menu button does nothing while it is up.
        let menu = Controls {
            menu: true,
            ..Controls::default()
        };
        frames(&mut p, 1, &menu, &Touch::default());
        assert!(p.menu.is_none());
        let sign = form.rows.len() - 1;
        let from = p.head.position + Vec3::new(0.2, -0.4, 0.0);
        let to = form.row_point(sign);
        let t = point(&p, from, to, 0.0);
        frames(&mut p, 2, &Controls::default(), &t);
        let t = point(&p, from, to, 1.0);
        frames(&mut p, 1, &Controls::default(), &t);
        assert!(p.form.is_none());
        assert_eq!(p.game.beat(), Beat::Incident);
        let at = p.head.position;
        assert!((Vec3::new(at.x, 0.0, at.z) - level::CHECKPOINT).length() < 1e-3);
        assert!(p.blink() > 0.5, "dark while put back together");
        frames(&mut p, 90, &Controls::default(), &Touch::default());
        assert_eq!(p.blink(), 0.0);
    }

    #[test]
    fn the_wrist_counts_the_water_down_only_once_it_is_rising() {
        let mut p = Play::new(Tuning::default());
        assert_eq!(p.wrist_text().1, "");
        p.skip_to(Beat::River, head());
        frames(&mut p, 72, &Controls::default(), &Touch::default());
        let (objective, footer) = p.wrist_text();
        assert_eq!(objective, Beat::River.objective());
        assert!(footer.starts_with("Hut floods in "), "{footer}");
        assert!(p.marker().is_some());
    }

    #[test]
    fn a_line_with_a_recording_is_said_from_where_its_speaker_stands() {
        use hd_sim::lines::LINES;
        let clips = std::sync::Arc::new(vp_audio::ClipBank::new(LINES.len()));
        // Only the first line is recorded.
        assert!(clips.publish(
            0,
            Box::new(vp_audio::Clip {
                rate: 24_000,
                samples: vec![0; 24_000].into_boxed_slice(),
            })
        ));
        let mut p = Play::new(Tuning::default());
        p.set_clips(clips);
        let (mut said, mut babbled, mut stopped) = (Vec::new(), 0, 0);
        for _ in 0..(72 * 14) {
            p.update(DT, &Controls::default(), &Touch::default(), head());
            for c in p.collect_audio_commands() {
                match c {
                    AudioCommand::SayLine { line, pos } => said.push((line, pos)),
                    AudioCommand::Speak { active: true, .. } => babbled += 1,
                    AudioCommand::StopLine => stopped += 1,
                    _ => {}
                }
            }
        }
        assert_eq!(said.len(), 1, "{said:?}");
        assert_eq!(said[0].0, 0);
        // From the guide's projection, not from between the ears.
        assert!((said[0].1 - level::GUIDE_SPOT).length() < 2.0, "{said:?}");
        assert!(babbled >= 1, "the lines after it have no recording yet");
        assert_eq!(stopped, 1, "and the first babble hushes the recording");
    }

    #[test]
    fn the_land_is_heard_the_river_always_the_pour_once_the_power_is_gone() {
        use vp_audio::LoopKind;
        let loops = |p: &mut Play| -> Vec<LoopKind> {
            p.collect_audio_commands()
                .into_iter()
                .filter_map(|c| match c {
                    AudioCommand::SetLoop { kind, .. } => Some(kind),
                    _ => None,
                })
                .collect()
        };
        let mut p = Play::new(Tuning::default());
        frames(&mut p, 10, &Controls::default(), &Touch::default());
        let fair = loops(&mut p);
        assert!(fair.contains(&LoopKind::JungleRiver) && fair.contains(&LoopKind::ThresholdHum));
        assert!(!fair.contains(&LoopKind::WaterPour) && !fair.contains(&LoopKind::Rain));
        p.skip_to(Beat::River, head());
        frames(&mut p, 72 * 30, &Controls::default(), &Touch::default());
        let storm = loops(&mut p);
        assert!(storm.contains(&LoopKind::WaterPour) && storm.contains(&LoopKind::Rain));
        assert!(!storm.contains(&LoopKind::ThresholdHum));
    }

    #[test]
    fn a_line_said_is_heard_and_logged() {
        let mut p = Play::new(Tuning::default());
        let mut speaking = 0;
        for _ in 0..200 {
            p.update(DT, &Controls::default(), &Touch::default(), head());
            for c in p.collect_audio_commands() {
                if let AudioCommand::Speak { active: true, .. } = c {
                    speaking += 1;
                }
            }
        }
        assert_eq!(speaking, 1, "a line babbles once");
        assert!(p.notices.iter().any(|n| n.starts_with("TAMSIN: ")));
    }
}
