//! Holodeck's simulation: the arrival, the first deck and the river
//! beyond it.
//!
//! The hands, the pen, the bow, the rope arrow and every hit are the
//! playground's (`vp_sim`), built here in a level of the game's own
//! (`level`). This crate adds the game: the story's beats and who says
//! what (`lines`), the people of the pavilion (`people`), the way the
//! watch points (`route`), what the deck makes and unmakes, the flood and
//! the log that stops it. No engine, clock or randomness: the client hands
//! [`Game::advance`] the controllers each frame and draws what it says;
//! the tests drive it headless.
//!
//! # What a client does with Level 1
//!
//! `Game::new` starts [`Chapter::Arrival`] at [`Beat::Descent`]. What the
//! game leaves to its client:
//!
//! - **The shuttle comes down.** To the simulation the shuttle has
//!   landed from the first frame: its cabin is fixed pieces of the level,
//!   and the player stands in it (`level::CABIN_START`, facing
//!   `level::CABIN_YAW`) with hands that meet its walls, its windows and
//!   its hatch. The descent is only where that cabin is *shown*: while
//!   [`Game::descent`] is `Some(offset)`, the client draws the cabin and
//!   what rides in it (`level::parts` tagged `Shuttle`/`ShuttleGlass`, the
//!   hatch prop, the player's two hands) moved by `offset`, and looks from
//!   a head moved by `offset`; or, which is the same picture, leaves those
//!   alone and draws everything else moved by `-offset`. `advance` takes
//!   the head and hands in the simulation's frame, the landed one; a
//!   client that has moved its rig by `offset` passes its input through
//!   [`Game::landed_input`] first. (Sound, fog and weather want the head
//!   where it is shown: up in the air.)
//! - **Moving.** No arc is thrown while [`Game::may_teleport`] is false,
//!   and a landing is taken only if [`Game::may_land`] says so (a shut
//!   door is real to hands and arrows, but `vp_sim`'s arc knows only the
//!   level's fixed pieces).
//! - **Drawn from the game**: the hatch and Deck 7's door are props
//!   (`props.hatch`, `props.door`: draw them at `sim.prop_pose`, or leave
//!   them to the prop renderer); the ink on the sheet is `sim.strokes()`
//!   in `level::SHEET`'s plane; [`Game::clerk`], [`Game::people`], the
//!   watch on `Game::watch`'s wrist at `level::WRIST` with its arrow along
//!   [`Game::waypoint`]; before the watch is on, a marker in the world at
//!   [`Game::marker_hint`]. The threshold's light and anything else of the
//!   Rule's is drawn only when [`Game::rule_runs`].
//! - **The end**: [`Game::day_report`] is `Some` when the day is done and
//!   said; [`Game::next_module`] carries on into the rope lesson.

pub mod level;
pub mod lines;
pub mod people;
pub mod route;
pub mod sign;

use std::collections::VecDeque;

use glam::{Vec2, Vec3};
pub use vp_sim;
use vp_sim::{Event, Input, LEFT, Pose, RIGHT, Sim, Tuning};

use level::Props;
use lines::{Line, duration, line};
pub use people::{Person, PersonKind};
pub use route::Waypoint;

/// Which part of the story a game plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Chapter {
    /// Level 1: the shuttle, the pavilion, signing in, the watch, and
    /// archery in Deck 7. Nothing goes wrong and the Rule is not in it.
    /// From [`Beat::Descent`] to [`Beat::DayDone`]; [`Game::next_module`]
    /// carries on from there.
    Arrival,
    /// The first chapter as it was built: Deck 7's three lessons, the
    /// Rule, the incident and the river, from [`Beat::Arrive`]. For later
    /// in the story.
    Deck7,
}

impl Chapter {
    /// From its name in a test run's options (`chapter=deck7`).
    pub fn named(name: &str) -> Option<Chapter> {
        Some(match name {
            "arrival" => Chapter::Arrival,
            "deck7" => Chapter::Deck7,
            _ => return None,
        })
    }

    /// The beat it starts at.
    pub const fn first(self) -> Beat {
        match self {
            Chapter::Arrival => Beat::Descent,
            Chapter::Deck7 => Beat::Arrive,
        }
    }
}

