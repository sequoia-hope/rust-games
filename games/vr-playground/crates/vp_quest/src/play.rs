//! The game in the headset, without the headset: the controllers to the
//! simulation's hands, where the player stands (the "rig": the tracking
//! space's pose in the world), the stations, and when the real room should
//! show (passthrough).
//!
//! Walk between the stations in the room, teleport, or jump: push either
//! stick forward to throw a teleport arc from that hand (the stick's way
//! turns where you will face; let go to go, if the arc is blue), and the
//! right stick flicks a 30° turn. The menu button opens a small menu (`hud`)
//! for everything else: the hub, the next or previous station, putting props
//! back, restarting a game. No face button leaves a game or changes
//! station. The upper face buttons (B, Y) hide the text near the player:
//! the subtitle for the line being said, the wrist guide, the menu. The
//! hands and what they hold come along on a teleport, a jump or a turn.

use glam::Vec3;
use pk_xr::touch::{LEFT, RIGHT, Touch, button};
use pk_xr::view::Pose as XrPose;
use vp_audio::{AreaMusic, AudioCommand, CharacterVoice, LoopKind, MusicMood, event_to_sound};
use vp_sim::area::AreaId;
use vp_sim::minigame::{CharacterId, MinigameId, MinigameState};
use vp_sim::model::Model;
use vp_sim::room::{self, PropKind, STATIONS};
use vp_sim::teleport::Arc;
use vp_sim::{Event, HandInput, Input, Pose, Sim, Tuning, facing};

use crate::hud::{Menu, MenuItem, Subtitle, WristDwell, item_station};

/// What the player asked for this frame, besides the hands.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Controls {
    /// The menu button: opens the menu, or closes it.
    pub menu: bool,
    /// A snap turn: -1 left, 1 right.
    pub turn: i32,
    /// The thumbsticks, for teleporting.
    pub sticks: [glam::Vec2; 2],
}

/// How far forward a stick goes to start a teleport arc, and how near the
/// middle it comes back to let it go.
const AIM_START: f32 = 0.7;
const AIM_RELEASE: f32 = 0.25;
/// The blink of a teleport: dark out, then back in, s.
const BLINK_OUT: f32 = 0.07;
const BLINK_IN: f32 = 0.12;

/// How fast the harpoon's line pulls you up, on average along the way,
/// m/s (it eases in and out, its top half again as fast), and how far the
/// view dims at the middle of the pull, for comfort.
pub const PULL_SPEED: f32 = 5.0;
pub const PULL_DIM: f32 = 0.3;

/// A pull up a harpoon's line: the feet's way, start to platform, and how
/// far along it, s.
#[derive(Clone, Debug, PartialEq)]
pub struct Pull {
    pub anchor: usize,
    pub path: [Vec3; 3],
    pub t: f32,
    pub total: f32,
}

impl Pull {
    fn length(&self) -> f32 {
        (self.path[1] - self.path[0]).length() + (self.path[2] - self.path[1]).length()
    }

    /// Where the feet are `s` (0..1) of the way along.
    fn at(&self, s: f32) -> Vec3 {
        let a = (self.path[1] - self.path[0]).length();
        let d = s * self.length();
        if d <= a {
            self.path[0].lerp(self.path[1], d / a.max(1e-6))
        } else {
            let b = (self.path[2] - self.path[1]).length();
            self.path[1].lerp(self.path[2], ((d - a) / b.max(1e-6)).min(1.0))
        }
    }

    /// How far along at time `t`: smoothly in and out.
    fn along(&self, t: f32) -> f32 {
        let x = (t / self.total).clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    }
}

/// A teleport being aimed.
#[derive(Clone, Debug, PartialEq)]
pub struct Aim {
    pub hand: usize,
    pub arc: Arc,
    /// Which way you will face on landing, its yaw.
    pub yaw: f32,
}

/// How near its middle the left stick has to be for its click to be the
/// menu's: a click with the stick pushed out is a thumb pressing too hard
/// on a teleport, not a request.
pub const MENU_CLICK_REST: f32 = 0.3;

/// The menu button opens the menu, and so does a click of the left stick
/// at rest ([`MENU_CLICK_REST`]): a runtime may keep the menu button for
/// itself (SteamVR opens its dashboard with it for a native program, and
/// the game never hears of the press). The right stick flicks a turn. The
/// lower face buttons (X, A) are the game's alone (a rope arrow, a magazine
/// out), and the upper ones hide the text near the player ([`HIDE`], read
/// in `Play::update`): none of them leaves a game or changes station.
pub fn controls(now: &Touch, before: &Touch) -> Controls {
    let click =
        now.pressed(before, button::LEFT_STICK) && now.hands[LEFT].stick.length() < MENU_CLICK_REST;
    Controls {
        menu: now.pressed(before, button::MENU) || click,
        // Not while the stick is pushed forward: that is a teleport.
        turn: if now.hands[RIGHT].stick.y.abs() < 0.5 {
            now.flick(before, RIGHT, 0, 0.6)
        } else {
            0
        },
        sticks: [now.hands[LEFT].stick, now.hands[RIGHT].stick],
    }
}

/// The buttons that hide the panel near the player (the subtitle, the
/// wrist guide, the menu): the upper face button of either hand. They are
/// the only face buttons with no part in any station: X and A (the lower
/// ones) draw a rope arrow and drop a magazine, the sticks teleport and
/// turn, the left menu button and the left stick's click are the menu's,
/// the right menu button the system's.
/// A stray press costs one line's subtitle (press again and it is back;
/// the line is still spoken, and is on the wrist and in the menu).
pub const HIDE: u32 = button::B | button::Y;

/// How long a line's babble lasts: a short burst for its first words,
/// never more than [`MAX_BABBLE`] s.
pub fn babble_secs(text: &str) -> f32 {
    (0.5 + 0.015 * text.len() as f32).min(MAX_BABBLE)
}

/// The longest a character babbles for one line, s.
pub const MAX_BABBLE: f32 = 1.6;

pub fn to_sim(p: XrPose) -> Pose {
    Pose::new(p.position, p.orientation)
}

pub fn to_xr(p: Pose) -> XrPose {
    XrPose::new(p.position, p.rotation)
}

/// The rig that puts a head now at `head` (in the tracking space) over
/// `at` (on the floor or a platform: the tracking space's floor goes to
/// `at.y`), facing `yaw`.
fn rig_putting(head: Pose, at: Vec3, yaw: f32) -> Pose {
    let turn = facing(yaw - head.yaw());
    let flat = Vec3::new(head.position.x, 0.0, head.position.z);
    Pose::new(at - turn * flat, turn)
}

/// The game.
pub struct Play {
    pub sim: Sim,
    pub station: usize,
    /// The tracking space in the world.
    pub rig: Pose,
    pub time: f32,
    /// The head in the world this frame.
    pub head: Pose,
    /// Lines for the log after something happened.
    pub notices: Vec<String>,
    /// A teleport being aimed, and one under way (where to, and how far
    /// through its blink, s).
    pub aim: Option<Aim>,
    going: Option<(Vec3, f32, f32)>,
    /// A harpoon's line pulling you up.
    pub pull: Option<Pull>,
    /// Remaining stun view-dim timer (seconds) on shield depletion.
    stun_blink: f32,
    /// Last music state sent to the audio mixer, to avoid redundant transitions.
    last_music: Option<(AreaMusic, MusicMood)>,
    last_speaking: Option<CharacterVoice>,
    /// The menu, while open.
    pub menu: Option<Menu>,
    /// A distant speaker's line, near the player.
    pub subtitle: Subtitle,
    /// The wrist guide, once a wrist is held in view.
    pub wrist: WristDwell,
    /// Whether a [`HIDE`] button was down last frame, so a press hides once.
    hide_down: bool,
    /// The line being voiced (its text's address) and when it began: the
    /// babble plays once at its start, then the subtitle carries it.
    voiced: Option<(usize, f32)>,
    /// The characters' recorded lines, once the audio engine has them
    /// (`set_clips`); a line with no clip babbles instead.
    clips: Option<std::sync::Arc<vp_audio::ClipBank>>,
    /// Whether the line being voiced is playing from its recording.
    recorded: bool,
}

