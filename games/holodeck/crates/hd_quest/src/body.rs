//! A scripted body that plays the game the way a headset does: a head, two
//! controllers and their sticks and buttons, handed to [`Play::update`]
//! every frame. It knows how to move (look, teleport, reach, close a hand,
//! flick a glove, draw an arrow from the quiver, shoot, haul a line, draw
//! a line with a pen, bring a hand to a place on itself, raise a wrist and
//! read it, go the way an arrow points), and nothing about what the game
//! wants: what to do next is the caller's to decide, from what the body
//! reports it saw, heard and felt.
//!
//! It is what the play tests are made of: `holodeck-quest-play` gives its
//! verbs to an agent that has never seen the game, a line at a time, and
//! the personas in `tests/` play whole runs with it.

use glam::{Quat, Vec2, Vec3};
use hd_sim::level::Food;
use hd_sim::people::PersonKind;
use hd_sim::{Beat, GameEvent, level};
use pk_xr::touch::{Touch, button};
use vp_quest::play::{Controls, to_xr};
use vp_sim::model::{self, Model};
use vp_sim::room::{MARKER_TIP, PropKind};
use vp_sim::{Event, GRAB_POINT, HandInput, LEFT, Pose, RIGHT, facing};

use crate::play::Play;

/// A headset frame, s.
pub const FRAME: f32 = 1.0 / 72.0;
/// Eye height, m, and how far a hand reaches from its shoulder.
const EYE: f32 = 1.6;
const REACH: f32 = 1.0;
/// How far the shoulders lean out over the feet for a thing just out of
/// reach, m, as anyone does at a desk.
const LEAN: f32 = 0.3;
/// How near a thing the body teleports: within reach, not on top of it.
const STAND_OFF: f32 = 0.6;
/// Where a line too slack to take at its grip mark is taken instead: this
/// far out from the reel on the belt along it, m.
const BELT_TAKE: f32 = 0.3;
/// What counts as in view: this far off the gaze, radians.
const VIEW: f32 = 0.96;
/// How far off a person walking by is still told of, m.
const PEOPLE_NEAR: f32 = 16.0;
/// Writing: how far the fingers tip down, radians; how far off the paper
/// the pen is carried to a line's start and lifted at its end, and how
/// far past the face it is pressed, m; how fast a line is drawn, m/s.
const PEN_PITCH: f32 = 0.3;
const PEN_OFF: f32 = 0.05;
const PEN_ON: f32 = 0.004;
const PEN_SPEED: f32 = 0.4;
/// How far a hand's line wanders for each degree of [`Body::skill`], m: a
/// fair hand's X is a millimetre or two out, a first day's wobbles.
const PEN_WOBBLE: f32 = 0.0012;
/// Where the hands hang (in the body's frame: +X right, -Z ahead).
const REST: [Vec3; 2] = [Vec3::new(-0.22, 1.05, -0.38), Vec3::new(0.22, 1.05, -0.38)];

/// A thing a player could name on sight.
#[derive(Clone, Debug, PartialEq)]
pub struct Thing {
    pub name: String,
    pub at: Vec3,
    /// The prop it is, if a hand could take it.
    pub prop: Option<usize>,
    /// How big it is, m: it is seen if a look gets this near its middle
    /// (a hut is seen by its wall).
    pub size: f32,
}

/// What a run has counted, for the play-test report.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Counts {
    pub hops: u32,
    pub hops_refused: u32,
    pub arrows: u32,
    pub hits: u32,
    pub ropes: u32,
    pub hauls: u32,
    pub lines: u32,
    pub words: u32,
    pub refused: u32,
    /// Seconds in each beat, in the order they were first entered.
    pub beats: Vec<(Beat, f32)>,
}

/// What a film of a run is made by: called with the game and the eye.
pub type OnFrame = Box<dyn FnMut(&Play, Pose)>;

/// The body. See the module's words.
pub struct Body {
    pub play: Play,
    /// Which way the body faces in its room, and the head on it (yaw to
    /// the right, pitch up), radians.
    turn: f32,
    look: (f32, f32),
    /// The hands' own frames (palm down, fingers ahead), in the body's.
    hands: [Pose; 2],
    grip: [f32; 2],
    trigger: [f32; 2],
    buttons: u32,
    sticks: [Vec2; 2],
    menu: bool,
    /// How wide of the mark an arrow is aimed, degrees (one standard
    /// deviation): 0 a machine, 1.5 a fair shot, 4 a first day.
    pub skill: f32,
    seed: u32,
    /// What has been seen, heard and felt since it was last taken.
    pub felt: Vec<String>,
    pub counts: Counts,
    /// Whether the tentacles have been described since they appeared.
    told_tentacles: bool,
    /// Called after every frame with the eye in the world (a film of the
    /// run).
    /// How far the knees are bent to reach something low, m.
    crouch: f32,
    /// How far the head and shoulders lean out over the feet, in the
    /// room (the tracking space), m.
    lean: Vec3,
    /// Where the feet are in the room (the tracking space), m: walked
    /// about by [`Body::step_by`].
    feet: Vec3,
    pub on_frame: Option<OnFrame>,
}

/// A rotation whose -Z points along `d`.
pub fn toward(d: Vec3) -> Quat {
    let d = d.normalize_or(Vec3::NEG_Z);
    facing(d.x.atan2(-d.z)) * Quat::from_rotation_x(d.y.clamp(-1.0, 1.0).asin())
}

/// How an arrow passing `a` at its nearest to `what` at `m` (`d` apart)
/// missed it, as seen from `eye`: left or right, high or low, short or
/// long. A player sees where an arrow goes; the body is told.
pub fn miss_words(eye: Vec3, a: Vec3, m: Vec3, d: f32, what: &str) -> String {
    let look = (m - eye).normalize_or_zero();
    let right = look.cross(Vec3::Y).normalize_or_zero();
    let up = right.cross(look).normalize_or_zero();
    let off = a - m;
    let (r, u, f) = (off.dot(right), off.dot(up), off.dot(look));
    let mut parts = Vec::new();
    if r.abs() >= 0.05 {
        parts.push(format!(
            "{:.1} m {}",
            r.abs(),
            if r > 0.0 { "right" } else { "left" }
        ));
    }
    if u.abs() >= 0.05 {
        parts.push(format!(
            "{:.1} m {}",
            u.abs(),
            if u > 0.0 { "high" } else { "low" }
        ));
    }
    if f.abs() >= 0.3 && parts.is_empty() {
        parts.push(format!(
            "{:.1} m {}",
            f.abs(),
            if f > 0.0 { "beyond it" } else { "short" }
        ));
    }
    let how = if parts.is_empty() {
        "a whisker off".to_string()
    } else {
        parts.join(" and ")
    };
    format!("It misses {what}: at its nearest it passes {d:.1} m from it, {how}.")
}

fn side(h: usize) -> &'static str {
    if h == LEFT { "left" } else { "right" }
}

impl Body {
    pub fn new(play: Play, skill: f32, seed: u32) -> Self {
        let rest = |h: usize| Pose::new(REST[h], Quat::IDENTITY);
        Self {
            play,
            turn: 0.0,
            look: (0.0, 0.0),
            hands: [rest(LEFT), rest(RIGHT)],
            grip: [0.0; 2],
            trigger: [0.0; 2],
            buttons: 0,
            sticks: [Vec2::ZERO; 2],
            menu: false,
            skill,
            seed: seed.wrapping_mul(2_654_435_761).wrapping_add(12_345) | 1,
            felt: Vec::new(),
            counts: Counts::default(),
            told_tentacles: false,
            crouch: 0.0,
            lean: Vec3::ZERO,
            feet: Vec3::ZERO,
            on_frame: None,
        }
    }

    /// The head in the tracking space.
    pub fn head(&self) -> Pose {
        Pose::new(
            self.feet + Vec3::Y * (EYE - self.crouch) + self.lean,
            facing(self.turn + self.look.0) * Quat::from_rotation_x(self.look.1),
        )
    }

    /// The eye in the world.
    pub fn eye(&self) -> Pose {
        self.play.rig.then(self.head())
    }

    fn body(&self) -> Pose {
        self.play.rig.then(Pose::new(self.feet, facing(self.turn)))
    }

    fn hand(&self, h: usize) -> Pose {
        self.body().then(self.hands[h])
    }

    fn set_hand(&mut self, h: usize, world: Pose) {
        self.hands[h] = self.body().inverse().then(world);
    }

    /// A hand's frame that puts its palm at `at`, fingers the way the
    /// body faces.
    fn grabbing(&self, at: Vec3) -> Pose {
        let r = self.body().rotation;
        Pose::new(at - r * GRAB_POINT, r)
    }

    fn shoulder(&self, h: usize) -> Vec3 {
        let x = if h == LEFT { -0.2 } else { 0.2 };
        self.body()
            .apply(Vec3::new(x, EYE - 0.22 - self.crouch, 0.0))
            + self.play.rig.rotation * self.lean
    }

    /// Leans the head and shoulders `by` (in the world, level) over the
    /// feet, in `secs`; `Vec3::ZERO` stands straight again.
    fn lean_to(&mut self, by: Vec3, secs: f32) {
        let to = self.play.rig.rotation.inverse() * Vec3::new(by.x, 0.0, by.z);
        let from = self.lean;
        if (to - from).length() < 1e-4 {
            return;
        }
        let frames = (secs / FRAME).round().max(1.0) as usize;
        for k in 1..=frames {
            self.lean = from.lerp(to, k as f32 / frames as f32);
            self.step();
        }
    }

    /// Leans toward `at` if hand `h` would otherwise fall just short of
    /// it; returns how far it then is from the shoulder.
    fn lean_for(&mut self, h: usize, at: Vec3) -> f32 {
        let to = at - self.shoulder(h);
        let far = to.length();
        if far > REACH && far < REACH + LEAN {
            let flat = Vec3::new(to.x, 0.0, to.z).normalize_or(Vec3::ZERO);
            self.lean_to(flat * (far - REACH + 0.08).min(LEAN), 0.25);
        }
        (at - self.shoulder(h)).length()
    }

    fn unit(&mut self) -> f32 {
        // xorshift: the same run every time.
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }

    /// About normal, mean 0 and deviation 1.
    fn noise(&mut self) -> f32 {
        (0..6).map(|_| self.unit()).sum::<f32>() * 1.414 - 4.243
    }

    // ---- time ----

    /// One frame.
    pub fn step(&mut self) {
        let mut t = Touch::default();
        for h in [LEFT, RIGHT] {
            let world = HandInput::from_hand(h, self.hand(h), self.grip[h])
                .pose
                .expect("posed");
            t.hands[h].pose = Some(to_xr(self.play.rig.inverse().then(world)));
            t.hands[h].squeeze = self.grip[h];
            t.hands[h].trigger = self.trigger[h];
            t.hands[h].stick = self.sticks[h];
        }
        t.buttons = self.buttons;
        let c = Controls {
            menu: std::mem::take(&mut self.menu),
            turn: 0,
            sticks: self.sticks,
        };
        let head = self.head();
        self.play.update(FRAME, &c, &t, head);
        self.notice();
        if let Some(mut f) = self.on_frame.take() {
            f(&self.play, self.eye());
            self.on_frame = Some(f);
        }
    }

    pub fn run(&mut self, secs: f32) {
        for _ in 0..(secs / FRAME).round().max(1.0) as usize {
            self.step();
        }
    }

    fn glide(&mut self, h: usize, to: Pose, secs: f32) {
        let from = self.hand(h);
        // A hand carrying a tray of food starts and stops gently.
        let tray = self.play.game.sim.holding(h) == Some(self.play.game.props.tray);
        let frames = (secs / FRAME).round().max(1.0) as usize;
        for k in 1..=frames {
            let t = k as f32 / frames as f32;
            let t = if tray { t * t * (3.0 - 2.0 * t) } else { t };
            self.set_hand(h, from.lerp(to, t));
            self.step();
        }
    }

    fn rest(&mut self, h: usize, secs: f32) {
        let b = self.body();
        let g = &self.play.game;
        let to = match Model::Bow.grip(h) {
            // A bow hangs upright at the side, out of the other hand's way.
            Some(grip) if g.sim.holding(h) == Some(g.props.bow) => {
                let x = if h == LEFT { -0.34 } else { 0.34 };
                b.then(Pose::new(Vec3::new(x, 1.0, -0.3), Quat::IDENTITY))
                    .then(grip.inverse())
            }
            _ => b.then(Pose::new(REST[h], Quat::IDENTITY)),
        };
        self.glide(h, to, secs);
    }