/// Where the story is, in the order it goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Beat {
    /// In the shuttle's cabin, coming down ([`Game::descent`]). Nothing
    /// to do but look. Ends a moment after touchdown, when the hatch
    /// opens.
    Descent,
    /// Out of the hatch, down the path, through the glass doors. Ends
    /// when the head is inside the atrium.
    Disembark,
    /// At the desk: take the pen, put an X on the sheet
    /// ([`Game::signed`]).
    SignIn,
    /// The watch is on the desk: press it to the other wrist
    /// ([`Game::watch`]).
    Watch,
    /// Follow the watch's arrow to Deck 7 ([`Game::waypoint`]). Ends when
    /// the head is inside the deck.
    FindDeck,
    /// Arrived in Deck 7: take the bow from the bench.
    Arrive,
    /// Pop the three balloons.
    Balloons,
    /// Level 1 is over: the guide says so, the program ends and takes its
    /// things, the door opens ([`Game::day_report`]). Only
    /// [`Chapter::Arrival`] stops here; [`Game::next_module`] goes on.
    DayDone,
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
            Beat::Descent => "Stand by for landing.",
            Beat::Disembark => "Go through the glass doors.",
            Beat::SignIn => "Take the pen. Put an X on the sheet.",
            Beat::Watch => "Press the watch to your other wrist.",
            Beat::FindDeck => "Raise the watch. Follow its arrow to Deck 7.",
            Beat::Arrive => "Take the bow from the bench.",
            Beat::Balloons => "Pop the three balloons.",
            Beat::DayDone => "That is day one.",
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

    /// The line said again when nothing has happened for a while, and by
    /// the menu's "say that again".
    const fn hint(self) -> Option<&'static str> {
        match self {
            Beat::Descent => Some("hint.descent"),
            Beat::Disembark => Some("hint.disembark"),
            Beat::SignIn => Some("hint.signin"),
            Beat::Watch => Some("hint.watch"),
            Beat::FindDeck => Some("hint.finddeck"),
            Beat::Arrive => Some("hint.bow"),
            Beat::Balloons => Some("hint.balloons"),
            Beat::DayDone => Some("done.2"),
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
            "descent" => Beat::Descent,
            "disembark" => Beat::Disembark,
            "signin" => Beat::SignIn,
            "watch" => Beat::Watch,
            "finddeck" => Beat::FindDeck,
            "arrive" => Beat::Arrive,
            "balloons" => Beat::Balloons,
            "daydone" => Beat::DayDone,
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
    /// The deck unmade prop `prop` at `at`: it crossed the threshold, or
    /// (in Level 1, the only time) its program ended and took it back.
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
    /// The shuttle is down on the pad ([`Game::descent`] is zero from
    /// here): a bump.
    Touchdown,
    /// The shuttle's hatch begins to open ([`Game::hatch`]).
    HatchOpened,
    /// The mark on the sheet is accepted: `tidy` if it was an X, not if
    /// the clerk let it pass.
    Signed {
        tidy: bool,
    },
    /// The clerk puts the watch on the desk, at `at`.
    WatchOut {
        at: Vec3,
    },
    /// The watch is on hand `hand`'s wrist, to stay.
    WatchOn {
        hand: usize,
    },
    /// Deck 7's door begins to open or to shut ([`Game::door`]).
    Door {
        open: bool,
    },
    /// Deck 7's program ended: its things were taken back (a
    /// [`GameEvent::Dissolved`] each, this frame).
    ProgramEnded,
    /// Prop `prop` was put back where it belongs, at `at`, without a
    /// word: a pen or a watch dropped on the floor, back on the desk; in
    /// Level 1, a thing of the deck's that got out of it.
    PutBack {
        prop: usize,
        at: Vec3,
    },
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

/// From touchdown to the hatch beginning to open, s; how long the hatch
/// takes, and Deck 7's door, s.
pub const HATCH_AFTER: f32 = 1.6;
pub const HATCH_SECS: f32 = 1.5;
pub const DOOR_SECS: f32 = 1.0;
/// How near the desk the clerk asks for the X, m.
pub const ASK_WITHIN: f32 = 4.0;
/// How long the pen is off the sheet (or still on it) before what is
/// there is judged as an attempt, s; and how much ink the clerk lets pass
/// once a second attempt was no X, m.
pub const SIGN_PAUSE: f32 = 2.5;
pub const SIGN_LENIENT: f32 = 0.2;
/// How near the other wrist (`level::WRIST`) the held watch is pressed to
/// go on, m.
pub const WATCH_ON_WITHIN: f32 = 0.1;
/// How long a pen or a watch lies off the desk before it is put back, s.
pub const PUT_BACK_AFTER: f32 = 3.0;
/// How near Deck 7's arch whoever is due there comes for its door to
/// open, m.
pub const DOOR_OPENS_WITHIN: f32 = 4.5;
/// How near the clerk a teleport may not land, m.
const CLERK_ROOM: f32 = 0.6;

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

/// Level 1's day, for its end card ([`Game::day_report`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DayReport {
    /// From touchdown to the third balloon, s.
    pub secs: f32,
    /// Arrows loosed.
    pub arrows: u32,
    /// Balloons popped.
    pub balloons: u32,
    /// The mark on the sheet was an X (not one the clerk let pass).
    pub tidy_x: bool,
}