impl Play {
    pub fn new(tuning: Tuning) -> Self {
        Self {
            sim: Sim::new(tuning),
            station: 0,
            rig: Pose::IDENTITY,
            time: 0.0,
            head: Pose::at(Vec3::Y * 1.6),
            notices: Vec::new(),
            aim: None,
            going: None,
            pull: None,
            stun_blink: 0.0,
            last_music: None,
            last_speaking: None,
            menu: None,
            subtitle: Subtitle::default(),
            wrist: WristDwell::default(),
            hide_down: false,
            voiced: None,
            clips: None,
            recorded: false,
        }
    }

    /// How dark the view is for a teleport's blink (or dimmed for a pull/stun),
    /// 0..1.
    pub fn blink(&self) -> f32 {
        let stun_dim = if self.stun_blink > 0.0 {
            let phase = (self.stun_blink / 3.0).clamp(0.0, 1.0);
            0.65 * (std::f32::consts::PI * phase).sin().max(0.35)
        } else {
            0.0
        };
        let move_dim = if let Some(p) = &self.pull {
            PULL_DIM * (std::f32::consts::PI * (p.t / p.total).clamp(0.0, 1.0)).sin()
        } else {
            match self.going {
                Some((_, _, t)) if t < BLINK_OUT => t / BLINK_OUT,
                Some((_, _, t)) => (1.0 - (t - BLINK_OUT) / BLINK_IN).clamp(0.0, 1.0),
                None => 0.0,
            }
        };
        move_dim.max(stun_dim)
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
                let rig = rig_putting(head, at, yaw);
                self.move_rig(rig);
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
        let Some(hand_pose) = self.sim.hand_views()[h].target else {
            self.aim = None;
            return;
        };
        let dir = hand_pose.rotation * Vec3::NEG_Z;
        let from = hand_pose.apply(Vec3::new(0.0, 0.0, -0.08));
        let arc = self.sim.teleport_arc(from, dir);
        // The stick turns the landing from the way the hand throws: pushed
        // straight ahead, you land facing along the arc.
        let along = Vec3::new(dir.x, 0.0, dir.z);
        let heading = if along.length() > 1e-3 {
            along.x.atan2(-along.z)
        } else {
            self.head.yaw()
        };
        let yaw = heading + stick.x.atan2(stick.y);
        self.aim = Some(Aim { hand: h, arc, yaw });
    }

    /// Starts a pull up the line to anchor `k`'s platform.
    pub fn start_pull(&mut self, k: usize) {
        let a = room::ANCHORS[k];
        let feet = Vec3::new(
            self.head.position.x,
            self.rig.position.y,
            self.head.position.z,
        );
        // Out from the wall below the plate and over the platform's edge,
        // then onto it.
        let over = Vec3::new(a.stand.x, a.stand.y + 0.5, a.plate.z) + a.normal * 0.5;
        let mut pull = Pull {
            anchor: k,
            path: [feet, over, a.stand],
            t: 0.0,
            total: 1.0,
        };
        pull.total = (pull.length() / PULL_SPEED).max(0.3);
        self.aim = None;
        self.pull = Some(pull);
    }

    /// Starts an eased, dimmed comfort traversal along a rigged zipline (R4).
    pub fn start_zipline(&mut self, from: Vec3, to: Vec3) {
        let feet = Vec3::new(
            self.head.position.x,
            self.rig.position.y,
            self.head.position.z,
        );
        let horiz = Vec3::new(to.x - from.x, 0.0, to.z - from.z).normalize_or(Vec3::NEG_Z);
        // Onto the floor just past the far post (which may be far below:
        // Beacon Ridge's line runs down to its landing field).
        let past = Vec3::new(to.x, to.y, to.z) + horiz * 1.0;
        let land = self
            .sim
            .teleport_arc(past + Vec3::Y * 0.5, Vec3::NEG_Y)
            .landing
            .map_or(Vec3::new(past.x, (to.y - 1.15).max(0.0), past.z), |l| l.at);
        // A line sags: the ride dips below the straight way between its ends
        // when it runs down, and bows up a little when it runs level.
        let sag = if land.y < feet.y - 0.5 { -0.6 } else { 0.25 };
        let mid = feet.lerp(land, 0.5) + Vec3::Y * sag;
        let mut pull = Pull {
            anchor: usize::MAX,
            path: [feet, mid, land],
            t: 0.0,
            total: 1.0,
        };
        pull.total = (pull.length() / PULL_SPEED).max(0.5);
        self.aim = None;
        self.pull = Some(pull);
    }

    /// Carries a pull on, the head now at `head` in the tracking space.
    fn pulling(&mut self, dt: f32, head: Pose) {
        let Some(p) = &mut self.pull else { return };
        p.t += dt;
        let p = p.clone();
        let feet = p.at(p.along(p.t));
        let yaw = self.rig.then(head).yaw();
        self.move_rig(rig_putting(head, feet, yaw));
        if p.t >= p.total {
            self.pull = None;
            if p.anchor != usize::MAX {
                self.sim.let_go_hook();
                self.notices.push(format!(
                    "pulled up to the {:.0} m platform: {:.1} m along the line in {:.1} s, {:.1} m/s on average, {:.1} at the most",
                    p.path[2].y,
                    p.length(),
                    p.total,
                    p.length() / p.total,
                    1.5 * p.length() / p.total,
                ));
            } else {
                self.notices.push("zipline arrival".into());
            }
        }
    }

    /// Moves the rig, the hands going with it.
    fn move_rig(&mut self, rig: Pose) {
        let delta = rig.then(self.rig.inverse());
        self.sim.shift(delta);
        self.rig = rig;
    }

    /// Stands the player at station `s`, with the head now at `head` in the
    /// tracking space.
    pub fn go_to(&mut self, s: usize, head: Pose) {
        self.aim = None;
        self.menu = None;
        self.going = None;
        if let Some(p) = self.pull.take()
            && p.anchor != usize::MAX
        {
            self.sim.let_go_hook();
        }
        self.station = s % STATIONS.len();
        let st = STATIONS[self.station];
        let rig = rig_putting(head, st.spot, st.yaw);
        self.move_rig(rig);
        self.notices
            .push(format!("station {}: {}", self.station + 1, st.name));
    }

    /// Stands the player over `at` facing `yaw`, the head now at `head` in
    /// the tracking space (for pictures and tests).
    pub fn stand(&mut self, at: Vec3, yaw: f32, head: Pose) {
        self.move_rig(rig_putting(head, at, yaw));
    }

    /// One frame: `dt` seconds with the controllers at `touch` and the head
    /// at `head`, both in the tracking space.
    pub fn update(&mut self, dt: f32, c: &Controls, touch: &Touch, head: Pose) {
        self.time += dt;
        if self.stun_blink > 0.0 {
            self.stun_blink = (self.stun_blink - dt).max(0.0);
        }
        if c.turn != 0 {
            // About the head, so it stays where it is.
            let pivot = self.rig.apply(head.position);
            let turn = facing(c.turn as f32 * 30f32.to_radians());
            let rig = Pose::new(
                pivot + turn * (self.rig.position - pivot),
                (turn * self.rig.rotation).normalize(),
            );
            self.move_rig(rig);
        }
        if self.pull.is_some() {
            self.pulling(dt, head);
        } else {
            self.teleport(dt, c, head);
        }
        self.head = self.rig.then(head);
        if c.menu {
            self.menu = match self.menu {
                Some(_) => None,
                None => {
                    let in_game = vp_sim::area::area_of(self.head.position) != AreaId::Hub;
                    Some(Menu::open(self.head, in_game))
                }
            };
        }
        // A press of B or Y hides the text nearest to hand: the menu if it
        // is open, else the wrist guide if it is up, else the subtitle
        // (pressed again, the subtitle comes back).
        let hide = touch.buttons & HIDE != 0;
        let hide_pressed = hide && !self.hide_down;
        self.hide_down = hide;
        if hide_pressed {
            if self.menu.is_some() {
                self.menu = None;
            } else if self.wrist.shown.is_some() {
                self.wrist.dismiss();
            } else {
                self.subtitle.toggle_hidden();
            }
        }
        // A menu left behind (a teleport, a jump) closes.
        if self
            .menu
            .as_ref()
            .is_some_and(|m| (m.pose.position - self.head.position).length() > 1.5)
        {
            self.menu = None;
        }
        let mut input = Input {
            head: self.head,
            ..Input::default()
        };
        // While the menu is open, the triggers point and pick: none of them
        // fires a bow or a gun, and no face button reaches the game.
        let menu_open = self.menu.is_some();
        for h in [LEFT, RIGHT] {
            let hand = &touch.hands[h];
            input.hands[h] = HandInput {
                pose: hand.pose.map(|p| self.rig.then(to_sim(p))),
                grip: hand.squeeze,
                trigger: if menu_open { 0.0 } else { hand.trigger },
                button: !menu_open && touch.held(if h == LEFT { button::X } else { button::A }),
            };
        }
        self.sim.advance(dt, &input);
        let triggers = [touch.hands[LEFT].trigger, touch.hands[RIGHT].trigger];
        if let Some(menu) = &mut self.menu
            && let Some(item) = menu.step(&self.sim, triggers)
        {
            self.pick(item, head);
        }
        self.subtitle.step(&self.sim, self.head, dt);
        self.wrist.step(&self.sim, dt);
        for e in self.sim.events.clone() {
            if let Some(line) = self.say(e) {
                self.notices.push(line);
            }
            if let Event::Hooked { anchor, .. } = e {
                self.start_pull(anchor);
            }
            if let Event::ZiplineStart { from, to } = e {
                self.start_zipline(from, to);
            }
            if let Event::PlayerStunned = e {
                self.stun_blink = 3.0;
            }
            if let Event::Portal { target_station } = e {
                self.go_to(target_station, head);
            }
        }
        // Walking through a portal's arch: the hub's two, or a minigame's exit door.
        if self.going.is_none()
            && self.pull.is_none()
            && let Some(p) = vp_sim::area::portal_at(self.head.position)
        {
            self.go_to(p.target_station, head);
        }
    }

