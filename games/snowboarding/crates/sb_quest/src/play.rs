//! The game in the headset, without a GPU: the player's head and
//! controllers to the simulation's `Input`, the menu, the run and its
//! results, where the player's room sits in the world each frame (the rig),
//! and what there is to read and hear.
//!
//! The player stands on the board. Leaning the head sideways carves,
//! crouching charges a jump and rising springs it, a squeezed grip grabs
//! the board, a trigger brakes; the sticks and buttons do all of it too,
//! and both are always on (a seated player rides on the sticks). In the air
//! only the sticks spin and flip: a body that is still leaning from the
//! carve it took off from would spin every jump.
//!
//! The view never rolls or pitches with the slope, and turns only slowly
//! with the course: what the board does (carves, spins, flips, a tumble) is
//! seen on the board under the player, not done to their eyes
//! (`Tuning::follow`, `turn_rate`, `comfort`).

use glam::{Quat, Vec2, Vec3};
use pk_xr::touch::{LEFT, RIGHT, Touch, button};
use pk_xr::view::Pose;
use sb_sim::course::CourseId;
use sb_sim::noise::wrap_angle;
use sb_sim::race::{CHARACTERS, Mode, Session, SessionEvent, State, TICK};
use sb_sim::rider::{Event, Input, Phase, Rider};
use sb_sim::tricks::{Grab, Landing};

use crate::tuning::Tuning;

/// The player this frame: the head and the controllers in the room's space
/// (floor at y = 0).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Body {
    pub head: Pose,
    pub touch: Touch,
}

/// From where the run is seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// On the board, through the rider's eyes.
    Ride,
    /// Floating behind the rider.
    Chase,
}

impl View {
    pub fn name(self) -> &'static str {
        match self {
            View::Ride => "On the board",
            View::Chase => "Chase",
        }
    }
    pub fn parse(s: &str) -> Option<View> {
        match s {
            "ride" => Some(View::Ride),
            "chase" => Some(View::Chase),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    /// At the gate, choosing.
    Menu,
    Riding,
    /// The run is over; the results are up.
    Results,
}

/// What is chosen in the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setup {
    pub course: CourseId,
    pub mode: Mode,
    pub character: usize,
    pub view: View,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            course: CourseId::Crystal,
            mode: Mode::TimeAttack,
            character: 0,
            view: View::Ride,
        }
    }
}

/// The menu's rows, top to bottom.
pub const ROWS: [&str; 5] = ["Course", "Mode", "Rider", "View", "Start"];
const ROW_START: usize = 4;

/// Something that happened this frame, for the sound and the hands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    /// A row or a value of the menu changed.
    Tick,
    /// The countdown's 3, 2, 1.
    Count,
    Go,
    Jump,
    /// The player landed, this hard (m/s into the snow).
    Land(f32),
    Trick(u32),
    Crash,
    Checkpoint,
    Finish,
}

/// A rider to draw, between the last two ticks.
#[derive(Clone, Copy, Debug)]
pub struct RiderView {
    pub who: usize,
    pub character: usize,
    pub pos: Vec3,
    pub vel: Vec3,
    /// Where the board points (`Rider::yaw`).
    pub yaw: f32,
    /// The flip so far.
    pub flip: f32,
    pub lean: f32,
    pub crouch: f32,
    pub normal: Vec3,
    pub airborne: bool,
    /// Tumbling, for this long.
    pub crashed: Option<f32>,
    pub grab: Option<Grab>,
    pub spray: f32,
    pub skid: f32,
}

/// What the controllers and the head ask for this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Controls {
    /// The simulation's input, as the body and the sticks give it.
    pub input: Input,
    /// The grab began this frame, where this hand reaches (as the stick
    /// would point): the first tick's input.
    pub grab_from: Option<Vec2>,
    /// Menu moves: a row up (-1) or down, a value left (-1) or right.
    pub row: i32,
    pub value: i32,
    /// Yes: start, again.
    pub accept: bool,
    /// No: back to the menu.
    pub back: bool,
    pub switch_view: bool,
    pub recentre: bool,
}

fn dead(x: f32, zone: f32) -> f32 {
    if x.abs() <= zone {
        0.0
    } else {
        (x.abs() - zone) / (1.0 - zone).max(1e-3) * x.signum()
    }
}