/// The clerk at the sign-in desk, as drawn ([`Game::clerk`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClerkView {
    /// The feet, behind the desk.
    pub at: Vec3,
    /// Facing the doors, turned a little toward the player when they are
    /// in the atrium.
    pub yaw: f32,
    pub speaking: bool,
    /// Calling a new arrival over: an arm up, until they come to the desk.
    pub hailing: bool,
    /// The watch is on the desk, not yet picked up: a hand toward it.
    pub offering: bool,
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
    /// Which chapter this game began as, and whether Level 1's rules
    /// still hold (the door shut on a running program, nothing unmade at
    /// it, not a word about the Rule): until [`Game::next_module`].
    chapter: Chapter,
    level_one: bool,
    /// The pavilion's crowd (Level 1), and the way to Deck 7.
    people: people::People,
    net: route::Net,
    /// When the shuttle touched down (the game's time).
    touchdown: Option<f32>,
    /// The hatch and Deck 7's door: how far open (0 to 1, before easing)
    /// and which way they are going.
    hatch: f32,
    hatch_open: bool,
    door: f32,
    door_open: bool,
    /// Signing in: asked for the X; the mark accepted, and as an X; the
    /// ink's revision last seen and how long it has been still; the
    /// revision and the ink (m) at the last judgement, and how many there
    /// have been.
    asked: bool,
    signed: bool,
    tidy: bool,
    ink_seen: u64,
    ink_still: f32,
    ink_judged: u64,
    ink_judged_len: f32,
    attempts: u32,
    /// The hand whose wrist the watch is on.
    watch: Option<usize>,
    /// How long the pen and the watch have lain off the desk, s.
    astray: [f32; 2],
    /// Arrows loosed in all.
    loosed: u32,
    /// Deck 7's program has ended, and when the third balloon went.
    ended: bool,
    done_at: Option<f32>,
    /// The least way left to where the beat wants the player, m: getting
    /// nearer is progress, and puts off the hint.
    progress: f32,
    /// Where the watch's arrow points, and when that was last worked out.
    waypoint: Option<Waypoint>,
    waypoint_t: f32,
    /// What happened during the last `advance`.
    pub events: Vec<GameEvent>,
}

impl Game {
    /// The whole game from its start: Level 1 ([`Chapter::Arrival`]).
    pub fn new(tuning: Tuning) -> Self {
        Self::chapter(tuning, Chapter::Arrival)
    }

    /// A game that plays `chapter`, from its first beat
    /// ([`Chapter::first`]). The world is the same in both; in
    /// [`Chapter::Deck7`] the pavilion is empty of people, the shuttle
    /// stands open on its pad, and Deck 7 has no door.
    pub fn chapter(mut tuning: Tuning, chapter: Chapter) -> Self {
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
        // The door and the hatch are the game's to move: slabs that hands
        // and arrows meet, and no glove calls.
        let arrival = chapter == Chapter::Arrival;
        let open = if arrival { 0.0 } else { 1.0 };
        sim.fix_prop(props.hatch, level::hatch_pose(open));
        sim.set_callable(props.hatch, false);
        sim.set_callable(props.door, false);
        if arrival {
            sim.fix_prop(props.door, level::door_pose(open));
        } else {
            sim.vanish(props.door);
        }
        let mut game = Self {
            sim,
            props,
            beat: chapter.first(),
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
            chapter,
            level_one: arrival,
            people: people::People::new(),
            net: route::Net::to_deck7(),
            touchdown: None,
            hatch: open,
            hatch_open: !arrival,
            door: open,
            door_open: !arrival,
            asked: false,
            signed: false,
            tidy: false,
            ink_seen: 0,
            ink_still: 0.0,
            ink_judged: 0,
            ink_judged_len: 0.0,
            attempts: 0,
            watch: None,
            astray: [0.0; 2],
            loosed: 0,
            ended: false,
            done_at: None,
            progress: f32::INFINITY,
            waypoint: None,
            waypoint_t: -1.0,
            events: Vec::new(),
        };
        let first: &[&str] = if arrival {
            &["pilot.1", "pilot.2"]
        } else {
            &["arrive.1", "arrive.2", "arrive.3"]
        };
        for id in first {
            game.say(id);
        }
        game
    }

    pub fn beat(&self) -> Beat {
        self.beat
    }

    /// The chapter this game began as.
    pub fn chapter_played(&self) -> Chapter {
        self.chapter
    }

    /// Whether the Rule is in the story yet: what the deck makes is
    /// unmade at its door, and the guide says so. False all through Level
    /// 1 (until [`Game::next_module`]), where a client draws no threshold
    /// light and nothing dissolves at the arch.
    pub fn rule_runs(&self) -> bool {
        !self.level_one
    }