    /// Does what menu item `item` says, the head at `head` in the tracking
    /// space; the menu closes.
    fn pick(&mut self, item: MenuItem, head: Pose) {
        self.menu = None;
        if let Some(s) = item_station(item, self.station, STATIONS.len()) {
            self.go_to(s, head);
            return;
        }
        match item {
            MenuItem::Repeat => {
                if let Some(id) = self.sim.minigame_here() {
                    self.sim.repeat_guide(id);
                }
            }
            MenuItem::Restart | MenuItem::PutBack => {
                let s = match self.sim.minigame_here() {
                    Some(MinigameId::Bow) => vp_sim::area::BOW_STATION,
                    Some(MinigameId::Gun) => vp_sim::area::GUN_STATION,
                    None => self.station,
                };
                self.sim.reset_station(s);
                self.notices
                    .push(format!("station {}: props put back", s + 1));
            }
            _ => {}
        }
    }

    /// Collects [`vp_audio::AudioCommand`]s for the current frame's simulation
    /// events, listener pose, area music/mood, speech ducking, and loops.
    pub fn collect_audio_commands(&mut self) -> Vec<AudioCommand> {
        let mut cmds = Vec::new();
        cmds.push(AudioCommand::SetListener(self.head));

        let area = self.sim.area_of_head();
        let mood_of = |state: MinigameState| match state {
            MinigameState::Idle | MinigameState::Intro => MusicMood::Intro,
            MinigameState::Playing => MusicMood::Gameplay,
            MinigameState::Won => MusicMood::Victory,
            MinigameState::Lost => MusicMood::Intro,
        };
        let target_music = match area {
            AreaId::Hub => (AreaMusic::Hub, MusicMood::Intro),
            AreaId::BeaconRidge => (
                AreaMusic::Bow,
                mood_of(self.sim.minigame_view(MinigameId::Bow).state),
            ),
            AreaId::RelayDepot => (
                AreaMusic::Gun,
                mood_of(self.sim.minigame_view(MinigameId::Gun).state),
            ),
        };
        if self.last_music != Some(target_music) {
            self.last_music = Some(target_music);
            cmds.push(AudioCommand::SetMusic {
                area: target_music.0,
                mood: target_music.1,
            });
        }

        // Each line babbles once, briefly, as it begins (a line said again
        // babbles again); then the voice is quiet while it is read.
        let line = self.sim.dialogue_line().copied();
        let again = self
            .sim
            .events
            .iter()
            .any(|e| matches!(e, Event::DialogueNext { .. }));
        let key = line.map(|l| l.text.as_ptr() as usize);
        let in_area = |l: &vp_sim::minigame::DialogueLine| {
            matches!(
                (area, l.speaker),
                (AreaId::BeaconRidge, CharacterId::Maren)
                    | (AreaId::RelayDepot, CharacterId::Tinker7)
            )
        };
        let began = match (key, self.voiced) {
            (Some(k), Some((v, _))) if k == v && !again => false,
            (Some(k), _) => {
                self.voiced = Some((k, self.time));
                true
            }
            (None, _) => {
                self.voiced = None;
                false
            }
        };
        // A line just begun plays from its recording if it has one, from
        // where its speaker stands; otherwise it babbles, as before.
        let was_recorded = self.recorded;
        if began && let Some(l) = line {
            let slot = vp_sim::lines::index_of(l.id)
                .filter(|&k| in_area(&l) && self.clips.as_ref().is_some_and(|c| c.has(k)));
            self.recorded = slot.is_some();
            if let Some(k) = slot {
                let who = match l.speaker {
                    CharacterId::Maren => 0,
                    CharacterId::Tinker7 => 1,
                };
                let at = self.sim.character_views()[who].pose.position + Vec3::Y * 1.55;
                cmds.push(AudioCommand::SayLine {
                    line: k as u16,
                    pos: at,
                });
            }
        }
        let gone = line.is_none_or(|l| !in_area(&l));
        if gone {
            self.recorded = false;
        }
        if was_recorded && (gone || (began && !self.recorded)) {
            cmds.push(AudioCommand::StopLine);
        }
        let voicing = match (line, self.voiced) {
            (Some(l), Some((_, start))) => {
                !self.recorded && self.time - start < babble_secs(l.text).min(l.duration)
            }
            _ => false,
        };
        let speaker = line
            .filter(|l| voicing && in_area(l))
            .map(|l| match l.speaker {
                CharacterId::Maren => CharacterVoice::Maren,
                CharacterId::Tinker7 => CharacterVoice::Tinker7,
            });
        if speaker != self.last_speaking {
            if let Some(prev) = self.last_speaking {
                cmds.push(AudioCommand::Speak {
                    voice: prev,
                    active: false,
                });
            }
            if let Some(next) = speaker {
                cmds.push(AudioCommand::Speak {
                    voice: next,
                    active: true,
                });
            }
            self.last_speaking = speaker;
        }

        // Ambient area loop in slot 0.
        match area {
            AreaId::Hub => cmds.push(AudioCommand::ClearLoop { slot: 0 }),
            // The wind rises with the storm.
            AreaId::BeaconRidge => cmds.push(AudioCommand::SetLoop {
                slot: 0,
                kind: LoopKind::MountainWind,
                pos: self.head.position,
                vel: Vec3::ZERO,
                gain: 0.35 + 0.75 * self.sim.storm(),
            }),
            AreaId::RelayDepot => cmds.push(AudioCommand::SetLoop {
                slot: 0,
                kind: LoopKind::DepotHum,
                pos: self.head.position,
                vel: Vec3::ZERO,
                gain: 0.40,
            }),
        }

        // Nearest flame loop in slot 1.
        let flames = self.sim.flame_views();
        let nearest_flame = flames
            .iter()
            .filter(|f| (f.pos - self.head.position).length() < 30.0)
            .min_by(|a, b| {
                (a.pos - self.head.position)
                    .length()
                    .total_cmp(&(b.pos - self.head.position).length())
            });
        if let Some(f) = nearest_flame {
            cmds.push(AudioCommand::SetLoop {
                slot: 1,
                kind: LoopKind::Fire,
                pos: f.pos,
                vel: Vec3::ZERO,
                gain: 0.65,
            });
        } else {
            cmds.push(AudioCommand::ClearLoop { slot: 1 });
        }

        // Active drones in slots 2..=6 (Doppler-shifted hum).
        let drones = self.sim.drone_views();
        for slot_off in 0..5usize {
            let slot = 2 + slot_off as u8;
            if let Some(d) = drones.get(slot_off)
                && (d.pose.position - self.head.position).length() < 45.0
            {
                cmds.push(AudioCommand::SetLoop {
                    slot,
                    kind: LoopKind::DroneHum,
                    pos: d.pose.position,
                    vel: d.vel,
                    gain: if d.is_carrier { 0.80 } else { 0.55 },
                });
            } else {
                cmds.push(AudioCommand::ClearLoop { slot });
            }
        }

        // The supply glider's motor in slot 7, while it is in the air over
        // Beacon Ridge.
        match self.sim.glider_pose() {
            Some(g)
                if area == AreaId::BeaconRidge
                    && self.sim.minigame_view(MinigameId::Bow).state != MinigameState::Lost =>
            {
                let landed = self.sim.village_lights() > 0.0;
                cmds.push(AudioCommand::SetLoop {
                    slot: 7,
                    kind: LoopKind::GliderDrone,
                    pos: g.position,
                    vel: g.rotation * Vec3::NEG_Z * 9.0,
                    gain: if landed { 0.0 } else { 1.4 },
                });
            }
            _ => cmds.push(AudioCommand::ClearLoop { slot: 7 }),
        }

        // One-shot SFX for every Event emitted this frame.
        cmds.extend(event_sfx(&self.sim));
        cmds
    }
}