    /// What this frame showed, said and shook, in a player's words.
    fn notice(&mut self) {
        let beat = self.play.game.beat();
        match self.counts.beats.last_mut() {
            Some((b, t)) if *b == beat => *t += FRAME,
            _ => self.counts.beats.push((beat, FRAME)),
        }
        let grown = self.play.game.tentacles().iter().any(Option::is_some);
        if grown && !self.told_tentacles {
            self.felt.push(
                "You are in a white suit, and its sleeves end at your elbows. From each \
                 elbow on your arm is a tentacle, as thick as a hand, wet, shining and heavy: \
                 straight along the forearm, bending at the wrist as your hand bends, then \
                 running on about 60 cm past the wrist to a blunt tip, springy near the wrist \
                 and limp toward the tip, with suckers in two rows underneath. They sag \
                 from their own weight and swing when you move your arms."
                    .into(),
            );
        }
        self.told_tentacles = grown;
        let g = &self.play.game;
        let mut felt = Vec::new();
        for e in &g.events {
            match *e {
                GameEvent::Said(l) => {
                    self.counts.lines += 1;
                    self.counts.words += l.text.split_whitespace().count() as u32;
                    felt.push(format!("{} says: \"{}\"", l.speaker.name(), l.text));
                }
                // What the program made goes with it: of all that, the bow
                // in the hand is what is noticed.
                GameEvent::Dissolved { prop, .. } if prop == g.props.bow => {
                    felt.push("The bow in your hand is gone, as if it had never been there.".into())
                }
                GameEvent::Dissolved { .. } => {}
                GameEvent::Made { .. } => {}
                GameEvent::Touchdown => felt.push(
                    "A bump up through the floor, in both hands too. The shuttle is down; nothing outside the windows moves any more."
                        .into(),
                ),
                GameEvent::HatchOpened => felt.push(
                    "A clunk, and the hatch in front of you starts to swing up and out. Daylight comes in under it."
                        .into(),
                ),
                GameEvent::Signed { .. } => felt.push(
                    "A stamp comes down on the sheet with a thump you feel in the pen.".into(),
                ),
                GameEvent::WatchOut { .. } => felt.push(
                    "The person behind the desk puts something small down on the desk with a click."
                        .into(),
                ),
                GameEvent::WatchOn { hand } => felt.push(format!(
                    "The strap snaps shut round your {} wrist. The watch's screen lights.",
                    ["left", "right"][hand]
                )),
                GameEvent::Door { open: true } => {
                    felt.push("A door slides open somewhere near, with a hiss.".into())
                }
                GameEvent::Door { open: false } => {
                    felt.push("A door slides shut somewhere near, with a clack.".into())
                }
                GameEvent::Gate { open: false } => felt.push(
                    "Behind you, a door slides shut in a gateway, with a clack.".into(),
                ),
                GameEvent::Gate { open: true } => {
                    felt.push("A door slides open in a gateway, with a hiss.".into())
                }
                GameEvent::Moved { .. } | GameEvent::ProgramStarted => {}
                GameEvent::BirdsOut { .. } => felt.push(
                    "The case bursts open with a snap, and paper birds pour out of it and up into the air, flapping."
                        .into(),
                ),
                GameEvent::BellRung { .. } => felt.push(
                    "CLANG. The bell on the ridge rings out, and the ring hangs in the air.".into(),
                ),
                GameEvent::ProgramEnding => felt.push(
                    "The meadow, the hills and the sky all go dim and grey together, as if a light were being turned down on the whole world."
                        .into(),
                ),
                GameEvent::ProgramEnded => felt.push(
                    "Darkness, a moment; then light comes up. You are standing in the middle of a bare room, ten metres across, dark panels lined with a glowing blue grid. The country is gone."
                        .into(),
                ),
                GameEvent::Scoop { food, n, .. } => felt.push(format!(
                    "Your hand closes on {n} bits of {}: a handful.",
                    food.name()
                )),
                GameEvent::Splat { food, hard, .. } => felt.push(if hard {
                    format!("The handful of {} flies and goes everywhere.", food.name())
                } else {
                    format!("The handful of {} spills out of your hand.", food.name())
                }),
                GameEvent::Bite { food, .. } => {
                    felt.push(format!("You eat a mouthful of {}.", food.name()))
                }
                // An arrow over the rim is back in the quiver: nobody
                // sees that.
                GameEvent::PutBack { prop, .. }
                    if g.props.arrows.contains(&prop) || g.props.rope_arrows.contains(&prop) => {}
                GameEvent::PutBack { prop, .. } => felt.push(format!(
                    "The {} is back where it was first, without anyone seeming to have moved it.",
                    self.name(prop)
                )),
                GameEvent::Beat(_) => {}
                GameEvent::Mine(m) => {
                    if let Some(f) = self.mine_felt(m) {
                        felt.push(f);
                    }
                }
                GameEvent::Climb(c) => {
                    use hd_sim::climb::ClimbEvent as C;
                    let over = g
                        .events
                        .iter()
                        .any(|e| matches!(e, GameEvent::Climb(C::ToppedOut { .. })));
                    match c {
                        C::LetGo if over => {}
                        C::Gripped { hand } => felt.push(format!(
                            "Your {} hand closes on something solid in the rock, and it takes your weight.",
                            side(hand)
                        )),
                        C::LetGo => felt.push("Nothing is holding you up. You drop.".into()),
                        C::Fell { fell, .. } => felt.push(format!(
                            "You land on your feet after a drop of about {fell:.0} m. A thump, and no worse: nothing hurts."
                        )),
                        C::ToppedOut { .. } => felt.push(
                            "You come up over the edge and find yourself standing on top of the rock."
                                .into(),
                        ),
                        C::PullBegan { .. } => felt.push(
                            "The hook bites into the orange plate. The line snaps tight and hauls you up off your feet, through the air, toward it."
                                .into(),
                        ),
                        C::PullEnded { .. } => felt.push(
                            "The line sets you down on top of the rock by the plate, and the hook reels back into the gun."
                                .into(),
                        ),
                        C::Flagged { .. } => felt.push(
                            "Your hand is on the pennant's pole: it hums under your palm, and a chime sounds."
                                .into(),
                        ),
                        C::Stage(_) => {}
                    }
                }
            }
        }
        for e in &g.sim.events {
            match *e {
                Event::Pop { balloon, .. } if g.props.bird(balloon) => {
                    felt.push("The paper bird bursts into a flutter of scraps.".into())
                }
                Event::Pop { .. } => felt.push("A balloon pops.".into()),
                Event::ArrowHit { hit, .. } => {
                    if hit.is_some() {
                        self.counts.hits += 1;
                    }
                    felt.push(match hit {
                        Some(p) => format!("Your arrow hits the {}.", self.name(p)),
                        None => "Your arrow hits the scenery.".into(),
                    });
                }
                Event::RopeAttach { target, .. } => {
                    self.counts.ropes += 1;
                    felt.push(match target {
                        Some(p) => format!(
                            "The rope arrow bites into the {}. A line runs from it back to a \
                             loose end hanging by your bow.",
                            self.name(p)
                        ),
                        None => "The rope arrow sticks, its line trailing back to a loose end \
                                 by your bow."
                            .into(),
                    });
                }
                Event::Pull { prop, .. } => {
                    felt.push(format!("The {} leaps toward your hand.", self.name(prop)))
                }
                Event::Catch { prop, .. } => {
                    felt.push(format!("You catch the {}.", self.name(prop)))
                }
                Event::Miss { prop, .. } => {
                    felt.push(format!("The {} flies past your hand.", self.name(prop)))
                }
                _ => {}
            }
        }
        self.felt.extend(felt);
    }

    // ---- what there is ----

    /// A prop's name, as a player would say it.
    pub fn name(&self, p: usize) -> String {
        let props = &self.play.game.props;
        if p == props.bow {
            "bow".into()
        } else if p == props.case {
            "case".into()
        } else if p == props.bell {
            "bell".into()
        } else if p == props.gate {
            "gate".into()
        } else if p == props.tray {
            "tray".into()
        } else if props.bird(p) {
            "paper bird".into()
        } else if let Some(f) = props.food(p) {
            format!("bit of {}", f.name())
        } else if props.balloons.contains(&p) || props.drifters.contains(&p) {
            "balloon".into()
        } else if p == props.pen {
            "pen".into()
        } else if p == props.watch {
            "watch".into()
        } else if p == props.gun {
            "line gun".into()
        } else if p == props.hatch {
            "hatch".into()
        } else if p == props.door {
            "door".into()
        } else if props.rope_arrows.contains(&p) {
            "rope arrow".into()
        } else if props.arrows.contains(&p) {
            "arrow".into()
        } else {
            self.play.game.sim.prop_kind(p).name().into()
        }
    }

    /// Everything nameable in the world now, seen or not.
    pub fn things(&self) -> Vec<Thing> {
        let g = &self.play.game;
        let sim = &g.sim;
        let mut out = Vec::new();
        let mut sized = |name: &str, at: Vec3, size: f32| {
            out.push(Thing {
                name: name.into(),
                at,
                prop: None,
                size,
            })
        };
        let arch_z = 0.5 * (level::ARCH_Z.0 + level::ARCH_Z.1);
        let pz = level::PROGRAM.z;
        {
            let mut place = |name: &str, at: Vec3| sized(name, at, 0.3);
            place("arch", Vec3::new(level::THRESHOLD_X, 1.0, arch_z));
            place("deck", level::ROOM_MIDDLE);
            place("meadow", Vec3::new(level::THRESHOLD_X + 5.0, 0.0, arch_z));
            // The range: what stands in it, and the trail's stops (a
            // pennant marks each).
            place("bench", level::BENCH + Vec3::Y * level::BENCH_HALF.y);
            place("gateway", Vec3::new(level::GATE_X, 1.0, arch_z + pz));
            place(
                "first-pennant",
                level::DRIFT_SPOT + Vec3::new(1.3, 1.4, -0.6),
            );
            place(
                "second-pennant",
                level::LEDGE_SPOT + Vec3::new(1.3, 1.4, -0.6),
            );
            place(
                "third-pennant",
                level::BELL_SPOT + Vec3::new(1.3, 1.4, -0.6),
            );
        }
        sized("rock", level::LEDGE + Vec3::Y * level::LEDGE_HALF.y, 2.0);
        sized(
            "ridge",
            level::BELL_ROCK + Vec3::Y * level::BELL_ROCK_HALF.y,
            1.6,
        );
        sized("river", Vec3::new(21.0, level::WATER_Y, 5.0), 4.0);
        sized("hut", level::HUT + Vec3::Y * 0.8, 2.4);
        let guide = g.guide();
        if guide.presence > 0.2 {
            sized("guide", guide.at + Vec3::Y * 1.4, 0.3);
        }
        // The pad, the shuttle, the pavilion and what is in it.
        let cabin = level::CABIN;
        let south = cabin.z + level::CABIN_HALF.y;
        sized("shuttle", cabin + Vec3::Y * 1.2, 2.6);
        sized("hatch", level::hatch_pose(g.hatch()).position, 0.5);
        if g.hatch() > 0.5 {
            sized(
                "ramp",
                Vec3::new(cabin.x, 0.5 * cabin.y, south + 0.5 * level::RAMP_RUN),
                0.3,
            );
        }
        if level::in_cabin(self.eye().position) {
            let y = cabin.y + 0.5 * (level::SHUTTLE_WINDOW_Y.0 + level::SHUTTLE_WINDOW_Y.1);
            for (name, x) in [
                ("right-window", -level::CABIN_HALF.x),
                ("left-window", level::CABIN_HALF.x),
            ] {
                sized(name, Vec3::new(cabin.x + x, y, cabin.z), 0.3);
            }
        }
        let (pad0, pad1) = level::LANDING;
        let _ = pad0;
        sized(
            "landing-pad",
            Vec3::new(cabin.x, 0.0, 0.5 * (south + level::RAMP_RUN + pad1.y)),
            1.0,
        );
        let (path0, path1) = level::PATH;
        sized(
            "path",
            Vec3::new(0.5 * (path0.x + path1.x), 0.0, 0.5 * (path0.y + path1.y)),
            0.3,
        );
        let (a0, a1) = level::ATRIUM;
        let doors_x = 0.5 * (level::DOORS_X.0 + level::DOORS_X.1);
        sized("glass-doors", Vec3::new(doors_x, 1.2, a0.y), 1.2);
        sized(
            "pavilion",
            Vec3::new(0.5 * (a0.x + a1.x), 3.0, 0.5 * (a0.y + a1.y)),
            9.0,
        );
        sized("desk", level::DESK + Vec3::Y * level::DESK_TOP, 0.5);
        sized("sheet", level::SHEET.center, 0.1);
        sized("desk-person", g.clerk().at + Vec3::Y * 1.4, 0.3);
        // The cafeteria: its doorway, the counter and its pans, the cook,
        // the tables and a seat at each.
        let (c0, _) = level::CAFE;
        let door_z = 0.5 * (level::CAFE_DOOR_Z.0 + level::CAFE_DOOR_Z.1);
        sized("cafeteria", Vec3::new(c0.x, 1.2, door_z), 1.0);
        sized(
            "counter",
            level::COUNTER + Vec3::Y * level::COUNTER_HALF.y,
            1.0,
        );
        sized("cook", g.cook().at + Vec3::Y * 1.4, 0.3);
        for f in Food::ALL {
            let name = f.name().replace(' ', "-");
            sized(&format!("pan-of-{name}"), level::pan_spot(f), 0.15);
        }
        for k in 0..level::TABLES.len() {
            sized(
                &format!("table-{}", k + 1),
                level::TABLES[k] + Vec3::Y * level::TABLE_TOP,
                0.4,
            );
            sized(&format!("seat-{}", k + 1), level::seat(k), 0.3);
        }
        for (number, z) in level::OTHER_DECKS {
            sized(
                &format!("deck-{number}-door"),
                Vec3::new(a0.x + 0.1, level::DECK_DOOR_HALF.y, z),
                0.3,
            );
        }
        // Deck 7's own door, while there is one to see: in the arch, or
        // on its way into the wall.
        if g.door() < 0.98 {
            sized("deck-7-door", level::door_pose(g.door()).position, 0.4);
        }
        for (k, person) in g.people().iter().enumerate() {
            sized(&format!("person-{}", k + 1), person.at + Vec3::Y * 1.4, 0.3);
        }
        if let Some(m) = self.play.marker() {
            sized("marker", m, 0.3);
        }
        if let Some(tail) = sim.rope_views().into_iter().find_map(|r| r.tail) {
            sized("rope-end", tail, 0.3);
        }
        let held = |p: usize| [LEFT, RIGHT].iter().any(|&h| sim.holding(h) == Some(p));
        let props = &g.props;
        let mut prop = |name: String, p: usize| {
            if !sim.is_stashed(p) && !held(p) {
                out.push(Thing {
                    name,
                    at: sim.prop_pose(p).position,
                    prop: Some(p),
                    size: 0.15,
                });
            }
        };
        prop("bow".into(), props.bow);
        prop("case".into(), props.case);
        prop("bell".into(), props.bell);
        prop("pen".into(), props.pen);
        prop("watch".into(), props.watch);
        prop("tray".into(), props.tray);
        for (k, &b) in props.balloons.iter().enumerate() {
            if !g.popped(k) {
                prop(format!("balloon-{}", k + 1), b);
            }
        }
        for (k, &b) in props.drifters.iter().enumerate() {
            prop(format!("balloon-{}", props.balloons.len() + k + 1), b);
        }
        for (k, &b) in props.birds.iter().enumerate() {
            prop(format!("bird-{}", k + 1), b);
        }
        // The food: what is in each pan, as one thing to scoop from
        // (where most of it lies); the bits about elsewhere, one by one
        // (counted, not listed, in what is in view). What a hand carries
        // is its own.
        let mut bits = [0usize; level::FOODS];
        let mut pans = Vec::new();
        for f in Food::ALL {
            let name = f.name().replace(' ', "-");
            let (mut sum, mut n, mut first) = (Vec3::ZERO, 0, None);
            for &b in &props.bits[f.index()] {
                if sim.is_stashed(b) || sim.tucked(b).is_some() {
                    continue;
                }
                let at = sim.prop_pose(b).position;
                if level::in_pan_of(f, at) {
                    sum += at;
                    n += 1;
                    first.get_or_insert(b);
                } else {
                    bits[f.index()] += 1;
                    prop(format!("{name}-bit-{}", bits[f.index()]), b);
                }
            }
            if let Some(b) = first {
                pans.push(Thing {
                    name,
                    at: sum / n as f32,
                    prop: Some(b),
                    size: 0.12,
                });
            }
        }
        // Deck 5's belt, its bins and the rocks on it.
        if g.beat() == Beat::Tentacles {
            use hd_sim::mine;
            let m = g.mine();
            out.push(Thing {
                name: "belt".into(),
                at: mine::on_belt(0.0, 0.0, mine::BELT_TOP),
                prop: None,
                size: 0.5,
            });
            for (k, name) in [(0, "left-bin"), (1, "right-bin")] {
                out.push(Thing {
                    name: name.into(),
                    at: mine::bin(k) + Vec3::Y * mine::BIN_TOP,
                    prop: None,
                    size: 0.25,
                });
            }
            for r in &m.rocks {
                if matches!(r.place, mine::Where::Gone) {
                    continue;
                }
                out.push(Thing {
                    name: format!("rock-{}", r.id),
                    at: r.at,
                    prop: None,
                    size: r.radius.max(0.05),
                });
            }
        }
        // Deck 6's yard: the holds up the first rock, each rock's edge
        // and top, the plates, the gun on its stand.
        if g.beat() == Beat::Climb {
            let eye = self.eye().position;
            let mut fixed = |name: String, at: Vec3, size: f32| {
                out.push(Thing {
                    name,
                    at,
                    prop: None,
                    size,
                })
            };
            for k in 0..level::HOLDS {
                fixed(
                    format!("hold-{}", k + 1),
                    level::hold(k) + Vec3::Z * level::HOLD_HALF.z,
                    0.1,
                );
            }
            let x = eye.x.clamp(level::STEP_X.0 + 0.4, level::STEP_X.1 - 0.4);
            for (k, name) in ["first", "second", "third"].into_iter().enumerate() {
                let (face, back, top) = level::STEPS[k];
                fixed(format!("{name}-edge"), Vec3::new(x, top, face), 0.3);
                fixed(
                    format!("{name}-rock"),
                    Vec3::new(level::DECK6.x, top, 0.5 * (face + back)),
                    1.5,
                );
            }
            for (k, a) in level::yard_anchors().into_iter().enumerate() {
                fixed(format!("plate-{}", k + 1), a.plate, 0.3);
            }
            fixed(
                "stand".into(),
                level::GUN_STAND + Vec3::Y * 2.0 * level::GUN_STAND_HALF.y,
                0.3,
            );
            fixed("yard".into(), level::YARD_SPOT, 1.0);
            fixed("pennant".into(), level::PENNANT + Vec3::Y * 1.3, 0.4);
            if !sim.is_stashed(props.gun) && !held(props.gun) {
                out.push(Thing {
                    name: "line-gun".into(),
                    at: sim.prop_pose(props.gun).position,
                    prop: Some(props.gun),
                    size: 0.2,
                });
            }
        }
        // Only what is in the same world as the eye: the range is a
        // kilometre from everything else, Deck 5 as far the other way,
        // and Deck 6 as far a third.
        let eye = self.eye().position;
        let (here, five, six) = (
            level::in_program(eye),
            level::in_deck5(eye),
            level::in_deck6(eye),
        );
        out.retain(|t| {
            t.name == "marker"
                || (level::in_program(t.at) == here
                    && level::in_deck5(t.at) == five
                    && level::in_deck6(t.at) == six)
        });
        // (The pans are the cafeteria's: nowhere near a deck's program.)
        if !here && !five && !six {
            out.extend(pans);
        }
        out
    }