    /// The shuttle on its way down: how far from its landed place the
    /// cabin, and everything in it, is to be shown this frame
    /// (`level::descent`: from 40 m up and 60 m back, down a straight
    /// line, slowing all the way, with no rotation in it). `Some` all
    /// through [`Beat::Descent`] (zero from [`GameEvent::Touchdown`] on),
    /// `None` after. The simulation itself is not moved by it: the
    /// player's head and hands are in the landed cabin throughout, which
    /// is why a hand can lean on a window on the way down, and why
    /// nothing on the ground minds a player who is, to the eye, in the
    /// sky.
    pub fn descent(&self) -> Option<Vec3> {
        (self.beat == Beat::Descent).then(|| level::descent(self.beat_t))
    }

    /// For a client that moves its rig by [`Game::descent`]: the input it
    /// reads from that rig, brought into the simulation's frame (the
    /// offset taken off the head and both controllers), to hand to
    /// [`Game::advance`]. With no descent it is the input unchanged.
    pub fn landed_input(&self, input: &Input) -> Input {
        let Some(offset) = self.descent() else {
            return *input;
        };
        let mut out = *input;
        out.head.position -= offset;
        for hand in &mut out.hands {
            if let Some(pose) = &mut hand.pose {
                pose.position -= offset;
            }
        }
        out
    }

    /// Whether the player may teleport at all: not in the shuttle on its
    /// way down, before the hatch opens.
    pub fn may_teleport(&self) -> bool {
        self.beat != Beat::Descent
    }

    /// Whether a teleport from where the head is may land at `at` (a
    /// landing `vp_sim`'s arc found good): not across Deck 7's door while
    /// it is anything but open, in or out; not on the clerk; nowhere
    /// while [`Game::may_teleport`] is false.
    pub fn may_land(&self, at: Vec3) -> bool {
        if !self.may_teleport() {
            return false;
        }
        let head = self.sim.head().position;
        let there = at + Vec3::Y;
        if self.door < 1.0 && level::in_deck(head) != level::in_deck(there) {
            return false;
        }
        let clerk = at - level::CLERK;
        !(self.chapter == Chapter::Arrival && Vec2::new(clerk.x, clerk.z).length() < CLERK_ROOM)
    }

    /// The shuttle's hatch: 0 shut, 1 open (eased over [`HATCH_SECS`]).
    /// The slab itself is `props.hatch`, at `level::hatch_pose` of this.
    pub fn hatch(&self) -> f32 {
        ease(self.hatch)
    }

    /// Deck 7's door: 0 shut, 1 open (eased over [`DOOR_SECS`]). In Level
    /// 1 it is shut until the player, watch on, comes for their lesson;
    /// shut again while the program runs (from the bow in hand to
    /// [`GameEvent::ProgramEnded`]), opening only to let back in a player
    /// who has got outside it; and open afterwards. The slab is
    /// `props.door`, at `level::door_pose` of this. In [`Chapter::Deck7`]
    /// there is no door: always 1.
    pub fn door(&self) -> f32 {
        ease(self.door)
    }

    /// Whether the mark on the sheet has been accepted.
    pub fn signed(&self) -> bool {
        self.signed
    }

    /// The hand (`vp_sim::LEFT`/`RIGHT`) whose wrist the watch is on, once
    /// it is: drawn at that hand's `level::WRIST`. `None` before, and all
    /// through [`Chapter::Deck7`].
    pub fn watch(&self) -> Option<usize> {
        self.watch
    }

    /// Where the watch's arrow should point now, once the watch is on:
    /// the next point of the way to where the player is due, one they can
    /// walk straight to from where they stand (never through a wall), or
    /// the place itself (`last`). To Deck 7 in [`Beat::FindDeck`] and for
    /// whoever wanders off before taking the bow; the bench with the bow
    /// for whoever is in the deck without it. `None` with no watch, and
    /// when there is nowhere to be sent (the balloons, the day done, the
    /// first chapter). Worked out ten times a second.
    pub fn waypoint(&self) -> Option<Waypoint> {
        self.waypoint
    }