/// The one-shot sound of every event of `sim`'s last frame, each from where
/// it happened: the playground's, and any game's on its simulation.
pub fn event_sfx(sim: &Sim) -> Vec<AudioCommand> {
    let mut cmds = Vec::new();
    for e in &sim.events {
        // An arrow's hit has its own thwack (`ArrowHit`); the tick is
        // the bullet's.
        if matches!(e, Event::Impact { kind, .. } if *kind != vp_sim::HitKind::Bullet) {
            continue;
        }
        cmds.push(AudioCommand::TriggerSfx {
            id: event_to_sound(e),
            pos: event_pos(sim, *e),
            gain: 1.0,
        });
    }
    cmds
}

/// Where event `e` of `sim` happened, if it has a place.
pub fn event_pos(sim: &Sim, e: Event) -> Option<Vec3> {
    EventPlace { sim }.event_pos(e)
}

struct EventPlace<'a> {
    sim: &'a Sim,
}

impl EventPlace<'_> {
    fn event_pos(&self, e: Event) -> Option<Vec3> {
        match e {
            Event::Grab { prop, .. }
            | Event::Release { prop, .. }
            | Event::Pull { prop, .. }
            | Event::Catch { prop, .. }
            | Event::Miss { prop, .. }
            | Event::Crush { prop }
            | Event::Wear { prop }
            | Event::Stroke { prop, .. }
            | Event::Erase { prop }
            | Event::Snap { prop, .. }
            | Event::Click { prop, .. }
            | Event::Holster { prop, .. }
            | Event::Ignite { prop }
            | Event::DrawbridgeDown { prop } => Some(self.sim.prop_pose(prop).position),
            Event::BurnCollapse { prop } | Event::Shatter { prop } => {
                Some(self.sim.event_prop_pos(prop))
            }
            Event::Shot { gun, .. }
            | Event::DryFire { gun }
            | Event::Empty { gun }
            | Event::Seat { gun, .. }
            | Event::Eject { gun, .. }
            | Event::Chamber { gun, .. } => Some(self.sim.prop_pose(gun).position),
            Event::Quiver { arrow, .. }
            | Event::Nock { arrow, .. }
            | Event::Loose { arrow, .. }
            | Event::ArrowHit { arrow, .. }
            | Event::ArrowIgnite { arrow }
            | Event::ArrowExtinguish { arrow }
            | Event::RopeAttach { arrow, .. } => Some(self.sim.prop_pose(arrow).position),
            Event::Pop { balloon, .. } => Some(self.sim.event_prop_pos(balloon)),
            Event::BalloonBack { balloon } => Some(self.sim.prop_pose(balloon).position),
            Event::PadlockBreak { padlock, .. } => Some(self.sim.prop_pose(padlock).position),
            Event::HookRefused { at, .. }
            | Event::DroneTelegraph { at, .. }
            | Event::DroneShot { at, .. }
            | Event::DroneDestroyed { at, .. }
            | Event::CarrierWeakPoint { at, .. }
            | Event::CarrierDestroyed { at }
            | Event::OrbShot { at }
            | Event::Impact { at, .. } => Some(at),
            Event::Bump { hand, .. } | Event::HookOut { hand } => Some(self.sim.palm(hand)),
            Event::Button { button, .. } => {
                self.sim.button_views().get(button).map(|b| b.cap.position)
            }
            _ => None,
        }
    }
}

impl Play {
    /// Pushes this frame's audio commands onto the live [`vp_audio::AudioEngine`].
    #[cfg(not(target_arch = "wasm32"))]
    /// Plays the characters' recorded lines from `clips` where they have
    /// one.
    pub fn set_clips(&mut self, clips: std::sync::Arc<vp_audio::ClipBank>) {
        self.clips = Some(clips);
    }

    pub fn pump_audio(&mut self, audio: &mut vp_audio::AudioEngine) {
        for cmd in self.collect_audio_commands() {
            let _ = audio.push(cmd);
        }
    }

    fn say(&self, e: Event) -> Option<String> {
        let name = |p: usize| self.sim.prop_kind(p).name();
        Some(match e {
            Event::Pull { prop, distance, .. } => {
                format!("pulled the {} from {distance:.1} m", name(prop))
            }
            Event::Catch { prop, .. } => {
                format!("caught the {}; {}", name(prop), self.sim.stats.line())
            }
            Event::Miss { prop, .. } => {
                format!("missed the {}; {}", name(prop), self.sim.stats.line())
            }
            Event::Button { button, on } => {
                format!("button {}: {}", button + 1, if on { "on" } else { "off" })
            }
            Event::Crush { .. } => "crushed the can".into(),
            Event::Wear { .. } => "wearing the bucket".into(),
            Event::Stroke {
                points,
                length,
                top_speed,
                ..
            } => format!(
                "stroke: {:.0} cm, {points} points, top speed {top_speed:.1} m/s, {:.1} mm between points",
                100.0 * length,
                1000.0 * length / points.max(1) as f32,
            ),
            Event::Erase { .. } => "erasing".into(),
            Event::Shot { hit, distance, .. } => {
                let what = match hit {
                    Some(p) => format!("shot: hit the {} at {distance:.1} m", name(p)),
                    None => format!("shot: {distance:.1} m"),
                };
                // At the lane, the tally too.
                if self.sim.lane.shots.iter().sum::<u32>() > 0
                    && (self.head.position - room::LANE_SPOT).length() < 3.0
                {
                    format!("{what}; {}", self.sim.lane.line())
                } else {
                    what
                }
            }
            Event::PlatesUp => "the plates are back up".into(),
            Event::Hooked { anchor, distance } => format!(
                "hooked the {:.0} m platform's plate at {distance:.1} m",
                room::ANCHORS[anchor].stand.y
            ),
            Event::HookRefused { distance, .. } => {
                format!("the hook won't hold there ({distance:.1} m); reeling in")
            }
            Event::Quiver { .. } => "an arrow from the quiver".into(),
            Event::Nock { .. } => "nocked".into(),
            Event::Loose { draw, speed, .. } => {
                format!("loosed: drawn {:.0} cm, {speed:.0} m/s", 100.0 * draw)
            }
            Event::Pop { distance, .. } => {
                format!("pop at {distance:.1} m; {}", self.sim.archery.line())
            }
            Event::ArrowHit { hit: None, .. } => format!("missed; {}", self.sim.archery.line()),
            Event::DryFire { .. } => "click: nothing chambered".into(),
            Event::Empty { .. } => "empty: the slide locks back".into(),
            Event::Seat { mag, .. } => {
                format!("magazine in ({} rounds)", self.sim.prop_views()[mag].rounds)
            }
            Event::Eject { .. } => "magazine out".into(),
            Event::Chamber { chambered, .. } => {
                if chambered {
                    "a round chambered".into()
                } else {
                    "racked: nothing to chamber".into()
                }
            }
            Event::Stash { prop, rounds } => {
                format!("{} into the backpack: {rounds} rounds there", name(prop))
            }
            Event::Unstash { rounds, left, .. } => {
                format!("a magazine from the backpack: {rounds} rounds, {left} left")
            }
            Event::BackpackEmpty { .. } => "the backpack has no rounds".into(),
            Event::Pocket { prop, hand } => format!(
                "{} in the {} wrist pocket",
                name(prop),
                if hand == LEFT { "left" } else { "right" }
            ),
            Event::Holster { hip, .. } => format!(
                "the pistol in the {} holster",
                if hip == LEFT { "left" } else { "right" }
            ),
            Event::Snap { prop, x } => match self.sim.prop_kind(prop) {
                PropKind::Model(Model::Door) => "the door latched".into(),
                PropKind::Model(Model::Drawer) => "the drawer closed".into(),
                PropKind::Model(Model::Lever) => {
                    format!("the lever: {}", if x > 0.0 { "on" } else { "off" })
                }
                PropKind::Model(Model::Plate) if x > 1.0 => "a plate down".into(),
                _ => return None,
            },
            // Every quarter turn of the valve.
            Event::Click { x, .. } if (x / std::f32::consts::FRAC_PI_2).fract() < 0.1 => {
                format!("the valve: {:.2} turns open", x / std::f32::consts::TAU)
            }
            Event::Release { prop, speed, .. } if speed > 2.0 => {
                format!("threw the {} at {speed:.1} m/s", name(prop))
            }
            Event::ArrowIgnite { .. } => "arrow tip lit".into(),
            Event::Ignite { prop } => format!("ignited the {}", name(prop)),
            Event::BurnCollapse { prop } => format!("the {} burned down", name(prop)),
            Event::BeaconLit { beacon } => format!("signal beacon {} lit!", beacon + 1),
            Event::DrawbridgeDown { .. } => "drawbridge lowered!".into(),
            Event::ZiplineRigged { .. } => "zipline rigged".into(),
            Event::ZiplineStart { .. } => "riding the zipline".into(),
            Event::PadlockBreak { .. } => "padlock broken".into(),
            Event::Shatter { prop } => format!("shattered the {}", name(prop)),
            Event::DroneDestroyed { .. } => "drone disabled".into(),
            Event::CarrierDestroyed { .. } => "carrier drone disabled!".into(),
            Event::ShieldHit { remaining } => format!("shield hit ({remaining} left)"),
            Event::PlayerStunned => "shield depleted: resetting wave".into(),
            Event::MinigameStart { id } => format!("started {}", id.name()),
            Event::MinigameWin { id, score } => format!("{} complete! score {score}", id.name()),
            Event::Portal { target_station } => {
                format!("entering {}", STATIONS[target_station].name)
            }
            _ => return None,
        })
    }