/// A unit vector along `yaw` (0 is -z, growing to the right), as
/// `Rider::yaw` is measured.
pub fn dir(yaw: f32) -> Vec3 {
    Vec3::new(yaw.sin(), 0.0, -yaw.cos())
}

fn right_of(yaw: f32) -> Vec3 {
    Vec3::new(yaw.cos(), 0.0, yaw.sin())
}

/// The turn about +Y that faces -Z along `yaw`.
pub fn turn(yaw: f32) -> Quat {
    Quat::from_rotation_y(-yaw)
}

fn heading_of(v: Vec3) -> f32 {
    v.x.atan2(-v.z)
}

/// Where the player stood when the ride was set to them: the middle of the
/// board is under that spot, and leaning is measured from it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    /// The head, in the room.
    pub at: Vec3,
    /// The way it faced, in the room (as `dir`).
    pub facing: f32,
}

impl Stand {
    pub fn of(head: Pose) -> Stand {
        let f = head.orientation * Vec3::NEG_Z;
        let facing = if Vec2::new(f.x, f.z).length() > 0.2 {
            heading_of(f)
        } else {
            // Looking straight up or down: the top of the head says more.
            heading_of(head.orientation * Vec3::Y * -f.y.signum())
        };
        Stand {
            at: head.position,
            facing,
        }
    }

    /// The spot on the floor under where the player stood, facing as they
    /// did: the seat, in the room. Panels are placed in it.
    pub fn seat(&self) -> Pose {
        Pose::new(Vec3::new(self.at.x, 0.0, self.at.z), turn(self.facing))
    }
}

pub struct Play {
    pub tuning: Tuning,
    pub setup: Setup,
    pub screen: Screen,
    pub session: Session,
    pub row: usize,
    pub stand: Option<Stand>,
    /// The simulation's input of the last frame (what the body asked for).
    pub input: Input,
    /// What happened this frame; the app drains it.
    pub cues: Vec<Cue>,
    /// How hard each hand shakes this frame, 0 .. 1.
    pub rumble: [f32; 2],
    /// How dark the edge of the view is, 0 .. 1.
    pub vignette: f32,
    /// The course changed: the world is to be built again.
    pub world_stale: bool,
    /// A line over the slope ahead (a trick, a split, a wipeout) and how
    /// long it has been up.
    pub callout: Option<(String, String, f32)>,
    /// Since Go, for the "GO!" over the gate.
    pub since_go: Option<f32>,
    /// Runs started, for the first run's hints.
    pub runs: u32,
    crouching: bool,
    before: Touch,
    /// The way the view looks (as `dir`), and how fast it is turning.
    heading: f32,
    turning: f32,
    /// The floor's height in the world under the player, sprung to the
    /// board's; and the tick before, to draw between.
    floor: f32,
    floor_v: f32,
    floor_before: f32,
    /// The board's fall as it has been lately (m/s, up positive).
    fall: f32,
    chase: Vec3,
    acc: f32,
    alpha: f32,
    riders_before: Vec<Rider>,
    clock: f32,
}

impl Play {
    pub fn new(tuning: Tuning, setup: Setup) -> Play {
        let session = Session::new(setup.course, setup.mode, setup.character, false);
        let mut p = Play {
            tuning,
            setup,
            screen: Screen::Menu,
            session,
            row: ROW_START,
            stand: None,
            input: Input::default(),
            cues: Vec::new(),
            rumble: [0.0; 2],
            vignette: 0.0,
            world_stale: true,
            callout: None,
            since_go: None,
            runs: 0,
            crouching: false,
            before: Touch::default(),
            heading: 0.0,
            turning: 0.0,
            floor: 0.0,
            floor_v: 0.0,
            floor_before: 0.0,
            fall: 0.0,
            chase: Vec3::ZERO,
            acc: 0.0,
            alpha: 1.0,
            riders_before: Vec::new(),
            clock: 0.0,
        };
        p.settle();
        p
    }

