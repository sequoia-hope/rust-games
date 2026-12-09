//! Holodeck's simulation: the first deck and the river beyond it.
//!
//! The hands, the bow, the rope arrow and every hit are the playground's
//! (`vp_sim`), built here in a level of the game's own (`level`). This
//! crate adds the game: what the deck makes and unmakes, the story's
//! beats and who says what (`lines`), the flood and the log that stops it.
//! No engine, clock or randomness: the client hands [`Game::advance`] the
//! controllers each frame and draws what it says; the tests drive it
//! headless.

pub mod level;
pub mod lines;

use std::collections::VecDeque;

use glam::Vec3;
pub use vp_sim;
use vp_sim::{Event, Input, Pose, Sim, Tuning};

use level::Props;
use lines::{Line, duration, line};

/// Where the story is, in the order it goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Beat {
    /// Arrived in Deck 7: take the bow from the bench.
    Arrive,
    /// Pop the three balloons.
    Balloons,
    /// Rope the supply case on the gantry and haul it in.
    Haul,
    /// Carry the canister out through the arch: the Rule.
    Rule,
    /// Go back inside.
    Return,
    /// Main power is gone: take the bow outside.
    Incident,
    /// At large with a bow that should not exist: rope the log.
    River,
    /// The line is on the log: haul it into the mouth of the cut.
    Hauling,
    /// The cut is blocked and the hollow drains.
    Saved,
    /// The hut went under: the form.
    Lost,
}

impl Beat {
    /// What to do now, in a few words: the wrist's line.
    pub const fn objective(self) -> &'static str {
        match self {
            Beat::Arrive => "Take the bow from the bench.",
            Beat::Balloons => "Pop the three balloons.",
            Beat::Haul => "Rope arrow the case. Haul it in to your feet.",
            Beat::Rule => "Carry the canister out through the arch.",
            Beat::Return => "Go back inside the deck.",
            Beat::Incident => "Take the bow outside.",
            Beat::River => "Rope arrow the log across the river.",
            Beat::Hauling => "Haul the log into the mouth of the cut.",
            Beat::Saved => "The hut is safe.",
            Beat::Lost => "Sign the form.",
        }
    }

    /// The line said again when nothing has happened for a while.
    const fn hint(self) -> Option<&'static str> {
        match self {
            Beat::Arrive => Some("hint.bow"),
            Beat::Balloons => Some("hint.balloons"),
            Beat::Haul => Some("hint.rope"),
            Beat::Rule => Some("hint.rule"),
            Beat::Return => Some("hint.return"),
            Beat::Incident => Some("hint.leave"),
            Beat::River => Some("hint.river"),
            Beat::Hauling => Some("hint.haul"),
            Beat::Saved | Beat::Lost => None,
        }
    }

    /// From its name in a test run's options (`beat=river`).
    pub fn named(name: &str) -> Option<Beat> {
        Some(match name {
            "arrive" => Beat::Arrive,
            "balloons" => Beat::Balloons,
            "haul" => Beat::Haul,
            "rule" => Beat::Rule,
            "return" => Beat::Return,
            "incident" => Beat::Incident,
            "river" => Beat::River,
            "hauling" => Beat::Hauling,
            "saved" => Beat::Saved,
            "lost" => Beat::Lost,
            _ => return None,
        })
    }
}

/// Something the game did, for sound, haptics and the log.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GameEvent {
    /// A line began.
    Said(&'static Line),
    Beat(Beat),
    /// The deck unmade prop `prop` at `at`: it crossed the threshold.
    Dissolved {
        prop: usize,
        at: Vec3,
    },
    /// The deck made prop `prop` at `at`.
    Made {
        prop: usize,
        at: Vec3,
    },
    PowerLost,
    /// The log came off the gravel it was stranded on, and floats.
    Freed,
    /// The log went into the mouth of the cut.
    Lodged,
    /// The player is put back together at the checkpoint.
    Reconstituted,
}

/// A shimmer where the deck made or unmade something.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shimmer {
    pub at: Vec3,
    /// 0 new, 1 gone.
    pub age: f32,
    /// Made (true) or unmade.
    pub made: bool,
}

/// Water thrown up where the log came off the gravel or went into the cut.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Splash {
    /// On the water.
    pub at: Vec3,
    /// 0 new, 1 gone.
    pub age: f32,
    /// How big, m across at its widest.
    pub size: f32,
}

/// How long a shimmer lasts, s, and a splash.
pub const SHIMMER: f32 = 0.7;
pub const SPLASH: f32 = 1.1;
/// How long the deck takes to make again what it unmade, s.
pub const REMAKE: f32 = 2.0;
/// From the incident, how long the water takes to reach the hut's floor,
/// after a grace while the guide explains, s.
pub const FLOOD_SECS: f32 = 240.0;
pub const FLOOD_GRACE: f32 = 12.0;
/// How long the hollow takes to drain once the cut is blocked, s.
pub const DRAIN_SECS: f32 = 30.0;
/// How long the log takes to go into the mouth once the water has it, s.
pub const LODGE_SECS: f32 = 0.7;
/// How long without progress before the guide says the hint, s.
pub const HINT_AFTER: f32 = 35.0;

