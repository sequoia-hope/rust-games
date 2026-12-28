//! The game in the headset, without the headset: the controllers to the
//! simulation's hands, where the player stands (the "rig": the tracking
//! space's pose in the world), the panels, what is heard and what is felt.
//!
//! Getting about is the playground's: push either stick forward to throw a
//! teleport arc from that hand (the stick's way turns where you will face;
//! let go to go, if the arc is blue), and the right stick flicks a 30°
//! turn. The menu button opens the menu. The face buttons are the game's
//! (X or A at the quiver is a rope arrow).
//!
//! The game moves the player twice by itself: into Deck 7's program as
//! they step through its arch, and back into the room when it ends
//! ([`GameEvent::Moved`]). The rig goes with them, so the room under
//! their feet never moves (DECISIONS H35).

use crate::sight::Solids;
use glam::{Quat, Vec3};
use hd_sim::level::Food;
use hd_sim::lines::Speaker;
use hd_sim::{Beat, Game, GameEvent, level};
use pk_xr::touch::{LEFT, RIGHT, Touch, button};
use vp_audio::{AreaMusic, AudioCommand, CharacterVoice, MusicMood, SoundId};
use vp_quest::play::{Aim, Controls, HIDE, babble_secs, event_sfx, to_sim};
use vp_sim::teleport::Refusal;
use vp_sim::{HandInput, Input, Pose, Tuning, facing};

use crate::hud::{Follow, Panel, Pick, Wrist};

/// How far forward a stick goes to start a teleport arc, and how near the
/// middle it comes back to let it go.
const AIM_START: f32 = 0.7;
const AIM_RELEASE: f32 = 0.25;
/// The blink of a teleport: dark out, then back in, s.
const BLINK_OUT: f32 = 0.07;
const BLINK_IN: f32 = 0.12;
/// A panel left this far behind closes (the menu) or comes along (the
/// day's card), m.
const PANEL_LEFT: f32 = 1.5;
/// How long the room takes to come up out of the dark when the program
/// has ended, s; its grid flares and settles over [`REVEAL_SECS`].
const ROOM_IN: f32 = 0.6;
pub const REVEAL_SECS: f32 = 3.0;
/// How near the glass doors their marker goes out, m.
const DOORS_NEAR: f32 = 3.5;
/// Standing this near the sheet with the pen in hand, the sheet is under
/// the hand and wants no marker over it (its printed box is the mark), m.
const SHEET_NEAR: f32 = 1.3;

/// The beat a test run starts at, by name (`beat=drift`).
pub fn beat_named(name: Option<&str>) -> Result<Option<Beat>, String> {
    match name {
        None => Ok(None),
        Some(n) => Beat::named(n)
            .map(Some)
            .ok_or_else(|| format!("no beat \"{n}\"")),
    }
}

/// The rig that puts a head now at `head` (in the tracking space) over
/// `at` on the floor, facing `yaw`.
fn rig_putting(head: Pose, at: Vec3, yaw: f32) -> Pose {
    let turn = facing(yaw - head.yaw());
    let flat = Vec3::new(head.position.x, 0.0, head.position.z);
    Pose::new(at - turn * flat, turn)
}