    /// A new session of what is set up, the player held at its gate.
    fn restart(&mut self) {
        let course = self.session.course.id;
        self.session = Session::new(
            self.setup.course,
            self.setup.mode,
            self.setup.character,
            false,
        );
        self.world_stale |= course != self.setup.course;
        self.callout = None;
        self.since_go = None;
        self.acc = 0.0;
        self.settle();
    }

    /// The view put where the rider is, at rest.
    fn settle(&mut self) {
        let r = &self.session.entrants[0].rider;
        self.heading = self.session.course.frame(r.s).theta;
        self.turning = 0.0;
        self.floor = r.pos.y;
        self.floor_before = r.pos.y;
        self.floor_v = 0.0;
        self.fall = 0.0;
        self.riders_before = self
            .session
            .entrants
            .iter()
            .map(|e| e.rider.clone())
            .collect();
        self.alpha = 1.0;
        self.chase = self.chase_target();
    }

    /// The player takes their place where they now stand, facing as they
    /// now face.
    pub fn stand_here(&mut self, head: Pose) {
        self.stand = Some(Stand::of(head));
        self.crouching = false;
    }

    /// The head and the controllers to what they ask of the game.
    pub fn controls(&mut self, body: &Body) -> Controls {
        let t = &self.tuning;
        let touch = &body.touch;
        let before = self.before;
        let stand = self.stand.unwrap_or_else(|| Stand::of(body.head));
        let offset = body.head.position - stand.at;
        let (right, ahead) = (right_of(stand.facing), dir(stand.facing));

        let stick =
            (touch.hands[LEFT].stick + touch.hands[RIGHT].stick).clamp(-Vec2::ONE, Vec2::ONE);
        let stick = Vec2::new(dead(stick.x, t.stick_dead), dead(stick.y, t.stick_dead));
        let trigger = touch.hands[LEFT].trigger.max(touch.hands[RIGHT].trigger);
        let brake = dead(trigger, t.trigger_dead).max(0.0);

        // The body: a lean of the head, and its tilt, which goes with it.
        let roll = (body.head.orientation * Vec3::Y).dot(right);
        let lean = dead(offset.dot(right) / t.lean_full, t.lean_dead / t.lean_full)
            + t.roll_gain * dead(roll, 0.05);
        let pitch = dead(
            offset.dot(ahead) / t.pitch_full,
            t.pitch_dead / t.pitch_full,
        );
        let drop = -offset.y;
        if drop > t.crouch_down {
            self.crouching = true;
        } else if drop < t.crouch_up {
            self.crouching = false;
        }

        let airborne = self.screen == Screen::Riding && self.session.player().rider.airborne();
        let mut input = Input {
            steer: stick.x,
            pitch: stick.y,
            jump: self.crouching || touch.held(button::A) || touch.held(button::X),
            grab: touch.hands.iter().any(|h| h.squeeze > t.grab_squeeze),
        };
        if !airborne {
            input.steer += lean;
            input.pitch += pitch - brake;
        }
        input.steer = input.steer.clamp(-1.0, 1.0);
        input.pitch = input.pitch.clamp(-1.0, 1.0);

        // A grab takes its name from where the stick points as it begins;
        // with the stick at rest, from which hand reaches and where.
        let grabbed = |t: &Touch, g: f32| [LEFT, RIGHT].map(|h| t.hands[h].squeeze > g);
        let (now, was) = (
            grabbed(touch, t.grab_squeeze),
            grabbed(&before, t.grab_squeeze),
        );
        let mut grab_from = None;
        if stick == Vec2::ZERO && !(was[LEFT] || was[RIGHT]) {
            let hand = if now[LEFT] {
                Some(LEFT)
            } else if now[RIGHT] {
                Some(RIGHT)
            } else {
                None
            };
            if let Some(h) = hand {
                let reach = touch.hands[h]
                    .pose
                    .map_or(0.0, |p| (p.position - stand.at).dot(ahead));
                let y = if reach > 0.28 {
                    1.0
                } else if reach < -0.05 {
                    -1.0
                } else {
                    0.0
                };
                grab_from = Some(Vec2::new(if h == LEFT { -1.0 } else { 1.0 }, y));
            }
        }

        let flick = |axis: usize| {
            let l = touch.flick(&before, LEFT, axis, 0.6);
            if l != 0 {
                l
            } else {
                touch.flick(&before, RIGHT, axis, 0.6)
            }
        };
        let pulled = |t: &Touch| t.hands.iter().any(|h| h.trigger > 0.7);
        let c = Controls {
            input,
            grab_from,
            row: -flick(1),
            value: flick(0),
            accept: touch.pressed(&before, button::A)
                || touch.pressed(&before, button::X)
                || (pulled(touch) && !pulled(&before)),
            back: touch.pressed(&before, button::MENU),
            switch_view: touch.pressed(&before, button::B) || touch.pressed(&before, button::Y),
            recentre: touch.pressed(&before, button::RIGHT_STICK)
                || touch.pressed(&before, button::LEFT_STICK),
        };
        self.before = *touch;
        c
    }