/// How near its mark a rope arrow need be loosed to find it, degrees
/// (`Tuning::rope_assist`; a `dev.txt` value above this is kept).
pub const ROPE_ASSIST: f32 = 3.0;
/// The quiet help: each arrow loosed since the last one that found a
/// balloon, the case or the log widens the cone in which the next flies to
/// its mark by this much, up to this many degrees. A first shot has none.
pub const MISS_ASSIST: f32 = 1.5;
pub const MISS_ASSIST_MOST: f32 = 7.5;

/// Line hauled against the gravel before the log comes off it, m; how
/// fast the river takes line back through open hands, m/s; and how much it
/// takes before the guide says so, m.
pub const WEDGE_HAUL: f32 = 1.2;
pub const SLIP: f32 = 0.5;
const SLIP_TOLD: f32 = 0.9;

/// How near her hut Ines hails a visitor, m, and how high the water is
/// (0 to 1) at each of her calls.
const INES_HAILS: f32 = 13.0;
/// How near the feet of whoever hauls it the case counts as hauled in, m.
pub const HAULED_IN: f32 = 1.7;
/// How near Ines the player comes, after, for her to say so, m.
const INES_THANKS: f32 = 7.0;
const INES_CALLS: [(f32, &str); 3] = [
    (0.16, "ines.water"),
    (0.5, "ines.step"),
    (0.76, "ines.roof"),
];

/// How the day went (`Game::report`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Report {
    /// From the power going to the log in the cut, s.
    pub saved_after: f32,
    /// How far under the hut's floor the water stopped, m.
    pub water_short: f32,
    /// Line the river took back through open hands, m.
    pub line_lost: f32,
    pub ines_on_roof: bool,
    /// Dissolution Incident Forms signed on the way.
    pub forms: u32,
}

/// Ines as drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurveyorView {
    pub at: Vec3,
    pub on_roof: bool,
    /// She has spoken to the player.
    pub met: bool,
    /// She is calling out: an arm up.
    pub hailing: bool,
}

/// An open hand this near a heavy thing's direction (radians), this long
/// (s), is trying to call it.
const POINT_CONE: f32 = 0.14;
const POINT_SECS: f32 = 0.8;

/// A line being said and how far through it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Saying {
    pub line: &'static Line,
    pub t: f32,
    pub total: f32,
}

/// The guide as drawn: where its projection stands, which way it faces,
/// and how much of it is there (1 solid, 0 gone; it stutters as the power
/// fails and is never outside the deck).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GuideView {
    pub at: Vec3,
    pub yaw: f32,
    pub presence: f32,
    pub speaking: bool,
}

/// The game.
pub struct Game {
    pub sim: Sim,
    pub props: Props,
    beat: Beat,
    /// Since the beat began, and since anything was last said, s.
    beat_t: f32,
    quiet: f32,
    /// Main power: the deck unmakes what leaves it only while it is on.
    power: bool,
    /// Since the power went, s.
    dark_t: f32,
    /// The water in the hollow: 0 dry, 1 at the hut's floor.
    flood: f32,
    lodged: bool,
    lodging: Option<(Pose, f32)>,
    /// The log has been pulled free of the gravel it was stranded on.
    afloat: bool,
    /// The haul: line hauled in against the gravel so far, m; the line's
    /// length when the arrow bit (the most the river takes back); line the
    /// river has taken since a hand last had it, m; the warning given.
    wedge: f32,
    line_full: Option<f32>,
    slipped: f32,
    told_slip: bool,
    /// Arrows loosed since one last found a mark.
    misses: u32,
    /// When an arrow was last loosed (the simulation's time).
    loosed_at: f32,
    /// For the day's report: the highest the water came, the line the
    /// river took in all, m, and how long after the power went the log
    /// went in, s.
    high_water: f32,
    line_lost: f32,
    saved_after: Option<f32>,
    popped: [bool; 3],
    /// Props to make again, and when (the game's time).
    remake: Vec<(usize, f32)>,
    time: f32,
    saying: Option<Saying>,
    queue: VecDeque<&'static Line>,
    shimmers: Vec<Shimmer>,
    splashes: Vec<Splash>,
    /// Told once that the bow came out with them.
    persisted: bool,
    /// How long an open hand has pointed at a thing the gloves won't
    /// call, and whether she has said so.
    pointing: f32,
    told_heavy: bool,
    /// The remarks made once (`react`).
    told: Vec<&'static str>,
    /// Dissolution Incident Forms signed.
    forms: u32,
    /// How long the case has lain on the floor, s.
    case_down: f32,
    /// How long the player has been out of the deck before taking the
    /// bow, s.
    out_early: f32,
    /// Which of Ines's lines have been called out: hello, then the three
    /// as the water comes up.
    ines: [bool; 4],
    /// The ids of the lines that have begun.
    said: Vec<&'static str>,
    /// What happened during the last `advance`.
    pub events: Vec<GameEvent>,
}