    /// How far the room has faded away (the orb's circle), 0..1.
    pub fn fade(&self) -> f32 {
        room::void_fade(self.head.position)
    }

    /// Whether the real room is wanted under the picture: a hole in sight
    /// (the window near and ahead, or the lens in a hand) or the room
    /// fading. The
    /// cameras cost power, so they rest otherwise.
    pub fn wants_passthrough(&self) -> bool {
        let lens_held = self
            .sim
            .prop_views()
            .iter()
            .any(|p| p.kind == PropKind::Lens && p.held.is_some());
        // The window within 4 m and in the front half of the view.
        let to = room::WINDOW_CENTER - self.head.position;
        let ahead = self.head.rotation * Vec3::NEG_Z;
        let near_window = to.length() < 4.0 && ahead.dot(to) > 0.0;
        lens_held || near_window || self.fade() > 0.0
    }

    /// The haptics this frame: amplitude per hand.
    pub fn rumble(&self) -> [f32; 2] {
        [self.sim.buzz(LEFT), self.sim.buzz(RIGHT)]
    }
}

/// A head in the tracking space, standing at `at` and facing `yaw`.
pub fn head_pose(at: Vec3, yaw: f32) -> Pose {
    Pose::new(at, facing(yaw))
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Quat;

    #[test]
    fn stations_put_the_head_at_their_spot_facing_them() {
        let mut p = Play::new(Tuning::default());
        let head = head_pose(Vec3::new(0.7, 1.6, -0.4), 1.1);
        for (s, st) in STATIONS.iter().enumerate() {
            p.go_to(s, head);
            let eye = p.rig.then(head);
            assert!((eye.position.x - st.spot.x).abs() < 1e-4);
            assert!((eye.position.z - st.spot.z).abs() < 1e-4);
            assert!(
                (eye.position.y - 1.6).abs() < 1e-4,
                "the floor is the room's"
            );
            let d = (eye.yaw() - st.yaw).rem_euclid(std::f32::consts::TAU);
            assert!(d < 1e-3 || d > std::f32::consts::TAU - 1e-3, "station {s}");
        }
    }

    #[test]
    fn the_controllers_drive_the_hands_where_the_rig_puts_them() {
        let mut p = Play::new(Tuning::default());
        let head = head_pose(Vec3::new(0.0, 1.6, 0.0), 0.0);
        p.go_to(1, head);
        let mut t = Touch::default();
        let held = XrPose::new(Vec3::new(0.2, 1.1, -0.3), Quat::IDENTITY);
        t.hands[RIGHT].pose = Some(held);
        for _ in 0..30 {
            p.update(1.0 / 72.0, &Controls::default(), &t, head);
        }
        let want = p.rig.then(to_sim(held)).position;
        let got = p.sim.hand_views()[RIGHT].target.expect("tracked").position;
        assert!((want - got).length() < 1e-4);
    }

    #[test]
    fn passthrough_is_wanted_near_the_window_and_in_the_circle() {
        let mut p = Play::new(Tuning::default());
        let head = head_pose(Vec3::new(0.0, 1.6, 0.0), 0.0);
        let t = Touch::default();
        p.go_to(0, head);
        p.update(1.0 / 72.0, &Controls::default(), &t, head);
        assert!(!p.wants_passthrough(), "at the hand bench");
        p.go_to(3, head);
        p.update(1.0 / 72.0, &Controls::default(), &t, head);
        assert!(p.wants_passthrough(), "at the window");
        p.go_to(4, head);
        p.update(1.0 / 72.0, &Controls::default(), &t, head);
        assert!(p.fade() > 0.99 && p.wants_passthrough(), "in the circle");
    }

    /// Every face button and the right stick's click, pressed once.
    fn every_face_button() -> Vec<(Touch, Touch)> {
        [
            button::A,
            button::B,
            button::X,
            button::Y,
            button::RIGHT_STICK,
        ]
        .into_iter()
        .map(|b| {
            let now = Touch {
                buttons: b,
                ..Touch::default()
            };
            (now, Touch::default())
        })
        .collect()
    }

    #[test]
    fn no_face_button_changes_station_in_the_hub_or_a_game() {
        use vp_sim::area::BOW_STATION;
        for st in [1, BOW_STATION] {
            let mut p = Play::new(Tuning::default());
            let head = head_pose(Vec3::new(0.0, 1.6, 0.0), 0.0);
            p.go_to(st, head);
            for (now, before) in every_face_button() {
                let c = controls(&now, &before);
                assert!(!c.menu, "a face button opened the menu");
                for t in [&now, &before] {
                    p.update(1.0 / 72.0, &c, t, head);
                }
                assert_eq!(p.station, st, "a face button moved from {st}");
                assert!(p.menu.is_none());
            }
        }
    }

    /// One frame with `buttons` down, the head at `world` (in the world).
    fn frame(p: &mut Play, buttons: u32, world: Pose) {
        let t = Touch {
            buttons,
            ..Touch::default()
        };
        let head = p.rig.inverse().then(world);
        p.update(1.0 / 72.0, &Controls::default(), &t, head);
    }

    /// Whether the subtitle is among the panels drawn.
    fn subtitled(p: &Play) -> bool {
        crate::panels::shown(p)
            .iter()
            .any(|s| s.index == crate::hud::SUBTITLE_PANEL)
    }

    #[test]
    fn b_or_y_hides_the_subtitle_for_this_line_and_the_next_line_shows() {
        use vp_sim::area::{BOW_STATION, MAREN_POS};
        use vp_sim::minigame::MinigameId;
        for hide in [button::B, button::Y] {
            let mut p = Play::new(Tuning::default());
            p.go_to(BOW_STATION, head_pose(Vec3::new(0.0, 1.6, 0.0), 0.0));
            // 4.5 m from Maren: her line is subtitled.
            let at = Pose::new(MAREN_POS + Vec3::new(4.0, 1.6, 2.0), Quat::IDENTITY);
            frame(&mut p, 0, at);
            p.sim.repeat_guide(MinigameId::Bow);
            frame(&mut p, 0, at);
            assert!(subtitled(&p), "the line is subtitled");
            let line = p.sim.dialogue_line().copied().expect("said").text;
            // One press hides it, held or let go, and it stays hidden.
            for buttons in [hide, hide, hide, 0, 0, 0] {
                frame(&mut p, buttons, at);
                assert!(!subtitled(&p) && !p.subtitle.showing());
            }
            // The line is still being said, and is still on the wrist guide
            // and behind the menu's "Repeat instructions".
            assert_eq!(p.sim.dialogue_line().map(|l| l.text), Some(line));
            let texts = crate::panels::panel_texts(&p);
            assert!(
                texts[crate::scene::WRIST_GUIDE_PANEL]
                    .body
                    .starts_with(line)
            );
            assert_eq!(p.station, BOW_STATION);
            // The lower face buttons are the game's: they do not bring it
            // back, and (pressed first) would not have hidden it.
            for buttons in [button::A, 0, button::X, 0] {
                frame(&mut p, buttons, at);
                assert!(!subtitled(&p));
            }
            // A second press shows it again; a third hides it.
            frame(&mut p, hide, at);
            assert!(subtitled(&p), "pressed again, it is back");
            frame(&mut p, 0, at);
            frame(&mut p, hide, at);
            frame(&mut p, 0, at);
            assert!(!subtitled(&p));
            // Walking up to her and away again does not bring it back.
            let near = Pose::new(MAREN_POS + Vec3::new(1.5, 1.6, 1.0), Quat::IDENTITY);
            frame(&mut p, 0, near);
            assert!(p.subtitle.pose.is_none(), "her own panel reads from here");
            frame(&mut p, 0, at);
            assert!(!subtitled(&p), "still hidden for this line");
            // The next thing said is shown: here, the same step asked for
            // again with the menu's "Repeat instructions".
            let head = p.rig.inverse().then(at);
            open_menu(&mut p, head);
            pick(&mut p, MenuItem::Repeat, head);
            assert!(p.menu.is_none());
            assert!(subtitled(&p), "the next line is shown");
            frame(&mut p, 0, at);
            assert!(subtitled(&p));
        }
    }

    #[test]
    fn x_and_a_do_not_hide_the_subtitle() {
        use vp_sim::area::{BOW_STATION, MAREN_POS};
        let mut p = Play::new(Tuning::default());
        p.go_to(BOW_STATION, head_pose(Vec3::new(0.0, 1.6, 0.0), 0.0));
        let at = Pose::new(MAREN_POS + Vec3::new(4.0, 1.6, 2.0), Quat::IDENTITY);
        frame(&mut p, 0, at);
        p.sim.repeat_guide(vp_sim::minigame::MinigameId::Bow);
        for buttons in [0, button::A, 0, button::X, 0, button::RIGHT_STICK, 0] {
            frame(&mut p, buttons, at);
            assert!(subtitled(&p), "buttons {buttons:#x}");
        }
        assert_eq!(HIDE & (button::A | button::X | button::MENU), 0);
    }

    #[test]
    fn b_closes_the_menu_and_hides_the_wrist_guide_until_the_wrist_is_raised_again() {
        use vp_sim::area::BOW_STATION;
        let mut p = Play::new(Tuning::default());
        let head = head_pose(Vec3::new(0.0, 1.6, 0.0), 0.0);
        p.go_to(BOW_STATION, head);
        // The menu: B closes it, and picks nothing.
        open_menu(&mut p, head);
        let b = Touch {
            buttons: button::B,
            ..Touch::default()
        };
        p.update(1.0 / 72.0, &Controls::default(), &b, head);
        assert!(p.menu.is_none(), "B closes the menu");
        assert_eq!(p.station, BOW_STATION);
        p.update(1.0 / 72.0, &Controls::default(), &Touch::default(), head);
        // The wrist guide: raised and read, then hidden with Y, and it
        // stays hidden while the wrist stays up.
        // (the left wrist 0.35 m under the eyes and 0.3 m ahead, its back
        // turned up to them, the head looking down at it).
        let eye = p.head.position;
        let down = Pose::new(eye, Quat::from_rotation_x(-(0.35f32 / 0.3).atan()));
        let head = p.rig.inverse().then(down);
        let raised = |p: &Play, buttons: u32| {
            let mut t = Touch {
                buttons,
                ..Touch::default()
            };
            let wrist = Pose::new(
                eye + Vec3::new(-0.05, -0.35, -0.3),
                Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2),
            );
            let grip = HandInput::from_hand(LEFT, wrist, 0.0).pose.unwrap();
            t.hands[LEFT].pose = Some(to_xr(p.rig.inverse().then(grip)));
            t
        };
        for _ in 0..72 {
            let t = raised(&p, 0);
            p.update(1.0 / 72.0, &Controls::default(), &t, head);
        }
        assert!(p.wrist.shown.is_some(), "the wrist guide is up");
        let t = raised(&p, button::Y);
        p.update(1.0 / 72.0, &Controls::default(), &t, head);
        assert!(p.wrist.shown.is_none(), "Y hides it");
        for _ in 0..72 {
            let t = raised(&p, 0);
            p.update(1.0 / 72.0, &Controls::default(), &t, head);
            assert!(p.wrist.shown.is_none(), "hidden while the wrist stays up");
        }
        // Lowered and raised again, it is asked for again.
        for _ in 0..10 {
            p.update(1.0 / 72.0, &Controls::default(), &Touch::default(), head);
        }
        for _ in 0..72 {
            let t = raised(&p, 0);
            p.update(1.0 / 72.0, &Controls::default(), &t, head);
        }
        assert!(p.wrist.shown.is_some(), "raised again, it shows again");
    }

    /// The right hand at `from` (in the world), pointing at `to`, as the
    /// Touch would say it in the tracking space, trigger `trigger`.
    fn point(p: &Play, from: Vec3, to: Vec3, trigger: f32) -> Touch {
        let turn = Quat::from_rotation_arc(Vec3::NEG_Z, (to - from).normalize());
        let hand = Pose::new(from, turn);
        let grip = HandInput::from_hand(RIGHT, hand, 0.0).pose.unwrap();
        let mut t = Touch::default();
        t.hands[RIGHT].pose = Some(to_xr(p.rig.inverse().then(grip)));
        t.hands[RIGHT].trigger = trigger;
        t
    }

    #[test]
    fn a_click_of_the_left_stick_at_rest_opens_the_menu_and_closes_it() {
        let mut p = Play::new(Tuning::default());
        let head = head_pose(Vec3::new(0.0, 1.6, 0.0), 0.0);
        let click = Touch {
            buttons: button::LEFT_STICK,
            ..Touch::default()
        };
        let c = controls(&click, &Touch::default());
        assert!(c.menu, "a runtime that keeps the menu button leaves this");
        p.update(1.0 / 72.0, &c, &click, head);
        assert!(p.menu.is_some());
        // Held, it is one press.
        let held = controls(&click, &click);
        assert!(!held.menu);
        p.update(1.0 / 72.0, &held, &click, head);
        assert!(p.menu.is_some());
        let up = Touch::default();
        p.update(1.0 / 72.0, &controls(&up, &click), &up, head);
        p.update(1.0 / 72.0, &controls(&click, &up), &click, head);
        assert!(p.menu.is_none(), "and again shuts it");
    }

    #[test]
    fn a_click_with_the_left_stick_pushed_out_is_not_the_menu() {
        for stick in [
            glam::Vec2::new(0.0, 0.9),
            glam::Vec2::new(0.0, MENU_CLICK_REST + 0.05),
            glam::Vec2::new(-0.6, 0.0),
        ] {
            let mut now = Touch {
                buttons: button::LEFT_STICK,
                ..Touch::default()
            };
            now.hands[LEFT].stick = stick;
            let mut before = Touch::default();
            before.hands[LEFT].stick = stick;
            assert!(!controls(&now, &before).menu, "stick at {stick}");
        }
        // The right stick's click is nobody's.
        let right = Touch {
            buttons: button::RIGHT_STICK,
            ..Touch::default()
        };
        assert!(!controls(&right, &Touch::default()).menu);
    }

    /// Opens the menu with the menu button.
    fn open_menu(p: &mut Play, head: Pose) {
        let now = Touch {
            buttons: button::MENU,
            ..Touch::default()
        };
        let c = controls(&now, &Touch::default());
        assert!(c.menu);
        p.update(1.0 / 72.0, &c, &now, head);
        assert!(p.menu.is_some(), "the menu button opens the menu");
    }

    /// Points the right hand at item `item` and pulls the trigger.
    fn pick(p: &mut Play, item: MenuItem, head: Pose) {
        let menu = p.menu.clone().expect("open");
        let k = menu.items.iter().position(|&i| i == item).expect("listed");
        let to = menu.item_point(k);
        let from = p.head.position + Vec3::new(0.2, -0.4, -0.15);
        for trigger in [0.0, 0.0, 1.0] {
            let t = point(p, from, to, trigger);
            p.update(1.0 / 72.0, &Controls::default(), &t, head);
        }
    }

    #[test]
    fn the_menus_hub_item_goes_back_to_the_portals() {
        use vp_sim::area::{BOW_STATION, PORTAL_STATION};
        let mut p = Play::new(Tuning::default());
        let head = head_pose(Vec3::new(0.0, 1.6, 0.0), 0.0);
        p.go_to(BOW_STATION, head);
        p.update(1.0 / 72.0, &Controls::default(), &Touch::default(), head);
        open_menu(&mut p, head);
        // Pointed at, it lights the item.
        let menu = p.menu.clone().unwrap();
        let k = menu.items.iter().position(|&i| i == MenuItem::Hub).unwrap();
        let from = p.head.position + Vec3::new(0.2, -0.4, -0.15);
        let t = point(&p, from, menu.item_point(k), 0.0);
        p.update(1.0 / 72.0, &Controls::default(), &t, head);
        assert_eq!(p.menu.as_ref().unwrap().hover, Some(k), "pointed at");
        pick(&mut p, MenuItem::Hub, head);
        assert_eq!(p.station, PORTAL_STATION);
        assert!(p.menu.is_none(), "a pick closes the menu");
    }

    #[test]
    fn the_menu_button_again_or_close_shuts_it() {
        let mut p = Play::new(Tuning::default());
        let head = head_pose(Vec3::new(0.0, 1.6, 0.0), 0.0);
        p.go_to(1, head);
        open_menu(&mut p, head);
        p.update(1.0 / 72.0, &Controls::default(), &Touch::default(), head);
        let now = Touch {
            buttons: button::MENU,
            ..Touch::default()
        };
        p.update(1.0 / 72.0, &controls(&now, &Touch::default()), &now, head);
        assert!(p.menu.is_none());
        open_menu(&mut p, head);
        pick(&mut p, MenuItem::Close, head);
        assert!(p.menu.is_none());
        assert_eq!(p.station, 1);
    }

    #[test]
    fn the_menu_repeats_the_next_step_in_a_game() {
        use vp_sim::area::BOW_STATION;
        let mut p = Play::new(Tuning::default());
        let head = head_pose(Vec3::new(0.0, 1.6, 0.0), 0.0);
        p.go_to(BOW_STATION, head);
        p.update(1.0 / 72.0, &Controls::default(), &Touch::default(), head);
        open_menu(&mut p, head);
        pick(&mut p, MenuItem::Repeat, head);
        let line = p.sim.dialogue_line().expect("Maren repeats the next step");
        assert_eq!(line.text, p.sim.guide(MinigameId::Bow).how);
        assert_eq!(p.station, BOW_STATION);
    }

    #[test]
    fn while_the_menu_is_open_a_trigger_never_reaches_the_game() {
        let mut p = Play::new(Tuning::default());
        let head = head_pose(Vec3::new(0.0, 1.6, 0.0), 0.0);
        p.go_to(1, head);
        open_menu(&mut p, head);
        let from = p.head.position + Vec3::new(0.2, -0.4, -0.15);
        let t = point(&p, from, from + Vec3::new(1.0, -0.5, 0.0), 1.0);
        for _ in 0..5 {
            p.update(1.0 / 72.0, &Controls::default(), &t, head);
        }
        assert_eq!(
            p.sim.hand_views()[RIGHT].trigger,
            0.0,
            "the sim saw a trigger"
        );
        assert!(p.menu.is_some(), "pulling off the menu picks nothing");
    }

    #[test]
    fn walking_through_a_minigames_exit_door_goes_back_to_the_portals() {
        use vp_sim::area::{BOW_STATION, EXIT_BEHIND, GUN_STATION, PORTAL_STATION};
        for st in [BOW_STATION, GUN_STATION] {
            let mut p = Play::new(Tuning::default());
            let t = Touch::default();
            let head = head_pose(Vec3::new(0.0, 1.6, 0.0), 0.0);
            p.go_to(st, head);
            p.update(1.0 / 72.0, &Controls::default(), &t, head);
            assert_eq!(p.station, st);
            // A step back is not enough; walking into the door is.
            let back = head_pose(Vec3::new(0.0, 1.6, 1.0), 0.0);
            p.update(1.0 / 72.0, &Controls::default(), &t, back);
            assert_eq!(p.station, st, "a step back stays");
            let door = head_pose(Vec3::new(0.0, 1.6, EXIT_BEHIND), 0.0);
            p.update(1.0 / 72.0, &Controls::default(), &t, door);
            assert_eq!(p.station, PORTAL_STATION, "through the door from {st}");
        }
    }

    #[test]
    fn a_line_with_a_recording_plays_it_instead_of_babbling() {
        use vp_sim::area::GUN_STATION;
        use vp_sim::lines;
        let clips = std::sync::Arc::new(vp_audio::ClipBank::new(lines::ALL.len()));
        // Only the first of Tinker-7's welcome lines is recorded.
        let first = lines::TINKER_INTRO_1.index();
        assert!(clips.publish(
            first,
            Box::new(vp_audio::Clip {
                rate: 24_000,
                samples: vec![0; 24_000].into_boxed_slice(),
            })
        ));
        let mut p = Play::new(Tuning::default());
        p.set_clips(clips);
        let t = Touch::default();
        let head = head_pose(Vec3::new(0.0, 1.6, 0.0), 0.0);
        p.go_to(GUN_STATION, head);
        let (mut said, mut babbled, mut stopped) = (Vec::new(), 0, 0);
        for _ in 0..(12 * 72) {
            p.update(1.0 / 72.0, &Controls::default(), &t, head);
            for c in p.collect_audio_commands() {
                match c {
                    AudioCommand::SayLine { line, pos } => {
                        let tinker = p.sim.character_views()[1].pose.position;
                        assert!((pos - tinker).length() < 2.0, "from Tinker-7");
                        said.push(line as usize);
                    }
                    AudioCommand::Speak { active: true, .. } => {
                        // Babble only once the recorded line is over.
                        assert!(
                            p.sim
                                .dialogue_line()
                                .is_some_and(|l| l.id != lines::TINKER_INTRO_1.id)
                        );
                        babbled += 1;
                    }
                    AudioCommand::StopLine => stopped += 1,
                    _ => {}
                }
            }
        }
        assert_eq!(said, [first], "the recorded line plays once");
        assert!(babbled >= 1, "unrecorded lines still babble");
        assert!(
            stopped >= 1,
            "the recording stops when the next line begins"
        );
    }

    #[test]
    fn tinker7_babbles_once_per_line_then_goes_quiet() {
        use vp_sim::area::GUN_STATION;
        let mut p = Play::new(Tuning::default());
        let t = Touch::default();
        let head = head_pose(Vec3::new(0.0, 1.6, 0.0), 0.0);
        p.go_to(GUN_STATION, head);
        // Tinker-7's welcome: four lines, under 30 s of subtitles.
        let (mut on, mut speaking, mut starts) = (false, 0.0, 0);
        for _ in 0..(32 * 72) {
            p.update(1.0 / 72.0, &Controls::default(), &t, head);
            for c in p.collect_audio_commands() {
                if let AudioCommand::Speak { active, .. } = c {
                    if active && !on {
                        starts += 1;
                    }
                    on = active;
                }
            }
            if on {
                speaking += 1.0 / 72.0;
            }
        }
        assert!(starts >= 2, "each line starts its babble: {starts}");
        assert!(
            speaking <= starts as f32 * MAX_BABBLE + 0.1,
            "babbled {speaking:.1} s over {starts} lines"
        );
        assert!(!on, "quiet once the lines are read");
    }

    #[test]
    fn x_while_holding_bow_in_left_does_not_step_station() {
        let mut p = Play::new(Tuning::default());
        let head = head_pose(Vec3::new(0.0, 1.6, 0.0), 0.0);
        let bow_station = vp_sim::area::BOW_STATION;
        p.go_to(bow_station, head);

        let bow = p
            .sim
            .props_of(bow_station)
            .into_iter()
            .find(|&i| p.sim.prop_kind(i) == PropKind::Model(Model::Bow))
            .expect("Beacon Ridge bow");
        let c = p.sim.prop_pose(bow).position;
        let r = vp_sim::facing(0.0);
        let over = |up: f32| {
            let hp = Pose::new(c + Vec3::Y * up - r * vp_sim::GRAB_POINT, r);
            vp_sim::HandInput::from_hand(LEFT, hp, 0.0).pose.unwrap()
        };
        let mut touch_hover = Touch::default();
        touch_hover.hands[LEFT].pose = Some(to_xr(p.rig.inverse().then(over(0.14))));
        p.update(1.0 / 72.0, &Controls::default(), &touch_hover, head);
        let mut touch_at = Touch::default();
        touch_at.hands[LEFT].pose = Some(to_xr(p.rig.inverse().then(over(0.03))));
        for _ in 0..8 {
            p.update(1.0 / 72.0, &Controls::default(), &touch_at, head);
        }
        touch_at.hands[LEFT].squeeze = 1.0;
        for _ in 0..4 {
            p.update(1.0 / 72.0, &Controls::default(), &touch_at, head);
        }
        assert_eq!(p.sim.holding(LEFT), Some(bow), "left hand should hold bow");

        let mut touch_x = touch_at;
        touch_x.buttons = button::X;
        let ctrl = controls(&touch_x, &touch_at);
        p.update(1.0 / 72.0, &ctrl, &touch_x, head);
        assert_eq!(
            p.station, bow_station,
            "pressing X while holding the bow in LEFT must draw rope arrows, not step stations"
        );
    }
}