    fn change(&mut self, by: i32) {
        let step = |i: usize, n: usize| (i as i32 + by).rem_euclid(n as i32) as usize;
        match self.row {
            0 => {
                let i = CourseId::ALL.iter().position(|c| *c == self.setup.course);
                self.setup.course = CourseId::ALL[step(i.unwrap_or(0), CourseId::ALL.len())];
            }
            1 => {
                let i = Mode::ALL.iter().position(|m| *m == self.setup.mode);
                self.setup.mode = Mode::ALL[step(i.unwrap_or(0), Mode::ALL.len())];
            }
            2 => self.setup.character = step(self.setup.character, CHARACTERS.len()),
            3 => {
                self.setup.view = match self.setup.view {
                    View::Ride => View::Chase,
                    View::Chase => View::Ride,
                }
            }
            _ => return,
        }
        self.cues.push(Cue::Tick);
        self.restart();
    }

    /// The run begins: the countdown, with the player set where they stand.
    pub fn start(&mut self, head: Pose) {
        self.restart();
        self.stand_here(head);
        self.session.entrants[0].rider.assist = self.tuning.assist;
        self.screen = Screen::Riding;
        self.runs += 1;
    }

    /// One frame: `dt` seconds of the game with the player as `body` has
    /// them.
    pub fn update(&mut self, dt: f32, body: &Body) {
        let dt = dt.clamp(0.0, 0.1);
        self.clock += dt;
        self.rumble = [0.0; 2];
        if self.stand.is_none() {
            self.stand_here(body.head);
        }
        let c = self.controls(body);
        self.input = c.input;
        if c.recentre {
            self.stand_here(body.head);
        }
        if c.switch_view && self.screen != Screen::Menu {
            self.setup.view = match self.setup.view {
                View::Ride => View::Chase,
                View::Chase => View::Ride,
            };
            self.chase = self.chase_target();
        }
        match self.screen {
            Screen::Menu => {
                if c.row != 0 {
                    self.row = (self.row as i32 + c.row).clamp(0, ROWS.len() as i32 - 1) as usize;
                    self.cues.push(Cue::Tick);
                }
                if c.value != 0 {
                    self.change(c.value);
                }
                if c.accept {
                    if self.row == ROW_START {
                        self.start(body.head);
                    } else {
                        self.row = ROW_START;
                        self.cues.push(Cue::Tick);
                    }
                }
            }
            Screen::Riding => {
                if c.back {
                    self.screen = Screen::Menu;
                    self.restart();
                }
            }
            Screen::Results => {
                if c.accept {
                    self.start(body.head);
                } else if c.back || c.switch_view {
                    self.screen = Screen::Menu;
                    self.restart();
                }
            }
        }
        if self.screen != Screen::Menu {
            self.step(dt, &c);
        }
        if let Some(t) = &mut self.since_go {
            *t += dt;
        }
        if let Some((_, _, age)) = &mut self.callout {
            *age += dt;
            if *age > CALLOUT_SECS {
                self.callout = None;
            }
        }
        self.look(dt);
    }