impl Game {
    pub fn new(mut tuning: Tuning) -> Self {
        // A rope arrow all but on the case or the log finds it: the rope
        // is the tool here, the balloons were the test of aim.
        tuning.rope_assist = tuning.rope_assist.max(ROPE_ASSIST);
        let (level, props) = level::level();
        let mut sim = Sim::with_level(tuning, &level);
        // The gloves fetch what a hand can carry (the bow, an arrow, the
        // canister). The case and the log want a rope: that is the game.
        for heavy in [props.case, props.log] {
            sim.set_callable(heavy, false);
            sim.set_rope_target(heavy, true);
        }
        let mut game = Self {
            sim,
            props,
            beat: Beat::Arrive,
            beat_t: 0.0,
            quiet: 0.0,
            power: true,
            dark_t: 0.0,
            flood: 0.0,
            lodged: false,
            lodging: None,
            afloat: false,
            wedge: 0.0,
            line_full: None,
            slipped: 0.0,
            told_slip: false,
            misses: 0,
            loosed_at: -10.0,
            high_water: 0.0,
            line_lost: 0.0,
            saved_after: None,
            popped: [false; 3],
            remake: Vec::new(),
            time: 0.0,
            saying: None,
            queue: VecDeque::new(),
            shimmers: Vec::new(),
            splashes: Vec::new(),
            persisted: false,
            pointing: 0.0,
            told_heavy: false,
            told: Vec::new(),
            forms: 0,
            case_down: 0.0,
            out_early: 0.0,
            ines: [false; 4],
            said: Vec::new(),
            events: Vec::new(),
        };
        for id in ["arrive.1", "arrive.2", "arrive.3"] {
            game.say(id);
        }
        game
    }

    pub fn beat(&self) -> Beat {
        self.beat
    }

    /// Whether main power is on (the deck unmakes what leaves it).
    pub fn power(&self) -> bool {
        self.power
    }

    /// Since the power went, s (0 while it is on).
    pub fn dark_for(&self) -> f32 {
        self.dark_t
    }

    /// The water in the hollow: 0 dry, 1 at the hut's floor.
    pub fn flood(&self) -> f32 {
        self.flood
    }

    /// Whether the log is across the mouth of the cut.
    pub fn lodged(&self) -> bool {
        self.lodged
    }

    pub fn time(&self) -> f32 {
        self.time
    }

    /// How long the story has been at this beat, s.
    pub fn beat_time(&self) -> f32 {
        self.beat_t
    }

    /// The line being said.
    pub fn saying(&self) -> Option<Saying> {
        self.saying
    }

    pub fn shimmers(&self) -> &[Shimmer] {
        &self.shimmers
    }

    /// Water in the air this frame.
    pub fn splashes(&self) -> &[Splash] {
        &self.splashes
    }

    fn splash(&mut self, at: Vec3, size: f32) {
        self.splashes.push(Splash {
            at: Vec3::new(at.x, level::WATER_Y, at.z),
            age: 0.0,
            size,
        });
    }

    /// Whether balloon `k` of the lesson has been popped.
    pub fn popped(&self, k: usize) -> bool {
        self.popped[k]
    }

    /// The guide's projection: in the deck while the power is on, facing
    /// the player; stuttering out over a few seconds when it fails.
    pub fn guide(&self) -> GuideView {
        let head = self.sim.head().position;
        let to = head - level::GUIDE_SPOT;
        let presence = if self.power {
            1.0
        } else {
            // Stutters, then gone.
            let left = (1.0 - self.dark_t / 6.0).clamp(0.0, 1.0);
            let stutter = ((self.dark_t * 23.0).sin() * (self.dark_t * 7.3).sin()).abs();
            left * (0.35 + 0.65 * stutter)
        };
        GuideView {
            at: level::GUIDE_SPOT,
            yaw: to.x.atan2(-to.z),
            presence,
            speaking: self
                .saying
                .is_some_and(|s| s.line.speaker == lines::Speaker::Guide),
        }
    }

    /// Queues line `id`.
    fn say(&mut self, id: &str) {
        self.queue.push_back(line(id));
    }

    /// Says line `id` now, over whatever was being said or waiting: what
    /// answers something the player just did.
    fn say_now(&mut self, id: &str) {
        // Ines's calls are hers, not part of what the guide was saying.
        self.queue.retain(|l| l.speaker == lines::Speaker::Surveyor);
        self.saying = None;
        self.queue.push_front(line(id));
    }

    /// Says line `id` now, once in a game, as a remark on something the
    /// player just did that the lesson did not ask for: what was being
    /// said is begun again after it (unless it was all but out), and
    /// what was waiting still waits.
    fn react(&mut self, id: &'static str) {
        if self.told.contains(&id) {
            return;
        }
        self.told.push(id);
        if let Some(s) = self.saying.take()
            && s.t < 0.7 * s.total
        {
            self.queue.push_front(s.line);
        }
        self.queue.push_front(line(id));
    }

    /// Says line `id` next, after the one being said, ahead of what was
    /// waiting: a remark that must not cost the player an instruction.
    fn interject(&mut self, id: &str) {
        self.queue.push_front(line(id));
    }