    /// Before the watch is on: where the client should mark the thing the
    /// player has been told about, in the world. The glass doors' middle
    /// in [`Beat::Disembark`]; the pen until it is in a hand and then the
    /// sheet, in [`Beat::SignIn`]; the watch on the desk in
    /// [`Beat::Watch`]. `None` otherwise: from [`Beat::FindDeck`] the
    /// watch's arrow has it ([`Game::waypoint`]), and in the deck the
    /// client marks the bench and the balloons as it always has.
    pub fn marker_hint(&self) -> Option<Vec3> {
        if !self.level_one {
            return None;
        }
        let held =
            |p: usize| self.sim.holding(LEFT) == Some(p) || self.sim.holding(RIGHT) == Some(p);
        match self.beat {
            Beat::Disembark => Some(Vec3::new(
                0.5 * (level::DOORS_X.0 + level::DOORS_X.1),
                1.3,
                level::ATRIUM.0.y,
            )),
            Beat::SignIn if held(self.props.pen) => Some(level::SHEET.center),
            Beat::SignIn => Some(self.sim.prop_pose(self.props.pen).position),
            Beat::Watch if !held(self.props.watch) => {
                Some(self.sim.prop_pose(self.props.watch).position)
            }
            _ => None,
        }
    }

    /// The clerk at the desk; `None` in [`Chapter::Deck7`].
    pub fn clerk(&self) -> Option<ClerkView> {
        if self.chapter != Chapter::Arrival {
            return None;
        }
        let head = self.sim.head().position;
        let to = head - level::CLERK;
        let watch = self.props.watch;
        Some(ClerkView {
            at: level::CLERK,
            yaw: if level::in_atrium(head) {
                level::CLERK_YAW + to.x.atan2(-to.z).clamp(-1.2, 1.2)
            } else {
                level::CLERK_YAW
            },
            speaking: self
                .saying
                .is_some_and(|s| s.line.speaker == lines::Speaker::Clerk),
            hailing: self.beat == Beat::SignIn && !self.asked,
            offering: self.beat == Beat::Watch
                && self.sim.holding(LEFT) != Some(watch)
                && self.sim.holding(RIGHT) != Some(watch),
        })
    }

    /// The pavilion's crowd this frame: the walkers, then the pairs who
    /// stand and talk (`people`). Empty in [`Chapter::Deck7`]. They have
    /// no colliders; an arrow goes through them.
    pub fn people(&self) -> &[Person] {
        if self.chapter == Chapter::Arrival {
            self.people.people()
        } else {
            &[]
        }
    }

    /// Level 1's day, once it is done and everyone has finished speaking:
    /// what the end card reads from.
    pub fn day_report(&self) -> Option<DayReport> {
        if self.beat != Beat::DayDone
            || !self.ended
            || self.saying.is_some()
            || !self.queue.is_empty()
        {
            return None;
        }
        Some(DayReport {
            secs: (self.done_at.unwrap_or(self.time) - self.touchdown.unwrap_or(0.0)).max(0.0),
            arrows: self.loosed,
            balloons: self.popped.iter().filter(|&&p| p).count() as u32,
            tidy_x: self.tidy,
        })
    }