    fn step(&mut self, dt: f32, c: &Controls) {
        self.acc += dt;
        let mut first = true;
        let mut ticks = 0;
        while self.acc >= TICK && ticks < 12 {
            self.acc -= TICK;
            ticks += 1;
            self.riders_before.clear();
            self.riders_before
                .extend(self.session.entrants.iter().map(|e| e.rider.clone()));
            self.floor_before = self.floor;
            let mut input = c.input;
            if let (true, Some(from)) = (first, c.grab_from) {
                input.steer = from.x;
                input.pitch = from.y;
            }
            first = false;
            self.session.step(input);
            self.ride();
            self.hear();
        }
        if ticks == 12 {
            // A frame this late is not caught up on.
            self.acc = 0.0;
        }
        self.alpha = (self.acc / TICK).clamp(0.0, 1.0);

        // The edge of the board on the snow, in the hands.
        let r = &self.session.entrants[0].rider;
        if self.session.state == State::Running && r.phase == Phase::Ground {
            let k = (0.25 * r.spray + 0.35 * r.skid).min(0.5);
            let side = (0.5 + 0.5 * r.lean).clamp(0.0, 1.0);
            self.rumble[LEFT] = self.rumble[LEFT].max(k * (1.0 - side));
            self.rumble[RIGHT] = self.rumble[RIGHT].max(k * side);
        }
        if self.session.state == State::Done && self.screen == Screen::Riding {
            self.screen = Screen::Results;
        }
    }

    /// The floor under the player follows the board through a spring: the
    /// legs take the moguls, the lip of a kicker and a landing. The spring
    /// is damped against the board's fall as it has been lately, not as it
    /// is this instant, so on a steady slope (or in the air) the floor is
    /// not left behind, while a bump's own up and down is smoothed away;
    /// and it never pushes harder than `ride_heave`.
    fn ride(&mut self) {
        let r = &self.session.entrants[0].rider;
        let before = self.riders_before.first().map_or(r.pos, |b| b.pos);
        let jumped = (r.pos - before).length() > 3.0;
        if jumped || matches!(self.session.state, State::Countdown(_)) {
            // Put back on the course after a crash, or still at the gate.
            self.floor = r.pos.y;
            self.floor_v = r.vel.y;
            self.fall = r.vel.y;
            if jumped {
                self.floor_before = self.floor;
                self.riders_before.clear();
                self.riders_before
                    .extend(self.session.entrants.iter().map(|e| e.rider.clone()));
                self.heading = self.session.course.frame(r.s).theta;
            }
            return;
        }
        let t = &self.tuning;
        self.fall += (r.vel.y - self.fall) * (TICK / t.ride_ease).min(1.0);
        let w = t.ride_stiffness;
        let mut a = (w * w * (r.pos.y - self.floor) + 2.0 * w * (self.fall - self.floor_v))
            .clamp(-t.ride_heave, t.ride_heave);
        // The legs are only so long: the floor may be `ride_slack` from the
        // board, under it (bent, taking a landing) or over it (light, over
        // a crest). A floor closing on either end is slowed to the board's
        // own fall evenly over what reach is left, which is the gentlest
        // way there is to stop it.
        let off = self.floor - r.pos.y;
        let reach = t.ride_slack;
        let side = if off < 0.0 { -1.0 } else { 1.0 };
        let closing = (self.floor_v - r.vel.y) * side;
        if closing > 0.0 {
            let left = (reach - off.abs()).max(0.02);
            let need = closing * closing / (2.0 * left);
            a = if side < 0.0 {
                a.max(need)
            } else {
                a.min(-need)
            };
        }
        self.floor_v += a * TICK;
        self.floor += self.floor_v * TICK;
        let off = self.floor - r.pos.y;
        if off.abs() > reach {
            self.floor = r.pos.y + off.clamp(-reach, reach);
            if (self.floor_v - r.vel.y) * off > 0.0 {
                self.floor_v = r.vel.y;
            }
        }
    }