    /// Says the current beat's instructions again (the menu's item, a
    /// touch).
    pub fn repeat(&mut self) {
        if let Some(id) = self.beat.hint() {
            self.say_now(id);
            self.quiet = 0.0;
        }
    }

    fn to(&mut self, beat: Beat) {
        self.beat = beat;
        self.beat_t = 0.0;
        self.quiet = 0.0;
        self.events.push(GameEvent::Beat(beat));
    }

    /// The deck makes prop `i`, where it starts.
    fn make(&mut self, i: usize) {
        self.sim.show_prop(i);
        let at = self.sim.prop_pose(i).position;
        self.shimmers.push(Shimmer {
            at,
            age: 0.0,
            made: true,
        });
        self.events.push(GameEvent::Made { prop: i, at });
    }

    /// Whether the bow is with the player: in a hand or on the back.
    pub fn has_bow(&self) -> bool {
        let bow = self.props.bow;
        self.sim.holding(vp_sim::LEFT) == Some(bow)
            || self.sim.holding(vp_sim::RIGHT) == Some(bow)
            || self.sim.slung_bow() == Some(bow)
    }

    /// What the deck made: everything of its station.
    fn deck_made(&self) -> Vec<usize> {
        self.sim.props_of(level::DECK)
    }

    /// One frame: `dt` seconds with the controllers at `input`.
    pub fn advance(&mut self, dt: f32, input: &Input) {
        self.events.clear();
        self.sim.advance(dt, input);
        let dt = dt.clamp(0.0, 0.1);
        self.time += dt;
        self.beat_t += dt;
        if !self.power {
            self.dark_t += dt;
        }
        self.unmake();
        self.remake();
        self.story(dt);
        self.water(dt);
        self.talk(dt);
        for s in &mut self.shimmers {
            s.age += dt / SHIMMER;
        }
        self.shimmers.retain(|s| s.age < 1.0);
        for s in &mut self.splashes {
            s.age += dt / SPLASH;
        }
        self.splashes.retain(|s| s.age < 1.0);
    }

    /// The Rule: while the power is on, what the deck made is unmade the
    /// moment it is outside the deck, and made again where it started.
    fn unmake(&mut self) {
        if !self.power {
            return;
        }
        for i in self.deck_made() {
            if self.sim.is_stashed(i) {
                continue;
            }
            let at = self.sim.prop_pose(i).position;
            if level::deck_keeps(at) {
                continue;
            }
            self.sim.vanish(i);
            self.shimmers.push(Shimmer {
                at,
                age: 0.0,
                made: false,
            });
            self.events.push(GameEvent::Dissolved { prop: i, at });
            self.remake.push((i, self.time + REMAKE));
            if i == self.props.canister && self.beat == Beat::Rule {
                self.say_now("rule.gone");
                self.say("rule.3");
                self.say("rule.4");
                self.to(Beat::Return);
            } else if i == self.props.bow && self.beat < Beat::Return {
                self.told.retain(|&id| id != "rule.early");
                self.react("rule.early");
            }
        }
    }

    /// What was unmade comes back: arrows to the quiver, the rest where
    /// the deck first made them.
    fn remake(&mut self) {
        let now = self.time;
        let due: Vec<usize> = self
            .remake
            .iter()
            .filter(|&&(_, t)| t <= now)
            .map(|&(i, _)| i)
            .collect();
        self.remake.retain(|&(_, t)| t > now);
        for i in due {
            let quiver = self.props.arrows.contains(&i) || self.props.rope_arrows.contains(&i);
            if quiver {
                self.sim.put_back(i);
            } else {
                self.make(i);
            }
        }
    }