    /// From [`Beat::DayDone`], on into what comes later: the rope lesson
    /// ([`Beat::Haul`]) and from there the first chapter as it is, the
    /// Rule and all. The deck makes the bow again on its bench and the
    /// case on its gantry; the door stays open. Whether it did (false
    /// anywhere but at [`Beat::DayDone`]).
    pub fn next_module(&mut self) -> bool {
        if self.beat != Beat::DayDone {
            return false;
        }
        if !self.ended {
            self.end_program();
        }
        self.level_one = false;
        self.queue.clear();
        self.saying = None;
        self.sim.set_callable(self.props.bow, true);
        self.make(self.props.bow);
        self.make(self.props.case);
        for id in ["module.bow", "rope.1", "rope.2", "rope.3"] {
            self.say(id);
        }
        self.misses = 0;
        self.to(Beat::Haul);
        true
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
        self.progress = f32::INFINITY;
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

    /// One frame: `dt` seconds with the head and the controllers at
    /// `input`, in the simulation's frame (during [`Beat::Descent`] that
    /// is the landed cabin's: [`Game::landed_input`]).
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
        self.pavilion(dt);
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
        if self.level_one {
            self.keep_in();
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

    /// Level 1 has no Rule to show: its door is shut while the program
    /// runs, and a thing of the deck's that gets outside all the same (a
    /// player can walk through a door that is only light and slab) is put
    /// back where the deck keeps it, without a shimmer or a word. The bow
    /// answers a glove only from inside the deck.
    fn keep_in(&mut self) {
        let inside = level::in_deck(self.sim.head().position);
        self.sim.set_callable(self.props.bow, inside);
        for i in self.deck_made() {
            if self.sim.is_stashed(i) || level::deck_keeps(self.sim.prop_pose(i).position) {
                continue;
            }
            if self.props.balloons.contains(&i) {
                self.sim.show_prop(i);
            } else {
                self.sim.put_back(i);
            }
            let at = self.sim.prop_pose(i).position;
            self.events.push(GameEvent::PutBack { prop: i, at });
        }
    }

    /// Deck 7's program ends: it takes back whatever of its own is about
    /// (the bow from the hand, arrows where they stuck), and the door
    /// opens.
    fn end_program(&mut self) {
        self.ended = true;
        for i in self.deck_made() {
            if self.sim.is_stashed(i) {
                continue;
            }
            let at = self.sim.prop_pose(i).position;
            self.sim.vanish(i);
            self.shimmers.push(Shimmer {
                at,
                age: 0.0,
                made: false,
            });
            self.events.push(GameEvent::Dissolved { prop: i, at });
        }
        self.events.push(GameEvent::ProgramEnded);
        self.set_door(true);
    }

    /// Sends Deck 7's door open or shut.
    fn set_door(&mut self, open: bool) {
        if self.door_open != open {
            self.door_open = open;
            self.events.push(GameEvent::Door { open });
        }
    }

    /// The welcome, to whoever has just come into Deck 7 for their lesson.
    fn enter_deck(&mut self) {
        self.set_door(true);
        self.say_now("arrive.1");
        self.say("arrive.2");
        self.say("arrive.3");
        self.to(Beat::Arrive);
    }

    /// The sign-in desk: the clerk asks, and judges what is put on the
    /// sheet. An X (`sign::is_x`) is taken the moment the pen leaves it.
    /// Anything else is an attempt once the ink has been still for
    /// [`SIGN_PAUSE`]: the first gets a remark, and from the second on
    /// whatever is there is let pass if it comes to [`SIGN_LENIENT`] of
    /// ink.
    fn sign_in(&mut self, dt: f32) {
        let head = self.sim.head().position;
        let to_desk = head - level::SIGN_SPOT;
        if !self.asked && Vec2::new(to_desk.x, to_desk.z).length() < ASK_WITHIN {
            self.asked = true;
            self.say("desk.ask");
        }
        let rev = self.sim.ink_rev();
        if rev != self.ink_seen {
            self.ink_seen = rev;
            self.ink_still = 0.0;
            // Someone writing is not someone lost.
            self.asked = true;
            self.quiet = 0.0;
        } else {
            self.ink_still += dt;
        }
        let lifted = self
            .sim
            .events
            .iter()
            .any(|e| matches!(e, Event::Stroke { .. }));
        let due = self.ink_seen != self.ink_judged && self.ink_still >= SIGN_PAUSE;
        if !lifted && !due {
            return;
        }
        let strokes = self.sim.strokes();
        if sign::is_x(strokes) {
            self.accept(true);
            return;
        }
        if !due {
            return;
        }
        // Judged once for each time the ink comes to rest; a speck more
        // of it is not another attempt.
        self.ink_judged = self.ink_seen;
        let ink = sign::ink(strokes);
        if ink - self.ink_judged_len < 0.02 {
            return;
        }
        self.ink_judged_len = ink;
        self.attempts += 1;
        if self.attempts >= 2 && ink >= SIGN_LENIENT {
            self.accept(false);
        } else if self.attempts == 1 {
            self.say_now("desk.mark");
        }
    }

    /// The mark is accepted, and the clerk puts the watch on the desk.
    fn accept(&mut self, tidy: bool) {
        self.signed = true;
        self.tidy = tidy;
        self.events.push(GameEvent::Signed { tidy });
        self.say_now(if tidy { "desk.signed" } else { "desk.close" });
        self.say("desk.watch.1");
        self.say("desk.watch.2");
        self.sim.show_prop(self.props.watch);
        self.events.push(GameEvent::WatchOut {
            at: level::WATCH_SPOT,
        });
        self.to(Beat::Watch);
    }

    /// The watch, held, pressed to the other hand's wrist, goes on it.
    /// The wrist is the controller's (where the player holds their arm),
    /// not the hand's body, which the watch itself may be pushing about.
    fn wear(&mut self) {
        let watch = self.props.watch;
        let hands = self.sim.hand_views();
        for h in [LEFT, RIGHT] {
            if self.sim.holding(h) != Some(watch) {
                continue;
            }
            let Some(other) = hands[1 - h].target else {
                continue;
            };
            let wrist = other.apply(level::WRIST);
            let held = self.sim.prop_pose(watch).position;
            let meant = hands[h]
                .target
                .map_or(held, |t| t.apply(vp_sim::GRAB_POINT));
            if (held - wrist).length().min((meant - wrist).length()) < WATCH_ON_WITHIN {
                self.sim.vanish(watch);
                self.watch = Some(1 - h);
                self.events.push(GameEvent::WatchOn { hand: 1 - h });
                self.say_now("desk.on");
                self.to(Beat::FindDeck);
                return;
            }
        }
    }

    /// The pen and the watch: dropped on the floor or carried off and
    /// left, they are back on the desk a few seconds later, and the clerk
    /// says so the first time it is the thing the player needs. (The
    /// gloves fetch them too.)
    fn tidy_desk(&mut self, dt: f32) {
        let things = [
            (self.props.pen, self.beat == Beat::SignIn, level::PEN_SPOT),
            (
                self.props.watch,
                self.beat == Beat::Watch,
                level::WATCH_SPOT,
            ),
        ];
        for (k, (prop, wanted, home)) in things.into_iter().enumerate() {
            let held =
                self.sim.holding(LEFT) == Some(prop) || self.sim.holding(RIGHT) == Some(prop);
            let at = self.sim.prop_pose(prop).position;
            let off = at.y < level::DESK_TOP - 0.15
                || Vec2::new(at.x - home.x, at.z - home.z).length() > 1.2;
            if held || !off || self.sim.is_stashed(prop) {
                self.astray[k] = 0.0;
                continue;
            }
            self.astray[k] += dt;
            if self.astray[k] > PUT_BACK_AFTER {
                self.astray[k] = 0.0;
                self.sim.show_prop(prop);
                self.events.push(GameEvent::PutBack { prop, at: home });
                if wanted {
                    self.react("desk.dropped");
                }
            }
        }
    }

    /// The pavilion's own business each frame: the hatch and the door on
    /// their way, the desk kept tidy, the crowd, the watch's arrow.
    fn pavilion(&mut self, dt: f32) {
        if self.chapter != Chapter::Arrival {
            return;
        }
        let head = self.sim.head().position;
        let inside = level::in_deck(head);
        if self.level_one {
            // The door: shut until the player is due and comes for it,
            // shut on a running program (but for someone shut out of it),
            // open before the lesson starts and after it ends.
            let open = match self.beat {
                Beat::FindDeck => {
                    let arch = Vec2::new(level::THRESHOLD_X - head.x, 1.0 - head.z);
                    self.door_open || arch.length() < DOOR_OPENS_WITHIN
                }
                Beat::Arrive => true,
                Beat::Balloons => !inside,
                Beat::DayDone => self.ended || !inside,
                _ => false,
            };
            self.set_door(open);
            self.tidy_desk(dt);
        }
        for (prop, at, open, secs, pose) in [
            (
                self.props.hatch,
                &mut self.hatch,
                self.hatch_open,
                HATCH_SECS,
                level::hatch_pose as fn(f32) -> Pose,
            ),
            (
                self.props.door,
                &mut self.door,
                self.door_open,
                DOOR_SECS,
                level::door_pose as fn(f32) -> Pose,
            ),
        ] {
            let want = if open { 1.0 } else { 0.0 };
            if *at != want {
                *at = if open {
                    (*at + dt / secs).min(1.0)
                } else {
                    (*at - dt / secs).max(0.0)
                };
                self.sim.move_fixed(prop, pose(ease(*at)));
            }
        }
        // The crowd minds the player once they are on the ground: until
        // the shuttle is down there is nobody in it to mind.
        let player = (self.beat != Beat::Descent).then_some(Vec2::new(head.x, head.z));
        self.people.step(dt, player);
        if self.time - self.waypoint_t >= 0.1
            || self.events.iter().any(|e| matches!(e, GameEvent::Beat(_)))
        {
            self.waypoint_t = self.time;
            self.waypoint = self.find_waypoint();
        }
        // Getting nearer to where the beat wants them is progress.
        let left = match self.beat {
            Beat::Disembark => {
                let doors = self.marker_hint().unwrap_or(head) - head;
                Some(Vec2::new(doors.x, doors.z).length())
            }
            Beat::FindDeck => Some(self.net.toward(head).left),
            _ => None,
        };
        if let Some(left) = left
            && left < self.progress - 1.5
        {
            self.progress = left;
            self.quiet = 0.0;
        }
    }

    fn find_waypoint(&self) -> Option<Waypoint> {
        self.watch?;
        if !self.level_one {
            return None;
        }
        let head = self.sim.head().position;
        match self.beat {
            Beat::Arrive if level::in_deck(head) => {
                let bench = Vec3::new(level::BENCH.x, level::BENCH_TOP, level::BENCH.z);
                Some(Waypoint {
                    at: bench,
                    name: "THE BOW",
                    last: true,
                    left: Vec2::new(bench.x - head.x, bench.z - head.z).length(),
                })
            }
            Beat::FindDeck | Beat::Arrive => Some(self.net.toward(head)),
            _ => None,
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
            Beat::Descent => {
                // Nothing to nag about on the way down.
                self.quiet = 0.0;
                if self.touchdown.is_none() && self.beat_t >= level::DESCENT_SECS {
                    self.touchdown = Some(self.time);
                    self.events.push(GameEvent::Touchdown);
                    self.say_now("pilot.down");
                }
                if self.touchdown.is_some_and(|t| self.time - t >= HATCH_AFTER) {
                    self.hatch_open = true;
                    self.events.push(GameEvent::HatchOpened);
                    self.say("pilot.go");
                    self.to(Beat::Disembark);
                }
            }
            Beat::Disembark => {
                if level::in_atrium(head) {
                    self.say_now("desk.hail");
                    self.to(Beat::SignIn);
                }
            }
            Beat::SignIn => self.sign_in(dt),
            Beat::Watch => {
                let watch = self.props.watch;
                if self
                    .sim
                    .events
                    .iter()
                    .any(|e| matches!(*e, Event::Grab { prop, .. } if prop == watch))
                {
                    self.quiet = 0.0;
                }
                self.wear();
            }
            Beat::FindDeck => {
                if inside {
                    self.enter_deck();
                }
            }
            Beat::Arrive => {
                // Out of the door before the lesson: she says so, and
                // does not go on about a bench that is not beside them.
                // (Not in Level 1, where out of the door is only out of
                // the door.)
                self.out_early = if inside { 0.0 } else { self.out_early + dt };
                if self.out_early > 1.0 && !self.level_one {
                    self.react("arrive.out");
                }
                if self.has_bow() {
                    self.say_now("bow.1");
                    if self.level_one {
                        // The program runs from here: the door shuts on
                        // it, and she says that is all it is.
                        self.set_door(false);
                        self.say("door.shut");
                    }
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
                    if self.level_one {
                        // That is the first day: she says so, and the
                        // program ends as she does.
                        self.say("done.1");
                        self.say("done.2");
                        self.done_at = Some(self.time);
                        self.to(Beat::DayDone);
                    } else {
                        for id in ["rope.1", "rope.2", "rope.3"] {
                            self.say(id);
                        }
                        self.make(self.props.case);
                        self.to(Beat::Haul);
                    }
                }
            }
            Beat::DayDone => {
                if !self.ended && self.said.contains(&"done.2") {
                    self.end_program();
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
                    self.loosed += 1;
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
            Beat::Arrive if self.level_one && !inside => "Go into Deck 7.",
            Beat::Balloons if self.level_one && !inside => "Go back into Deck 7.",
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
                // The day's last line is not nagged with.
                if self.quiet > HINT_AFTER
                    && self.beat != Beat::DayDone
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
    /// ([`Beat::spot`]), and the bow still waits on its bench (but at
    /// [`Beat::DayDone`], where the program has taken it). In a
    /// [`Chapter::Arrival`] game a beat from [`Beat::Haul`] on is as after
    /// [`Game::next_module`]; Level 1's own beats (before
    /// [`Beat::Arrive`]) are only for such a game.
    pub fn skip_to(&mut self, beat: Beat) {
        self.queue.clear();
        self.saying = None;
        let p = self.props.clone();
        if self.chapter == Chapter::Arrival {
            self.level_one = beat < Beat::Haul;
            if beat > Beat::Descent {
                self.touchdown.get_or_insert(self.time);
                self.hatch_open = true;
                self.hatch = 1.0;
                self.sim.fix_prop(p.hatch, level::hatch_pose(1.0));
            }
            if beat >= Beat::Watch {
                self.asked = true;
                self.signed = true;
                self.tidy = true;
            }
            if beat == Beat::Watch {
                self.sim.show_prop(p.watch);
            } else if beat > Beat::Watch {
                self.sim.vanish(p.watch);
                self.watch.get_or_insert(LEFT);
            }
            // The door as that beat has it, without the sound of it.
            self.door_open = beat == Beat::Arrive || beat >= Beat::DayDone;
            self.door = if self.door_open { 1.0 } else { 0.0 };
            self.sim.fix_prop(p.door, level::door_pose(self.door));
            if beat == Beat::DayDone {
                self.popped = [true; 3];
                self.ended = true;
                self.done_at = Some(self.time);
                self.sim.vanish(p.bow);
            }
            self.waypoint_t = -1.0;
        }
        if beat == Beat::Balloons {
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
            Beat::Descent | Beat::Disembark => (level::CABIN_START, level::CABIN_YAW),
            Beat::SignIn | Beat::Watch | Beat::FindDeck => (level::SIGN_SPOT, level::SIGN_YAW),
            Beat::Arrive | Beat::Balloons | Beat::DayDone | Beat::Haul => (level::START, 0.0),
            Beat::Rule | Beat::Return | Beat::Incident => (level::START, FRAC_PI_2),
            Beat::River | Beat::Hauling | Beat::Saved | Beat::Lost => (level::HAUL_SPOT, FRAC_PI_2),
        }
    }
}

/// A door's ease: slow off its stop and slow onto the other.
fn ease(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}