/// How each speaker babbles until they have recorded lines: the guide
/// chirps (she is the deck's) and so does the pilot (an intercom); the
/// clerk and the cook speak.
fn voice_of(s: Speaker) -> CharacterVoice {
    match s {
        Speaker::Guide | Speaker::Pilot => CharacterVoice::Tinker7,
        Speaker::Clerk | Speaker::Cook => CharacterVoice::Maren,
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
    pub subtitle: Follow,
    pub wrist: Wrist,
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
    /// How many shifts at the belt have had their card.
    shifts_reported: u32,
    /// Whether this climb's card has been shown.
    climb_reported: bool,
    /// How long since the program ended and the room showed, s (`None`
    /// before).
    pub revealed: Option<f32>,
    /// A hide button (B, Y) was down last frame, so a press hides once.
    hide_down: bool,
    /// The level's fixed pieces, for lines of sight.
    pub solids: Solids,
    /// The last frame's length, s.
    dt: f32,
    music: Option<(AreaMusic, MusicMood)>,
    /// What happened, for the log.
    pub notices: Vec<String>,
    /// This frame's sounds from the story (the hands' own are the sim's).
    sounds: Vec<AudioCommand>,
}

impl Play {
    /// The day from its start, in the shuttle.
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
            subtitle: Follow::default(),
            wrist: Wrist::default(),
            jolt: [0.0; 2],
            babble: None,
            clips: None,
            recorded: false,
            reported: false,
            shifts_reported: 0,
            climb_reported: false,
            revealed: None,
            hide_down: false,
            solids: Solids::of_level(),
            dt: 0.0,
            music: None,
            notices: Vec::new(),
            sounds: Vec::new(),
        };
        let (at, yaw) = Beat::Descent.spot();
        p.stand(at, yaw, Pose::new(Vec3::Y * 1.6, facing(0.0)));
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
        if beat != Beat::Descent {
            self.game.skip_to(beat);
        }
        let (at, yaw) = beat.spot();
        self.stand(at, yaw, head);
        self.revealed = (beat > Beat::Bell).then_some(REVEAL_SECS);
    }

    /// Starts the day over, the head now at `head` in the tracking space.
    fn restart(&mut self, head: Pose) {
        self.game = Game::new(self.tuning.clone());
        self.rig = Pose::IDENTITY;
        let (at, yaw) = Beat::Descent.spot();
        self.stand(at, yaw, head);
        self.aim = None;
        self.going = None;
        self.menu = None;
        self.subtitle = Follow::default();
        self.wrist = Wrist::default();
        self.reported = false;
        self.revealed = None;
    }

    /// Whether the player is in Deck 7's program: the range is drawn, and
    /// nothing of the world.
    pub fn in_program(&self) -> bool {
        level::in_program(self.head.position)
    }

    /// The head as it is shown: in the shuttle on its way down, up in the
    /// air with it ([`Game::descent`]); what is heard wants this one.
    pub fn shown_head(&self) -> Pose {
        let off = self.game.descent().unwrap_or(Vec3::ZERO);
        Pose::new(self.head.position + off, self.head.rotation)
    }

    fn move_rig(&mut self, rig: Pose) {
        let delta = rig.then(self.rig.inverse());
        self.game.shift(delta);
        self.rig = rig;
    }

    /// Aims, lets go and carries out teleports, with the head at `head` in
    /// the tracking space.
    fn teleport(&mut self, dt: f32, c: &Controls, head: Pose) {
        // Not in the shuttle on its way down.
        if !self.game.may_teleport() {
            self.aim = None;
            self.going = None;
            return;
        }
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
        // Not from a hand pushed through a wall; and not where the game
        // will not have it (across a shut door, onto the clerk): the arc
        // shows red there, as on any ground that is no landing.
        let mut arc = self
            .game
            .sim
            .teleport_arc_seen(self.head.position, from, dir);
        if let Some(l) = &mut arc.landing
            && l.ok()
            && !self.game.may_land(l.at)
        {
            l.refusal = Some(Refusal::NotYet);
        }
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
        for j in &mut self.jolt {
            *j = (*j - 3.0 * dt).max(0.0);
        }
        if let Some(t) = &mut self.revealed {
            *t += dt;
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
        if c.menu {
            self.menu = match self.menu {
                Some(_) => None,
                None => Some(Panel::menu(self.head, &self.game)),
            };
        }
        let left = |p: &Panel| (p.pose.position - self.head.position).length() > PANEL_LEFT;
        if self.menu.as_ref().is_some_and(left) {
            // The menu is left behind; a day's card comes along (a blind
            // player who was mid-teleport as it opened never saw it, and
            // nothing else says the day is over).
            match &mut self.menu {
                Some(card) if card.stays => card.bring(self.head),
                _ => self.menu = None,
            }
        }
        // B or Y hides the subtitle for the line being said, and shows it
        // again: they do nothing else in this game.
        let hide = touch.buttons & HIDE != 0;
        if hide && !self.hide_down {
            self.subtitle.toggle_hidden();
        }
        self.hide_down = hide;

        let mut input = Input {
            head: self.head,
            ..Input::default()
        };
        // While a panel is up the triggers point and pick: none of them
        // looses an arrow, and no face button reaches the game.
        let pointing = self.menu.is_some();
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
        // The game may have moved the player (into the program, or back
        // into the room): the rig goes too, before anything is drawn.
        for e in self.game.events.clone() {
            if let GameEvent::Moved { by } = e {
                self.rig.position += by;
                self.head.position += by;
                self.aim = None;
                self.going = None;
                if let Some(m) = &mut self.menu {
                    m.bring(self.head);
                }
            }
        }

        let triggers = [touch.hands[LEFT].trigger, touch.hands[RIGHT].trigger];
        let picked = self
            .menu
            .as_mut()
            .and_then(|p| p.step(&self.game.sim, triggers));
        if let Some(pick) = picked {
            self.pick(pick, head);
        }
        self.story();
        // The day's card, once, when everyone has said their piece.
        if !self.reported
            && self.menu.is_none()
            && let Some(day) = self.game.day_report()
        {
            self.reported = true;
            self.menu = Some(Panel::day(self.head, &day));
        }
        // A shift's card, once a shift, when the guide has said her piece.
        if self.menu.is_none()
            && self.shifts_reported < self.game.mine().shifts
            && let Some(t) = self.game.shift_report()
        {
            self.shifts_reported = self.game.mine().shifts;
            self.menu = Some(Panel::shift(self.head, &t));
        }
        // And a climb's, at the top.
        if self.menu.is_none()
            && !self.climb_reported
            && let Some(t) = self.game.climb_report()
        {
            self.climb_reported = true;
            // Beside the pennant's pole, not behind it, for whoever
            // stands with a hand on it.
            let mut head = self.head;
            let to = level::PENNANT - head.position;
            if Vec3::new(to.x, 0.0, to.z).length() < 1.5 {
                let f = head.rotation * Vec3::NEG_Z;
                let right = f.z * to.x - f.x * to.z <= 0.0;
                let turn = if right { 0.6 } else { -0.6 };
                head.rotation = Quat::from_rotation_y(turn) * head.rotation;
            }
            self.menu = Some(Panel::climb(head, &t));
        }
        let points = self.task_points();
        self.subtitle
            .step(self.game.saying(), self.head, &points, &self.solids, dt);
        // The wrist: the watch's, on the hand that wears it, once there is
        // one.
        match self.game.watch() {
            Some(h) => self.wrist.step_watch(&self.game.sim, h, dt),
            None => self.wrist = Wrist::default(),
        }
    }

    fn pick(&mut self, pick: Pick, head: Pose) {
        match pick {
            Pick::Repeat => {
                self.game.repeat();
                self.menu = None;
            }
            // Back to where this part of the day began (in the range,
            // to its stop; nobody is taken out of the program by it).
            Pick::Checkpoint => {
                let (at, yaw) = self.game.beat().spot();
                if level::in_program(at) == self.in_program() {
                    self.stand(at, yaw, head);
                    self.notices.push("back to where this part began".into());
                }
                self.menu = None;
            }
            Pick::StartOver => {
                self.restart(head);
                self.notices.push("started over".into());
            }
            Pick::Close => self.menu = None,
            // Day two: Deck 5, wherever the day had got to.
            Pick::DayTwo => {
                self.skip_to(Beat::Tentacles, head);
                self.menu = None;
                self.reported = true;
                self.notices.push("on to Deck 5".into());
            }
            Pick::Shift => {
                self.game.another_shift();
                self.menu = None;
                self.notices.push("another shift".into());
            }
            // Out of a deck: back in the station, day one done.
            Pick::Leave => {
                self.skip_to(Beat::DayDone, head);
                self.menu = None;
                // The day's card has been had, or was never earned.
                self.reported = true;
                self.notices.push("left the deck".into());
            }
            // Day three: Deck 6, wherever the day had got to.
            Pick::DayThree => {
                self.skip_to(Beat::Climb, head);
                self.menu = None;
                self.reported = true;
                self.climb_reported = false;
                self.notices.push("on to Deck 6".into());
            }
            Pick::Climb => {
                self.game.another_climb();
                self.stand(level::YARD_SPOT, level::YARD_YAW, head);
                self.menu = None;
                self.climb_reported = false;
                self.notices.push("the climb again".into());
            }
            Pick::Card => {
                self.menu = self
                    .game
                    .day_report()
                    .map(|day| Panel::day(self.head, &day));
            }
        }
    }

    /// This frame of the story: what is heard and felt of it.
    fn story(&mut self) {
        let sfx = |sounds: &mut Vec<AudioCommand>, id, pos: Option<Vec3>, gain| {
            sounds.push(AudioCommand::TriggerSfx { id, pos, gain });
        };
        self.sounds
            .extend(crate::sound::story_sounds(&self.game, self.head));
        let holds = |g: &Game, p: usize| {
            [LEFT, RIGHT]
                .into_iter()
                .find(|&h| g.sim.holding(h) == Some(p))
        };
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
                        // The chirp that begins it comes from whoever
                        // speaks: the cabin's intercom, the desk, the
                        // counter (the babble itself has no place).
                        let from = match line.speaker {
                            Speaker::Pilot | Speaker::Clerk | Speaker::Cook => Some(
                                crate::sound::speaker_pos(&self.game, line.speaker, self.head),
                            ),
                            Speaker::Guide => None,
                        };
                        sfx(&mut self.sounds, SoundId::DialogueNext, from, 0.5);
                    }
                    self.recorded = clip.is_some();
                }
                GameEvent::Beat(b) => {
                    self.notices.push(format!("beat: {b:?}"));
                }
                GameEvent::Dissolved { prop, .. } => {
                    self.notices
                        .push(format!("gone with the program: prop {prop}"));
                }
                GameEvent::Made { .. } => {}
                // The shuttle is down: a bump up through the floor.
                GameEvent::Touchdown => {
                    self.jolt = [0.9; 2];
                    self.notices.push("touchdown".into());
                }
                // The hatch's latch lets go: a tick.
                GameEvent::HatchOpened => {
                    self.jolt = [self.jolt[0].max(0.25), self.jolt[1].max(0.25)];
                }
                // The stamp, felt in the hand that has the pen.
                GameEvent::Signed { tidy } => {
                    if let Some(h) = holds(&self.game, self.game.props.pen) {
                        self.jolt[h] = 0.45;
                    }
                    self.notices.push(format!("signed in (an X: {tidy})"));
                }
                GameEvent::WatchOut { .. } => {}
                // The strap closes: a snap on the wrist it is on, a tick in
                // the hand that put it there.
                GameEvent::WatchOn { hand } => {
                    self.jolt[hand] = 0.8;
                    self.jolt[1 - hand] = self.jolt[1 - hand].max(0.3);
                    self.notices.push(format!(
                        "the watch is on the {} wrist",
                        if hand == LEFT { "left" } else { "right" }
                    ));
                }
                GameEvent::Door { open } => {
                    self.notices.push(format!(
                        "Deck 7's door {}",
                        if open { "opens" } else { "shuts" }
                    ));
                }
                GameEvent::Gate { open } => {
                    self.notices.push(format!(
                        "the range's gate {}",
                        if open { "opens" } else { "shuts" }
                    ));
                }
                // (A climber is moved every frame: nothing to note.)
                GameEvent::Moved { by } => {
                    if by.length() > 3.0 {
                        self.notices
                            .push(format!("moved by ({:.0}, {:.0}, {:.0})", by.x, by.y, by.z));
                    }
                }
                GameEvent::Climb(c) => {
                    use hd_sim::climb::ClimbEvent as C;
                    match c {
                        C::Gripped { hand } => self.jolt[hand] = self.jolt[hand].max(0.5),
                        C::LetGo => {}
                        C::Fell { fell, .. } => {
                            let hard = (0.3 + 0.12 * fell).min(1.0);
                            self.jolt = [hard; 2];
                            self.notices.push(format!("fell {fell:.1} m"));
                        }
                        C::ToppedOut { .. } => {
                            self.jolt = [0.4; 2];
                            self.notices.push("up onto the ledge".into());
                        }
                        C::PullBegan { anchor } => {
                            self.jolt = [0.6; 2];
                            self.notices
                                .push(format!("the line pulls to plate {anchor}"));
                        }
                        C::PullEnded { .. } => self.jolt = [0.4; 2],
                        C::Flagged { hand } => {
                            self.jolt[hand] = 0.7;
                            self.notices.push("a hand on the pennant".into());
                        }
                        C::Stage(s) => self.notices.push(format!("the climb: {s:?}")),
                    }
                }
                GameEvent::ProgramStarted => {
                    self.notices.push("into Deck 7's program".into());
                }
                GameEvent::ProgramEnding => {
                    self.notices.push("the program is ending".into());
                }
                GameEvent::ProgramEnded => {
                    self.revealed = Some(0.0);
                    self.notices.push("Deck 7's program ended".into());
                }
                GameEvent::BirdsOut { .. } => {
                    self.notices.push("the case bursts: birds".into());
                }
                // The bell: felt in the bow hand.
                GameEvent::BellRung { .. } => {
                    if let Some(h) = holds(&self.game, self.game.props.bow) {
                        self.jolt[h] = 0.6;
                    }
                    self.notices.push("the bell rang".into());
                }
                GameEvent::Scoop { food, n, .. } => {
                    self.notices
                        .push(format!("scooped {n} bits of {}", food.name()));
                }
                GameEvent::Splat { food, hard, .. } => {
                    self.notices.push(format!(
                        "a handful of {} {}",
                        food.name(),
                        if hard {
                            "went everywhere"
                        } else {
                            "tipped out"
                        }
                    ));
                }
                GameEvent::Bite { food, .. } => {
                    self.jolt = [self.jolt[0].max(0.2), self.jolt[1].max(0.2)];
                    self.notices.push(format!("a bite of {}", food.name()));
                }
                GameEvent::PutBack { prop, .. } => {
                    self.notices.push(format!("put back: prop {prop}"));
                }
                // The belt: the suckers felt in the arm that fires them.
                GameEvent::Mine(m) => {
                    use hd_sim::mine::MineEvent as M;
                    match m {
                        M::Fired { hand } => self.jolt[hand] = self.jolt[hand].max(0.2),
                        M::Bit { hand, id, ore } => {
                            self.jolt[hand] = 0.8;
                            self.notices.push(format!("bit rock {id} (ore: {ore})"));
                        }
                        M::Binned { ore, id, right, .. } => {
                            if !right {
                                self.jolt = [0.5, 0.5];
                            }
                            self.notices.push(format!(
                                "rock {id} in the {} bin (ore: {ore})",
                                if right { "right" } else { "wrong" }
                            ));
                        }
                        M::Lost { id, .. } => self.notices.push(format!("rock {id} missed")),
                        M::Quickened => self.notices.push("the belt quickens".into()),
                        M::Started => self.notices.push("the belt starts".into()),
                        M::Ended => self.notices.push("the shift ends".into()),
                        M::Whiffed { .. } | M::LetGo { .. } => {}
                    }
                }
            }
        }
    }

    /// How dark the whole view is, 0..1: a teleport's blink; the program
    /// going out round the player, and the room coming up after.
    pub fn blink(&self) -> f32 {
        let going = match self.going {
            Some((_, _, t)) if t < BLINK_OUT => t / BLINK_OUT,
            Some((_, _, t)) => (1.0 - (t - BLINK_OUT) / BLINK_IN).clamp(0.0, 1.0),
            None => 0.0,
        };
        let ending = if self.game.program() {
            self.game.program_fade().powf(1.5)
        } else {
            0.0
        };
        let room = match self.revealed {
            Some(t) if t < ROOM_IN => 1.0 - t / ROOM_IN,
            _ => 0.0,
        };
        // A fall and a ride up the line: dimmed a little, for comfort.
        let climb = self.game.climb();
        let moved = if climb.pulled() {
            vp_quest::play::PULL_DIM
        } else if climb.falling() {
            0.25
        } else {
            0.0
        };
        going.max(ending).max(room).max(moved)
    }

    /// The haptics this frame: amplitude a hand.
    pub fn rumble(&self) -> [f32; 2] {
        [LEFT, RIGHT].map(|h| self.game.sim.buzz(h).max(self.jolt[h]))
    }

    /// What the wrist panel says: the objective, and under it where the
    /// watch's arrow leads and how far.
    pub fn wrist_text(&self) -> (&'static str, String) {
        let g = &self.game;
        let footer = g
            .waypoint()
            .map(|way| format!("{}: {:.0} m", way.name, way.left.max(1.0)))
            .unwrap_or_default();
        (g.objective(), footer)
    }

    /// Whether something stands between `a` and `b` that cannot be seen
    /// through: a fixed piece of the level that is not glass, Deck 7's
    /// door while it is shut, the range's gate while it is, the shuttle's
    /// hatch while it is (but for its window).
    pub fn blocked(&self, a: Vec3, b: Vec3) -> bool {
        if self.solids.blocks(a, b, true) {
            return true;
        }
        let d = b - a;
        // A door in an arch: Deck 7's, or the gate's in the range.
        let through = |open: f32, x: f32, z: (f32, f32)| {
            if open >= 0.9 || d.x.abs() < 1e-4 {
                return false;
            }
            let t = (x - a.x) / d.x;
            let p = a + d * t;
            (0.0..=1.0).contains(&t) && p.z > z.0 && p.z < z.1 && p.y < level::ARCH_TOP
        };
        if through(self.game.door(), level::THRESHOLD_X, level::ARCH_Z) {
            return true;
        }
        let pz = level::PROGRAM.z;
        if through(
            self.game.gate(),
            level::GATE_X,
            (level::ARCH_Z.0 + pz, level::ARCH_Z.1 + pz),
        ) {
            return true;
        }
        // The hatch, in the cabin's south end.
        if self.game.hatch() < 0.5 && d.z.abs() > 1e-4 {
            let c = level::CABIN;
            let t = (c.z + level::CABIN_HALF.y - a.z) / d.z;
            let p = a + d * t;
            let (mid, half) = level::HATCH_WINDOW;
            let slab = level::hatch_pose(0.0).position;
            let window =
                (p.x - slab.x - mid.x).abs() < half.x && (p.y - slab.y - mid.y).abs() < half.y;
            if (0.0..=1.0).contains(&t)
                && (p.x - c.x).abs() < level::HATCH_HALF_WIDTH
                && p.y > c.y
                && p.y < c.y + level::HATCH_HEIGHT
                && !window
            {
                return true;
            }
        }
        false
    }

    /// Whether the head can see the place `at` (a point on the floor, or
    /// a thing): a look at chest height over it, or at it, gets there.
    fn in_sight(&self, at: Vec3) -> bool {
        let eye = self.head.position;
        !self.blocked(eye, at + Vec3::Y * 0.1) || !self.blocked(eye, at + Vec3::Y * 1.2)
    }

    /// Whether prop `p` is in a hand.
    fn in_hand(&self, p: usize) -> bool {
        [LEFT, RIGHT]
            .iter()
            .any(|&h| self.game.sim.holding(h) == Some(p))
    }

    /// The first food not yet on the tray, if any.
    fn next_food(&self) -> Option<Food> {
        let served = self.game.served();
        Food::ALL.into_iter().find(|f| !served[f.index()])
    }

    /// Where the objective's marker stands, if the objective is a place:
    /// before the watch, the thing the player was told about; once it is
    /// on, its arrow leads, and a marker stands only on what is in plain
    /// sight (never a beam through a wall).
    pub fn marker(&self) -> Option<Vec3> {
        let g = &self.game;
        let bench = level::BENCH + Vec3::Y * level::BENCH_HALF.y;
        let at_the_end = |g: &Game| {
            g.waypoint()
                .filter(|w| w.last && self.in_sight(w.at))
                .map(|w| w.at)
        };
        match g.beat() {
            Beat::Arrive if g.has_bow() => None,
            Beat::Arrive => Some(bench).filter(|&b| self.in_sight(b)),
            // The sheet under a hand that has the pen needs no mark over
            // it: the box printed on it is the mark.
            Beat::SignIn => g.marker_hint().filter(|&at| {
                at != level::SHEET.center || (at - self.head.position).length() > SHEET_NEAR
            }),
            // The doors' mark is for finding them from the pad: not in the
            // face of whoever is walking through them.
            Beat::Disembark => g
                .marker_hint()
                .filter(|&at| (at - self.head.position).length() > DOORS_NEAR),
            // The place the arrow leads to, once it can be seen.
            Beat::FindDeck | Beat::Drift | Beat::Ledge | Beat::Bell | Beat::Lunch => at_the_end(g),
            // A tray first; then the pan of the next thing not yet on it.
            Beat::Serve if !g.served().iter().any(|&s| s) && !self.in_hand(g.props.tray) => {
                Some(g.sim.prop_pose(g.props.tray).position)
            }
            Beat::Serve => self.next_food().map(level::pan_spot),
            // A seat, until one is sat in.
            Beat::Eat => {
                let feet = Vec3::new(self.head.position.x, 0.0, self.head.position.z);
                let seat = (0..level::TABLES.len())
                    .map(level::seat)
                    .min_by(|a, b| (*a - feet).length().total_cmp(&(*b - feet).length()))?;
                ((seat - feet).length() > hd_sim::SEATED).then_some(seat)
            }
            _ => g.marker_hint(),
        }
    }

    /// What the beat has the player look at, aim at or reach for: the
    /// subtitle keeps off the lines of sight to these (`hud::Follow`).
    pub fn task_points(&self) -> Vec<Vec3> {
        let g = &self.game;
        let mut out: Vec<Vec3> = self.marker().into_iter().collect();
        let lying = |p: usize| {
            (!g.sim.is_stashed(p) && !self.in_hand(p)).then(|| g.sim.prop_pose(p).position)
        };
        let live = |ps: &[usize]| -> Vec<Vec3> {
            ps.iter()
                .filter(|&&p| !g.sim.is_stashed(p))
                .map(|&p| g.sim.prop_pose(p).position)
                .collect()
        };
        match g.beat() {
            // The windows, and the land through them.
            Beat::Descent => {
                let (c, h) = (level::CABIN, level::CABIN_HALF);
                let y = c.y + 0.5 * (level::SHUTTLE_WINDOW_Y.0 + level::SHUTTLE_WINDOW_Y.1);
                for side in [-1.0f32, 1.0] {
                    let pane = Vec3::new(c.x + side * h.x, y, c.z);
                    out.push(pane);
                    out.push(pane + Vec3::new(side * 30.0, -8.0, 6.0));
                }
                let (mid, _) = level::HATCH_WINDOW;
                out.push(level::hatch_pose(0.0).apply(Vec3::new(mid.x, mid.y, 0.0)));
            }
            // The doors, from their foot to the marker over them.
            Beat::Disembark => {
                let x = 0.5 * (level::DOORS_X.0 + level::DOORS_X.1);
                out.push(Vec3::new(x, 0.1, level::ATRIUM.0.y));
                out.push(Vec3::new(x, 1.3, level::ATRIUM.0.y));
            }
            Beat::SignIn => {
                out.push(level::SHEET.center);
                out.extend(lying(g.props.pen));
            }
            Beat::Watch => {
                out.extend(lying(g.props.watch));
                out.push(level::CLERK + Vec3::Y * 1.5);
            }
            Beat::FindDeck | Beat::Lunch => {
                out.extend(g.waypoint().map(|w| w.at + Vec3::Y * 0.1));
            }
            Beat::Arrive | Beat::Reveal | Beat::DayDone => {}
            Beat::Balloons => {
                for (k, &b) in g.props.balloons.iter().enumerate() {
                    if !g.popped(k) {
                        out.push(g.sim.prop_pose(b).position);
                    }
                }
            }
            Beat::Drift => out.extend(live(&g.props.drifters)),
            Beat::Ledge => out.extend(lying(g.props.case)),
            Beat::Birds => out.extend(live(&g.props.birds)),
            Beat::Bell => out.push(level::BELL),
            // The counter, where the cook is and the pans.
            Beat::Serve => {
                out.push(level::COOK + Vec3::Y * 1.5);
                out.extend(Food::ALL.map(level::pan_spot));
                out.extend(lying(g.props.tray));
            }
            Beat::Eat => {
                out.extend(lying(g.props.tray));
            }
            // The next thing to take: a hold, the lip, the gun, a plate.
            Beat::Climb => {
                use hd_sim::climb::Stage;
                let anchors = level::yard_anchors();
                match g.climb().stage {
                    Stage::Wall | Stage::LetGo | Stage::Top => {
                        let feet = g.climb().feet().unwrap_or(0.0);
                        out.extend(
                            (0..level::HOLDS)
                                .map(level::hold)
                                .filter(|h| h.y > feet + 0.8 && h.y < feet + 2.3),
                        );
                    }
                    Stage::Gun => {
                        out.extend(lying(g.props.gun));
                        out.push(anchors[1].plate);
                    }
                    Stage::Tower => out.push(anchors[2].plate),
                    Stage::Done => out.push(level::PENNANT + Vec3::Y * 1.3),
                }
            }
            // Your own arms, down to their tips.
            Beat::Tentacles => {
                for t in g.tentacles().iter().flatten() {
                    out.push(t.at[hd_sim::tentacle::ROOT]);
                    out.push(t.tip());
                }
            }
        }
        // A line to haul on: its end, wherever it hangs.
        out.extend(g.sim.rope_views().into_iter().filter_map(|r| r.tail));
        // Whoever is speaking is looked at: the words go beside them, not
        // over them.
        if let Some(s) = g.saying() {
            let who = crate::sound::speaker_pos(g, s.line.speaker, self.head);
            if (who - self.head.position).length() > 0.6 {
                out.push(who);
            }
        }
        out
    }

    /// This frame's sounds: where the ears are, the hands' and props' own
    /// sounds, the story's, the babble of whoever speaks, the storm.
    pub fn collect_audio_commands(&mut self) -> Vec<AudioCommand> {
        // The ears are where the head is: the hands' sounds, the hatch
        // and the cabin are placed about it. The land's loops are placed
        // from where the head is shown (`sound::ambience`).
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
        // The range has its music; the rest of the day is quiet but for
        // the place itself.
        let music = match g.beat() {
            _ if g.program() && g.program_fade() > 0.0 => (AreaMusic::Bow, MusicMood::Victory),
            b if b.in_program() && b > Beat::Arrive => (AreaMusic::Bow, MusicMood::Gameplay),
            _ => (AreaMusic::Hub, MusicMood::Intro),
        };
        if self.music != Some(music) {
            self.music = Some(music);
            cmds.push(AudioCommand::SetMusic {
                area: music.0,
                mood: music.1,
            });
        }
        // The land: the river, the wind in the range, the rooms' air.
        cmds.extend(crate::sound::ambience(&self.game, self.head));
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
    fn the_menu_button_opens_the_menu_and_its_rows_work() {
        let mut p = Play::new(Tuning::default());
        p.skip_to(Beat::Drift, head());
        p.stand(level::START, 0.0, head());
        let menu = Controls {
            menu: true,
            ..Controls::default()
        };
        frames(&mut p, 1, &menu, &Touch::default());
        assert!(p.menu.is_some());
        // Back to the meadow's stop.
        choose(&mut p, Pick::Checkpoint);
        assert!(p.menu.is_none());
        let at = p.head.position;
        let (spot, _) = Beat::Drift.spot();
        assert!((Vec3::new(at.x, 0.0, at.z) - spot).length() < 1e-3);
        assert_eq!(p.game.beat(), Beat::Drift, "the story stays where it was");
        // The button again shuts it.
        frames(&mut p, 1, &menu, &Touch::default());
        assert!(p.menu.is_some());
        frames(&mut p, 1, &menu, &Touch::default());
        assert!(p.menu.is_none());
    }

    /// SteamVR keeps the menu button from a native program (H53): the left
    /// stick's click, as the app reads it, opens the same menu.
    #[test]
    fn a_click_of_the_left_stick_opens_the_menu_with_its_skips() {
        use vp_quest::play::controls;
        let mut p = Play::new(Tuning::default());
        p.stand(level::START, 0.0, head());
        let click = Touch {
            buttons: button::LEFT_STICK,
            ..Touch::default()
        };
        let rest = Touch::default();
        frames(&mut p, 1, &controls(&click, &rest), &click);
        let m = p.menu.clone().expect("the menu");
        assert_eq!(m.title, "MENU");
        assert!(
            m.rows.iter().any(|r| r.pick == Some(Pick::DayThree)),
            "the skips"
        );
        frames(&mut p, 1, &controls(&rest, &click), &rest);
        frames(&mut p, 1, &controls(&click, &rest), &click);
        assert!(p.menu.is_none(), "and shuts it");
        // Bearing down on a stick that aims a teleport is not a request.
        let mut aiming = click;
        aiming.hands[LEFT].stick = glam::Vec2::new(0.0, 1.0);
        let mut pushed = rest;
        pushed.hands[LEFT].stick = glam::Vec2::new(0.0, 1.0);
        frames(&mut p, 1, &controls(&aiming, &pushed), &aiming);
        assert!(p.menu.is_none());
    }

    /// Picks the row of the open panel that does `pick`, with the right
    /// hand.
    fn choose(p: &mut Play, pick: Pick) {
        let m = p.menu.clone().expect("a panel");
        let row = m
            .rows
            .iter()
            .position(|r| r.pick == Some(pick))
            .unwrap_or_else(|| panic!("no row for {pick:?}"));
        let from = p.head.position + p.head.rotation * Vec3::new(0.2, -0.4, 0.0);
        let to = m.row_point(row);
        let t = point(p, from, to, 0.0);
        frames(p, 2, &Controls::default(), &t);
        let t = point(p, from, to, 1.0);
        frames(p, 1, &Controls::default(), &t);
    }

    /// The right hand held out, thrown `pitch` degrees up, the stick
    /// forward: a teleport being aimed.
    fn throw(p: &Play, pitch: f32) -> (Controls, Touch) {
        let body = facing(p.head.yaw());
        let from = p.head.position + body * Vec3::new(0.25, -0.4, -0.35);
        let dir = body * (glam::Quat::from_rotation_x(pitch.to_radians()) * Vec3::NEG_Z);
        let mut c = Controls::default();
        c.sticks[RIGHT] = glam::Vec2::new(0.0, 1.0);
        (c, point(p, from, from + dir, 0.0))
    }

    #[test]
    fn a_trigger_on_a_panel_never_looses_an_arrow() {
        let mut p = Play::new(Tuning::default());
        p.skip_to(Beat::Balloons, head());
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
    fn the_game_begins_in_the_shuttle_and_nobody_teleports_out_of_it_in_the_air() {
        let mut p = Play::new(Tuning::default());
        assert_eq!(p.game.beat(), Beat::Descent);
        frames(&mut p, 2, &Controls::default(), &Touch::default());
        assert!(level::in_cabin(p.head.position));
        // Shown high over the land, and far back from where it lands.
        let shown = p.shown_head().position - p.head.position;
        assert!(shown.y > 30.0 && shown.z < -40.0, "{shown}");
        let before = p.rig;
        for pitch in [-30.0, 0.0, 25.0] {
            let (c, t) = throw(&p, pitch);
            frames(&mut p, 12, &c, &t);
            assert!(p.aim.is_none(), "no arc is drawn in the air");
            frames(&mut p, 12, &Controls::default(), &t);
        }
        assert_eq!(p.rig, before);
        // Landed, with the hatch open, the same throw aims.
        p.skip_to(Beat::Disembark, head());
        let (c, t) = throw(&p, 10.0);
        frames(&mut p, 12, &c, &t);
        assert!(p.aim.is_some());
    }

    #[test]
    fn an_arc_that_comes_down_on_the_clerk_shows_as_no_landing() {
        let mut p = Play::new(Tuning::default());
        p.skip_to(Beat::SignIn, head());
        // Behind the desk, a few steps south of the clerk, facing them.
        p.stand(level::CLERK + Vec3::Z * 2.4, 0.0, head());
        frames(&mut p, 2, &Controls::default(), &Touch::default());
        let (mut refused, mut landed) = (0, 0);
        for pitch in (-40..=40).step_by(2) {
            let (c, t) = throw(&p, pitch as f32);
            frames(&mut p, 2, &c, &t);
            let Some(l) = p.aim.as_ref().and_then(|a| a.arc.landing) else {
                continue;
            };
            if p.game.may_land(l.at) {
                landed += usize::from(l.ok());
            } else {
                assert!(!l.ok(), "an arc onto the clerk at {} is good", l.at);
                refused += 1;
            }
        }
        assert!(refused > 0, "some throw comes down on the clerk");
        assert!(landed > 0, "and some beside them");
    }

    #[test]
    fn touchdown_is_felt_in_both_hands() {
        let mut p = Play::new(Tuning::default());
        let mut felt = None;
        for k in 0..(30.0 / DT) as usize {
            frames(&mut p, 1, &Controls::default(), &Touch::default());
            let down = p.game.descent().is_none_or(|o| o.length() < 1e-4);
            if !down {
                assert_eq!(p.jolt, [0.0; 2], "nothing before it lands");
            } else if p.jolt[LEFT] > 0.8 && p.jolt[RIGHT] > 0.8 {
                felt = Some(k as f32 * DT);
                break;
            }
        }
        let at = felt.expect("a jolt at touchdown");
        assert!((at - level::DESCENT_SECS).abs() < 1.0, "at {at} s");
        // It fades.
        frames(&mut p, 72, &Controls::default(), &Touch::default());
        assert!(p.jolt[LEFT] < 0.05 && p.jolt[RIGHT] < 0.05);
    }

    #[test]
    fn b_and_y_hide_the_words_and_do_nothing_else() {
        let mut p = Play::new(Tuning::default());
        p.skip_to(Beat::Balloons, head());
        p.game.repeat();
        frames(&mut p, 4, &Controls::default(), &Touch::default());
        assert!(p.subtitle.showing());
        let (rig, held) = (p.rig, p.game.sim.holding(RIGHT));
        let press = |b: u32| Touch {
            buttons: b,
            ..Touch::default()
        };
        // B hides the line being said; it is still said.
        frames(&mut p, 3, &Controls::default(), &press(button::B));
        assert!(!p.subtitle.showing());
        assert!(p.subtitle.model().is_none(), "nothing is drawn");
        assert!(p.game.saying().is_some());
        frames(&mut p, 3, &Controls::default(), &Touch::default());
        assert!(
            !p.subtitle.showing(),
            "it stays hidden when the button is up"
        );
        // Y brings it back.
        frames(&mut p, 3, &Controls::default(), &press(button::Y));
        assert!(p.subtitle.showing());
        frames(&mut p, 1, &Controls::default(), &Touch::default());
        // Hidden again, the next thing said shows.
        frames(&mut p, 1, &Controls::default(), &press(button::Y));
        assert!(!p.subtitle.showing());
        frames(&mut p, 1, &Controls::default(), &Touch::default());
        p.game.repeat();
        frames(&mut p, 2, &Controls::default(), &Touch::default());
        assert!(p.subtitle.showing(), "a line said again is shown again");
        // And that is all they did: no menu, no arc, no arrow, no move.
        assert!(p.menu.is_none() && p.aim.is_none());
        assert_eq!(p.rig, rig);
        assert_eq!(p.game.sim.holding(RIGHT), held);
        assert_eq!(p.game.beat(), Beat::Balloons);
    }

    #[test]
    fn the_rig_goes_with_the_player_into_the_program_and_back_into_the_room() {
        let mut p = Play::new(Tuning::default());
        p.skip_to(Beat::FindDeck, head());
        // Just outside the arch, the door open.
        let outside = Vec3::new(level::THRESHOLD_X + 0.9, 0.0, 1.0);
        p.stand(outside, -std::f32::consts::FRAC_PI_2, head());
        frames(
            &mut p,
            (hd_sim::DOOR_SECS / DT) as usize + 30,
            &Controls::default(),
            &Touch::default(),
        );
        assert_eq!(p.game.door(), 1.0);
        assert!(!p.in_program());
        // A step in: the head comes into the tracking space's middle less
        // than a metre on, and the game puts them in the program.
        let mut walked = head();
        for _ in 0..90 {
            walked.position += Vec3::NEG_Z * (1.8 / 90.0);
            p.update(DT, &Controls::default(), &Touch::default(), walked);
            if p.in_program() {
                break;
            }
        }
        assert!(p.in_program(), "into the range");
        assert_eq!(p.game.beat(), Beat::Arrive);
        // Where the tracking space says the head is, the world agrees.
        let shown = p.rig.then(walked).position;
        assert!((shown - p.head.position).length() < 1e-3);
        // And the game, from the next frame's head on.
        p.update(DT, &Controls::default(), &Touch::default(), walked);
        assert!((p.head.position - p.game.sim.head().position).length() < 0.05);
        assert!(level::in_program(p.head.position));
    }

    #[test]
    fn an_arc_through_the_open_arch_is_good_and_lands_in_the_program() {
        let mut p = Play::new(Tuning::default());
        p.skip_to(Beat::FindDeck, head());
        // Outside the arch, facing it, the door open.
        let outside = Vec3::new(level::THRESHOLD_X + 1.6, 0.0, 1.0);
        p.stand(outside, -std::f32::consts::FRAC_PI_2, head());
        frames(
            &mut p,
            (hd_sim::DOOR_SECS / DT) as usize + 30,
            &Controls::default(),
            &Touch::default(),
        );
        assert_eq!(p.game.door(), 1.0);
        // Thrown level, the arc goes through the arch and comes down on
        // the room's floor: blue.
        let (c, t) = throw(&p, 0.0);
        frames(&mut p, 3, &c, &t);
        let aim = p.aim.clone().expect("an arc");
        let l = aim.arc.landing.expect("it comes down");
        assert!(level::in_deck(l.at + Vec3::Y), "outside the deck: {}", l.at);
        assert!(l.ok(), "refused: {:?}", l.refusal);
        // Let go: the blink, the move, and the program round them.
        let t = point(&p, p.head.position, p.head.position + Vec3::NEG_X, 0.0);
        frames(&mut p, 40, &Controls::default(), &t);
        assert!(p.in_program(), "into the range");
        assert_eq!(p.game.beat(), Beat::Arrive);
        let feet = p.head.position - level::PROGRAM;
        let off = Vec3::new(feet.x - l.at.x, 0.0, feet.z - l.at.z).length();
        assert!(off < 0.05, "{off} m from where the arc came down");
    }

    #[test]
    fn the_days_card_comes_up_once_when_lunch_is_eaten() {
        let mut p = Play::new(Tuning::default());
        p.skip_to(Beat::DayDone, head());
        frames(&mut p, 4, &Controls::default(), &Touch::default());
        let card = p.menu.clone().expect("the day's card");
        assert_eq!(card.title, "DAY ONE: DONE");
        choose(&mut p, Pick::Close);
        assert!(p.menu.is_none());
        frames(&mut p, 30, &Controls::default(), &Touch::default());
        assert!(p.menu.is_none(), "the card does not come back by itself");
        // The menu offers it again.
        let menu = Controls {
            menu: true,
            ..Controls::default()
        };
        frames(&mut p, 1, &menu, &Touch::default());
        choose(&mut p, Pick::Card);
        assert_eq!(p.menu.as_ref().map(|m| m.title), Some("DAY ONE: DONE"));
        // Starting over is the shuttle again, from the top.
        choose(&mut p, Pick::StartOver);
        assert_eq!(p.game.beat(), Beat::Descent);
        assert!(p.game.time() < 0.1);
    }

    #[test]
    fn the_wrist_says_where_the_watch_leads_and_how_far() {
        let mut p = Play::new(Tuning::default());
        assert_eq!(p.wrist_text().1, "");
        p.skip_to(Beat::Drift, head());
        frames(&mut p, 72, &Controls::default(), &Touch::default());
        let (objective, footer) = p.wrist_text();
        assert_eq!(objective, Beat::Drift.objective());
        assert!(footer.starts_with("THE MEADOW: "), "{footer}");
    }

    #[test]
    fn a_line_with_a_recording_is_said_from_where_its_speaker_stands() {
        use hd_sim::lines::LINES;
        let clips = std::sync::Arc::new(vp_audio::ClipBank::new(LINES.len()));
        // Only the pilot's first line is recorded.
        let first = crate::sound::line_index("pilot.1").expect("a line") as usize;
        assert!(clips.publish(
            first,
            Box::new(vp_audio::Clip {
                rate: 24_000,
                samples: vec![0; 24_000].into_boxed_slice(),
            })
        ));
        let mut p = Play::new(Tuning::default());
        p.set_clips(clips);
        let (mut said, mut babbled, mut stopped) = (Vec::new(), 0, 0);
        for _ in 0..(72 * 20) {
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
        assert_eq!(usize::from(said[0].0), first);
        // From the intercom over the hatch, not from between the ears.
        assert!(level::in_cabin(said[0].1), "{said:?}");
        assert!(babbled >= 1, "the lines after it have no recording yet");
        assert_eq!(stopped, 1, "and the first babble hushes the recording");
    }

    #[test]
    fn a_line_said_is_heard_and_logged() {
        let mut p = Play::new(Tuning::default());
        let mut speaking = 0;
        for _ in 0..(72 * 12) {
            p.update(DT, &Controls::default(), &Touch::default(), head());
            for c in p.collect_audio_commands() {
                if let AudioCommand::Speak { active: true, .. } = c {
                    speaking += 1;
                }
            }
        }
        assert!(speaking >= 1);
        assert!(
            p.notices.iter().any(|n| n.starts_with("PILOT: ")),
            "{:?}",
            p.notices
        );
    }
}