    fn story(&mut self, dt: f32) {
        let head = self.sim.head().position;
        let inside = level::in_deck(head);
        match self.beat {
            Beat::Arrive => {
                // Out of the door before the lesson: she says so, and
                // does not go on about a bench that is not beside them.
                self.out_early = if inside { 0.0 } else { self.out_early + dt };
                if self.out_early > 1.0 {
                    self.react("arrive.out");
                }
                if self.has_bow() {
                    self.say_now("bow.1");
                    self.say("bow.2");
                    self.say("bow.3");
                    for k in 0..3 {
                        self.make(self.props.balloons[k]);
                    }
                    self.to(Beat::Balloons);
                }
            }
            Beat::Balloons => {
                let pops: Vec<usize> = self
                    .sim
                    .events
                    .iter()
                    .filter_map(|e| match *e {
                        Event::Pop { balloon, .. } => {
                            self.props.balloons.iter().position(|&b| b == balloon)
                        }
                        _ => None,
                    })
                    .collect();
                for k in pops {
                    if !self.popped[k] {
                        self.popped[k] = true;
                        let n = self.popped.iter().filter(|&&p| p).count();
                        self.say_now(["pop.1", "pop.2", "pop.3"][n - 1]);
                        self.quiet = 0.0;
                    }
                }
                if self.popped.iter().all(|&p| p) {
                    for id in ["rope.1", "rope.2", "rope.3"] {
                        self.say(id);
                    }
                    self.make(self.props.case);
                    self.to(Beat::Haul);
                }
            }
            Beat::Haul => {
                let case = self.props.case;
                if self
                    .sim
                    .events
                    .iter()
                    .any(|e| matches!(*e, Event::RopeAttach { target: Some(t), .. } if t == case))
                {
                    self.say_now("rope.attached");
                    self.quiet = 0.0;
                }
                self.plain_arrow_in(case);
                let at = self.sim.prop_pose(case).position;
                let flat = Vec3::new(at.x - level::PAD.x, 0.0, at.z - level::PAD.z);
                let landed = !self.sim.is_stashed(case)
                    && at.y < level::CASE_HALF + 0.15
                    && self.sim.prop_velocity(case).length() < 0.6;
                // Hauled in: on the pad, or at the feet of whoever hauled
                // it, wherever they stood.
                let to_feet = Vec3::new(at.x - head.x, 0.0, at.z - head.z).length();
                let home = flat.length() < level::PAD_RADIUS || to_feet < HAULED_IN;
                self.case_down = if landed { self.case_down + dt } else { 0.0 };
                if self.case_down > 1.5 && !home {
                    self.react("rope.short");
                }
                if landed && home {
                    // The lesson's line is done with: none trails after.
                    self.sim.unrope(case);
                    self.say_now("rope.done");
                    for id in ["rule.1", "rule.2"] {
                        self.say(id);
                    }
                    self.make(self.props.canister);
                    self.to(Beat::Rule);
                }
            }
            // The canister's unmaking moves this on (`unmake`).
            Beat::Rule => {}
            Beat::Return => {
                if inside {
                    self.queue.retain(|l| l.id != "rule.4");
                }
                // Back inside a moment, or they would rather look around.
                if (inside && self.beat_t > 1.5 && self.queue.is_empty() && self.saying.is_none())
                    || self.beat_t > 60.0
                {
                    // What the deck owed, it makes with its last breath.
                    for (_, t) in &mut self.remake {
                        *t = 0.0;
                    }
                    self.remake();
                    self.power = false;
                    self.dark_t = 0.0;
                    self.events.push(GameEvent::PowerLost);
                    self.queue.clear();
                    // What and where, then go: why the gates opened can
                    // wait until they are out there.
                    for id in ["incident.1", "incident.2", "incident.4", "incident.5"] {
                        self.say(id);
                    }
                    self.to(Beat::Incident);
                }
            }
            Beat::Incident => {
                if !inside && self.has_bow() {
                    self.left_with_the_bow();
                    self.say("river.1");
                    self.say("incident.3");
                    self.say("persist.2");
                    self.to(Beat::River);
                }
            }
            Beat::River => {
                self.plain_arrow_in(self.props.log);
                if self.sim.roped(self.props.log) {
                    self.say_now("river.attached");
                    self.to(Beat::Hauling);
                }
            }
            Beat::Hauling => {
                if !self.lodged && self.lodging.is_none() && !self.sim.roped(self.props.log) {
                    self.say_now("river.loose");
                    self.to(Beat::River);
                }
            }
            Beat::Saved | Beat::Lost => {}
        }
        self.aim();
        self.gloves(dt);
        self.ines();
        // The log near the mouth: the water takes it in.
        self.lodge(dt);
        if self.lodged && matches!(self.beat, Beat::River | Beat::Hauling | Beat::Incident) {
            self.left_with_the_bow();
            self.say_now("river.lodged");
            // "Up there!" is for someone up there.
            if self.by_ines() {
                self.told.push("ines.thanks");
                self.say("ines.thanks");
            } else {
                self.say("saved.1");
            }
            self.say("saved.2");
            self.say("saved.3");
            self.to(Beat::Saved);
        }
    }

    /// The quiet help for a player who keeps missing (`MISS_ASSIST`): the
    /// marks are the balloons still up, the case and the log.
    fn aim(&mut self) {
        let p = &self.props;
        let marks: Vec<usize> = p.balloons.iter().copied().chain([p.case, p.log]).collect();
        let before = self.misses;
        for e in &self.sim.events {
            match *e {
                Event::Loose { .. } => {
                    self.misses += 1;
                    self.loosed_at = self.sim.time();
                }
                Event::Pop { .. } => self.misses = 0,
                Event::ArrowHit { hit: Some(t), .. } if marks.contains(&t) => self.misses = 0,
                _ => {}
            }
        }
        // Three arrows gone and the third has had time to land: closer
        // is allowed.
        if self.misses >= 3 && self.beat == Beat::Balloons && self.sim.time() - self.loosed_at > 1.2
        {
            self.react("hint.closer");
        }
        if self.misses != before || self.time < 0.1 {
            let cone = (MISS_ASSIST * self.misses as f32).min(MISS_ASSIST_MOST);
            let rope = self.sim.tuning.rope_assist;
            for m in marks {
                // On top of what a rope arrow has from the start.
                let heavy = m == self.props.case || m == self.props.log;
                let cone = if heavy && cone > 0.0 {
                    cone + rope
                } else {
                    cone
                };
                self.sim.set_aim_assist(m, cone);
            }
        }
    }