    /// The session's events of the last tick, as cues, shakes and lines.
    fn hear(&mut self) {
        let events: Vec<SessionEvent> = std::mem::take(&mut self.session.events);
        for e in events {
            match e {
                SessionEvent::Count(_) => self.cues.push(Cue::Count),
                SessionEvent::Go => {
                    self.cues.push(Cue::Go);
                    self.since_go = Some(0.0);
                }
                SessionEvent::Rider(0, ev) => match ev {
                    Event::Jump { .. } => {
                        self.cues.push(Cue::Jump);
                        self.shake(0.25);
                    }
                    Event::Land { landing, impact } => {
                        self.cues.push(Cue::Land(impact));
                        self.shake((impact / 12.0).clamp(0.2, 1.0));
                        if landing == Landing::Sloppy {
                            self.say("Sloppy!", "");
                        }
                    }
                    Event::Trick(t) => {
                        self.cues.push(Cue::Trick(t.points));
                        self.say(&t.name, &format!("+{}", t.points));
                    }
                    Event::Crash { .. } => {
                        self.cues.push(Cue::Crash);
                        self.shake(1.0);
                        self.say("Wipeout!", "");
                    }
                    Event::Respawn => {}
                },
                SessionEvent::Checkpoint {
                    who: 0,
                    index,
                    time,
                } => {
                    self.cues.push(Cue::Checkpoint);
                    if self.session.mode != Mode::TrickAttack {
                        self.say(&format!("Split {}", index + 1), &clock(time));
                    }
                }
                SessionEvent::Finish { who: 0, .. } => {
                    self.cues.push(Cue::Finish);
                    self.shake(0.5);
                }
                _ => {}
            }
        }
    }

    fn shake(&mut self, k: f32) {
        self.rumble = [self.rumble[0].max(k), self.rumble[1].max(k)];
    }

    fn say(&mut self, title: &str, sub: &str) {
        self.callout = Some((title.to_string(), sub.to_string(), 0.0));
    }

    /// Turns the view: toward the course's direction, and part of the way
    /// from it toward where the rider is going.
    fn look(&mut self, dt: f32) {
        let t = &self.tuning;
        let r = &self.session.entrants[0].rider;
        let along = self.session.course.frame(r.s).theta;
        let flat = Vec3::new(r.vel.x, 0.0, r.vel.z);
        let moving = self.session.state == State::Running
            && flat.length() > 3.0
            && !matches!(r.phase, Phase::Crashed(_));
        let off = if moving {
            wrap_angle(heading_of(flat) - along).clamp(-t.follow_max, t.follow_max) * t.follow
        } else {
            0.0
        };
        let want = wrap_angle(along + off - self.heading);
        self.turning = (want * t.turn_ease).clamp(-t.turn_rate, t.turn_rate);
        self.heading = wrap_angle(self.heading + self.turning * dt);

        // The edge of the view darkens while the world turns round the
        // player, and through a tumble.
        let turn = ((self.turning.abs() - 0.25) / 0.75).clamp(0.0, 1.0);
        let tumble = match r.phase {
            Phase::Crashed(_) if self.setup.view == View::Ride => 0.8,
            _ => 0.0,
        };
        let want = t.comfort * turn.max(tumble);
        self.vignette += (want - self.vignette) * (dt * 6.0).min(1.0);

        let target = self.chase_target();
        if (target - self.chase).length() > 30.0 {
            self.chase = target;
        }
        self.chase += (target - self.chase) * (dt * 5.0).min(1.0);
    }

    /// The player's rider between the last two ticks.
    fn me(&self) -> RiderView {
        self.rider(0)
    }

    fn rider(&self, who: usize) -> RiderView {
        let e = &self.session.entrants[who];
        let b = &e.rider;
        let a = self.riders_before.get(who).unwrap_or(b);
        let k = self.alpha;
        let mix = |x: f32, y: f32| x + (y - x) * k;
        RiderView {
            who,
            character: e.character,
            pos: a.pos.lerp(b.pos, k),
            vel: b.vel,
            yaw: a.yaw + wrap_angle(b.yaw - a.yaw) * k,
            flip: mix(a.pitch, b.pitch),
            lean: mix(a.lean, b.lean),
            crouch: mix(a.crouch, b.crouch),
            normal: a.normal.lerp(b.normal, k).normalize_or(Vec3::Y),
            airborne: b.airborne(),
            crashed: match b.phase {
                Phase::Crashed(t) => Some(t),
                _ => None,
            },
            grab: b.grab,
            spray: b.spray,
            skid: b.skid,
        }
    }

    /// Every rider, to draw.
    pub fn riders(&self) -> Vec<RiderView> {
        (0..self.session.entrants.len())
            .map(|i| self.rider(i))
            .collect()
    }