    /// The food lying about: on the tray, on the floor, elsewhere.
    fn food_report(&self) -> Option<String> {
        let g = &self.play.game;
        let sim = &g.sim;
        let tray = sim.prop_pose(g.props.tray);
        let (mut on_tray, mut floor) = (0, 0);
        for p in 0..sim.prop_views().len() {
            if g.props.food(p).is_none() || sim.is_stashed(p) || sim.tucked(p).is_some() {
                continue;
            }
            let at = sim.prop_pose(p).position;
            let local = tray.inverse().apply(at);
            if local.x.abs() < level::TRAY_HALF.x
                && local.z.abs() < level::TRAY_HALF.z
                && local.y > 0.0
                && local.y < 0.12
            {
                on_tray += 1;
            } else if at.y < 0.08 {
                floor += 1;
            }
        }
        let served: Vec<&str> = Food::ALL
            .into_iter()
            .filter(|f| g.served()[f.index()])
            .map(|f| f.name())
            .collect();
        if on_tray == 0 && floor == 0 && served.is_empty() {
            return None;
        }
        let mut s = format!("FOOD: {on_tray} pieces on the tray");
        if !served.is_empty() {
            s += &format!(" ({})", served.join(", "));
        }
        s += &format!("; {floor} on the floor.");
        Some(s)
    }

    /// Where `at` is to the eye: on the way down in the shuttle, the land
    /// and everything on it is shown below and ahead (`Game::descent`);
    /// only the cabin is where it is.
    fn shown(&self, at: Vec3) -> Vec3 {
        match self.play.game.descent() {
            Some(off) if !level::in_cabin(at) => at - off,
            _ => at,
        }
    }

    /// Whether the eye could see `at`: in the cone of view, with nothing
    /// in between that cannot be seen through (a wall, a shut door; glass
    /// can).
    pub fn sees(&self, at: Vec3) -> bool {
        self.sees_within(at, 0.1)
    }

    /// The same for a thing `size` big: a look need only get that near.
    fn sees_within(&self, at: Vec3, size: f32) -> bool {
        let eye = self.eye();
        let to = self.shown(at) - eye.position;
        let far = to.length();
        if far > 0.3 && (eye.rotation * Vec3::NEG_Z).angle_between(to) > VIEW {
            return false;
        }
        // On the way down, the cabin's own walls are all that is in the
        // way of the land below, and only the big things on it are made
        // out.
        if self.play.game.descent().is_some() && !level::in_cabin(at) {
            let through = eye.position + to.normalize_or(Vec3::NEG_Z) * 4.0;
            return size >= 1.0 && !self.play.blocked(eye.position, through);
        }
        let short = (far - size).max(0.5 * far);
        !self
            .play
            .blocked(eye.position, eye.position + to / far.max(1e-3) * short)
    }

    /// Where the body stands, as a player would say it.
    fn whereabouts(&self) -> String {
        let g = &self.play.game;
        let eye = self.eye().position;
        if let Some(off) = g.descent() {
            return if off != Vec3::ZERO {
                format!(
                    "standing in the cabin of a small shuttle in flight: six-sided, glass \
                     all the way round from knee to over your head, a hatch with a window in \
                     it in one side. Through the glass the land is {} and coming up",
                    if off.y >= 1.5 {
                        format!("about {:.0} m below", off.y)
                    } else {
                        "just under the shuttle".into()
                    }
                )
            } else {
                "standing in the shuttle's cabin. It is on the ground; the hatch is shut".into()
            };
        }
        if level::in_cabin(eye) {
            return if g.hatch() > 0.5 {
                "in the shuttle's cabin. The hatch is open: a ramp runs down from it to a \
                 landing pad, and a paved path goes on from there to a glass building"
                    .into()
            } else {
                "in the shuttle's cabin, on the ground. The hatch is opening".into()
            };
        }
        if level::in_program(eye) {
            return "outdoors, in wide open country: a meadow under a big sky, hills all round, \
                    a mown trail across the grass"
                .into();
        }
        if level::in_deck(eye) {
            return "inside a bare room of dark panels lined with a glowing blue grid (Deck 7)"
                .into();
        }
        if level::in_deck5(eye) {
            return "in a grimy steel ore bay: pipes along the walls, amber work lights, \
                    a long window ahead onto the black sky and grey surface of an asteroid, \
                    mining towers out on it and a big ringed planet low on the right; a rusty \
                    tube comes in from outside to a hopper over the belt's left end"
                .into();
        }
        if level::in_deck6(eye) {
            let floor = level::yard_floor(eye.x, eye.z);
            let (lo, hi) = level::YARD;
            return if eye.x < lo.x || eye.x > hi.x || eye.z < lo.y || eye.z > hi.y {
                "out on the dry plateau above the quarry, outside the yard's walls: sand \
                 and boulders, flat-topped hills far off, the pit behind you"
                    .into()
            } else if floor >= level::STEPS[2].2 - 0.1 {
                "on the top of the highest rock, above the rim of the quarry: open country \
                 all round under a big sky, a dry plateau with flat-topped hills far off; a \
                 pennant on a pole beside you; the yard a long way down below"
                    .into()
            } else {
                "in a quarry yard open to the sky (Deck 6): sheer cut walls all round, a \
                 paved floor, and against the far wall three great steps of sandstone, each \
                 higher than the last, a pennant flying on the top one. A row of yellow \
                 holds runs up the face of the first step; an orange plate with a white \
                 border is set high in the face of each step"
                    .into()
            };
        }
        if level::in_cafe(eye) {
            return "indoors, in a cafeteria: a serving counter with pans of food along one \
                    wall, a cook behind it, tables by a window onto the river"
                .into();
        }
        if level::in_atrium(eye) {
            return "indoors, in a tall hall with glass walls (the pavilion): a desk in the \
                    middle, numbered doors along one side, people about"
                .into();
        }
        let arch = Vec3::new(
            level::THRESHOLD_X,
            eye.y,
            0.5 * (level::ARCH_Z.0 + level::ARCH_Z.1),
        );
        if g.door() > 0.5 && self.play.revealed.is_none() && (eye - arch).length() < 1.3 {
            return "in the open arch of Deck 7: the doorway is filled with a sheet of pale blue \
                    light; nothing can be seen through it"
                .into();
        }
        if level::under_roof(eye) {
            return "under the roof of a covered walk along the pavilion's side".into();
        }
        let on =
            |(lo, hi): (Vec2, Vec2)| eye.x > lo.x && eye.x < hi.x && eye.z > lo.y && eye.z < hi.y;
        if on(level::LANDING) {
            "outdoors, on the landing pad by the shuttle".into()
        } else if on(level::PATH) {
            "outdoors, on the paved path between the landing pad and the glass pavilion".into()
        } else if on(level::OVERLOOK) {
            "outdoors, on a railed terrace that runs out over the edge of the hill: below, \
             the hillside is built down in levels, roof under roof, to yards, tanks and \
             landing pads in the valley"
                .into()
        } else if level::on_gallery(eye) {
            "indoors, on the pavilion's upper floor: a gallery behind a glass balustrade, \
             looking down into the hall on one side and out over the hill on the other"
                .into()
        } else {
            "outdoors".into()
        }
    }