#[cfg(test)]
mod teleport_tests {
    use super::*;
    use glam::{Quat, Vec2};

    /// The right controller held at the chest, pointing `pitch_deg` up
    /// along the tracking space's -Z.
    fn pointing(pitch_deg: f32) -> Touch {
        let mut t = Touch::default();
        let hand = Pose::new(
            Vec3::new(0.2, 1.2, -0.25),
            Quat::from_rotation_x(pitch_deg.to_radians()),
        );
        let grip = HandInput::from_hand(RIGHT, hand, 0.0).pose.unwrap();
        t.hands[RIGHT].pose = Some(XrPose::new(grip.position, grip.rotation));
        t
    }

    fn stick(x: f32, y: f32) -> Controls {
        let mut c = Controls::default();
        c.sticks[RIGHT] = Vec2::new(x, y);
        c
    }

    fn frames(p: &mut Play, n: usize, c: &Controls, t: &Touch, head: Pose) {
        for _ in 0..n {
            p.update(1.0 / 72.0, c, t, head);
        }
    }

    #[test]
    fn stick_forward_aims_and_letting_go_teleports() {
        let mut p = Play::new(Tuning::default());
        let head = head_pose(Vec3::new(0.0, 1.6, 0.0), 0.0);
        // Stand beyond the window wall, facing open floor (+Z is behind the
        // tracking space's -Z there: station 4 faces +Z).
        p.go_to(3, head);
        let t = pointing(20.0);
        frames(&mut p, 10, &Controls::default(), &t, head);
        let start = p.head.position;
        frames(&mut p, 5, &stick(0.0, 1.0), &t, head);
        let aim = p.aim.clone().expect("aiming");
        let landing = aim.arc.landing.expect("came down");
        assert!(landing.ok(), "{landing:?}");
        frames(&mut p, 3, &stick(0.0, 0.0), &t, head);
        assert!(p.aim.is_none());
        assert!(p.blink() > 0.0, "the view blinks");
        frames(&mut p, 30, &Controls::default(), &t, head);
        assert_eq!(p.blink(), 0.0);
        let moved = p.head.position;
        let flat = |v: Vec3| Vec3::new(v.x, 0.0, v.z);
        assert!(
            (flat(moved) - flat(landing.at)).length() < 0.01,
            "the head is over the landing: {moved:?} {landing:?}"
        );
        assert!(
            (flat(moved) - flat(start)).length() > 1.5,
            "it went somewhere"
        );
        // Facing along the arc.
        let d = (p.head.yaw() - aim.yaw).rem_euclid(std::f32::consts::TAU);
        assert!(d < 1e-3 || d > std::f32::consts::TAU - 1e-3);
    }