    /// Where the chase view floats: behind the rider along the view, and
    /// never under the snow.
    fn chase_target(&self) -> Vec3 {
        let me = self.me();
        let t = &self.tuning;
        let at = me.pos - dir(self.heading) * t.chase_back;
        let ground = self
            .session
            .course
            .ground(at, self.session.entrants[0].rider.s);
        Vec3::new(at.x, (me.pos.y + t.chase_up).max(ground.height + 0.4), at.z)
    }

    /// The room in the world this frame: where its floor's origin is and
    /// which way it is turned. It only ever turns about the vertical.
    pub fn rig(&self) -> Pose {
        let stand = self.stand.unwrap_or(Stand {
            at: Vec3::Y * 1.6,
            facing: 0.0,
        });
        let q = turn(self.heading - stand.facing);
        let under = match self.setup.view {
            View::Ride => {
                let me = self.me();
                let floor = self.floor_before + (self.floor - self.floor_before) * self.alpha;
                Vec3::new(me.pos.x, floor + BOARD_TOP, me.pos.z)
            }
            View::Chase => self.chase,
        };
        Pose::new(under - q * Vec3::new(stand.at.x, 0.0, stand.at.z), q)
    }

    /// The seat in the world: the spot on the floor the player took, facing
    /// the way the view looks.
    pub fn seat(&self) -> Pose {
        match self.stand {
            Some(s) => self.rig().then(s.seat()),
            None => self.rig(),
        }
    }

    pub fn heading(&self) -> f32 {
        self.heading
    }

    /// How fast the view is turning (rad/s): what the comfort is judged by.
    pub fn turning(&self) -> f32 {
        self.turning
    }

    /// Seconds since the game began, for what moves on its own.
    pub fn clock(&self) -> f32 {
        self.clock
    }
}

/// How far the top of the board is over its base.
pub const BOARD_TOP: f32 = 0.03;

/// How long a callout stays up.
pub const CALLOUT_SECS: f32 = 2.4;

