//! A scripted body that plays the game the way a headset does: a head, two
//! controllers and their sticks and buttons, handed to [`Play::update`]
//! every frame. It knows how to move (look, teleport, reach, close a hand,
//! flick a glove, draw an arrow from the quiver, shoot, haul a line), and
//! nothing about what the game wants: what to do next is the caller's to
//! decide, from what the body reports it saw, heard and felt.
//!
//! It is what the play tests are made of: `holodeck-quest-play` gives its
//! verbs to an agent that has never seen the game, a line at a time, and
//! the personas in `tests/` play whole runs with it.

use glam::{Quat, Vec2, Vec3};
use hd_sim::{Beat, GameEvent, level};
use pk_xr::touch::{Touch, button};
use vp_quest::play::{Controls, to_xr};
use vp_sim::model::{self, Model};
use vp_sim::room::PropKind;
use vp_sim::{Event, GRAB_POINT, HandInput, LEFT, Pose, RIGHT, facing};

use crate::play::Play;

/// A headset frame, s.
pub const FRAME: f32 = 1.0 / 72.0;
/// Eye height, m, and how far a hand reaches from its shoulder.
const EYE: f32 = 1.6;
const REACH: f32 = 1.0;
/// How near a thing the body teleports: within reach, not on top of it.
const STAND_OFF: f32 = 0.6;
/// What counts as in view: this far off the gaze, radians.
const VIEW: f32 = 0.96;
/// Where the hands hang (in the body's frame: +X right, -Z ahead).
const REST: [Vec3; 2] = [Vec3::new(-0.22, 1.05, -0.38), Vec3::new(0.22, 1.05, -0.38)];

/// A thing a player could name on sight.
#[derive(Clone, Debug, PartialEq)]
pub struct Thing {
    pub name: String,
    pub at: Vec3,
    /// The prop it is, if a hand could take it.
    pub prop: Option<usize>,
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
    /// Called after every frame with the eye in the world (a film of the
    /// run).
    /// How far the knees are bent to reach something low, m.
    crouch: f32,
    pub on_frame: Option<OnFrame>,
}