    /// Ines at her hut: she greets whoever comes out to look on the fair
    /// day, and calls up as the water rises.
    fn ines(&mut self) {
        let head = self.sim.head().position;
        // An arrow through the guide's projection.
        let guide = self.guide();
        // Its flight, near enough: from the player to where it stuck,
        // past someone standing at `feet`, within `r` of them at any
        // height of theirs.
        let past = |g: &Game, feet: Vec3, r: f32| {
            g.sim.events.iter().any(|e| {
                matches!(*e, Event::ArrowHit { arrow, .. } if {
                    let to = g.sim.prop_pose(arrow).position - head;
                    let them = feet - head;
                    let flat = |v: Vec3| Vec3::new(v.x, 0.0, v.z);
                    let t = (flat(them).dot(flat(to)) / flat(to).length_squared().max(1e-6))
                        .clamp(0.0, 1.0);
                    let by = them - to * t;
                    flat(by).length() < r && by.y < 0.3 && by.y > -2.1
                })
            })
        };
        if guide.presence > 0.5 && past(self, guide.at, 0.5) {
            self.react("guide.hey");
        }
        let her = self.surveyor().at + Vec3::Y;
        let close = self.sim.events.iter().any(|e| {
            matches!(*e, Event::ArrowHit { arrow, .. }
                if (self.sim.prop_pose(arrow).position - her).length() < 1.6)
        });
        if close || past(self, self.surveyor().at, 0.7) {
            self.react("ines.hey");
        }
        // Whoever comes over to her afterwards; and whoever comes to
        // look while the water is rising is told what would stop it.
        if self.beat == Beat::Saved
            && self.saying.is_none()
            && self.queue.is_empty()
            && self.by_ines()
        {
            self.react("ines.thanks");
        }
        if !self.power && !self.lodged && self.beat != Beat::Lost && self.by_ines() {
            self.react("ines.near");
        }
        if self.power {
            let near = (head - level::SURVEYOR).length() < INES_HAILS;
            if !self.ines[0] && near && !level::in_deck(head) {
                self.ines[0] = true;
                self.interject("ines.hello");
            }
            return;
        }
        if self.lodged || self.beat == Beat::Lost {
            return;
        }
        for (k, (at, id)) in INES_CALLS.iter().enumerate() {
            if !self.ines[k + 1] && self.flood >= *at {
                self.ines[k + 1] = true;
                self.interject(id);
            }
        }
    }

    /// Whether the player is over by the hut, near enough to talk.
    fn by_ines(&self) -> bool {
        let head = self.sim.head().position;
        let her = self.surveyor().at;
        Vec3::new(head.x - her.x, 0.0, head.z - her.z).length() < INES_THANKS
    }

    /// Ines as drawn: on her porch, or on the roof once the water is over
    /// the step (and there she stays until someone comes for her).
    pub fn surveyor(&self) -> SurveyorView {
        let roof = self.ines[2];
        SurveyorView {
            at: if roof {
                Vec3::new(level::HUT.x, level::HUT.y + 2.2, level::HUT.z)
            } else {
                level::SURVEYOR
            },
            on_roof: roof,
            met: self.ines.iter().any(|&said| said) || self.beat == Beat::Saved,
            hailing: self
                .saying
                .is_some_and(|s| s.line.speaker == lines::Speaker::Surveyor),
        }
    }

    /// An open hand held on the case or the log, as if to call it: she
    /// says once why nothing comes.
    fn gloves(&mut self, dt: f32) {
        // Not with the bow up: a hand that has just loosed at the thing
        // is pointing at it too.
        if self.told_heavy
            || !matches!(self.beat, Beat::Haul | Beat::River)
            || self.sim.time() - self.loosed_at < 2.0
            || self.sim.nocked_on(self.props.bow).is_some()
        {
            self.pointing = 0.0;
            return;
        }
        let heavy = if self.beat == Beat::Haul {
            self.props.case
        } else {
            self.props.log
        };
        let at = self.sim.prop_pose(heavy).position;
        let range = self.sim.tuning.pull_range;
        let roped = self.sim.roped(heavy);
        let pointing = self.sim.hand_views().iter().any(|h| {
            let Some(t) = h.target else { return false };
            // Open, or closed on nothing as the glove's gesture asks; a
            // hand closed near a roped thing is hauling.
            if h.holding || h.trigger > 0.3 || (h.grip > 0.3 && roped) {
                return false;
            }
            let to = at - t.position;
            let d = to.length();
            d > 0.6 && d < range && (t.rotation * Vec3::NEG_Z).angle_between(to / d) < POINT_CONE
        });
        self.pointing = if pointing { self.pointing + dt } else { 0.0 };
        if self.pointing > POINT_SECS {
            self.told_heavy = true;
            self.interject("gloves.heavy");
        }
    }

    /// The first time out of the dead deck with the bow.
    fn left_with_the_bow(&mut self) {
        if !self.persisted {
            self.persisted = true;
            self.say_now("persist.1");
            // What they left too soon to hear about the hut, before
            // anything else.
            if !self.said.contains(&"incident.4") {
                self.say("incident.4");
            }
        }
    }