    #[test]
    fn the_stick_turns_where_you_will_face() {
        let mut p = Play::new(Tuning::default());
        let head = head_pose(Vec3::new(0.0, 1.6, 0.0), 0.0);
        p.go_to(3, head);
        let t = pointing(20.0);
        frames(&mut p, 5, &stick(0.0, 1.0), &t, head);
        let ahead = p.aim.as_ref().unwrap().yaw;
        frames(&mut p, 5, &stick(1.0, 0.0), &t, head);
        let right = p.aim.as_ref().unwrap().yaw;
        let turned = (right - ahead).rem_euclid(std::f32::consts::TAU);
        assert!(
            (turned - std::f32::consts::FRAC_PI_2).abs() < 1e-3,
            "{turned}"
        );
    }

    #[test]
    fn a_red_arc_goes_nowhere() {
        let mut p = Play::new(Tuning::default());
        let head = head_pose(Vec3::new(0.0, 1.6, 0.0), 0.0);
        // At the hand bench, pointing level at its wall.
        p.go_to(0, head);
        let t = pointing(0.0);
        frames(&mut p, 5, &stick(0.0, 1.0), &t, head);
        let l = p.aim.as_ref().unwrap().arc.landing.expect("hits the wall");
        assert!(!l.ok());
        let rig = p.rig;
        frames(&mut p, 20, &stick(0.0, 0.0), &t, head);
        assert_eq!(p.rig, rig, "stayed");
        assert_eq!(p.blink(), 0.0);
    }