/// A time as the scoreboard writes it: `1:07.42`.
pub fn clock(t: f32) -> String {
    let t = t.max(0.0);
    let m = (t / 60.0).floor();
    format!("{}:{:05.2}", m as u32, t - m * 60.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pk_xr::touch::Hand;

    fn standing() -> Body {
        Body {
            head: Pose::new(Vec3::new(0.2, 1.7, -0.1), Quat::IDENTITY),
            touch: Touch::default(),
        }
    }

    fn riding() -> (Play, Body) {
        let mut p = Play::new(Tuning::default(), Setup::default());
        let b = standing();
        p.start(b.head);
        (p, b)
    }

    #[test]
    fn a_lean_carves_and_a_stick_does_too() {
        let (mut p, mut b) = riding();
        assert_eq!(p.controls(&b).input, Input::default());
        b.head.position.x += 0.16;
        assert!(
            p.controls(&b).input.steer > 0.8,
            "leaning right carves right"
        );
        b.head.position.x -= 0.32;
        assert!(p.controls(&b).input.steer < -0.8);
        let mut b = standing();
        b.touch.hands[LEFT].stick.x = 0.9;
        assert!(p.controls(&b).input.steer > 0.8);
    }

    #[test]
    fn leaning_is_measured_from_the_way_the_player_faced() {
        let mut p = Play::new(Tuning::default(), Setup::default());
        // Facing +X in the room: their right is +Z.
        let mut b = standing();
        b.head.orientation = Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2);
        p.start(b.head);
        b.head.position.z += 0.16;
        let c = p.controls(&b);
        assert!(c.input.steer > 0.8 && c.input.pitch.abs() < 0.1);
        let mut b2 = b;
        b2.head.position.z -= 0.16;
        b2.head.position.x += 0.2;
        assert!(p.controls(&b2).input.pitch > 0.8, "leaning ahead tucks");
    }

    #[test]
    fn a_crouch_charges_and_rising_lets_go() {
        let (mut p, mut b) = riding();
        b.head.position.y -= 0.25;
        assert!(p.controls(&b).input.jump);
        b.head.position.y += 0.1;
        assert!(
            p.controls(&b).input.jump,
            "still down: between the two heights"
        );
        b.head.position.y += 0.1;
        assert!(!p.controls(&b).input.jump);
        b.touch.buttons = button::A;
        assert!(p.controls(&b).input.jump);
    }

    #[test]
    fn a_trigger_brakes_and_a_grip_grabs_by_the_hand_that_reaches() {
        let (mut p, mut b) = riding();
        b.touch.hands[RIGHT].trigger = 1.0;
        assert!(p.controls(&b).input.pitch < -0.9);
        let mut b = standing();
        b.touch.hands[LEFT] = Hand {
            squeeze: 1.0,
            pose: Some(Pose::new(
                b.head.position + Vec3::new(-0.2, -0.9, 0.3),
                Quat::IDENTITY,
            )),
            ..Hand::default()
        };
        let c = p.controls(&b);
        assert!(c.input.grab);
        assert_eq!(
            c.grab_from,
            Some(Vec2::new(-1.0, -1.0)),
            "left hand, behind"
        );
        assert_eq!(Grab::from_stick(-1.0, -1.0), Grab::Method);
        assert_eq!(p.controls(&b).grab_from, None, "held is not a new grab");
    }

    #[test]
    fn the_menu_chooses_and_starts() {
        let mut p = Play::new(Tuning::default(), Setup::default());
        let mut b = standing();
        p.update(1.0 / 72.0, &b);
        assert_eq!((p.screen, p.row), (Screen::Menu, ROW_START));
        // Up to the course's row, and one to the right.
        for _ in 0..4 {
            b.touch.hands[LEFT].stick.y = 0.9;
            p.update(1.0 / 72.0, &b);
            b.touch.hands[LEFT].stick.y = 0.0;
            p.update(1.0 / 72.0, &b);
        }
        assert_eq!(p.row, 0);
        p.world_stale = false;
        b.touch.hands[LEFT].stick.x = 0.9;
        p.update(1.0 / 72.0, &b);
        b.touch.hands[LEFT].stick.x = 0.0;
        assert_eq!(p.setup.course, CourseId::ALL[1]);
        assert!(p.world_stale && p.session.course.id == CourseId::ALL[1]);
        // A on a row that is not Start goes to Start; again, starts.
        for want in [Screen::Menu, Screen::Riding] {
            b.touch.buttons = button::A;
            p.update(1.0 / 72.0, &b);
            b.touch.buttons = 0;
            p.update(1.0 / 72.0, &b);
            assert_eq!(p.screen, want);
        }
        assert_eq!(p.session.player().rider.assist, p.tuning.assist);
    }

    #[test]
    fn the_room_only_turns_about_the_vertical_and_sits_on_the_board() {
        let (mut p, b) = riding();
        for _ in 0..(72 * 8) {
            p.update(1.0 / 72.0, &b);
            let rig = p.rig();
            let up = rig.orientation * Vec3::Y;
            assert!((up - Vec3::Y).length() < 1e-4, "the horizon stays level");
            // The spot the player stood on is over the board.
            let me = p.me();
            let spot = rig.apply(Vec3::new(b.head.position.x, 0.0, b.head.position.z));
            assert!(Vec2::new(spot.x - me.pos.x, spot.z - me.pos.z).length() < 1e-3);
            assert!((spot.y - me.pos.y).abs() <= p.tuning.ride_slack + BOARD_TOP + 1e-3);
            assert!(p.turning().abs() <= p.tuning.turn_rate + 1e-4);
        }
        assert!(
            p.session.player().rider.speed() > 5.0,
            "and it is under way"
        );
    }

    #[test]
    fn the_view_faces_down_the_course_as_the_player_faced_the_room() {
        let mut p = Play::new(Tuning::default(), Setup::default());
        let mut b = standing();
        b.head.orientation = Quat::from_rotation_y(0.7);
        p.start(b.head);
        p.update(1.0 / 72.0, &b);
        let looks = p.rig().orientation * (b.head.orientation * Vec3::NEG_Z);
        let along = dir(p.session.course.frame(p.session.player().rider.s).theta);
        assert!(looks.dot(along) > 0.999, "{looks} against {along}");
    }

    #[test]
    fn times_read_as_a_scoreboard() {
        assert_eq!(clock(67.416), "1:07.42");
        assert_eq!(clock(9.0), "0:09.00");
    }
}