    /// A plain arrow in the thing a rope arrow is wanted in: she says
    /// which arrow that was.
    fn plain_arrow_in(&mut self, mark: usize) {
        let plain = self.sim.events.iter().any(|e| {
            matches!(*e, Event::ArrowHit { arrow, hit: Some(h) }
                if h == mark && self.props.arrows.contains(&arrow))
        });
        if plain && !self.sim.roped(mark) {
            self.react("rope.plain");
        }
    }

    /// What the wrist says there is to do.
    pub fn objective(&self) -> &'static str {
        let inside = level::in_deck(self.sim.head().position);
        match self.beat {
            Beat::Return if inside => "Stand by.",
            Beat::Incident if !self.has_bow() => "Take the bow. Go out through the arch.",
            b => b.objective(),
        }
    }

    /// The line on the log. Stranded, the log gives nothing: line hauled
    /// in is strain on the gravel, and after `WEDGE_HAUL` of it the log
    /// comes off and floats. Afloat, the river takes line back through
    /// open hands, as far as the line was long when it bit.
    fn haul(&mut self, dt: f32) {
        let log = self.props.log;
        let Some(len) = self.sim.rope_len(log) else {
            self.line_full = None;
            self.slipped = 0.0;
            return;
        };
        let full = *self.line_full.get_or_insert(len);
        if !self.afloat {
            if len < full {
                self.wedge += full - len;
                self.sim.pay_out(log, full - len);
            }
            // It rocks, and stays where it is.
            let v = self.sim.prop_velocity(log);
            self.sim
                .set_prop_velocity(log, Vec3::new(0.25 * v.x, v.y, 0.25 * v.z));
            if self.wedge >= WEDGE_HAUL {
                self.afloat = true;
                self.sim.set_prop_velocity(log, Vec3::new(0.0, 0.9, 0.0));
                let at = self.sim.prop_pose(log).position;
                self.splash(at, 2.6);
                self.events.push(GameEvent::Freed);
                self.say_now("river.free");
            }
            return;
        }
        if self.sim.rope_hand(log).is_some() {
            self.slipped = 0.0;
            return;
        }
        let give = (SLIP * dt).min(full - len);
        if give > 0.0 {
            self.sim.pay_out(log, give);
            self.slipped += give;
            self.line_lost += give;
            if self.slipped > SLIP_TOLD && !self.told_slip {
                self.told_slip = true;
                self.say_now("river.slip");
            }
        }
    }

    /// How hard the line pulls on each hand, 0 to 1: the gravel's hold,
    /// then the river's, on the hand that has the log's line.
    pub fn strain(&self) -> [f32; 2] {
        let mut out = [0.0; 2];
        if self.lodged || self.lodging.is_some() {
            return out;
        }
        if let Some(h) = self.sim.rope_hand(self.props.log) {
            out[h] = if self.afloat { 0.16 } else { 0.3 };
        }
        out
    }

    /// The day, once the hut is saved and everyone has said their piece:
    /// what the end card reads from.
    pub fn report(&self) -> Option<Report> {
        if self.beat != Beat::Saved || self.saying.is_some() || !self.queue.is_empty() {
            return None;
        }
        Some(Report {
            saved_after: self.saved_after.unwrap_or(0.0),
            water_short: (1.0 - self.high_water).max(0.0) * (level::HUT.y - level::HOLLOW_Y),
            line_lost: self.line_lost,
            ines_on_roof: self.ines[2],
            forms: self.forms,
        })
    }

    /// The river is taking line: the log is afloat on a line no hand has.
    pub fn slipping(&self) -> bool {
        self.afloat
            && !self.lodged
            && self.lodging.is_none()
            && self.sim.rope_hand(self.props.log).is_none()
            && self
                .sim
                .rope_len(self.props.log)
                .zip(self.line_full)
                .is_some_and(|(len, full)| len < full - 1e-3)
    }

    /// The log is off the gravel.
    pub fn afloat(&self) -> bool {
        self.afloat
    }

    fn lodge(&mut self, dt: f32) {
        let log = self.props.log;
        if self.lodged || self.power {
            return;
        }
        match self.lodging {
            None => {
                let pose = self.sim.prop_pose(log);
                self.haul(dt);
                // Pulled free of the gravel, it floats: the river carries
                // it, toward the open cut when it is near.
                if self.afloat && level::in_river(pose.position) {
                    let v = self.sim.prop_velocity(log);
                    let want = level::current(pose.position);
                    let flat = Vec3::new(v.x, 0.0, v.z);
                    let carried = flat + (want - flat) * (4.0 * dt).min(1.0);
                    self.sim
                        .set_prop_velocity(log, Vec3::new(carried.x, v.y, carried.z));
                }
                // In the mouth's draw: it is going in, and she says so
                // (the seconds of drift after the last haul are not
                // silence).
                if self.afloat
                    && level::in_river(pose.position)
                    && level::mouth_distance(pose.position) < level::DRAW_REACH
                    && !self.told.contains(&"river.swing")
                {
                    self.told.push("river.swing");
                    self.say_now("river.swing");
                }
                if level::in_river(pose.position)
                    && level::mouth_distance(pose.position) < level::MOUTH_REACH
                {
                    self.sim.fix_prop(log, pose);
                    self.lodging = Some((pose, 0.0));
                }
            }
            Some((from, t)) => {
                let t = t + dt;
                let u = (t / LODGE_SECS).clamp(0.0, 1.0);
                let ease = u * u * (3.0 - 2.0 * u);
                // Along the river either way up: the nearer half turn.
                let mut to = level::lodged();
                if (from.rotation * Vec3::Z).dot(to.rotation * Vec3::Z) < 0.0 {
                    to.rotation *= glam::Quat::from_rotation_y(std::f32::consts::PI);
                }
                self.sim.move_fixed(log, from.lerp(to, ease));
                if u >= 1.0 {
                    self.lodging = None;
                    self.lodged = true;
                    self.splash(level::MOUTH, 3.4);
                    self.saved_after = Some(self.dark_t);
                    self.events.push(GameEvent::Lodged);
                } else {
                    self.lodging = Some((from, t));
                }
            }
        }
    }

    /// The hollow fills while the cut is open and the power is gone, and
    /// drains once the log is in.
    fn water(&mut self, dt: f32) {
        if self.power || self.beat == Beat::Lost {
            return;
        }
        self.high_water = self.high_water.max(self.flood);
        if self.lodged {
            self.flood = (self.flood - dt / DRAIN_SECS).max(0.0);
            return;
        }
        if self.dark_t > FLOOD_GRACE {
            self.flood += dt / FLOOD_SECS;
        }
        if self.flood >= 1.0 {
            self.flood = 1.0;
            self.queue.clear();
            self.say("lost.1");
            self.say("lost.2");
            self.to(Beat::Lost);
        }
    }

    /// Signs the form: a copy from before the hut went under, at the
    /// checkpoint, the river as it was. The client stands the player at
    /// `level::CHECKPOINT` on [`GameEvent::Reconstituted`].
    pub fn reconstitute(&mut self) {
        if self.beat != Beat::Lost {
            return;
        }
        self.flood = 0.0;
        self.high_water = 0.0;
        self.line_lost = 0.0;
        self.forms += 1;
        self.dark_t = FLOOD_GRACE;
        self.lodged = false;
        self.lodging = None;
        self.afloat = false;
        self.wedge = 0.0;
        self.line_full = None;
        self.slipped = 0.0;
        self.ines = [self.ines[0], false, false, false];
        self.sim.put_back(self.props.log);
        self.queue.clear();
        self.saying = None;
        self.say("again.1");
        self.events.push(GameEvent::Reconstituted);
        self.to(Beat::Incident);
    }

    /// Lines begin, last their time, and follow one another; a hint after
    /// a long quiet.
    fn talk(&mut self, dt: f32) {
        if let Some(s) = &mut self.saying {
            s.t += dt;
            if s.t >= s.total {
                self.saying = None;
            }
        }
        if self.saying.is_none() {
            if let Some(l) = self.queue.pop_front() {
                self.saying = Some(Saying {
                    line: l,
                    t: 0.0,
                    total: duration(l.text),
                });
                self.events.push(GameEvent::Said(l));
                self.said.push(l.id);
                self.quiet = 0.0;
            } else {
                self.quiet += dt;
                if self.quiet > HINT_AFTER
                    && let Some(id) = self.beat.hint()
                {
                    self.say(id);
                    self.quiet = 0.0;
                }
            }
        }
    }

    /// Jumps the story to `beat`, as if everything before it had been done
    /// (for tests, pictures and a test run's `beat=` option). The player
    /// is not moved: the client stands them where the beat happens
    /// ([`Beat::spot`]), and the bow still waits on its bench.
    pub fn skip_to(&mut self, beat: Beat) {
        self.queue.clear();
        self.saying = None;
        let p = self.props.clone();
        if beat >= Beat::Balloons && beat < Beat::Haul {
            for b in p.balloons {
                self.sim.show_prop(b);
            }
        }
        if beat >= Beat::Haul {
            self.popped = [true; 3];
            if beat == Beat::Haul {
                self.sim.show_prop(p.case);
            }
        }
        if beat >= Beat::Rule {
            self.sim.show_prop(p.canister);
        }
        if beat >= Beat::Incident {
            self.power = false;
            self.dark_t = FLOOD_GRACE;
            self.persisted = beat >= Beat::River;
        }
        if beat == Beat::Saved {
            self.sim.fix_prop(p.log, level::lodged());
            self.lodged = true;
        }
        if beat == Beat::Lost {
            self.flood = 1.0;
        }
        self.beat = beat;
        self.beat_t = 0.0;
        self.quiet = 0.0;
    }
}

impl Beat {
    /// Where the beat happens: a place to stand and the way to face
    /// (positive right from -Z), for pictures and test runs.
    pub fn spot(self) -> (Vec3, f32) {
        use std::f32::consts::FRAC_PI_2;
        match self {
            Beat::Arrive | Beat::Balloons | Beat::Haul => (level::START, 0.0),
            Beat::Rule | Beat::Return | Beat::Incident => (level::START, FRAC_PI_2),
            Beat::River | Beat::Hauling | Beat::Saved | Beat::Lost => (level::HAUL_SPOT, FRAC_PI_2),
        }
    }
}