    #[test]
    fn a_hooked_plate_pulls_you_up_onto_its_platform() {
        let mut p = Play::new(Tuning::default());
        let head = head_pose(Vec3::new(0.0, 1.6, 0.0), 0.0);
        p.go_to(room::HARPOON, head);
        frames(&mut p, 5, &Controls::default(), &Touch::default(), head);
        for k in 0..room::ANCHORS.len() {
            p.start_pull(k);
            let mut dim: f32 = 0.0;
            for _ in 0..(6.0 * 72.0) as usize {
                frames(&mut p, 1, &Controls::default(), &Touch::default(), head);
                dim = dim.max(p.blink());
            }
            assert!(p.pull.is_none(), "arrived");
            let stand = room::ANCHORS[k].stand;
            let feet = p.head.position - Vec3::Y * 1.6;
            assert!((feet - stand).length() < 1e-3, "{feet} for {stand}");
            assert!((dim - PULL_DIM).abs() < 0.02);
            // Teleporting may land you there too: it is a floor.
            let arc = p
                .sim
                .teleport_arc(stand + Vec3::new(0.0, 3.0, -0.5), Vec3::NEG_Y);
            assert!(arc.landing.is_some_and(|l| l.ok()), "{:?}", arc.landing);
        }
    }

    #[test]
    fn a_platform_lifts_the_floor() {
        let mut p = Play::new(Tuning::default());
        let head = head_pose(Vec3::new(0.0, 1.6, 0.0), 0.0);
        p.going = Some((room::COURSE + Vec3::Y * 0.3, 0.0, 0.0));
        frames(&mut p, 20, &Controls::default(), &Touch::default(), head);
        assert!((p.head.position.y - 1.9).abs() < 1e-3, "{:?}", p.head);
    }
}