    /// Which way `at` is from where the body faces, as a watch's arrow
    /// shows it: in words.
    fn way_words(&self, at: Vec3) -> &'static str {
        let b = self.body();
        let to = at - b.position;
        let f = b.rotation * Vec3::NEG_Z;
        let bearing = (to.x.atan2(-to.z) - f.x.atan2(-f.z)).to_degrees();
        let bearing = (bearing + 540.0).rem_euclid(360.0) - 180.0;
        let right = bearing > 0.0;
        match bearing.abs() {
            a if a < 15.0 => "straight ahead",
            a if a < 50.0 && right => "ahead and a little to your right",
            a if a < 50.0 => "ahead and a little to your left",
            a if a < 125.0 && right => "to your right",
            a if a < 125.0 => "to your left",
            a if a < 165.0 && right => "right and a little behind you",
            a if a < 165.0 => "left and a little behind you",
            _ => "behind you",
        }
    }

    /// A point on the sheet as the body says it: across and up, in
    /// hundredths of the sheet, from its near left corner.
    fn on_sheet(uv: Vec2) -> (f32, f32) {
        let h = level::SHEET.half;
        (
            (50.0 + 50.0 * uv.x / h[0]).round(),
            (50.0 + 50.0 * uv.y / h[1]).round(),
        )
    }

    fn find(&self, name: &str) -> Result<Thing, String> {
        let things = self.things();
        // By its name, or by what a numbered thing is ("balloon"): of
        // those, the nearest.
        let numbered = format!("{name}-");
        let eye = self.eye().position;
        things
            .iter()
            .find(|t| t.name == name)
            .or_else(|| {
                things
                    .iter()
                    .filter(|t| t.name.starts_with(&numbered))
                    .min_by(|a, b| (a.at - eye).length().total_cmp(&(b.at - eye).length()))
            })
            .cloned()
            .ok_or_else(|| format!("There is no \"{name}\" here that you know of."))
    }

    /// What the body knows now, as a player would tell it.
    pub fn observe(&mut self) -> String {
        let mut s = String::new();
        let g = &self.play.game;
        s += &format!("TIME {:.0} s\n", self.play.time);
        for f in self.felt.drain(..) {
            s += &format!("- {f}\n");
        }
        let eye = self.eye();
        s += &format!("YOU ARE {}.\n", self.whereabouts());
        for h in [LEFT, RIGHT] {
            // A tentacle where the hand was (Deck 5): what it is doing.
            if let (Some(t), Some(hand)) = (&g.tentacles()[h], g.sim.hand_views()[h].pose) {
                let tip = t.tip();
                let below = hand.position.y - tip.y;
                let out = Vec2::new(tip.x - hand.position.x, tip.z - hand.position.z).length();
                let lying = if tip.y < 0.06 {
                    ", lying on the floor"
                } else {
                    ""
                };
                let held = match g.mine().held(h) {
                    Some(r) => format!(
                        "; its suckers hold rock-{} ({}, {:.0} cm across)",
                        r.id,
                        if r.ore { "shiny" } else { "dull" },
                        r.radius * 200.0
                    ),
                    None => String::new(),
                };
                s += &format!(
                    "YOUR {} ARM: a tentacle, no hand; its tip {below:.2} m below where your \
                     hand would be and {out:.2} m out from it{lying}{held}.\n",
                    side(h).to_uppercase()
                );
                continue;
            }
            let handful = g.handful(h);
            let what = match g.sim.holding(h) {
                Some(p) => self.name(p),
                None if !handful.is_empty() => format!(
                    "a handful of {} ({} bits)",
                    self.handful_of(h),
                    handful.len()
                ),
                None if g.climb().holds(h) => "closed on the rock, holding you up".into(),
                None => "empty".into(),
            };
            s += &format!("{} HAND: {what}\n", side(h).to_uppercase());
        }
        if g.beat() == Beat::Tentacles && level::in_deck5(eye.position) {
            s += &self.belt_report();
        }
        if g.beat() == Beat::Climb && level::in_deck6(eye.position) {
            let c = g.climb();
            let on = [LEFT, RIGHT]
                .into_iter()
                .filter(|&h| c.holds(h))
                .map(side)
                .collect::<Vec<_>>();
            s += &match c.feet() {
                Some(feet) if !on.is_empty() => format!(
                    "YOU ARE: on the rock face, held up by your {} hand{}. Your feet hang {feet:.1} m above the ground.\n",
                    on.join(" and "),
                    if on.len() > 1 { "s" } else { "" }
                ),
                Some(_) => "YOU ARE: in the air.\n".to_string(),
                None => {
                    let floor = level::yard_floor(eye.position.x, eye.position.z);
                    let (lo, hi) = level::YARD;
                    let p = eye.position;
                    if p.x < lo.x || p.x > hi.x || p.z < lo.y || p.z > hi.y {
                        "YOU ARE: standing on the plateau's sand, outside the yard.\n".to_string()
                    } else if floor > 0.5 {
                        format!(
                            "YOU ARE: standing on top of a rock, {floor:.1} m above the yard's ground.\n"
                        )
                    } else {
                        "YOU ARE: standing on the yard's ground.\n".to_string()
                    }
                }
            };
        }
        if let Some(h) = g.watch() {
            s += &format!(
                "ON YOUR {} WRIST: a watch, its small screen lit.\n",
                side(h).to_uppercase()
            );
        }
        if let Some(bow) = [LEFT, RIGHT]
            .into_iter()
            .filter_map(|h| g.sim.holding(h))
            .find(|&p| p == g.props.bow)
            && g.sim.nocked_on(bow).is_some()
        {
            s += "An arrow is on the string.\n";
        }
        s += "IN VIEW:";
        let fwd = eye.rotation * Vec3::NEG_Z;
        let mut any = false;
        for t in self.things() {
            // Of the crowd, those near enough to matter.
            let person = t.name.strip_prefix("person-").and_then(|k| {
                let k: usize = k.parse().ok()?;
                g.people().get(k - 1)
            });
            if person.is_some_and(|p| (p.at - eye.position).length() > PEOPLE_NEAR) {
                continue;
            }
            // The food's bits are counted (FOOD, below), not listed.
            if t.name.contains("-bit-") || !self.sees_within(t.at, t.size) {
                continue;
            }
            let to = self.shown(t.at) - eye.position;
            let bearing = (to.x.atan2(-to.z) - fwd.x.atan2(-fwd.z)).to_degrees();
            let bearing = (bearing + 540.0).rem_euclid(360.0) - 180.0;
            let where_ = if bearing.abs() < 8.0 {
                "ahead".to_string()
            } else if bearing > 0.0 {
                format!("{bearing:.0}° right")
            } else {
                format!("{:.0}° left", -bearing)
            };
            let doing = match person.map(|p| p.kind) {
                Some(PersonKind::Walking) => ", walking",
                Some(PersonKind::Waiting) => ", stopped, waiting for you to move",
                Some(PersonKind::Talking) => ", standing talking",
                None => "",
            };
            // What a hand closes on to climb: whether an arm reaches it.
            let grip =
                t.name.starts_with("hold-") || t.name.ends_with("-edge") || t.name == "pennant";
            let arms = [LEFT, RIGHT]
                .into_iter()
                .filter(|&h| grip && (t.at - self.shoulder(h)).length() <= REACH)
                .map(side)
                .collect::<Vec<_>>();
            let reach = match arms.len() {
                _ if !grip => String::new(),
                0 => ", out of arm's reach".to_string(),
                1 => format!(", in reach of your {} hand", arms[0]),
                _ => ", in reach of either hand".to_string(),
            };
            s += &format!(
                " {} ({:.1} m, {where_}{doing}{reach});",
                t.name,
                to.length()
            );
            any = true;
        }
        if !any {
            s += " nothing you can name";
        }
        s += "\n";
        // The sheet, to someone standing at it: what is on it.
        let sheet = level::SHEET;
        if (sheet.center - eye.position).length() < 1.6 && self.sees(sheet.center) {
            s += "THE SHEET lies on the desk in front of you, tilted up toward you: paper, 30 cm \
                  wide and 22 cm tall, with a box printed in the middle of it. A point on it is \
                  named across,up in hundredths from its near left corner (50,50 is its middle).";
            let ink = g.sim.strokes();
            if ink.is_empty() {
                s += " There is no ink on it.\n";
            } else {
                s += " Ink on it:";
                for k in ink {
                    if let (Some(&a), Some(&b)) = (k.points.first(), k.points.last()) {
                        let (a, b) = (Self::on_sheet(a), Self::on_sheet(b));
                        s += &format!(
                            " a line from {:.0},{:.0} to {:.0},{:.0} ({:.0} cm);",
                            a.0,
                            a.1,
                            b.0,
                            b.1,
                            100.0 * k.length
                        );
                    }
                }
                s += "\n";
            }
        }
        if level::in_cafe(eye.position)
            && let Some(f) = self.food_report()
        {
            s += &f;
            s += "\n";
        }
        // A panel to point at: what it says, and which lines can be picked.
        if let Some(p) = &self.play.menu {
            let what = if p.title == "MENU" { "MENU" } else { "PANEL" };
            s += &format!(
                "A {what} hangs in front of you, headed \"{}\". A beam from your hand points at it. It reads:\n",
                p.title
            );
            for (k, row) in p.rows.iter().enumerate() {
                let mark = if row.pick.is_some() {
                    "(can be picked)"
                } else {
                    ""
                };
                s += &format!("  line {}: {} {mark}\n", k + 1, row.text);
            }
        }
        s
    }

    /// Carries what hand `h` holds over the thing called `name`, lowers
    /// it there and lets go: a handful onto a tray, a tray onto a table.
    pub fn put(&mut self, h: usize, name: &str) -> Result<String, String> {
        if self.play.game.sim.holding(h).is_none() && !self.play.game.handful(h).is_empty() {
            return self.tip(h, name);
        }
        let Some(p) = self.play.game.sim.holding(h) else {
            return Err(format!("Your {} hand is empty.", side(h)));
        };
        let what = self.name(p);
        // Onto what the other hand holds (a tray), or a thing about.
        let other = self
            .play
            .game
            .sim
            .holding(1 - h)
            .filter(|&q| self.name(q) == name);
        let t = match other {
            Some(q) => Thing {
                name: name.into(),
                at: self.play.game.sim.prop_pose(q).position,
                prop: Some(q),
                size: 0.15,
            },
            None => self.find(name)?,
        };
        let onto = if let Some(q) = t.prop {
            self.play.game.sim.prop_pose(q).position
        } else if let Some(k) = name
            .strip_prefix("table-")
            .and_then(|k| k.parse::<usize>().ok())
        {
            // On its near half, by the seat, as anyone sets a tray down.
            let k = k.clamp(1, level::TABLES.len()) - 1;
            let (t, seat) = (level::TABLES[k], level::seat(k));
            let near = Vec3::new(seat.x - t.x, 0.0, seat.z - t.z).normalize_or_zero();
            t + near * 0.22 + Vec3::Y * level::TABLE_TOP
        } else {
            t.at
        };
        self.look_at(onto);
        let far = self.lean_for(h, onto);
        if far > REACH {
            self.lean_to(Vec3::ZERO, 0.2);
            self.counts.refused += 1;
            return Err(format!(
                "The {name} is {far:.1} m from your shoulder: out of arm's reach."
            ));
        }
        // Where it is now the head has turned to it (a tray in the other
        // hand turns with the body).
        let onto = match t.prop {
            Some(q) => self.play.game.sim.prop_pose(q).position,
            None => onto,
        };
        // Over it, then gently down to just above it, then open.
        let lift = if p == self.play.game.props.tray {
            0.03
        } else {
            0.06
        };
        let held = self.play.game.sim.prop_pose(p).position;
        let hand = self.hand(h);
        let grip = hand.position - held;
        let over = Pose::new(onto + Vec3::Y * 0.25 + grip, hand.rotation);
        let down = Pose::new(onto + Vec3::Y * lift + grip, hand.rotation);
        self.glide(h, over, 0.5);
        self.glide(h, down, 0.8);
        self.run(0.2);
        let before = self.felt.len();
        let r = self.drop(h);
        // Up and away, without sweeping anything off.
        let up = Pose::new(self.hand(h).position + Vec3::Y * 0.25, hand.rotation);
        self.glide(h, up, 0.3);
        self.rest(h, 0.3);
        self.lean_to(Vec3::ZERO, 0.2);
        r?;
        Ok(if self.felt.len() > before {
            format!("You put the {what} down on the {name}.")
        } else {
            format!("You put the {what} down on the {name}. It stays there.")
        })
    }

    /// What hand `h`'s handful is mostly of.
    fn handful_of(&self, h: usize) -> String {
        let g = &self.play.game;
        let mut n = [0; level::FOODS];
        for &b in g.handful(h) {
            if let Some(f) = g.props.food(b) {
                n[f.index()] += 1;
            }
        }
        let k = (0..level::FOODS).max_by_key(|&k| n[k]).unwrap_or(0);
        Food::ALL[k].name().into()
    }

    /// Hand `h` closes over the food at `at` (named `name`), coming down
    /// on it from above, and comes up with what it gathered.
    fn scoop(&mut self, h: usize, name: &str, at: Vec3) -> Result<String, String> {
        if !self.play.game.handful(h).is_empty() {
            return Err(format!("Your {} hand already has a handful.", side(h)));
        }
        self.crouch = (0.9 - at.y).clamp(0.0, 0.75);
        self.look_at(at);
        let far = self.lean_for(h, at);
        if far > REACH {
            self.lean_to(Vec3::ZERO, 0.2);
            self.crouch = 0.0;
            self.counts.refused += 1;
            return Err(format!(
                "The {name} is {far:.1} m from your shoulder: out of arm's reach."
            ));
        }
        // What the other hand carries (a tray), out of the way to its
        // side, near the body and over the pans' rims.
        if self.play.game.sim.holding(1 - h).is_some() {
            let s = if h == LEFT { 1.0 } else { -1.0 };
            let aside = self.body().apply(Vec3::new(0.3 * s, 1.08, -0.12));
            let r = self.hand(1 - h).rotation;
            self.glide(1 - h, Pose::new(aside, r), 0.4);
        }
        self.grip[h] = 0.0;
        self.glide(h, self.grabbing(at + Vec3::Y * 0.25), 0.35);
        self.glide(h, self.grabbing(at + Vec3::Y * 0.015), 0.35);
        self.run(0.1);
        self.grip[h] = 1.0;
        self.run(0.2);
        self.glide(h, self.grabbing(at + Vec3::Y * 0.25), 0.3);
        self.crouch = 0.0;
        self.lean_to(Vec3::ZERO, 0.2);
        let n = self.play.game.handful(h).len();
        if n == 0 {
            self.grip[h] = 0.0;
            self.rest(h, 0.3);
            return Err(format!("Your hand closes on nothing: no {name} under it."));
        }
        Ok(format!(
            "You scoop up a handful of {} ({n} bits); your hand stays closed on it.",
            self.handful_of(h)
        ))
    }

    /// Hand `h` tips its handful out over the thing named `name`.
    fn tip(&mut self, h: usize, name: &str) -> Result<String, String> {
        let what = self.handful_of(h);
        let other = self
            .play
            .game
            .sim
            .holding(1 - h)
            .filter(|&q| self.name(q) == name);
        let onto = match other {
            Some(q) => self.play.game.sim.prop_pose(q).position,
            None => self.find(name)?.at,
        };
        self.look_at(onto);
        let far = self.lean_for(h, onto);
        if far > REACH {
            self.lean_to(Vec3::ZERO, 0.2);
            self.counts.refused += 1;
            return Err(format!(
                "The {name} is {far:.1} m from your shoulder: out of arm's reach."
            ));
        }
        let onto = match other {
            Some(q) => self.play.game.sim.prop_pose(q).position,
            None => onto,
        };
        // Over its far side, clear of a hand holding it, and low.
        let side = if h == LEFT { -0.12 } else { 0.12 };
        let over = onto + self.body().rotation * Vec3::new(side, 0.0, -0.07);
        self.glide(h, self.grabbing(over + Vec3::Y * 0.25), 0.4);
        self.glide(h, self.grabbing(over + Vec3::Y * 0.05), 0.4);
        self.run(0.1);
        self.grip[h] = 0.0;
        self.run(0.6);
        self.glide(h, self.grabbing(over + Vec3::Y * 0.3), 0.25);
        self.rest(h, 0.3);
        self.lean_to(Vec3::ZERO, 0.2);
        Ok(format!(
            "You open your hand over the {name}; the {what} tips out onto it."
        ))
    }

    // ---- verbs ----

    /// Turns to face `at` and looks at it.
    pub fn look_at(&mut self, at: Vec3) {
        let eye = self.eye().position;
        let to = at - eye;
        let yaw = to.x.atan2(-to.z) - self.play.rig.yaw();
        let pitch = (to.y / to.length().max(1e-3)).clamp(-1.0, 1.0).asin();
        self.look_to(yaw, pitch);
    }

    /// Turns to `yaw` in the room, the head pitched `pitch`.
    fn look_to(&mut self, yaw: f32, pitch: f32) {
        let from = (self.turn + self.look.0, self.look.1);
        let mut by = (yaw - from.0).rem_euclid(std::f32::consts::TAU);
        if by > std::f32::consts::PI {
            by -= std::f32::consts::TAU;
        }
        // Slowly with a tray in hand, as anyone carrying one turns.
        let tray = self.carrying_tray();
        let frames = (14 + (by.abs() * 12.0) as usize) * if tray { 4 } else { 1 };
        for k in 1..=frames {
            let t = k as f32 / frames as f32;
            let t = t * t * (3.0 - 2.0 * t);
            self.turn = from.0 + by * t;
            self.look = (0.0, from.1 + (pitch - from.1) * t);
            self.step();
        }
    }

    /// Looks `right` and `up` degrees from where it looks now.
    pub fn look_by(&mut self, right: f32, up: f32) {
        let yaw = self.turn + self.look.0 + right.to_radians();
        let pitch = (self.look.1 + up.to_radians()).clamp(-1.3, 1.3);
        self.look_to(yaw, pitch);
    }

    /// Turns the gaze `right` degrees and levels it.
    pub fn turn_by(&mut self, right: f32) {
        let yaw = self.turn + self.look.0 + right.to_radians();
        self.look_to(yaw, 0.0);
    }

    /// Raises the left wrist and reads it.
    pub fn read_wrist(&mut self) -> String {
        let pitch = self.look.1;
        let up = self.body().then(Pose::new(
            Vec3::new(-0.05, 1.25, -0.32),
            Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2),
        ));
        self.glide(LEFT, up, 0.3);
        self.look_to(self.turn, -40f32.to_radians());
        self.run(0.8);
        let (title, footer) = self.play.wrist_text();
        self.look_to(self.turn, pitch);
        self.rest(LEFT, 0.3);
        if footer.is_empty() {
            format!("Your wrist reads: \"{title}\"")
        } else {
            format!("Your wrist reads: \"{title}\" and under it \"{footer}\"")
        }
    }

    /// Raises the wrist with the watch on it, whatever that hand holds,
    /// and reads it: what it says, and which way its arrow points from
    /// where the body faces.
    pub fn read_watch(&mut self) -> String {
        let Some(h) = self.play.game.watch() else {
            // No watch yet: a bare wrist.
            let pitch = self.look.1;
            self.raise_wrist(LEFT);
            self.look_to(self.turn, pitch);
            self.rest(LEFT, 0.3);
            return "You raise your left wrist and look at it. It is bare.".into();
        };
        let pitch = self.look.1;
        self.raise_wrist(h);
        let shown = self.play.wrist.shown.is_some();
        let (title, footer) = self.play.wrist_text();
        let way = self.play.game.waypoint();
        let words = way.map(|w| self.way_words(w.at));
        self.look_to(self.turn, pitch);
        self.rest(h, 0.3);
        if !shown {
            return format!(
                "You raise your {} wrist and look at the watch, but nothing comes up beside it.",
                side(h)
            );
        }
        match words {
            Some(words) => format!(
                "Your watch reads: \"{title}\" Over it floats an arrow, lying level. The arrow \
                 on your watch points {words}: {footer}."
            ),
            None if footer.is_empty() => {
                format!("Your watch reads: \"{title}\" There is no arrow over it.")
            }
            None => format!("Your watch reads: \"{title}\" and under it \"{footer}\""),
        }
    }

    /// Brings hand `h`'s wrist up in front of the chest, its back to the
    /// eyes, and looks down at it for long enough to read.
    fn raise_wrist(&mut self, h: usize) {
        let s = if h == LEFT { -1.0 } else { 1.0 };
        let up = self.body().then(Pose::new(
            Vec3::new(0.05 * s, 1.25, -0.32),
            Quat::from_rotation_y(s * std::f32::consts::FRAC_PI_2),
        ));
        self.glide(h, up, 0.3);
        self.look_to(self.turn, -40f32.to_radians());
        self.run(0.8);
    }

    /// Goes the way the watch's arrow points, a hop of up to `metres`.
    pub fn follow(&mut self, metres: f32) -> Result<String, String> {
        let g = &self.play.game;
        if g.watch().is_none() {
            return Err("You have no arrow to follow.".into());
        }
        let Some(way) = g.waypoint() else {
            return Err("Your watch shows no arrow just now.".into());
        };
        let eye = self.eye().position;
        let to = Vec3::new(way.at.x - eye.x, 0.0, way.at.z - eye.z);
        // No farther than the watch says there is to go.
        let far = metres.clamp(0.5, 30.0).min(way.left.max(0.5));
        let dir = to.normalize_or(Vec3::NEG_Z);
        // The next corner of the way, if it is nearer than that: a look
        // at the arrow on arriving shows the turn.
        let far = if way.last {
            far
        } else {
            far.min(to.length() + 0.4)
        };
        let target = Vec3::new(eye.x, 0.0, eye.z) + dir * far;
        self.go_to(target, 0.0, 5)
    }

    /// A line on the sheet with the pen in hand, from `a` to `b`: points
    /// across,up in hundredths of the sheet from its near left corner.
    /// As straight as this body's hand is steady ([`Body::skill`]).
    pub fn stroke(&mut self, a: Vec2, b: Vec2) -> Result<String, String> {
        let sim = &self.play.game.sim;
        let Some(h) = [RIGHT, LEFT].into_iter().find(|&h| {
            sim.holding(h)
                .is_some_and(|p| sim.prop_kind(p) == PropKind::Marker)
        }) else {
            return Err("You have nothing in either hand that writes.".into());
        };
        let sheet = level::SHEET;
        let far = self.lean_for(h, sheet.center + (sheet.center - self.shoulder(h)) * 0.06);
        if far > REACH || !self.sees_within(sheet.center, 0.0) {
            self.lean_to(Vec3::ZERO, 0.2);
            self.counts.refused += 1;
            return Err(format!(
                "There is no sheet within reach to write on (it is {far:.1} m from your shoulder)."
            ));
        }
        let half = Vec2::from(sheet.half);
        let uv = |p: Vec2| (p / 50.0 - Vec2::ONE) * half;
        // An unsteady hand starts and ends a little off, and wanders on
        // the way.
        let wobble = self.skill * PEN_WOBBLE;
        let off = |b: &mut Body, k: f32| Vec2::new(b.noise(), b.noise()) * wobble * k;
        let (from, to) = (uv(a) + off(self, 1.5), uv(b) + off(self, 1.5));
        let length = (to - from).length();
        let steps = ((length / 0.012).ceil() as usize).clamp(2, 40);
        let mut drift = Vec2::ZERO;
        let path: Vec<Vec2> = (0..=steps)
            .map(|k| {
                drift = drift * 0.7 + off(self, 0.6);
                from.lerp(to, k as f32 / steps as f32) + drift
            })
            .collect();
        let before = self.play.game.sim.strokes().len();
        let grip = PropKind::Marker.grip().expect("a pen has a grip");
        let r = self.body().rotation * Quat::from_rotation_x(-PEN_PITCH);
        let writing =
            |p: Vec2, lift: f32| Pose::new(sheet.at(p, lift) - r * grip.apply(MARKER_TIP), r);
        self.look_at(sheet.center);
        self.glide(h, writing(path[0], PEN_OFF), 0.35);
        self.glide(h, writing(path[0], -PEN_ON), 0.15);
        let each = (length / PEN_SPEED / steps as f32).max(FRAME);
        for &p in &path[1..] {
            self.glide(h, writing(p, -PEN_ON), each);
        }
        self.glide(h, writing(path[steps], PEN_OFF), 0.15);
        self.rest(h, 0.3);
        self.lean_to(Vec3::ZERO, 0.2);
        let ink = self.play.game.sim.strokes();
        if ink.len() > before
            && let Some(k) = ink.last()
            && let (Some(&p), Some(&q)) = (k.points.first(), k.points.last())
        {
            let (p, q) = (Self::on_sheet(p), Self::on_sheet(q));
            Ok(format!(
                "You draw a line on the sheet from {:.0},{:.0} to {:.0},{:.0}.",
                p.0, p.1, q.0, q.1
            ))
        } else {
            Err("You move the pen over the sheet, but it leaves no line.".into())
        }
    }

    /// Brings hand `h`, and whatever it holds, to a place on the body:
    /// the other wrist, the chest, the face, a shoulder, a hip.
    pub fn bring(&mut self, h: usize, place: &str) -> Result<String, String> {
        let what = match self.play.game.sim.holding(h) {
            Some(p) => format!("the {} in your {} hand", self.name(p), side(h)),
            None => format!("your empty {} hand", side(h)),
        };
        let s = if h == LEFT { -1.0 } else { 1.0 };
        let b = self.body();
        let wrist = |of: usize| {
            if of == LEFT {
                "left-wrist"
            } else {
                "right-wrist"
            }
        };
        if place == wrist(h) {
            return Err("A hand cannot reach its own wrist.".into());
        }
        let before = self.felt.len();
        if place == wrist(1 - h) {
            // The other forearm up across the body, the back of its
            // wrist uppermost; then this hand down onto it.
            let other = 1 - h;
            let arm = b.then(Pose::new(Vec3::new(-0.2 * s, 1.15, -0.3), Quat::IDENTITY));
            self.glide(other, arm, 0.3);
            self.run(0.3);
            let onto = self.grabbing(arm.apply(level::WRIST) + Vec3::Y * 0.03);
            self.glide(h, onto, 0.5);
            self.run(0.4);
            self.rest(h, 0.3);
            self.rest(other, 0.3);
        } else {
            let at = match place {
                "chest" => Vec3::new(0.0, 1.25, -0.2),
                "face" => Vec3::new(0.0, EYE - 0.05, -0.18),
                "mouth" => Vec3::new(0.0, EYE - 0.1, -0.12),
                "shoulder" => Vec3::new(0.15 * s, EYE - 0.1, 0.15),
                "hip" => Vec3::new(0.2 * s, 0.95, -0.1),
                _ => {
                    return Err(format!(
                        "\"{place}\" is not a place on you that a hand can go to. Say \
                         left-wrist, right-wrist, chest, face, mouth, shoulder or hip."
                    ));
                }
            };
            self.glide(h, self.grabbing(b.apply(at)), 0.5);
            self.run(0.4);
            self.rest(h, 0.3);
        }
        let place = place.replace('-', " ");
        Ok(if self.felt.len() > before {
            format!("You bring {what} to your {place}.")
        } else {
            format!("You bring {what} to your {place}. Nothing comes of it.")
        })
    }

    /// Where a teleport arc thrown toward `to` could come down nearest
    /// it: the hand to throw it with, and the landing.
    fn arc_to(&self, h: usize, to: Vec3, off: f32, sides: usize) -> Option<(Pose, Vec3)> {
        let from = self.body().apply(Vec3::new(REST[h].x, 1.2, -0.35));
        let ahead = Vec3::new(to.x - from.x, 0.0, to.z - from.z).normalize_or(Vec3::NEG_Z);
        let near = Vec3::new(to.x, 0.0, to.z) - ahead * off;
        let mut best: Option<(Pose, Vec3, f32)> = None;
        // Straight at it first, then to either side (round a bench).
        let sides = (0..sides).map(|k| {
            let k = k as f32;
            7.5 * (k * 0.5).ceil() * if k as i32 % 2 == 0 { 1.0 } else { -1.0 }
        });
        for side in sides {
            let side: f32 = side;
            let flat = Quat::from_rotation_y(side.to_radians()) * ahead;
            for k in 0..44 {
                let pitch = (-62.0 + 2.5 * k as f32).to_radians();
                let dir = flat * pitch.cos() + Vec3::Y * pitch.sin();
                let hand = Pose::new(from, toward(dir));
                // The arc leaves the hand the way its fingers point.
                let arc = self.play.game.sim.teleport_arc_seen(
                    self.eye().position,
                    hand.apply(Vec3::new(0.0, 0.0, -0.08)),
                    dir,
                );
                // Where the arc shows blue: ground to stand on, and not
                // somewhere the game will not have it (a shut door).
                let Some(l) = arc
                    .landing
                    .filter(|l| l.ok() && self.play.game.may_land(l.at))
                else {
                    continue;
                };
                // Arm's length from it on this side, not on top of it.
                let d = (l.at - near).length();
                if best.is_none_or(|(_, _, b)| d < b - 0.05) {
                    best = Some((hand, l.at, d));
                }
            }
        }
        best.map(|(hand, at, _)| (hand, at))
    }

    /// Teleports toward `to`, a hop at a time, as far as the arc allows.
    pub fn go(&mut self, to: Vec3) -> Result<String, String> {
        self.go_to(to, STAND_OFF, 24)
    }

    /// Teleports toward `to` to stand `off` from it, throwing the arc no
    /// further to either side than `sides` tries of 7.5 degrees (few: a
    /// step taken blind does not go looking for a door).
    pub fn go_to(&mut self, to: Vec3, off: f32, sides: usize) -> Result<String, String> {
        if !self.play.game.may_teleport() {
            self.counts.refused += 1;
            return Err(
                "You push the thumbstick forward, but no arc comes from your hand: there is \
                 no going anywhere just now."
                    .into(),
            );
        }
        // The arc is thrown from the right hand's stick, unless that hand
        // carries something held level (a tray) and the left is free.
        let sim = &self.play.game.sim;
        let h = match (sim.holding(LEFT), sim.holding(RIGHT)) {
            (None, Some(p)) if p == self.play.game.props.tray => LEFT,
            _ => RIGHT,
        };
        let feet = |b: &Body| {
            let p = b.eye().position;
            Vec3::new(p.x, 0.0, p.z)
        };
        let flat = |v: Vec3| Vec3::new(v.x, 0.0, v.z);
        let start = feet(self);
        let mut hops = 0;
        for _ in 0..8 {
            let here = feet(self);
            let left = flat(to - here).length();
            if left < off + 0.3 {
                break;
            }
            self.look_at(Vec3::new(to.x, self.eye().position.y - 0.3, to.z));
            let Some((hand, land)) = self.arc_to(h, to, off, sides) else {
                self.counts.hops_refused += 1;
                break;
            };
            // No nearer: this is as far as the ground goes.
            if flat(to - land).length() > left - 0.3 {
                break;
            }
            self.glide(h, hand, 0.2);
            self.sticks[h] = Vec2::Y;
            self.run(0.2);
            // The stick turns the landing: come down facing it.
            let throw = hand.rotation * Vec3::NEG_Z;
            let facing_it = flat(to - land);
            if facing_it.length() > 0.3 {
                let a = facing_it.x.atan2(-facing_it.z) - throw.x.atan2(-throw.z);
                self.sticks[h] = Vec2::new(a.sin(), a.cos());
            }
            self.run(0.15);
            self.sticks[h] = Vec2::ZERO;
            self.run(0.3);
            self.rest(h, 0.15);
            if flat(feet(self) - here).length() < 0.2 {
                self.counts.hops_refused += 1;
                break;
            }
            hops += 1;
            self.counts.hops += 1;
            // Into Deck 7 by the arc: the program starts round whoever
            // lands there and they are in its range, a kilometre from
            // where they aimed. Nothing more to hop toward.
            let now = feet(self);
            if level::in_program(now) != level::in_program(here) {
                self.look_to(self.turn, 0.0);
                return Ok(format!(
                    "You teleport {:.1} m in {hops} hop(s), and the place is another place.",
                    flat(land - start).length()
                ));
            }
        }
        // Eyes up on arriving: at the thing, not at the ground under it;
        // standing on the place itself, level, the way they came.
        let eye = self.eye().position;
        let here = feet(self);
        let left = flat(to - here).length();
        if off > 0.0 || left > 0.8 {
            self.look_at(Vec3::new(to.x, to.y.max(eye.y - 0.45), to.z));
        } else {
            let on = flat(here - start);
            if on.length() > 0.3 {
                self.look_at(eye + on);
            }
        }
        let moved = flat(here - start).length();
        if hops == 0 && left >= off + 0.3 {
            self.counts.refused += 1;
            return Err(format!(
                "The arc finds nowhere to land that way: you stay where you are, {left:.1} m \
                 from it."
            ));
        }
        Ok(if left < 1.6 {
            format!("You teleport {moved:.1} m in {hops} hop(s) and arrive.")
        } else {
            format!(
                "You teleport {moved:.1} m in {hops} hop(s). You cannot land any nearer: it is \
                 still {left:.1} m away."
            )
        })
    }

    /// Reaches hand `h` to the thing called `name` and closes on it.
    pub fn grab(&mut self, h: usize, name: &str) -> Result<String, String> {
        if name == "rope-end" {
            return self.haul(1);
        }
        let t = self.find(name)?;
        if t.prop.is_none() && (t.name.starts_with("hold-") || t.name.ends_with("-edge")) {
            return self.grip_on(h, &t.name, t.at);
        }
        if t.prop.is_none() && t.name == "pennant" {
            return self.touch_pole(h, t.at);
        }
        let Some(p) = t.prop else {
            return Err(format!("The {name} is not a thing a hand can pick up."));
        };
        if self.play.game.props.food(p).is_some() {
            return self.scoop(h, name, t.at);
        }
        if let Some(q) = self.play.game.sim.holding(h) {
            return Err(format!(
                "Your {} hand already holds the {}.",
                side(h),
                self.name(q)
            ));
        }
        // Knees bent for a thing on the floor, as anyone would.
        self.crouch = (0.9 - t.at.y).clamp(0.0, 0.75);
        self.look_at(t.at);
        let far = self.lean_for(h, t.at);
        if far > REACH {
            self.lean_to(Vec3::ZERO, 0.2);
            self.crouch = 0.0;
            self.counts.refused += 1;
            return Err(format!(
                "The {name} is {far:.1} m from your shoulder: out of arm's reach."
            ));
        }
        self.grip[h] = 0.0;
        // Down onto it from above, so the hand knocks nothing over.
        self.glide(h, self.grabbing(t.at + Vec3::Y * 0.3), 0.35);
        self.glide(h, self.grabbing(t.at + Vec3::Y * 0.12), 0.2);
        self.glide(h, self.grabbing(t.at + Vec3::Y * 0.03), 0.25);
        self.grip[h] = 1.0;
        self.run(0.2);
        // Something else in the way (a bit of salad over the tofu): the
        // hand has that instead, as a real one would.
        if let Some(q) = self.play.game.sim.holding(h).filter(|&q| q != p) {
            self.crouch = 0.0;
            self.rest(h, 0.35);
            self.lean_to(Vec3::ZERO, 0.2);
            return Ok(format!(
                "You reach for the {name}, and come up with the {} instead.",
                self.name(q)
            ));
        }
        let got = self.play.game.sim.holding(h) == Some(p);
        if got && self.play.game.sim.is_sticky(p) {
            // It stays in the hand on its own.
            self.grip[h] = 0.0;
        }
        if !got {
            self.grip[h] = 0.0;
        }
        self.crouch = 0.0;
        self.rest(h, 0.35);
        self.lean_to(Vec3::ZERO, 0.2);
        if self.play.game.sim.holding(h) == Some(p) {
            Ok(format!("You pick up the {name} in your {} hand.", side(h)))
        } else if got {
            Err(format!(
                "You close your hand on the {name} and pull, but it will not come with you."
            ))
        } else {
            Err(format!(
                "Your hand closes on nothing: the {name} stays put."
            ))
        }
    }

    /// Closes hand `h` on a hold or an edge of the rock, at `at`.
    fn grip_on(&mut self, h: usize, name: &str, at: Vec3) -> Result<String, String> {
        if let Some(q) = self.play.game.sim.holding(h) {
            return Err(format!(
                "Your {} hand already holds the {}.",
                side(h),
                self.name(q)
            ));
        }
        self.look_at(at);
        let far = (at - self.shoulder(h)).length();
        if far > REACH - 0.1 {
            self.counts.refused += 1;
            let up = at.y - self.shoulder(h).y;
            return Err(format!(
                "The {name} is {far:.1} m from your shoulder ({up:.1} m above it): out of reach of your arm, which is about {:.1} m long.",
                REACH - 0.1
            ));
        }
        self.grip[h] = 0.0;
        self.run(0.08);
        // In from in front of the rock, the palm onto it.
        self.glide(h, self.grabbing(at + Vec3::new(0.0, 0.0, 0.22)), 0.3);
        self.glide(h, self.grabbing(at + Vec3::new(0.0, 0.0, 0.04)), 0.2);
        self.grip[h] = 1.0;
        self.run(0.15);
        if self.play.game.climb().holds(h) {
            Ok(format!(
                "You close your {} hand on the {name}. It is solid: it would take your weight.",
                side(h)
            ))
        } else {
            self.grip[h] = 0.0;
            self.rest(h, 0.3);
            Err(format!(
                "Your hand closes on nothing: it slips off the {name}."
            ))
        }
    }

    /// Puts hand `h` on the pennant's pole, at `at`.
    fn touch_pole(&mut self, h: usize, at: Vec3) -> Result<String, String> {
        self.look_at(at);
        let far = (at - self.shoulder(h)).length();
        if far > REACH {
            self.counts.refused += 1;
            return Err(format!(
                "The pennant's pole is {far:.1} m from your shoulder: out of arm's reach."
            ));
        }
        let back = (self.shoulder(h) - at) * Vec3::new(1.0, 0.0, 1.0);
        let back = back.normalize_or(Vec3::Z);
        self.glide(h, self.grabbing(at + back * 0.2), 0.3);
        self.glide(h, self.grabbing(at + back * 0.02), 0.25);
        self.grip[h] = 1.0;
        self.run(0.3);
        self.grip[h] = 0.0;
        self.rest(h, 0.3);
        Ok(format!(
            "You put your {} hand on the pennant's pole and close it.",
            side(h)
        ))
    }

    /// Pulls the hand that holds on down to the hip: the body goes up.
    pub fn heave(&mut self, h: usize) -> Result<String, String> {
        if !self.play.game.climb().holds(h) {
            return Err(format!(
                "Your {} hand is not holding on to anything.",
                side(h)
            ));
        }
        // One hand at a time: the other comes off the rock.
        let other = 1 - h;
        let freed = self.play.game.climb().holds(other);
        if freed {
            self.grip[other] = 0.0;
            self.run(0.1);
            self.rest(other, 0.2);
        }
        let was = self.eye().position.y;
        let from = self.hands[h].position;
        let to = Vec3::new(from.x, 0.82, from.z.max(-0.3));
        let frames = ((from - to).length() / 0.9 / FRAME).round().max(8.0) as usize;
        for k in 1..=frames {
            self.hands[h].position = from.lerp(to, k as f32 / frames as f32);
            self.step();
        }
        self.run(0.1);
        let rose = self.eye().position.y - was;
        let feet = self.play.game.climb().feet().unwrap_or(0.0);
        let first = if freed {
            format!(
                "You open your {} hand and take it off the rock. ",
                side(other)
            )
        } else {
            String::new()
        };
        Ok(format!(
            "{first}You pull your {} hand down to your hip, and your whole body goes up the rock with it: {rose:.1} m. Your feet hang about {feet:.1} m up.",
            side(h)
        ))
    }

    /// Opens both hands (what sticks to a hand stays in it) and waits out
    /// whatever follows.
    pub fn let_go(&mut self) -> Result<String, String> {
        let held = [LEFT, RIGHT]
            .into_iter()
            .any(|h| self.play.game.climb().holds(h));
        self.grip = [0.0; 2];
        self.run(0.15);
        for _ in 0..40 {
            if !self.play.game.climb().off_the_ground() {
                break;
            }
            self.run(0.1);
        }
        for h in [LEFT, RIGHT] {
            if self.play.game.sim.holding(h).is_none() {
                self.rest(h, 0.2);
            }
        }
        if held {
            Ok("You open both hands.".into())
        } else {
            Err("Neither hand was holding on to anything.".into())
        }
    }

    /// Points what hand `h` holds at a thing and squeezes its trigger
    /// once; then waits for what comes of it.
    pub fn fire(&mut self, h: usize, name: &str) -> Result<String, String> {
        let t = self.find(name)?;
        let g = &self.play.game;
        let Some(gun) = g.sim.holding(h).filter(|&p| p == g.props.gun) else {
            return Err(format!(
                "Your {} hand holds nothing with a trigger to point.",
                side(h)
            ));
        };
        self.look_at(t.at);
        let from = self.shoulder(h) + self.body().rotation * Vec3::new(0.0, 0.05, -0.4);
        let d = (t.at - from).normalize();
        let r = facing(d.x.atan2(-d.z)) * Quat::from_rotation_x(d.y.asin());
        let grip = Model::Harpoon.grip(h).expect("a grip");
        self.glide(h, Pose::new(from, r).then(grip.inverse()), 0.5);
        self.run(0.3);
        // As a player does: the line of light shows where it would go;
        // bring it onto the thing.
        let sway = self.skill.to_radians() * 0.35 * self.noise();
        for _ in 0..4 {
            let p = self.play.game.sim.prop_pose(gun);
            let mouth = p.apply(vp_sim::model::HARPOON_MUZZLE);
            let secs = (t.at - mouth).length() / 40.0;
            let want = (t.at + Vec3::Y * 4.9 * secs * secs - mouth).normalize();
            let turn = Quat::from_rotation_arc(p.rotation * Vec3::NEG_Z, want);
            let c = self.hand(h);
            self.set_hand(h, Pose::new(c.position, turn * c.rotation));
            self.run(0.3);
        }
        if sway.abs() > 1e-4 {
            let c = self.hand(h);
            self.set_hand(
                h,
                Pose::new(c.position, Quat::from_rotation_y(sway) * c.rotation),
            );
            self.run(0.2);
        }
        let shown = match self.play.game.sim.hook_aim(h) {
            Some(a) if a.anchor.is_some() => "The gun's line of light runs to it and shows green.",
            Some(_) => "The gun's line of light runs out toward it and shows red.",
            None => "",
        };
        self.trigger[h] = 1.0;
        self.run(0.12);
        self.trigger[h] = 0.0;
        for _ in 0..80 {
            self.run(0.1);
            if self.play.game.sim.hook().is_none() && !self.play.game.climb().pulled() {
                break;
            }
        }
        self.rest(h, 0.3);
        Ok(format!(
            "You point the line gun at the {name}. {shown} You squeeze the trigger: the hook shoots out on its line."
        ))
    }

    /// Lets go of what hand `h` holds.
    pub fn drop(&mut self, h: usize) -> Result<String, String> {
        if self.play.game.climb().holds(h) {
            self.grip[h] = 0.0;
            self.run(0.3);
            if self.play.game.sim.holding(h).is_none() && !self.play.game.climb().off_the_ground() {
                self.rest(h, 0.2);
            }
            return Ok(format!("You open your {} hand.", side(h)));
        }
        if self.play.game.sim.holding(h).is_none() && !self.play.game.handful(h).is_empty() {
            let what = self.handful_of(h);
            self.grip[h] = 0.0;
            self.run(0.4);
            return Ok(format!("You open your hand; the {what} falls out of it."));
        }
        let Some(p) = self.play.game.sim.holding(h) else {
            self.grip[h] = 0.0;
            self.run(0.1);
            return Err(format!("Your {} hand is empty.", side(h)));
        };
        let name = self.name(p);
        if self.play.game.sim.is_sticky(p) {
            // Squeeze and hold.
            self.grip[h] = 1.0;
            self.run(1.3);
        }
        self.grip[h] = 0.0;
        self.run(0.4);
        if self.play.game.sim.holding(h).is_none() {
            Ok(format!("You let go of the {name}."))
        } else {
            Err(format!("The {name} stays in your hand."))
        }
    }

    /// The gravity glove: points hand `h` at the thing, closes, flicks.
    pub fn call(&mut self, h: usize, name: &str) -> Result<String, String> {
        let t = self.find(name)?;
        if self.play.game.sim.holding(h).is_some() {
            return Err(format!("Your {} hand is full.", side(h)));
        }
        self.look_at(t.at);
        let chest = self.body().apply(Vec3::new(REST[h].x, 1.25, -0.35));
        let aim = Quat::from_rotation_arc(Vec3::NEG_Z, (t.at - chest).normalize());
        let pointing = Pose::new(chest, aim);
        self.grip[h] = 0.0;
        self.glide(h, pointing, 0.3);
        self.run(0.9);
        let aimed = self.play.game.sim.aim(h);
        self.grip[h] = 1.0;
        self.run(0.1);
        let flicked = Pose::new(chest, aim * Quat::from_rotation_x(45f32.to_radians()));
        self.glide(h, flicked, 4.0 * FRAME);
        self.run(1.8);
        let got = self.play.game.sim.holding(h);
        if let Some(p) = got
            && self.play.game.sim.is_sticky(p)
        {
            self.grip[h] = 0.0;
        }
        if got.is_none() {
            self.grip[h] = 0.0;
        }
        self.rest(h, 0.3);
        match (got, aimed) {
            (Some(p), _) => Ok(format!(
                "It flies to you: the {} is in your {} hand.",
                self.name(p),
                side(h)
            )),
            (None, Some(p)) if Some(p) == t.prop => Err(format!(
                "The {name} jumped at your flick, but you did not catch it."
            )),
            _ => {
                self.counts.refused += 1;
                Err(format!(
                    "No beam finds the {name}: your glove does nothing to it."
                ))
            }
        }
    }

    /// The hand that holds the bow, and the other.
    fn bow_hands(&self) -> Option<(usize, usize)> {
        let g = &self.play.game;
        [LEFT, RIGHT]
            .into_iter()
            .find(|&h| g.sim.holding(h) == Some(g.props.bow))
            .map(|h| (h, 1 - h))
    }

    /// Reaches over the shoulder for an arrow (`rope`: with the bow
    /// hand's lower button held).
    pub fn arrow(&mut self, rope: bool) -> Result<String, String> {
        let (bow, draw) = self.bow_hands().unwrap_or((LEFT, RIGHT));
        if let Some(p) = self.play.game.sim.holding(draw) {
            return Err(format!(
                "Your {} hand already holds the {}.",
                side(draw),
                self.name(p)
            ));
        }
        let x = if draw == RIGHT { 0.15 } else { -0.15 };
        let over =
            self.grabbing(self.eye().position + self.body().rotation * Vec3::new(x, -0.1, 0.15));
        self.grip[draw] = 0.0;
        self.glide(draw, over, 0.3);
        let b = if bow == LEFT { button::X } else { button::A };
        if rope {
            self.buttons |= b;
        }
        self.grip[draw] = 1.0;
        self.run(0.12);
        self.buttons &= !b;
        let got = self.play.game.sim.holding(draw);
        if got.is_none() {
            self.grip[draw] = 0.0;
        }
        self.rest(draw, 0.3);
        match got {
            Some(p) => Ok(format!(
                "You reach over your shoulder and come back with {} {}.",
                if self.name(p) == "arrow" { "an" } else { "a" },
                self.name(p)
            )),
            None => {
                self.counts.refused += 1;
                Err("You reach over your shoulder and close your hand on nothing.".into())
            }
        }
    }

    /// Nocks the arrow in the draw hand, draws it full, and looses it at
    /// `at` (as well as this body shoots).
    pub fn shoot(&mut self, at: Vec3) -> Result<String, String> {
        self.shoot_moving(at, None)
    }

    /// Shoots at a thing at `at`, or at prop `prop` if it is one: aimed
    /// where it will be when the arrow gets there, as anyone leads a bird
    /// (its way and speed as they are once the head has turned to it).
    pub fn shoot_moving(&mut self, at: Vec3, prop: Option<usize>) -> Result<String, String> {
        // From the command to the loose, s: the glides below.
        const DRAWING: f32 = 0.4 + 0.1 + 0.3 + 0.25 + 0.45 + 0.25;
        let Some((bh, dh)) = self.bow_hands() else {
            return Err("You have no bow in your hands.".into());
        };
        let g = &self.play.game;
        let bow = g.props.bow;
        let Some(arrow) = g.sim.holding(dh) else {
            return Err(format!(
                "You raise the bow, but there is no arrow in your {} hand.",
                side(dh)
            ));
        };
        let PropKind::Model(m) = g.sim.prop_kind(arrow) else {
            return Err(format!("The {} is not an arrow.", self.name(arrow)));
        };
        if m.grip(dh).is_none() || Model::Bow.grip(bh).is_none() {
            return Err("That does not go on a string.".into());
        }
        self.look_at(at);
        let (at, v) = match prop {
            Some(p) => {
                let sim = &self.play.game.sim;
                (sim.prop_pose(p).position, sim.prop_velocity(p))
            }
            None => (at, Vec3::ZERO),
        };
        let eye = self.eye().position - Vec3::Y * 0.1;
        let aimed = |d: Vec3| {
            let r = toward(d);
            Pose::new(eye + r * Vec3::new(0.0, 0.0, -0.55), r)
        };
        let (mut at, start) = (at + v * DRAWING, at);
        let launch = aimed((at - eye).normalize()).position;
        let mut flight = (at - launch).length() / model::ARROW_SPEED;
        for _ in 0..3 {
            at = start + v * (DRAWING + flight);
            flight = (at - launch).length() / model::ARROW_SPEED;
        }
        let dir = (at + Vec3::Y * 0.5 * 9.81 * flight * flight - launch).normalize();
        let off = self.skill.to_radians();
        let (dx, dy) = (self.noise() * off, self.noise() * off);
        let dir = toward(dir) * Quat::from_rotation_y(dx) * Quat::from_rotation_x(dy) * Vec3::NEG_Z;
        let holding =
            |m: Model, h: usize, pose: Pose| pose.then(m.grip(h).expect("checked").inverse());
        self.glide(bh, holding(Model::Bow, bh, aimed(dir)), 0.4);
        self.run(0.1);
        let bp = self.play.game.sim.prop_pose(bow);
        let on = |back: f32| holding(m, dh, bp.then(model::nocked(back)));
        self.glide(dh, on(0.15), 0.3);
        self.glide(dh, on(0.0), 0.25);
        if !self
            .play
            .game
            .sim
            .nocked_on(bow)
            .is_some_and(|(a, _, _)| a == arrow)
        {
            self.rest(dh, 0.3);
            self.rest(bh, 0.3);
            return Err("The arrow would not sit on the string.".into());
        }
        self.glide(dh, on(model::DRAW_MAX), 0.45);
        // At full draw, on the mark as it is now: both hands swing
        // together, the string held back.
        if let Some(p) = prop {
            // The draw hand where it is on the bow, held so as it swings.
            let on_bow = self
                .hand(bh)
                .then(Model::Bow.grip(bh).expect("checked"))
                .inverse()
                .then(self.hand(dh));
            for k in 1..=18 {
                let sim = &self.play.game.sim;
                let (now, v) = (sim.prop_pose(p).position, sim.prop_velocity(p));
                let left = (18 - k) as f32 * FRAME;
                let mut to = now;
                for _ in 0..3 {
                    to = now + v * (left + flight);
                    flight = (to - launch).length() / model::ARROW_SPEED;
                }
                let d = (to + Vec3::Y * 0.5 * 9.81 * flight * flight - launch).normalize();
                let d =
                    toward(d) * Quat::from_rotation_y(dx) * Quat::from_rotation_x(dy) * Vec3::NEG_Z;
                let bow_at = holding(Model::Bow, bh, aimed(d));
                self.set_hand(bh, bow_at);
                let moved = bow_at.then(Model::Bow.grip(bh).expect("checked"));
                self.set_hand(dh, moved.then(on_bow));
                self.step();
            }
        } else {
            self.run(0.25);
        }
        self.grip[dh] = 0.0;
        self.counts.arrows += 1;
        let before = self.felt.len();
        // Where the arrow went: its nearest pass by the mark, as an agent
        // at the bow would see it from behind (a player sees the arrow).
        let eye = self.eye().position;
        let mark = |b: &Body| match prop {
            Some(p) => b.play.game.sim.prop_pose(p).position,
            None => start,
        };
        let mut nearest: Option<(f32, Vec3, Vec3)> = None;
        for _ in 0..((0.2 + flight.min(2.0)) / FRAME).round().max(1.0) as usize {
            self.step();
            let (a, m) = (self.play.game.sim.prop_pose(arrow).position, mark(self));
            let d = (a - m).length();
            if nearest.is_none_or(|(n, _, _)| d < n) {
                nearest = Some((d, a, m));
            }
        }
        self.rest(dh, 0.25);
        self.rest(bh, 0.3);
        let felt = &self.felt[before..];
        let landed = felt
            .iter()
            .any(|f| f.starts_with("Your arrow") || f.starts_with("The rope arrow"));
        let scored = felt.iter().any(|f| {
            f.starts_with("A balloon pops")
                || f.contains("bursts into")
                || f.starts_with("CLANG")
                || f.starts_with("The rope arrow bites")
                || prop.is_some_and(|p| *f == format!("Your arrow hits the {}.", self.name(p)))
        });
        let mut said = if landed {
            "You draw and loose.".to_string()
        } else {
            "You draw and loose. The arrow flies off; you do not see it land.".to_string()
        };
        if !scored && let Some((d, a, m)) = nearest {
            said.push(' ');
            let what = prop.map_or_else(
                || "the mark".to_string(),
                |p| format!("the {}", self.name(p)),
            );
            said.push_str(&miss_words(eye, a, m, d, &what));
        }
        Ok(said)
    }

    /// Swings the arms `hs` out to the side and back across, twice over two
    /// seconds, and back to rest: what anyone does with new arms.
    /// The belt as a player at it sees it: the rocks coming, nearest
    /// first, and the board.
    fn belt_report(&self) -> String {
        use hd_sim::mine::{self, Where};
        let g = &self.play.game;
        let m = g.mine();
        let way = mine::belt_way();
        let me = (self.eye().position - mine::on_belt(0.0, 0.0, 0.0)).dot(way);
        let mut s = String::new();
        let left = m.shift.map(|t| (mine::SHIFT - t).max(0.0));
        s += &format!(
            "THE BOARD over the belt: sorted {} (ore {}, slag {}), wrong bin {}, missed {}; pace {:.1}; {}. \
             The bins: the yellow one on your right says ORE, the grey one on your left says SLAG.\n",
            m.tally.sorted(),
            m.tally.ore,
            m.tally.slag,
            m.tally.wrong,
            m.tally.lost,
            m.pace,
            match left {
                Some(t) if t > 0.0 => format!("{t:.0} s left in the shift"),
                Some(_) => "no more rocks coming".into(),
                None if m.done() => "the shift is over".into(),
                None => "the belt has not started".into(),
            }
        );
        let mut rocks: Vec<_> = m
            .rocks
            .iter()
            .filter(|r| matches!(r.place, Where::Belt | Where::Falling(_)))
            .map(|r| ((r.at - mine::on_belt(0.0, 0.0, 0.0)).dot(way) - me, r))
            .filter(|(rel, _)| *rel < 1.5)
            .collect();
        rocks.sort_by(|a, b| a.0.abs().total_cmp(&b.0.abs()));
        if rocks.is_empty() {
            s += "THE BELT, waist high in front of you, running from your left to your right: \
                  no rocks on it near you.\n";
            return s;
        }
        s += "THE BELT, waist high in front of you, running from your left to your right. \
              Rocks on it, nearest first:\n";
        for (rel, r) in rocks.into_iter().take(6) {
            let kind = if r.ore { "shiny" } else { "dull" };
            let size = r.radius * 200.0;
            let place = if matches!(r.place, Where::Falling(_)) {
                "falling".to_string()
            } else if rel < -0.08 {
                format!(
                    "{:.2} m to your left, coming (in front of you in {:.1} s)",
                    -rel,
                    -rel / mine::BELT_SPEED
                )
            } else if rel > 0.08 {
                format!("{rel:.2} m to your right, going away")
            } else {
                "right in front of you".into()
            };
            s += &format!("  rock-{}: {kind}, {size:.0} cm across, {place}\n", r.id);
        }
        s
    }

    /// What a belt event felt like.
    fn mine_felt(&self, e: hd_sim::mine::MineEvent) -> Option<String> {
        use hd_sim::mine::MineEvent as M;
        let g = &self.play.game;
        let kind = |ore: bool| if ore { "shiny" } else { "dull" };
        Some(match e {
            M::Fired { hand } => format!(
                "You squeeze the {} trigger: the suckers along your {} tentacle pucker and pull.",
                side(hand),
                side(hand)
            ),
            M::Bit { hand, id, ore } => format!(
                "The suckers of your {} tentacle clamp onto rock-{id}, a {} one; you feel its weight drag the tentacle down.",
                side(hand),
                kind(ore)
            ),
            M::Whiffed { hand } => {
                // For testers: how far the nearest rock was from the
                // suckers when they gave up.
                let t = g.tentacles()[hand].as_ref()?;
                let near = g
                    .mine()
                    .rocks
                    .iter()
                    .filter(|r| {
                        matches!(
                            r.place,
                            hd_sim::mine::Where::Belt | hd_sim::mine::Where::Falling(_)
                        )
                    })
                    .map(|r| {
                        let gap = (hd_sim::tentacle::SUCKERS_FROM - 1..hd_sim::tentacle::BEADS)
                            .map(|i| {
                                t.at[i].distance(r.at) - r.radius - hd_sim::tentacle::radius(i)
                            })
                            .fold(f32::MAX, f32::min);
                        (r.id, gap)
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                let tail = match near {
                    Some((id, gap)) => format!(
                        " (as they gave up, the nearest rock, rock-{id}, was {:.2} m from the suckers)",
                        gap.max(0.0)
                    ),
                    None => String::new(),
                };
                format!(
                    "The suckers of your {} tentacle let go again: they closed on nothing{tail}.",
                    side(hand)
                )
            }
            M::LetGo { hand, id } => format!(
                "You ease off the {} trigger and rock-{id} comes away from the suckers.",
                side(hand)
            ),
            M::Binned { id, ore, bin, right, .. } => {
                let k = if bin == 0 { "left" } else { "right" };
                let how = if right { "the right bin for it" } else { "the wrong bin: a buzzer sounds" };
                format!("Rock-{id}, a {} one, drops into the {k} bin with a thud: {how}.", kind(ore))
            }
            M::Lost { id, ore, .. } => {
                format!("Rock-{id}, a {} one, is gone: off the end of the belt or onto the floor.", kind(ore))
            }
            M::Quickened => "The belt's motor whines up a note: it runs faster now, and the rocks come thicker.".into(),
            M::Started => "With a clunk and a whirr, the belt in front of you starts to run, from your left to your right.".into(),
            M::Ended => "The belt runs empty, and stops.".into(),
        })
    }

    /// Squeezes or eases off hand `h`'s trigger.
    pub fn squeeze(&mut self, h: usize, on: bool) -> Result<String, String> {
        self.trigger[h] = if on { 1.0 } else { 0.0 };
        self.run(0.1);
        Ok(format!(
            "You {} the {} trigger.",
            if on { "squeeze" } else { "ease off" },
            side(h)
        ))
    }

    /// Brings tentacle `h` down onto a rock on the belt, as it passes in
    /// front: lifts the arm over where the rock will be, then lowers it so
    /// the tentacle lies across it, squeezing the trigger `after` seconds
    /// from the start of the downswing (the suckers bite for a moment
    /// only: too soon and they close on nothing).
    pub fn slap(&mut self, h: usize, name: &str, after: f32) -> Result<String, String> {
        use hd_sim::mine;
        if self.play.game.tentacles()[h].is_none() {
            return Err(format!("Your {} arm is no tentacle.", side(h)));
        }
        let id: u32 = name
            .strip_prefix("rock-")
            .and_then(|n| n.parse().ok())
            .ok_or_else(|| format!("\"{name}\" is not a rock: say rock-<number>."))?;
        let rock = |b: &Body| {
            b.play
                .game
                .mine()
                .rocks
                .iter()
                .find(|r| r.id == id)
                .copied()
        };
        let r = rock(self).ok_or_else(|| format!("There is no rock-{id} on the belt."))?;
        if r.place != mine::Where::Belt {
            return Err(format!("Rock-{id} is not on the belt."));
        }
        const DOWN: f32 = 0.5;
        const UP: f32 = 0.3;
        // Where it will be when the tentacle comes down on it.
        let at = r.at + mine::belt_way() * mine::BELT_SPEED * (UP + DOWN);
        let b = self.body();
        let ahead = b.rotation * Vec3::NEG_Z;
        // The hand over the near side of it, the wrist bent so the
        // tentacle hangs out and down onto it.
        let pitch = Quat::from_rotation_x(-0.9);
        let over = |lift: f32| {
            let wrist = at - ahead * 0.22 + Vec3::Y * (0.42 + lift);
            let rot = b.rotation * pitch;
            Pose::new(wrist - rot * hd_sim::tentacle::WRIST_IN_HAND, rot)
        };
        self.trigger[h] = 0.0;
        self.glide(h, over(0.25), UP);
        let frames = (DOWN / FRAME).round() as usize;
        let from = self.hand(h);
        let mut fired = false;
        for k in 1..=frames + 18 {
            let u = (k as f32 / frames as f32).min(1.0);
            self.set_hand(h, from.lerp(over(0.0), u));
            if !fired && k as f32 * FRAME >= after {
                self.trigger[h] = 1.0;
                fired = true;
            }
            self.step();
        }
        if !fired {
            self.trigger[h] = 1.0;
            self.run(0.4);
        }
        let held = self.play.game.mine().held(h).map(|r| r.id);
        // Lift it clear, the trigger still held.
        self.glide(h, over(0.3), 0.3);
        Ok(match held {
            Some(got) if got == id => format!(
                "You bring your {} tentacle down across rock-{id} and squeeze: it comes up stuck to the suckers. You are still squeezing.",
                side(h)
            ),
            Some(got) => format!(
                "You bring your {} tentacle down by rock-{id}; the suckers took rock-{got} instead. You are still squeezing.",
                side(h)
            ),
            None => format!(
                "You bring your {} tentacle down by rock-{id} and squeeze {after:.2} s into the swing; nothing sticks. You are still squeezing (ease off to fire again).",
                side(h)
            ),
        })
    }

    /// Carries what tentacle `h` holds over bin `k` and lets go.
    pub fn bin(&mut self, h: usize, k: usize) -> Result<String, String> {
        use hd_sim::mine;
        let Some(r) = self.play.game.mine().held(h).copied() else {
            return Err(format!("Your {} tentacle holds nothing.", side(h)));
        };
        let target = mine::bin(k) + Vec3::Y * (mine::BIN_TOP + 0.15 + r.radius);
        let b = self.body();
        let rot = b.rotation * Quat::from_rotation_x(-0.6);
        // Move the arm so the rock hangs over the bin, and again as the
        // tentacle settles.
        let mut wrist = target + Vec3::Y * 0.4;
        for _ in 0..4 {
            self.glide(
                h,
                Pose::new(wrist - rot * hd_sim::tentacle::WRIST_IN_HAND, rot),
                0.35,
            );
            let Some(now) = self.play.game.mine().held(h).copied() else {
                break;
            };
            let off = target - now.at;
            wrist += Vec3::new(off.x, off.y * 0.5, off.z);
        }
        self.trigger[h] = 0.0;
        self.run(1.0);
        let place = self
            .play
            .game
            .mine()
            .rocks
            .iter()
            .find(|q| q.id == r.id)
            .map(|q| q.place);
        let name = ["left", "right"][k];
        Ok(match place {
            Some(mine::Where::Binned(b)) if b == k => {
                format!(
                    "You swing rock-{} over the {name} bin and let go: it drops in.",
                    r.id
                )
            }
            Some(mine::Where::Held { .. }) => format!("Rock-{} is still stuck to you.", r.id),
            _ => format!(
                "You swing rock-{} toward the {name} bin and let go, but it misses the bin.",
                r.id
            ),
        })
    }

    pub fn swing(&mut self, hs: &[usize]) -> Result<String, String> {
        const SECS: f32 = 2.0;
        let frames = (SECS / FRAME).round() as usize;
        for k in 0..frames {
            let t = k as f32 / frames as f32;
            let b = self.body();
            for &h in hs {
                let out = if h == LEFT { -1.0 } else { 1.0 };
                let a = (t * 2.0 * std::f32::consts::TAU).sin();
                let at = Vec3::new(out * (0.2 + 0.35 * a), 1.2 + 0.08 * a, -0.42);
                self.set_hand(h, b.then(Pose::new(at, Quat::IDENTITY)));
            }
            self.step();
        }
        for &h in hs {
            self.rest(h, 0.3);
        }
        let which = match hs {
            [h] => format!("your {} arm", side(*h)),
            _ => "both arms".into(),
        };
        Ok(format!("You swing {which} out and back across you, twice."))
    }

    /// Takes the loose end of the line in the free hand and pulls it
    /// back, `n` times.
    pub fn haul(&mut self, n: usize) -> Result<String, String> {
        let h = self.bow_hands().map_or(RIGHT, |(_, d)| d);
        if let Some(p) = self.play.game.sim.holding(h) {
            return Err(format!(
                "Your {} hand holds the {}: it cannot take the line.",
                side(h),
                self.name(p)
            ));
        }
        let mut pulled = 0;
        let mut length = 0.0;
        for _ in 0..n.max(1) {
            let ropes = self.play.game.sim.rope_views();
            let shoulder = self.shoulder(h);
            // The nearest loose end.
            let Some((tail, far, reel)) = ropes
                .iter()
                .filter_map(|r| {
                    let tail = r.tail?;
                    let far = r
                        .points
                        .iter()
                        .copied()
                        .max_by(|a, b| (*a - tail).length().total_cmp(&(*b - tail).length()))?;
                    Some((tail, far, r.reel))
                })
                .min_by(|a, b| {
                    (a.0 - shoulder)
                        .length()
                        .total_cmp(&(b.0 - shoulder).length())
                })
            else {
                break;
            };
            // The line is taken at its grip mark; where that hangs too low
            // to reach (a slack line sags), where it leaves the reel on the
            // belt, a hand's length out, as anyone would.
            let tail = match reel {
                Some(reel) if (tail - shoulder).length() > REACH => {
                    reel + (far - reel).normalize_or(Vec3::NEG_Z) * BELT_TAKE
                }
                _ => tail,
            };
            let reach = (tail - self.shoulder(h)).length();
            if reach > REACH {
                if pulled == 0 {
                    self.counts.refused += 1;
                    return Err(format!(
                        "The line's loose end is {reach:.1} m from your shoulder: out of reach."
                    ));
                }
                break;
            }
            let back = Vec3::new(tail.x - far.x, 0.0, tail.z - far.z).normalize_or(Vec3::Z);
            // Hand over hand: the hand that takes the line next closes on
            // it before the one that has it lets go, so it is never loose.
            // (A bow in that hand goes onto the back as it closes there.)
            let holder = [LEFT, RIGHT]
                .into_iter()
                .find(|&k| self.grip[k] > 0.5 && self.play.game.sim.holding(k).is_none());
            let h = match holder {
                Some(k) if pulled > 0 => 1 - k,
                _ => h,
            };
            let before = (far - tail).length();
            self.grip[h] = 0.0;
            // Out along the line from the hand that has it, or at its end.
            let take = if holder.is_some() && pulled > 0 {
                tail - back * 0.45
            } else {
                tail
            };
            self.glide(h, self.grabbing(take), 0.22);
            self.grip[h] = 1.0;
            self.run(0.06);
            if let Some(k) = holder.filter(|_| pulled > 0) {
                self.grip[k] = 0.0;
            }
            self.glide(h, self.grabbing(take + back * 0.55), 0.32);
            pulled += 1;
            self.counts.hauls += 1;
            length += before;
        }
        // Let go of the line.
        for k in [LEFT, RIGHT] {
            if self.play.game.sim.holding(k).is_none() {
                self.grip[k] = 0.0;
            }
        }
        self.run(0.4);
        self.rest(LEFT, 0.2);
        self.rest(h, 0.25);
        if pulled == 0 {
            self.counts.refused += 1;
            return Err("There is no line here to pull.".into());
        }
        let _ = length;
        let moved = self
            .play
            .game
            .sim
            .rope_views()
            .first()
            .map(|r| r.taut)
            .unwrap_or(false);
        Ok(format!(
            "You take the line and pull it back, hand over hand, {pulled} time(s). {}",
            if moved {
                "The line is taut: what it holds is coming."
            } else {
                "The line has slack in it yet."
            }
        ))
    }

    /// Whether a hand carries the tray.
    fn carrying_tray(&self) -> bool {
        let g = &self.play.game;
        [LEFT, RIGHT]
            .iter()
            .any(|&h| g.sim.holding(h) == Some(g.props.tray))
    }

    /// Walks over to the thing called `name` (on real feet, without
    /// turning: a sidestep along a counter), to arm's length of it, up to
    /// 3 m.
    pub fn step_to(&mut self, name: &str) -> Result<String, String> {
        let t = self.find(name)?;
        let eye = self.eye().position;
        let to = Vec3::new(t.at.x - eye.x, 0.0, t.at.z - eye.z);
        let far = to.length() - 0.55;
        if far <= 0.05 {
            return Ok(format!("You are at the {name} already."));
        }
        if far > 3.0 {
            self.counts.refused += 1;
            return Err(format!(
                "The {name} is {:.1} m away: too far to walk to in the room you have.",
                to.length()
            ));
        }
        let chest = eye - Vec3::Y * 0.5;
        let way = to.normalize();
        if self.play.blocked(chest, chest + way * far) {
            self.counts.refused += 1;
            return Err("A wall is in the way.".into());
        }
        let flat = self.play.rig.rotation.inverse() * way;
        // Gently, from a stand and to one, with a tray of food.
        let tray = self.carrying_tray();
        let speed = if tray { 0.5 } else { 0.8 };
        let frames = (far / speed / FRAME).round().max(1.0) as usize;
        let start = self.feet;
        for k in 1..=frames {
            let t = k as f32 / frames as f32;
            let t = if tray { t * t * (3.0 - 2.0 * t) } else { t };
            self.feet = start + flat * (far * t);
            self.step();
        }
        self.run(0.3);
        Ok(format!("You walk {far:.1} m over to the {name}."))
    }

    /// Walks `metres` (in the room, on real feet: no teleport) the way
    /// `dir` says from where the head faces: ahead, back, left or right.
    /// A wall stops it short.
    pub fn step_by(&mut self, dir: &str, metres: f32) -> Result<String, String> {
        let way = match dir {
            "ahead" | "forward" => Vec3::NEG_Z,
            "back" => Vec3::Z,
            "left" => Vec3::NEG_X,
            "right" => Vec3::X,
            _ => {
                return Err(format!(
                    "Step which way is \"{dir}\"? Say ahead, back, left or right."
                ));
            }
        };
        let metres = metres.clamp(0.1, 3.0);
        // In the room, flat: the way the head faces.
        let flat = facing(self.turn + self.look.0) * way;
        let eye = self.eye();
        let world = self.play.rig.rotation * flat;
        let chest = eye.position - Vec3::Y * 0.5;
        if self.play.blocked(chest, chest + world * (metres + 0.25)) {
            self.counts.refused += 1;
            return Err("A wall is in the way.".into());
        }
        let frames = (metres / 1.0 / FRAME).round().max(1.0) as usize;
        let before = self.felt.len();
        for _ in 0..frames {
            self.feet += flat * (metres / frames as f32);
            self.step();
        }
        self.run(0.3);
        Ok(if self.felt.len() > before {
            format!("You walk {metres:.1} m {dir}.")
        } else {
            format!("You walk {metres:.1} m {dir}. Nothing happens.")
        })
    }

    /// Opens or closes the menu.
    pub fn menu(&mut self) {
        self.menu = true;
        self.run(0.4);
    }

    /// Points the right hand's beam at line `n` (from 1) of the panel
    /// that is up, and pulls the trigger.
    pub fn pick(&mut self, n: usize) -> Result<String, String> {
        let Some(panel) = self.play.menu.as_ref() else {
            return Err("There is no panel in front of you to point at.".into());
        };
        if n == 0 || n > panel.rows.len() {
            return Err(format!("The panel has {} lines.", panel.rows.len()));
        }
        let text = panel.rows[n - 1].text.clone();
        let to = panel.row_point(n - 1);
        // Which panel, not only whether: a pick may put one panel in
        // place of another.
        let before = (self.play.menu.as_ref().map(|m| m.title), self.felt.len());
        let from = self.eye().position + self.eye().rotation * Vec3::new(0.22, -0.42, -0.2);
        let p = Pose::new(
            from,
            Quat::from_rotation_arc(Vec3::NEG_Z, (to - from).normalize()),
        );
        self.glide(RIGHT, p, 0.4);
        self.run(0.3);
        self.trigger[RIGHT] = 1.0;
        self.run(0.2);
        self.trigger[RIGHT] = 0.0;
        self.run(1.0);
        self.rest(RIGHT, 0.3);
        let after = (self.play.menu.as_ref().map(|m| m.title), self.felt.len());
        if before == after {
            Err(format!(
                "You point at \"{text}\" and pull the trigger. Nothing happens."
            ))
        } else {
            Ok(format!("You point at \"{text}\" and pull the trigger."))
        }
    }

    /// One verb, as a line of text. See [`HELP`].
    pub fn act(&mut self, line: &str) -> Result<String, String> {
        let w: Vec<&str> = line.split_whitespace().collect();
        let hand = |s: &str| match s {
            "left" => Ok(LEFT),
            "right" => Ok(RIGHT),
            _ => Err(format!("Which hand is \"{s}\"? Say left or right.")),
        };
        match w.as_slice() {
            ["wait", secs] => {
                let secs: f32 = secs.parse().map_err(|_| "wait how many seconds?")?;
                self.run(secs.clamp(0.1, 60.0));
                Ok(format!("You wait {:.0} s.", secs.clamp(0.1, 60.0)))
            }
            ["look", "wrist" | "watch"] => Ok(self.read_watch()),
            [
                "look",
                dir @ ("left" | "right" | "behind" | "up" | "down" | "level"),
            ] => {
                match *dir {
                    // Turning the head brings it level.
                    "left" => self.turn_by(-60.0),
                    "right" => self.turn_by(60.0),
                    "behind" => self.turn_by(180.0),
                    "up" => self.look_by(0.0, 30.0),
                    "down" => self.look_by(0.0, -30.0),
                    _ => self.look_to(self.turn, 0.0),
                }
                Ok(format!("You look {dir}."))
            }
            ["look", name] => {
                let t = self.find(name)?;
                self.look_at(t.at);
                Ok(format!("You look at the {name}."))
            }
            ["step", "to", name] => self.step_to(name),
            ["step", dir, m] => {
                let m: f32 = m.parse().map_err(|_| "step how many metres?")?;
                self.step_by(dir, m)
            }
            ["go", "ahead", m] => {
                let m: f32 = m.parse().map_err(|_| "go ahead how many metres?")?;
                let eye = self.eye();
                let f = eye.rotation * Vec3::NEG_Z;
                let f = Vec3::new(f.x, 0.0, f.z).normalize_or(Vec3::NEG_Z);
                self.go_to(eye.position + f * m.clamp(0.5, 30.0), 0.0, 5)
            }
            ["go", name] => {
                let t = self.find(name)?;
                // Into or out of the deck is by the arch, as anyone who
                // can see the door would go.
                let arch_z = 0.5 * (level::ARCH_Z.0 + level::ARCH_Z.1);
                let door = |dx: f32| Vec3::new(level::THRESHOLD_X + dx, 0.0, arch_z);
                let (here, there) = (level::in_deck(self.eye().position), level::in_deck(t.at));
                if here != there {
                    // To the arch, and on foot through it.
                    let near = if here { -0.9 } else { 1.1 };
                    let _ = self.go_to(door(near), 0.0, 24);
                    let through = door(if here { 1.1 } else { -1.0 });
                    self.look_at(through + Vec3::Y * EYE);
                    let far = Vec3::new(
                        through.x - self.eye().position.x,
                        0.0,
                        through.z - self.eye().position.z,
                    );
                    let _ = self.step_by("ahead", far.length());
                    // Through the arch may be somewhere else altogether.
                    if level::in_program(self.eye().position) {
                        return Ok("You step through the arch.".into());
                    }
                }
                // A place on the floor is stood on; a thing, stood by.
                let floor = [
                    "marker",
                    "seat-1",
                    "seat-2",
                    "meadow",
                    "deck",
                    "landing-pad",
                    "path",
                    "ramp",
                    "glass-doors",
                ];
                if floor.contains(name) {
                    self.go_to(t.at, 0.0, 24)
                } else {
                    self.go(t.at)
                }
            }
            ["grab", h, name] => self.grab(hand(h)?, name),
            ["drop", h] => self.drop(hand(h)?),
            ["heave", h] => self.heave(hand(h)?),
            ["let", "go"] => self.let_go(),
            ["fire", h, name] => self.fire(hand(h)?, name),
            ["put", h, name] => self.put(hand(h)?, name),
            ["call", h, name] => self.call(hand(h)?, name),
            ["arrow"] => self.arrow(false),
            ["arrow", "rope"] => self.arrow(true),
            ["shoot", name] => {
                let t = self.find(name)?;
                self.shoot_moving(t.at, t.prop)
            }
            ["follow"] => self.follow(4.0),
            ["follow", m] => self.follow(m.parse().map_err(|_| "follow how many metres?")?),
            ["stroke", a, b] => {
                let point = |s: &str| -> Result<Vec2, String> {
                    let bad = || {
                        format!(
                            "\"{s}\" is not a point on the sheet: say across,up (0 to 100 each)."
                        )
                    };
                    let (x, y) = s.split_once(',').ok_or_else(bad)?;
                    let (x, y): (f32, f32) =
                        (x.parse().map_err(|_| bad())?, y.parse().map_err(|_| bad())?);
                    if !(0.0..=100.0).contains(&x) || !(0.0..=100.0).contains(&y) {
                        return Err(bad());
                    }
                    Ok(Vec2::new(x, y))
                };
                self.stroke(point(a)?, point(b)?)
            }
            ["bring", h, place] => self.bring(hand(h)?, place),
            ["pull"] => self.haul(1),
            ["pull", n] => self.haul(n.parse().map_err(|_| "pull how many times?")?),
            ["menu"] => {
                self.menu();
                Ok("You press the menu button.".into())
            }
            ["pick", n] => self.pick(n.parse().map_err(|_| "pick which line?")?),
            ["slap", h, rock] => self.slap(hand(h)?, rock, 0.45),
            ["slap", h, rock, after] => {
                let after: f32 = after
                    .parse()
                    .map_err(|_| "slap <hand> <rock> <seconds into the swing to squeeze>")?;
                self.slap(hand(h)?, rock, after.clamp(0.0, 1.5))
            }
            ["bin", h, which] => {
                let k = match *which {
                    "left-bin" | "left" => 0,
                    "right-bin" | "right" => 1,
                    _ => return Err("Which bin? left-bin or right-bin.".into()),
                };
                self.bin(hand(h)?, k)
            }
            ["squeeze", h] => self.squeeze(hand(h)?, true),
            ["ease", h] => self.squeeze(hand(h)?, false),
            ["swing", h] => {
                let hs = match *h {
                    "both" => vec![LEFT, RIGHT],
                    h => vec![hand(h)?],
                };
                self.swing(&hs)
            }
            _ => Err(format!(
                "\"{line}\" is not something your body knows how to do.\n{HELP}"
            )),
        }
    }
}

/// What the body can do, for whoever is deciding.
pub const HELP: &str = "\
You are in a VR headset with a controller in each hand. Things you can do, one per turn:
  look <thing>             turn and look at something you have seen named
  look left|right|behind|up|down|level
  look wrist               raise your wrist and read what is written there (your watch, once you wear one)
  go <thing>               teleport toward it (thumbstick arc); it lands only on ground you can stand on
  go ahead <metres>        teleport the way you are looking
  step ahead|back|left|right <metres>
                           walk, on your own feet, in the room you are standing in (up to 3 m)
  step to <thing>          walk over to it without turning, to arm's length (up to 3 m)
  follow [metres]          teleport the way the arrow on your watch points (4 m unless you say)
  grab left|right <thing>  reach out and close that hand on it (arm's reach only)
  drop left|right          open that hand: let go of what it holds
  heave left|right         with that hand closed on something fixed (a hold, an edge), pull it
                           down to your hip
  let go                   open both hands
  fire left|right <thing>  point what that hand holds at the thing and squeeze its trigger once
  put left|right <thing>   carry what that hand holds over the thing, lower it onto it, let go
  bring left|right <place> bring that hand, and what it holds, to a place on you:
                           left-wrist, right-wrist, chest, face, mouth, shoulder, hip
  stroke <a> <b>           with a pen in hand, draw one line on a sheet in reach, from point a to
                           point b; a point is across,up in hundredths of the sheet from its near
                           left corner (stroke 20,20 80,80 runs from near-left to far-right)
  call left|right <thing>  point at it, close your hand and flick your wrist back (the gloves you wear)
  arrow                    reach over your shoulder and close your hand
  arrow rope               the same, holding the lower button under your bow-hand thumb
  shoot <thing>            put the arrow on the string, draw, aim at it and let go
  pull [n]                 take a loose line's end in your free hand and pull it back, n times
  menu                     press the menu button (a panel opens, or closes)
  pick <line>              point at that line of a panel in front of you and pull the trigger
  swing left|right|both    swing that arm out to the side and back across you, twice
  slap left|right <rock> [secs]
                           (tentacles) bring that tentacle down across a rock on the belt as it
                           passes, squeezing the trigger that many seconds into the 0.5 s
                           downswing (0.45 unless you say); the suckers bite for 0.35 s only
  bin left|right left-bin|right-bin
                           (tentacles) swing what that tentacle holds over a bin and ease off the trigger
  squeeze left|right       squeeze that trigger and keep it squeezed
  ease left|right          ease off that trigger
  wait <seconds>           do nothing for a while (people keep talking)";