/// A rotation whose -Z points along `d`.
pub fn toward(d: Vec3) -> Quat {
    let d = d.normalize_or(Vec3::NEG_Z);
    facing(d.x.atan2(-d.z)) * Quat::from_rotation_x(d.y.clamp(-1.0, 1.0).asin())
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
            crouch: 0.0,
            on_frame: None,
        }
    }

    /// The head in the tracking space.
    pub fn head(&self) -> Pose {
        Pose::new(
            Vec3::Y * (EYE - self.crouch),
            facing(self.turn + self.look.0) * Quat::from_rotation_x(self.look.1),
        )
    }

    /// The eye in the world.
    pub fn eye(&self) -> Pose {
        self.play.rig.then(self.head())
    }

    fn body(&self) -> Pose {
        self.play.rig.then(Pose::new(Vec3::ZERO, facing(self.turn)))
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
        let frames = (secs / FRAME).round().max(1.0) as usize;
        for k in 1..=frames {
            self.set_hand(h, from.lerp(to, k as f32 / frames as f32));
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
        let g = &self.play.game;
        let mut felt = Vec::new();
        for e in &g.events {
            match *e {
                GameEvent::Said(l) => {
                    self.counts.lines += 1;
                    self.counts.words += l.text.split_whitespace().count() as u32;
                    felt.push(format!("{} says: \"{}\"", l.speaker.name(), l.text));
                }
                GameEvent::Dissolved { prop, .. } => felt.push(format!(
                    "The {} breaks up into light at the arch and is gone.",
                    self.name(prop)
                )),
                GameEvent::Made { prop, .. } => felt.push(format!(
                    "A shimmer, and there is a {} that was not there before.",
                    self.name(prop)
                )),
                GameEvent::PowerLost => felt.push(
                    "A deep thump. The deck's grid drops from blue to a dull red; the light goes dim."
                        .into(),
                ),
                GameEvent::Freed => felt.push(
                    "The log lurches off the gravel with a splash and floats. The line drags at your hand."
                        .into(),
                ),
                GameEvent::Lodged => {
                    felt.push("The log swings into the channel's mouth and jams there.".into())
                }
                GameEvent::Reconstituted => {
                    felt.push("A white flash. You are standing in the deck by the arch.".into())
                }
                GameEvent::Beat(_) => {}
            }
        }
        for e in &g.sim.events {
            match *e {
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
        } else if p == props.canister {
            "canister".into()
        } else if p == props.log {
            "log".into()
        } else if props.balloons.contains(&p) {
            "balloon".into()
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
        let mut place = |name: &str, at: Vec3| {
            out.push(Thing {
                name: name.into(),
                at,
                prop: None,
            })
        };
        place("bench", level::BENCH + Vec3::Y * level::BENCH_HALF.y);
        place("gantry", level::GANTRY);
        // The pad is dark until its lesson.
        if g.beat() >= Beat::Haul {
            place("pad", level::PAD);
        }
        place("stand", level::STAND + Vec3::Y * level::STAND_HALF.y);
        let arch_z = 0.5 * (level::ARCH_Z.0 + level::ARCH_Z.1);
        place("arch", Vec3::new(level::THRESHOLD_X, 1.0, arch_z));
        place("deck", level::START + Vec3::Y);
        place("meadow", Vec3::new(level::THRESHOLD_X + 5.0, 0.0, arch_z));
        place("river", Vec3::new(21.0, level::WATER_Y, 5.0));
        place("channel", level::MOUTH);
        place("hut", level::HUT + Vec3::Y * 0.8);
        place(
            "posts",
            Vec3::new(
                0.5 * (level::RIVER_X.0 + level::RIVER_X.1),
                0.2,
                level::BOOM_Z,
            ),
        );
        let guide = g.guide();
        if guide.presence > 0.2 {
            place("guide", guide.at + Vec3::Y * 1.4);
        }
        // Someone at the hut, until she has said who she is.
        let ines = g.surveyor();
        place(
            if ines.met { "ines" } else { "stranger" },
            ines.at + Vec3::Y * 1.4,
        );
        if let Some(m) = self.play.marker() {
            place("marker", m);
        }
        if let Some(tail) = sim.rope_views().into_iter().find_map(|r| r.tail) {
            place("rope-end", tail);
        }
        let held = |p: usize| [LEFT, RIGHT].iter().any(|&h| sim.holding(h) == Some(p));
        let props = &g.props;
        let mut prop = |name: String, p: usize| {
            if !sim.is_stashed(p) && !held(p) {
                out.push(Thing {
                    name,
                    at: sim.prop_pose(p).position,
                    prop: Some(p),
                });
            }
        };
        prop("bow".into(), props.bow);
        prop("case".into(), props.case);
        prop("canister".into(), props.canister);
        prop("log".into(), props.log);
        for (k, &b) in props.balloons.iter().enumerate() {
            if !g.popped(k) {
                prop(format!("balloon-{}", k + 1), b);
            }
        }
        out
    }

    /// Whether the eye could see `at`: in the cone of view, and not
    /// through the deck's wall (only through its arch).
    pub fn sees(&self, at: Vec3) -> bool {
        let eye = self.eye();
        let to = at - eye.position;
        if to.length() > 0.3 && (eye.rotation * Vec3::NEG_Z).angle_between(to) > VIEW {
            return false;
        }
        let (a, b) = (level::in_deck(eye.position), level::in_deck(at));
        if a == b {
            return true;
        }
        // Where the sight line crosses the threshold's plane.
        let t = (level::THRESHOLD_X - eye.position.x) / to.x;
        let p = eye.position + to * t;
        p.z > level::ARCH_Z.0 && p.z < level::ARCH_Z.1 && p.y < level::ARCH_TOP
    }

    fn find(&self, name: &str) -> Result<Thing, String> {
        let things = self.things();
        // By its name, or by what a numbered thing is ("balloon").
        let numbered = format!("{name}-");
        things
            .iter()
            .find(|t| t.name == name)
            .or_else(|| things.iter().find(|t| t.name.starts_with(&numbered)))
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
        let inside = level::in_deck(eye.position);
        s += &format!(
            "YOU ARE {}.\n",
            if inside && g.power() {
                "inside the deck (a room of dark panels and a glowing grid)"
            } else if inside {
                "inside the deck (dark panels, dim; the grid has gone a dull red)"
            } else {
                "outdoors"
            }
        );
        for h in [LEFT, RIGHT] {
            let what = match g.sim.holding(h) {
                Some(p) => self.name(p),
                None => "empty".into(),
            };
            s += &format!("{} HAND: {what}\n", side(h).to_uppercase());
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
            if !self.sees(t.at) {
                continue;
            }
            let to = t.at - eye.position;
            let bearing = (to.x.atan2(-to.z) - fwd.x.atan2(-fwd.z)).to_degrees();
            let bearing = (bearing + 540.0).rem_euclid(360.0) - 180.0;
            let where_ = if bearing.abs() < 8.0 {
                "ahead".to_string()
            } else if bearing > 0.0 {
                format!("{bearing:.0}° right")
            } else {
                format!("{:.0}° left", -bearing)
            };
            s += &format!(" {} ({:.1} m, {where_});", t.name, to.length());
            any = true;
        }
        if !any {
            s += " nothing you can name";
        }
        s += "\n";
        // A panel to point at: what it says, and which lines can be picked.
        for (what, panel) in [("FORM", &self.play.form), ("MENU", &self.play.menu)] {
            let Some(p) = panel else { continue };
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
        let frames = 14 + (by.abs() * 12.0) as usize;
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
                let Some(l) = arc.landing.filter(|l| l.ok()) else {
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
        let h = RIGHT;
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
        let Some(p) = t.prop else {
            return Err(format!("The {name} is not a thing a hand can pick up."));
        };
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
        let far = (t.at - self.shoulder(h)).length();
        if far > REACH {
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

    /// Lets go of what hand `h` holds.
    pub fn drop(&mut self, h: usize) -> Result<String, String> {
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
        let eye = self.eye().position - Vec3::Y * 0.1;
        let aimed = |d: Vec3| {
            let r = toward(d);
            Pose::new(eye + r * Vec3::new(0.0, 0.0, -0.55), r)
        };
        let launch = aimed((at - eye).normalize()).position;
        let flight = (at - launch).length() / model::ARROW_SPEED;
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
        self.run(0.25);
        self.grip[dh] = 0.0;
        self.counts.arrows += 1;
        let before = self.felt.len();
        self.run(0.2 + flight.min(2.0));
        self.rest(dh, 0.25);
        self.rest(bh, 0.3);
        let landed = self.felt[before..]
            .iter()
            .any(|f| f.starts_with("Your arrow") || f.starts_with("The rope arrow"));
        Ok(if landed {
            "You draw and loose.".into()
        } else {
            "You draw and loose. The arrow flies off; you do not see it land.".into()
        })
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
            let Some((tail, far)) = ropes
                .iter()
                .filter_map(|r| {
                    let tail = r.tail?;
                    let far = r
                        .points
                        .iter()
                        .copied()
                        .max_by(|a, b| (*a - tail).length().total_cmp(&(*b - tail).length()))?;
                    Some((tail, far))
                })
                .min_by(|a, b| {
                    (a.0 - shoulder)
                        .length()
                        .total_cmp(&(b.0 - shoulder).length())
                })
            else {
                break;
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

    /// Opens or closes the menu.
    pub fn menu(&mut self) {
        self.menu = true;
        self.run(0.4);
    }

    /// Points the right hand's beam at line `n` (from 1) of the panel
    /// that is up, and pulls the trigger.
    pub fn pick(&mut self, n: usize) -> Result<String, String> {
        let panel = self.play.form.as_ref().or(self.play.menu.as_ref());
        let Some(panel) = panel else {
            return Err("There is no panel in front of you to point at.".into());
        };
        if n == 0 || n > panel.rows.len() {
            return Err(format!("The panel has {} lines.", panel.rows.len()));
        }
        let text = panel.rows[n - 1].text.clone();
        let to = panel.row_point(n - 1);
        let before = (
            self.play.form.is_some(),
            self.play.menu.is_some(),
            self.felt.len(),
        );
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
        let after = (
            self.play.form.is_some(),
            self.play.menu.is_some(),
            self.felt.len(),
        );
        if before == after {
            Err(format!(
                "You point at \"{text}\" and pull the trigger. Nothing happens."
            ))
        } else {
            Ok(format!("You point at \"{text}\" and pull the trigger."))
        }
    }

    /// Points at the form's signing line and pulls the trigger.
    pub fn sign(&mut self) -> Result<String, String> {
        let Some(form) = self.play.form.as_ref() else {
            return Err("There is nothing to sign.".into());
        };
        let last = form.rows.len();
        self.pick(last)?;
        if self.play.form.is_none() {
            Ok("You sign the form.".into())
        } else {
            Err("The form is still there, unsigned.".into())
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
            ["look", "wrist"] => Ok(self.read_wrist()),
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
                Ok(if *name == "ines" {
                    "You look at Ines.".into()
                } else {
                    format!("You look at the {name}.")
                })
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
                    let (near, far) = if here { (-0.9, 1.1) } else { (1.1, -0.9) };
                    let _ = self.go_to(door(near), 0.0, 24);
                    let _ = self.go_to(door(far), 0.0, 24);
                }
                // A place on the floor is stood on; a thing, stood by.
                if ["pad", "marker", "meadow", "deck"].contains(name) {
                    self.go_to(t.at, 0.0, 24)
                } else {
                    self.go(t.at)
                }
            }
            ["grab", h, name] => self.grab(hand(h)?, name),
            ["drop", h] => self.drop(hand(h)?),
            ["call", h, name] => self.call(hand(h)?, name),
            ["arrow"] => self.arrow(false),
            ["arrow", "rope"] => self.arrow(true),
            ["shoot", name] => {
                let t = self.find(name)?;
                self.shoot(t.at)
            }
            ["pull"] => self.haul(1),
            ["pull", n] => self.haul(n.parse().map_err(|_| "pull how many times?")?),
            ["menu"] => {
                self.menu();
                Ok("You press the menu button.".into())
            }
            ["sign"] => self.sign(),
            ["pick", n] => self.pick(n.parse().map_err(|_| "pick which line?")?),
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
  look wrist               raise your left wrist and read what is written there
  go <thing>               teleport toward it (thumbstick arc); it lands only on ground you can stand on
  go ahead <metres>        teleport the way you are looking
  grab left|right <thing>  reach out and close that hand on it (arm's reach only)
  drop left|right          let go
  call left|right <thing>  point at it, close your hand and flick your wrist back (the gloves you wear)
  arrow                    reach over your shoulder and close your hand
  arrow rope               the same, holding the lower button under your bow-hand thumb
  shoot <thing>            put the arrow on the string, draw, aim at it and let go
  pull [n]                 take a loose line's end in your free hand and pull it back, n times
  menu                     press the menu button (a panel opens, or closes)
  pick <line>              point at that line of a panel in front of you and pull the trigger
  sign                     point at a form's signature line and pull the trigger
  wait <seconds>           do nothing for a while (people keep talking)";
