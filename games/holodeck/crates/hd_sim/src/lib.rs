//! Holodeck's simulation: day one at the Institute.
//!
//! The hands, the pen, the bow, the rope arrow and every hit are the
//! playground's (`vp_sim`), built here in a level of the game's own
//! (`level`). This crate adds the game: the story's beats and who says
//! what (`lines`), the people of the pavilion (`people`), the way the
//! watch points (`route`), Deck 7's program (a range far bigger than the
//! room it runs in) and lunch. No engine, clock or randomness: the client
//! hands [`Game::advance`] the controllers each frame and draws what it
//! says; the tests drive it headless.
//!
//! # What a client does with it
//!
//! `Game::new` starts at [`Beat::Descent`]. What the game leaves to its
//! client:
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
//!   [`Game::landed_input`] first.
//! - **The game moves the player twice**: into Deck 7's program as they
//!   step through its arch, and back into the room's middle when the
//!   program ends (the deck's floor is a treadmill, which nobody says).
//!   Each time it shifts the simulation's hands and what they hold
//!   itself, and says so with [`GameEvent::Moved`]: the client moves its
//!   rig (the tracking space in the world) by the same amount, that
//!   frame, so that the next input comes from where the player now is.
//! - **Moving.** No arc is thrown while [`Game::may_teleport`] is false,
//!   and a landing is taken only if [`Game::may_land`] says so.
//! - **Drawn from the game**: the hatch, Deck 7's door and the gate's are
//!   props (`props.hatch`, `props.door`, `props.gate`); the ink on the
//!   sheet is `sim.strokes()` in `level::SHEET`'s plane; [`Game::clerk`],
//!   [`Game::cook`], [`Game::people`], [`Game::guide`]; the watch on
//!   `Game::watch`'s wrist at `level::WRIST` with its arrow along
//!   [`Game::waypoint`]; before the watch is on, a marker in the world at
//!   [`Game::marker_hint`]. The range (`level::Part::Range`) is drawn
//!   while [`Game::program`] says it runs, fading out as it ends
//!   ([`Game::program_fade`]); the room's grid otherwise. Paper birds are
//!   balloons to the simulation (`Props::bird`), food is blocks
//!   (`Props::food`).
//! - **The end**: [`Game::day_report`] is `Some` when the day is done and
//!   said.

pub mod climb;
pub mod level;
pub mod lines;
pub mod mine;
pub mod people;
pub mod route;
pub mod sign;
pub mod tentacle;

use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};

pub use vp_sim;

use glam::{Vec2, Vec3};
use level::Food;
use vp_sim::{Event, Input, LEFT, Pose, RIGHT, Sim, Tuning};

use lines::{Line, line};
pub use people::{Person, PersonKind};
pub use route::Waypoint;

/// How short of a full draw an arrow may be and pass without a word
/// (against the full draw), how much the last few draws may differ, how
/// many are looked at, and how often the guide reminds, s.
const DRAW_SHORT: f32 = 0.85;
const DRAW_SPREAD: f32 = 0.2;
const DRAWS_KEPT: usize = 4;
const DRAW_TELL_EVERY: f32 = 40.0;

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
    /// Follow the watch's arrow to Deck 7. Ends when the player steps
    /// through its arch, into the program.
    FindDeck,
    /// In the program: take the bow from the bench.
    Arrive,
    /// Pop the first three balloons.
    Balloons,
    /// Down the trail to the meadow; pop three of the balloons drifting
    /// across it.
    Drift,
    /// At the rock: rope arrow the case on top, haul it in to your feet.
    Ledge,
    /// The case let out paper birds: pop three as they circle.
    Birds,
    /// Ring the bell on the ridge.
    Bell,
    /// The program ends: the range goes, the room is there, and the door
    /// opens.
    Reveal,
    /// Follow the watch to the cafeteria.
    Lunch,
    /// Take a tray and put a handful of each food on it.
    Serve,
    /// Sit at a table and eat three handfuls.
    Eat,
    /// Day one is done: the guide says so, and the day's card.
    DayDone,
    /// Day two, Deck 5: the hands are tentacles ([`Game::tentacles`]).
    /// Nothing to do yet but get the feel of them: its training is still
    /// to be designed.
    Tentacles,
    /// Day three, Deck 6: the Yard. Climb, fall, and the line gun
    /// ([`climb`]).
    Climb,
}

impl Beat {
    /// What to do now, in a few words: the watch's line.
    pub const fn objective(self) -> &'static str {
        match self {
            Beat::Descent => "Stand by for landing.",
            Beat::Disembark => "Go through the glass doors.",
            Beat::SignIn => "Take the pen. Put an X on the sheet.",
            Beat::Watch => "Press the watch to your other wrist.",
            Beat::FindDeck => "Raise the watch. Follow its arrow to Deck 7.",
            Beat::Arrive => "Take the bow from the bench.",
            Beat::Balloons => "Pop the three balloons.",
            Beat::Drift => "Pop three drifting balloons.",
            Beat::Ledge => "Rope arrow the case. Haul it in to your feet.",
            Beat::Birds => "Pop three paper birds.",
            Beat::Bell => "Ring the bell on the ridge.",
            Beat::Reveal => "Stand by.",
            Beat::Lunch => "Follow the watch to the cafeteria.",
            Beat::Serve => "Take a tray. A handful of each food on it.",
            Beat::Eat => "Sit at a table. Eat three handfuls.",
            Beat::DayDone => "That is day one.",
            Beat::Tentacles => "Deck 5. Sort the rocks: shiny ore right, dull slag left.",
            Beat::Climb => "Deck 6. Climb to the top of the Yard.",
        }
    }

    /// What is said again after a while with nothing happening.
    pub const fn hint(self) -> Option<&'static str> {
        match self {
            Beat::Descent => Some("hint.descent"),
            Beat::Disembark => Some("hint.disembark"),
            Beat::SignIn => Some("hint.signin"),
            Beat::Watch => Some("hint.watch"),
            Beat::FindDeck => Some("hint.finddeck"),
            Beat::Arrive => Some("hint.bow"),
            Beat::Balloons => Some("hint.balloons"),
            Beat::Drift => Some("hint.drift"),
            Beat::Ledge => Some("hint.rope"),
            Beat::Birds => Some("hint.birds"),
            Beat::Bell => Some("hint.bell"),
            Beat::Lunch => Some("hint.lunch"),
            Beat::Serve => Some("hint.serve"),
            Beat::Eat => Some("hint.eat"),
            Beat::Tentacles => Some("hint.tentacles"),
            Beat::Climb => Some("hint.climb.wall"),
            Beat::Reveal | Beat::DayDone => None,
        }
    }

    /// From its name in a test run's options (`beat=ledge`).
    pub fn named(name: &str) -> Option<Beat> {
        Some(match name {
            "descent" => Beat::Descent,
            "disembark" => Beat::Disembark,
            "signin" => Beat::SignIn,
            "watch" => Beat::Watch,
            "finddeck" => Beat::FindDeck,
            "arrive" => Beat::Arrive,
            "balloons" => Beat::Balloons,
            "drift" => Beat::Drift,
            "ledge" => Beat::Ledge,
            "birds" => Beat::Birds,
            "bell" => Beat::Bell,
            "reveal" => Beat::Reveal,
            "lunch" => Beat::Lunch,
            "serve" => Beat::Serve,
            "eat" => Beat::Eat,
            "daydone" => Beat::DayDone,
            "tentacles" => Beat::Tentacles,
            "climb" => Beat::Climb,
            _ => return None,
        })
    }

    /// Whether the beat is in Deck 7's program.
    pub fn in_program(self) -> bool {
        (Beat::Arrive..=Beat::Bell).contains(&self)
    }

    /// Where the beat happens: a place to stand and the way to face
    /// (positive right from -Z), for pictures and test runs.
    pub fn spot(self) -> (Vec3, f32) {
        match self {
            Beat::Descent | Beat::Disembark => (level::CABIN_START, level::CABIN_YAW),
            Beat::SignIn | Beat::Watch | Beat::FindDeck => (level::SIGN_SPOT, level::SIGN_YAW),
            Beat::Arrive | Beat::Balloons => (level::START, 0.0),
            Beat::Drift => (level::DRIFT_SPOT, level::DRIFT_YAW),
            Beat::Ledge | Beat::Birds => (level::LEDGE_SPOT, level::LEDGE_YAW),
            Beat::Bell => (level::BELL_SPOT, level::BELL_YAW),
            Beat::Reveal | Beat::Lunch => (level::ROOM_MIDDLE, PI / 2.0),
            Beat::Serve => (level::SERVE_SPOT, level::SERVE_YAW),
            Beat::Eat | Beat::DayDone => (level::seat(0), level::SEAT_YAW),
            Beat::Tentacles => (level::DECK5_SPOT, level::DECK5_YAW),
            Beat::Climb => (level::YARD_SPOT, level::YARD_YAW),
        }
    }
}

/// Something the game did, for sound, haptics and the log.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GameEvent {
    /// A line began.
    Said(&'static Line),
    Beat(Beat),
    /// The deck unmade prop `prop` at `at`: its program ended and took it
    /// back.
    Dissolved {
        prop: usize,
        at: Vec3,
    },
    /// The deck made prop `prop` at `at`.
    Made {
        prop: usize,
        at: Vec3,
    },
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
    /// The gate's door, in the program, begins to open or to shut.
    Gate {
        open: bool,
    },
    /// The game moved the player, their hands and what they hold by `by`
    /// (in the world): the client moves its rig by as much, now.
    Moved {
        by: Vec3,
    },
    /// The player stepped through the arch into Deck 7's program.
    ProgramStarted,
    /// At Deck 5's ore belt.
    Mine(mine::MineEvent),
    /// In Deck 6's yard.
    Climb(climb::ClimbEvent),
    /// The program begins to end ([`Game::program_fade`]).
    ProgramEnding,
    /// Deck 7's program ended: its things were taken back (a
    /// [`GameEvent::Dissolved`] each, this frame) and the player stands in
    /// the room.
    ProgramEnded,
    /// The case burst open at `at` and the paper birds flew out.
    BirdsOut {
        at: Vec3,
    },
    /// An arrow rang the bell.
    BellRung {
        at: Vec3,
    },
    /// A hand scooped up `n` bits, mostly of `food`, at `at`.
    Scoop {
        food: Food,
        n: usize,
        at: Vec3,
    },
    /// A handful, mostly of `food`, was let go of at `at`: thrown hard,
    /// or not.
    Splat {
        food: Food,
        at: Vec3,
        hard: bool,
    },
    /// The player ate a bite of `food`, at their mouth.
    Bite {
        food: Food,
        at: Vec3,
    },
    /// Prop `prop` was put back where it belongs, at `at`, without a
    /// word: a pen or a watch dropped on the floor, back on the desk; a
    /// thing of the deck's that got out of the range.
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

/// How long a shimmer lasts, s.
pub const SHIMMER: f32 = 0.7;
/// After this long with nothing said or done, the beat's hint, s.
pub const HINT_AFTER: f32 = 35.0;
/// After touchdown, how long until the hatch begins to open, and how long
/// it takes to open, s; how long a deck door takes.
pub const HATCH_AFTER: f32 = 1.6;
/// How long the game says nothing after it begins, s: time to look
/// round before anyone speaks.
pub const FIRST_WORD: f32 = 6.0;
pub const HATCH_SECS: f32 = 1.5;
pub const DOOR_SECS: f32 = 1.0;
/// How near the desk the clerk asks for the X, m (flat).
pub const ASK_WITHIN: f32 = 4.0;
/// A mark that is not yet an X is judged once the ink has been still this
/// long, s; from the second judgement on, this much ink, m, passes.
pub const SIGN_PAUSE: f32 = 2.5;
pub const SIGN_LENIENT: f32 = 0.2;
/// A held watch this near the other wrist goes on it, m.
pub const WATCH_ON_WITHIN: f32 = 0.1;
/// A pen or watch left off the desk this long goes back on it, s.
pub const PUT_BACK_AFTER: f32 = 3.0;
/// How near Deck 7's arch the door opens for someone due there, m.
pub const DOOR_OPENS_WITHIN: f32 = 4.5;
/// How long after stepping through the gate it shuts behind them, s.
pub const GATE_SHUTS_AFTER: f32 = 1.2;
/// How long the range takes to go when the program ends, s.
pub const ENDING_SECS: f32 = 1.6;
/// The clerk's own floor, m: no landing that near.
const CLERK_ROOM: f32 = 0.6;
/// A rope arrow loosed within this many degrees of the case flies to it.
pub const ROPE_ASSIST: f32 = 3.0;
/// The quiet help for a player who keeps missing: each arrow that finds
/// nothing widens a cone round the marks by this much, up to the most.
/// Never on a first shot.
pub const MISS_ASSIST: f32 = 1.5;
pub const MISS_ASSIST_MOST: f32 = 7.5;
/// The bell is far: it starts with this much of a cone, and each miss
/// adds [`MISS_ASSIST`] on top.
pub const BELL_ASSIST: f32 = 1.5;
/// A case lying this near the feet of whoever hauled it is hauled in, m.
pub const HAULED_IN: f32 = 1.7;
/// How near a stop the player is when they have come to it, m (flat).
pub const AT_STOP: f32 = 6.0;
/// How long the birds take to fly out of the case to their circle, s, and
/// how fast they go round it (radians a second).
pub const BIRDS_OUT_SECS: f32 = 2.5;
pub const BIRDS_TURN: f32 = 0.32;
/// A handful let go of at this speed or more is thrown, m/s.
pub const THROWN: f32 = 2.2;
/// How far from the palm a closing hand gathers food, m, and how much it
/// holds.
pub const SCOOP_REACH: f32 = 0.075;
pub const HANDFUL: usize = 7;
/// How near the mouth food is eaten, m.
pub const MOUTH_REACH: f32 = 0.14;
/// How near a seat (flat) someone is sitting at its table, m.
pub const SEATED: f32 = 0.9;
/// Bites that make a lunch.
pub const BITES: u32 = 3;
/// Bits on the floor before the cook says something.
const MESS: u32 = 4;
/// An open hand this near a heavy thing's direction (radians), this long
/// (s), is trying to call it.
const POINT_CONE: f32 = 0.14;
const POINT_SECS: f32 = 0.8;

/// Day one, for its end card ([`Game::day_report`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DayReport {
    /// From touchdown to the last bite, s.
    pub secs: f32,
    /// Arrows loosed.
    pub arrows: u32,
    /// Targets hit: balloons, drifting balloons and birds.
    pub targets: u32,
    /// The mark on the sheet was an X (not one the clerk let pass).
    pub tidy_x: bool,
    /// Bites eaten, and bits of lunch left on the floor.
    pub bites: u32,
    pub on_floor: u32,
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

/// A line being said and how far through it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Saying {
    pub line: &'static Line,
    pub t: f32,
    pub total: f32,
}

/// The guide as drawn: where its projection stands, which way it faces,
/// and how much of it is there (1 solid, 0 gone). She is in Deck 7: at
/// each stop of the range while the program runs, in the room after it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GuideView {
    pub at: Vec3,
    pub yaw: f32,
    pub presence: f32,
    pub speaking: bool,
}

/// Lunch: the food in the pans and about, the handfuls in the hands,
/// what is on the tray.
#[derive(Clone, Debug, Default)]
struct Lunch {
    /// The bits each hand carries, scooped up.
    hand: [Vec<usize>; 2],
    /// Each hand's grip is closed (with a little give either way).
    closed: [bool; 2],
    /// Where each palm was last frame, for its speed.
    palm_was: [Option<Vec3>; 2],
    /// The next bit of each food to use when its pan wants filling.
    next_bit: [usize; level::FOODS],
    /// Till a pan is filled again, s.
    fill_in: f32,
    /// Each food has been on the tray.
    served: [bool; level::FOODS],
    /// The tray has been taken.
    tray_taken: bool,
    bites: u32,
    /// Bits on the floor.
    on_floor: u32,
}

/// The game.
pub struct Game {
    pub sim: Sim,
    pub props: level::Props,
    beat: Beat,
    /// Since the beat began, and since anything was last said, s.
    beat_t: f32,
    quiet: f32,
    /// Arrows loosed since one last found a mark.
    misses: u32,
    /// When an arrow was last loosed (the simulation's time).
    loosed_at: f32,
    /// The draws of the last few arrows loosed, m, newest last; and when
    /// the player was last reminded to draw to the chin (the game's
    /// time) and how many times.
    draws: VecDeque<f32>,
    draw_told_at: f32,
    draw_told: u32,
    /// A reminder waiting for a quiet moment.
    draw_due: Option<&'static str>,
    /// The first three balloons popped; drifting balloons and birds
    /// popped.
    popped: [bool; 3],
    drift_pops: u32,
    bird_pops: u32,
    /// Which drifters are out of the sky (popped, or gone off on the wind
    /// once enough are), and where each was last frame along its way.
    drift_gone: [bool; level::DRIFTERS],
    drift_x: [f32; level::DRIFTERS],
    /// When the drifters and the birds set off (the game's time).
    drift_t: f32,
    birds_t: f32,
    birds_from: Vec3,
    bird_gone: [bool; level::BIRDS],
    time: f32,
    saying: Option<Saying>,
    queue: VecDeque<&'static Line>,
    shimmers: Vec<Shimmer>,
    /// How long an open hand has pointed at the case, and whether she has
    /// said so.
    pointing: f32,
    told_heavy: bool,
    /// The remarks made once (`react`).
    told: Vec<&'static str>,
    /// How long the case has lain on the ground, s.
    case_down: f32,
    /// The ids of the lines that have begun.
    said: Vec<&'static str>,
    /// The pavilion's crowd, and the ways to Deck 7 and to lunch.
    people: people::People,
    net: route::Net,
    cafe_net: route::Net,
    /// When the shuttle touched down (the game's time).
    touchdown: Option<f32>,
    /// The hatch, Deck 7's door and the gate's: how far open (0 to 1,
    /// before easing) and which way they are going.
    hatch: f32,
    hatch_open: bool,
    door: f32,
    door_open: bool,
    gate: f32,
    gate_open: bool,
    /// The program: running (the player is in it), when it began, and
    /// when it began to end.
    program: bool,
    program_t: f32,
    ending: Option<f32>,
    ended: bool,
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
    /// When the last bite was eaten.
    done_at: Option<f32>,
    lunch: Lunch,
    /// The least way left to where the beat wants the player, m: getting
    /// nearer is progress, and puts off the hint.
    progress: f32,
    /// Where the watch's arrow points, and when that was last worked out.
    waypoint: Option<Waypoint>,
    waypoint_t: f32,
    /// The tentacles where the hands were, in Deck 5 (each grown once
    /// its hand is seen).
    tentacles: [Option<tentacle::Tentacle>; 2],
    /// Deck 5's ore belt.
    mine: mine::Mine,
    /// Deck 6's yard.
    climb: climb::Climb,
    /// What happened during the last `advance`.
    pub events: Vec<GameEvent>,
}

impl Game {
    /// Day one, from the shuttle's descent.
    pub fn new(mut tuning: Tuning) -> Self {
        // A rope arrow all but on the case finds it: the rope is the tool
        // there, the balloons were the test of aim.
        tuning.rope_assist = tuning.rope_assist.max(ROPE_ASSIST);
        let (lvl, props) = level::level();
        let mut sim = Sim::with_level(tuning, &lvl);
        // The gloves fetch what a hand can carry (the bow, an arrow, a
        // tray, food). The case wants a rope; the bell, the doors and the
        // hatch are the game's.
        sim.set_callable(props.case, false);
        sim.set_rope_target(props.case, true);
        for fixed in [props.hatch, props.door, props.gate, props.bell] {
            sim.set_callable(fixed, false);
        }
        // Food is scooped up by the handful (`Game::handfuls`), not held.
        for &b in props.bits.iter().flatten() {
            sim.set_takeable(b, false);
        }
        sim.fix_prop(props.hatch, level::hatch_pose(0.0));
        sim.fix_prop(props.door, level::door_pose(0.0));
        sim.fix_prop(props.gate, level::gate_pose(1.0));
        let mut game = Self {
            sim,
            props,
            beat: Beat::Descent,
            beat_t: 0.0,
            quiet: 0.0,
            misses: 0,
            loosed_at: -10.0,
            draws: VecDeque::new(),
            draw_told_at: -100.0,
            draw_told: 0,
            draw_due: None,
            popped: [false; 3],
            drift_pops: 0,
            bird_pops: 0,
            drift_gone: [false; level::DRIFTERS],
            drift_x: [0.0; level::DRIFTERS],
            drift_t: 0.0,
            birds_t: 0.0,
            birds_from: level::CASE_SPOT,
            bird_gone: [false; level::BIRDS],
            time: 0.0,
            saying: None,
            queue: VecDeque::new(),
            shimmers: Vec::new(),
            pointing: 0.0,
            told_heavy: false,
            told: Vec::new(),
            case_down: 0.0,
            said: Vec::new(),
            people: people::People::new(),
            net: route::Net::to_deck7(),
            cafe_net: route::Net::to_cafe(),
            touchdown: None,
            hatch: 0.0,
            hatch_open: false,
            door: 0.0,
            door_open: false,
            gate: 1.0,
            gate_open: true,
            program: false,
            program_t: 0.0,
            ending: None,
            ended: false,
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
            done_at: None,
            lunch: Lunch::default(),
            progress: f32::INFINITY,
            waypoint: None,
            waypoint_t: -1.0,
            tentacles: [None, None],
            mine: mine::Mine::default(),
            climb: climb::Climb::default(),
            events: Vec::new(),
        };
        game.set_lunch();
        game
    }

    pub fn beat(&self) -> Beat {
        self.beat
    }

    /// The shuttle on its way down: how far from its landed place the
    /// cabin, and everything in it, is to be shown this frame
    /// (`level::descent`). `Some` all through [`Beat::Descent`] (zero
    /// from [`GameEvent::Touchdown`] on), `None` after. The simulation
    /// itself is not moved by it.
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
    /// way down, nor while the program ends round them.
    pub fn may_teleport(&self) -> bool {
        self.beat != Beat::Descent && self.ending.is_none() && !self.climb.off_the_ground()
    }

    /// Whether a teleport from where the head is may land at `at` (a
    /// landing `vp_sim`'s arc found good): not across Deck 7's door while
    /// it is anything but open, in or out; into the deck before its
    /// program only where the program has ground to stand on (the spot
    /// is the range's a frame later); not on the clerk; nowhere while
    /// [`Game::may_teleport`] is false.
    pub fn may_land(&self, at: Vec3) -> bool {
        if !self.may_teleport() {
            return false;
        }
        let head = self.sim.head().position;
        let there = at + Vec3::Y;
        if level::in_program(head) != level::in_program(there) {
            return false;
        }
        // In the Yard nobody teleports up: up is climbed, or the line's.
        if level::in_deck6(head) && at.y > level::yard_floor(head.x, head.z) + 0.5 {
            return false;
        }
        if self.door < 1.0 && level::in_deck(head) != level::in_deck(there) {
            return false;
        }
        // Through the open arch by an arc, as on foot (DECISIONS H52):
        // once the program has ended the room is a room; before it, what
        // is past the arch is the range, and the landing must be good
        // there too (not under its bench, not in a post of its gate).
        if !self.program
            && !self.ended
            && !level::in_deck(head)
            && level::in_deck(there)
            && !self.stands_in_program(at)
        {
            return false;
        }
        let clerk = at - level::CLERK;
        Vec2::new(clerk.x, clerk.z).length() >= CLERK_ROOM
    }

    /// Whether the spot of Deck 7's room at `at` is somewhere to stand in
    /// its program: an arc dropped on the same spot of the range comes
    /// down on its ground, at the room's level, with room for a body.
    fn stands_in_program(&self, at: Vec3) -> bool {
        let over = at + level::PROGRAM + Vec3::Y * 1.2;
        self.sim
            .teleport_arc(over, Vec3::NEG_Y)
            .landing
            .is_some_and(|l| l.ok() && (l.at.y - at.y).abs() < 0.05)
    }

    /// The shuttle's hatch: 0 shut, 1 open (eased over [`HATCH_SECS`]).
    pub fn hatch(&self) -> f32 {
        ease(self.hatch)
    }

    /// Deck 7's door: 0 shut, 1 open (eased over [`DOOR_SECS`]). Shut
    /// until the player, watch on, comes for their lesson; shut while the
    /// program runs; open once it has ended.
    pub fn door(&self) -> f32 {
        ease(self.door)
    }

    /// The gate's door, in the program: open as the player comes through,
    /// shut behind them.
    pub fn gate(&self) -> f32 {
        ease(self.gate)
    }

    /// Whether Deck 7's program is running: the player is in the range.
    pub fn program(&self) -> bool {
        self.program
    }

    /// How far the range has gone as the program ends: 0 while it runs, up
    /// to 1 the moment it is gone and the player stands in the room.
    pub fn program_fade(&self) -> f32 {
        match self.ending {
            Some(t) => ((self.time - t) / ENDING_SECS).clamp(0.0, 1.0),
            None if self.ended => 1.0,
            None => 0.0,
        }
    }

    /// Whether the program has run and ended.
    pub fn program_ended(&self) -> bool {
        self.ended
    }

    /// Whether the mark on the sheet has been accepted.
    pub fn signed(&self) -> bool {
        self.signed
    }

    /// The hand (`vp_sim::LEFT`/`RIGHT`) whose wrist the watch is on, once
    /// it is: drawn at that hand's `level::WRIST`.
    pub fn watch(&self) -> Option<usize> {
        self.watch
    }

    /// Where the watch's arrow should point now, once the watch is on:
    /// the next point of the way to where the player is due (never
    /// through a wall), or the place itself (`last`). Worked out ten
    /// times a second.
    pub fn waypoint(&self) -> Option<Waypoint> {
        self.waypoint
    }

    /// Before the watch is on: where the client should mark the thing the
    /// player has been told about, in the world. After it, `None`: the
    /// watch's arrow has it.
    pub fn marker_hint(&self) -> Option<Vec3> {
        let held = |p: usize| self.held(p);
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

    /// The clerk at the desk.
    pub fn clerk(&self) -> ClerkView {
        let head = self.sim.head().position;
        let to = head - level::CLERK;
        let watch = self.props.watch;
        ClerkView {
            at: level::CLERK,
            yaw: if level::in_atrium(head) {
                level::CLERK_YAW + to.x.atan2(-to.z).clamp(-1.2, 1.2)
            } else {
                level::CLERK_YAW
            },
            speaking: self.speaking(lines::Speaker::Clerk),
            hailing: self.beat == Beat::SignIn && !self.asked,
            offering: self.beat == Beat::Watch && !self.held(watch),
        }
    }

    /// The cook behind the counter: drawn as the clerk is (hailing a new
    /// arrival, offering toward the trays).
    pub fn cook(&self) -> ClerkView {
        let head = self.sim.head().position;
        let to = head - level::COOK;
        ClerkView {
            at: level::COOK,
            yaw: if level::in_cafe(head) {
                // Toward the player, from facing the room, at most so far.
                let off = (to.x.atan2(-to.z) - level::COOK_YAW + PI).rem_euclid(TAU) - PI;
                level::COOK_YAW + off.clamp(-1.2, 1.2)
            } else {
                level::COOK_YAW
            },
            speaking: self.speaking(lines::Speaker::Cook),
            hailing: self.beat == Beat::Lunch && level::in_cafe(head),
            offering: self.beat == Beat::Serve && !self.lunch.tray_taken,
        }
    }

    /// The pavilion's crowd this frame: the walkers, then the pairs who
    /// stand and talk (`people`). They have no colliders.
    pub fn people(&self) -> &[Person] {
        self.people.people()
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

    fn speaking(&self, who: lines::Speaker) -> bool {
        self.saying.is_some_and(|s| s.line.speaker == who)
    }

    pub fn shimmers(&self) -> &[Shimmer] {
        &self.shimmers
    }

    /// Whether balloon `k` of the first lesson has been popped.
    pub fn popped(&self, k: usize) -> bool {
        self.popped[k]
    }

    /// Targets hit so far: balloons, drifting balloons, birds.
    pub fn targets(&self) -> u32 {
        self.popped.iter().filter(|&&p| p).count() as u32 + self.drift_pops + self.bird_pops
    }

    /// Bites eaten.
    pub fn bites(&self) -> u32 {
        self.lunch.bites
    }

    /// The bits of food hand `h` carries, scooped up.
    pub fn handful(&self, h: usize) -> &[usize] {
        &self.lunch.hand[h]
    }

    /// Which foods have been on the tray ([`Food::ALL`]'s order).
    pub fn served(&self) -> [bool; level::FOODS] {
        self.lunch.served
    }

    /// Whether prop `i` is in a hand.
    pub fn held(&self, i: usize) -> bool {
        self.sim.holding(LEFT) == Some(i) || self.sim.holding(RIGHT) == Some(i)
    }

    /// The guide's projection: at the stop the player is due at while the
    /// program runs, in the room after it ends until they leave it, and
    /// nowhere else (outside the deck she is a voice at the wrist).
    pub fn guide(&self) -> GuideView {
        let head = self.sim.head().position;
        let (at, presence) = if self.program {
            (self.guide_spot(), 1.0 - self.program_fade())
        } else if self.ended && level::in_deck(head) {
            (level::ROOM_MIDDLE + Vec3::new(-2.0, 0.0, -1.5), 1.0)
        } else if self.beat == Beat::Tentacles && level::in_deck5(head) {
            (level::DECK5_SPOT + Vec3::new(-1.6, 0.0, 1.9), 1.0)
        } else if self.beat == Beat::Climb && level::in_deck6(head) {
            (self.climb.stage.guide_spot(), 1.0)
        } else {
            (level::GUIDE_SPOT, 0.0)
        };
        let to = head - at;
        GuideView {
            at,
            yaw: to.x.atan2(-to.z),
            presence,
            speaking: self.speaking(lines::Speaker::Guide),
        }
    }

    /// Where she stands in the range: beside the stop the player is due
    /// at, to its left, out of the way of the shot.
    fn guide_spot(&self) -> Vec3 {
        let beside = |spot: Vec3, yaw: f32| spot + vp_sim::facing(yaw) * Vec3::new(-2.2, 0.0, -0.8);
        match self.beat {
            Beat::Arrive | Beat::Balloons => level::GUIDE_SPOT,
            Beat::Drift if self.said.contains(&"drift.1") => {
                beside(level::DRIFT_SPOT, level::DRIFT_YAW)
            }
            Beat::Drift => level::GUIDE_SPOT,
            Beat::Ledge if self.said.contains(&"ledge.1") => {
                beside(level::LEDGE_SPOT, level::LEDGE_YAW)
            }
            Beat::Ledge => beside(level::DRIFT_SPOT, level::DRIFT_YAW),
            Beat::Birds => beside(level::LEDGE_SPOT, level::LEDGE_YAW),
            _ if self.said.contains(&"bell.1") => beside(level::BELL_SPOT, level::BELL_YAW),
            _ => beside(level::LEDGE_SPOT, level::LEDGE_YAW),
        }
    }

    /// Queues line `id`.
    fn say(&mut self, id: &str) {
        self.queue.push_back(line(id));
    }

    /// Says line `id` now, over whatever was being said or waiting: what
    /// answers something the player just did.
    fn say_now(&mut self, id: &str) {
        self.queue.clear();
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
        self.held(bow) || self.sim.slung_bow() == Some(bow)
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
        self.keep_in();
        self.story(dt);
        self.pavilion(dt);
        self.lunch(dt);
        self.grow(dt);
        self.ascend(dt, input);
        self.talk(dt);
        for s in &mut self.shimmers {
            s.age += dt / SHIMMER;
        }
        self.shimmers.retain(|s| s.age < 1.0);
    }

    /// The tentacles: one where each hand is, in Deck 5, flopping as it
    /// moves (`tentacle`); none anywhere else.
    fn grow(&mut self, dt: f32) {
        if self.beat != Beat::Tentacles || !level::in_deck5(self.sim.head().position) {
            self.tentacles = [None, None];
            return;
        }
        let mut blocks: Vec<tentacle::Block> = level::deck5_blocks()
            .into_iter()
            .map(|(center, half)| tentacle::Block { center, half })
            .collect();
        blocks.extend(mine::blocks());
        let balls = self.mine.balls();
        let hands = self.sim.hand_views();
        let head = self.sim.head();
        let world = tentacle::World {
            blocks: &blocks,
            balls: &balls,
        };
        for h in [LEFT, RIGHT] {
            let Some(pose) = hands[h].pose else {
                continue;
            };
            let arm = tentacle::Arm::estimate(pose, head, h == RIGHT);
            let load = self.mine.load(h);
            let (l, r) = self.tentacles.split_at_mut(1);
            let (me, other) = if h == LEFT {
                (&mut l[0], r[0].as_ref())
            } else {
                (&mut r[0], l[0].as_ref())
            };
            match me {
                Some(t) => {
                    t.set_load(load);
                    t.step(dt, arm, world, other);
                }
                None => *me = Some(tentacle::Tentacle::new(arm)),
            }
        }
        // The belt: once the welcome is said, a shift; the suckers bite
        // by the triggers.
        if self.mine.shift.is_none()
            && self.mine.shifts == 0
            && self.saying.is_none()
            && self.queue.is_empty()
        {
            for id in ["deck5.4", "deck5.5", "deck5.6"] {
                self.say(id);
            }
            self.mine.start();
        }
        let trigger = [hands[LEFT].trigger, hands[RIGHT].trigger];
        let [l, r] = &self.tentacles;
        self.mine.step(dt, trigger, [l.as_ref(), r.as_ref()]);
        let events = self.mine.events.clone();
        for e in events {
            match e {
                mine::MineEvent::Binned { right: false, .. } => self.react("deck5.wrong"),
                mine::MineEvent::Binned { ore: true, .. } => self.react("deck5.ore"),
                mine::MineEvent::Binned { ore: false, .. } => self.react("deck5.slag"),
                // Missed rocks are remarked on once the trainee has the
                // idea (a few sorted), not while they are still learning.
                mine::MineEvent::Lost { .. } if self.mine.tally.sorted() >= 3 => {
                    self.react("deck5.missed")
                }
                mine::MineEvent::Quickened => self.react("deck5.faster"),
                mine::MineEvent::Whiffed { .. } => self.react("deck5.whiff"),
                mine::MineEvent::Ended => self.say("deck5.end"),
                _ => {}
            }
            self.events.push(GameEvent::Mine(e));
        }
    }

    /// Deck 5's ore belt.
    pub fn mine(&self) -> &mine::Mine {
        &self.mine
    }

    /// How the shift at the belt went, once it is over and the talking
    /// is done: for its card. `None` before then, and outside Deck 5.
    pub fn shift_report(&self) -> Option<mine::Tally> {
        (self.beat == Beat::Tentacles
            && self.mine.done()
            && self.saying.is_none()
            && self.queue.is_empty())
        .then_some(self.mine.tally)
    }

    /// Runs the belt again for another shift, once one has ended.
    pub fn another_shift(&mut self) {
        if self.beat == Beat::Tentacles && self.mine.done() {
            self.mine.start();
        }
    }

    /// The tentacles where the hands are, in Deck 5 (left, right).
    pub fn tentacles(&self) -> &[Option<tentacle::Tentacle>; 2] {
        &self.tentacles
    }

    /// The player's rig moved by `delta` (a snap turn or a teleport, in
    /// the world): their hands, what they hold and their tentacles come
    /// along as they are. A client calls this, not `sim.shift`.
    pub fn shift(&mut self, delta: Pose) {
        self.sim.shift(delta);
        for t in self.tentacles.iter_mut().flatten() {
            t.carry(delta);
        }
    }

    /// Shifts the player by `by`: their hands and what they hold now,
    /// their rig by the client ([`GameEvent::Moved`]).
    fn move_player(&mut self, by: Vec3) {
        self.shift(Pose::at(by));
        self.events.push(GameEvent::Moved { by });
    }

    /// The player steps through the arch: into the program, the gate
    /// open behind them, and the guide's welcome.
    fn start_program(&mut self) {
        self.program = true;
        self.program_t = self.time;
        self.move_player(level::PROGRAM);
        self.set_door(false);
        self.door = 0.0;
        self.sim.fix_prop(self.props.door, level::door_pose(0.0));
        self.gate = 1.0;
        self.gate_open = true;
        self.sim.fix_prop(self.props.gate, level::gate_pose(1.0));
        // The range as it stands: the case on its rock, the bell on its
        // ridge, there from the start and in view.
        self.sim.show_prop(self.props.case);
        self.sim.show_prop(self.props.bell);
        self.sim.fix_prop(self.props.bell, Pose::at(level::BELL));
        self.events.push(GameEvent::ProgramStarted);
        self.say_now("arrive.1");
        for id in ["arrive.2", "arrive.3"] {
            self.say(id);
        }
        self.to(Beat::Arrive);
    }

    /// The bell is rung: the program begins to end.
    fn end_program(&mut self) {
        if self.ending.is_none() && !self.ended {
            self.ending = Some(self.time);
            self.events.push(GameEvent::ProgramEnding);
        }
    }

    /// The range is gone: the deck takes back what it made, and the player
    /// stands in the room's middle, wherever in the range they were. The
    /// door opens.
    fn program_gone(&mut self) {
        self.ending = None;
        self.ended = true;
        self.program = false;
        for i in self.sim.props_of(level::DECK) {
            if self.sim.is_stashed(i) {
                continue;
            }
            let at = self.sim.prop_pose(i).position;
            self.sim.vanish(i);
            self.events.push(GameEvent::Dissolved { prop: i, at });
        }
        for b in self.props.drifters.iter().chain(&self.props.birds) {
            self.sim.steer_balloon(*b, None, Vec3::ZERO);
        }
        let head = self.sim.head().position;
        let by = Vec3::new(
            level::ROOM_MIDDLE.x - head.x,
            0.0,
            level::ROOM_MIDDLE.z - head.z,
        );
        self.move_player(by);
        self.events.push(GameEvent::ProgramEnded);
        self.set_door(true);
        self.say_now("reveal.1");
        for id in ["reveal.2", "reveal.3"] {
            self.say(id);
        }
        self.to(Beat::Reveal);
    }

    /// A thing of the deck's that gets out of the range (thrown over its
    /// rim, or left behind by the move into it) is put back where the
    /// deck keeps it, without a word.
    fn keep_in(&mut self) {
        if !self.program {
            return;
        }
        let (lo, hi) = level::RANGE;
        for i in self.sim.props_of(level::DECK) {
            if self.sim.is_stashed(i) || i == self.props.gate {
                continue;
            }
            let p = self.sim.prop_pose(i).position;
            let inside = p.x > lo.x - 3.0
                && p.x < hi.x + 3.0
                && p.z > lo.y - 3.0
                && p.z < hi.y + 3.0
                && p.y > -2.0;
            if inside {
                continue;
            }
            self.sim.put_back(i);
            let at = self.sim.prop_pose(i).position;
            self.events.push(GameEvent::PutBack { prop: i, at });
        }
    }

    /// Sends Deck 7's door open or shut.
    fn set_door(&mut self, open: bool) {
        if self.door_open != open {
            self.door_open = open;
            self.events.push(GameEvent::Door { open });
        }
    }

    /// Sends the gate open or shut.
    fn set_gate(&mut self, open: bool) {
        if self.gate_open != open {
            self.gate_open = open;
            self.events.push(GameEvent::Gate { open });
        }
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
            let held = self.held(prop);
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

    /// The pavilion's own business each frame: the hatch and the doors on
    /// their way, the desk kept tidy, the crowd, the watch's arrow.
    fn pavilion(&mut self, dt: f32) {
        let head = self.sim.head().position;
        // Deck 7's door: shut until the player is due and comes for it,
        // shut on the running program, open once it has ended.
        let open = match self.beat {
            Beat::FindDeck => {
                let arch = Vec2::new(level::THRESHOLD_X - head.x, 1.0 - head.z);
                self.door_open || arch.length() < DOOR_OPENS_WITHIN
            }
            b if b.in_program() => false,
            _ => self.ended,
        };
        self.set_door(open);
        // The gate shuts behind whoever came through it.
        if self.program && self.time - self.program_t > GATE_SHUTS_AFTER {
            self.set_gate(false);
        }
        self.tidy_desk(dt);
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
            (
                self.props.gate,
                &mut self.gate,
                self.gate_open,
                DOOR_SECS,
                level::gate_pose as fn(f32) -> Pose,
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
        let player =
            (self.beat != Beat::Descent && !self.program).then_some(Vec2::new(head.x, head.z));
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
            Beat::FindDeck | Beat::Lunch | Beat::Drift | Beat::Ledge | Beat::Bell => {
                self.waypoint.map(|w| w.left)
            }
            _ => None,
        };
        if let Some(left) = left
            && left < self.progress - 1.5
        {
            self.progress = left;
            self.quiet = 0.0;
        }
    }

    /// The stop the player is due at in the range, and its name on the
    /// watch.
    fn stop(&self) -> Option<(Vec3, &'static str)> {
        match self.beat {
            Beat::Arrive => Some((Vec3::new(level::BENCH.x, 0.0, level::BENCH.z), "THE BOW")),
            Beat::Drift => Some((level::DRIFT_SPOT, "THE MEADOW")),
            Beat::Ledge | Beat::Birds => Some((level::LEDGE_SPOT, "THE ROCK")),
            Beat::Bell => Some((level::BELL_SPOT, "THE RIDGE")),
            _ => None,
        }
    }

    fn find_waypoint(&self) -> Option<Waypoint> {
        self.watch?;
        let head = self.sim.head().position;
        if self.program {
            // In the open: straight to the stop.
            let (at, name) = self.stop()?;
            let left = Vec2::new(at.x - head.x, at.z - head.z).length();
            return Some(Waypoint {
                at,
                name,
                last: true,
                left,
            });
        }
        match self.beat {
            Beat::FindDeck => Some(self.net.toward(head)),
            Beat::Lunch | Beat::Serve if !level::in_cafe(head) => Some(self.cafe_net.toward(head)),
            Beat::Eat if !level::in_cafe(head) => Some(self.cafe_net.toward(head)),
            _ => None,
        }
    }

    /// The story's beats, a frame at a time.
    fn story(&mut self, dt: f32) {
        let head = self.sim.head().position;
        // Through the arch, into the program; a program that is ending,
        // gone.
        // (On foot, the head past the arch's plane; by an arc through the
        // open arch, wherever in the room it came down.)
        if !self.program
            && !self.ended
            && self.beat == Beat::FindDeck
            && (level::through_arch(head) || (self.door >= 1.0 && level::in_deck(head)))
        {
            self.start_program();
            return;
        }
        if let Some(t) = self.ending
            && self.time - t >= ENDING_SECS
        {
            self.program_gone();
            return;
        }
        let near = |spot: Vec3| Vec2::new(head.x - spot.x, head.z - spot.z).length() < AT_STOP;
        match self.beat {
            Beat::Descent => {
                // Nothing to nag about on the way down, and nothing said
                // at all until whoever has just put the headset on has
                // had a look round the cabin and out of its glass.
                self.quiet = 0.0;
                if self.beat_t >= FIRST_WORD && !self.said.contains(&"pilot.1") {
                    self.say("pilot.1");
                    self.say("pilot.2");
                }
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
            // Stepping through the arch moves this on (above).
            Beat::FindDeck => {}
            Beat::Arrive => {
                if self.gate_open || self.gate > 0.0 {
                    // "Don't mind the gate", as it shuts behind them.
                    if !self.gate_open && !self.told.contains(&"door.shut") {
                        self.told.push("door.shut");
                        self.interject("door.shut");
                    }
                }
                if self.has_bow() {
                    self.queue.retain(|l| l.id != "door.shut");
                    self.say_now("bow.1");
                    self.say("bow.2");
                    self.say("bow.anchor");
                    self.say("bow.3");
                    for k in 0..3 {
                        self.make(self.props.balloons[k]);
                    }
                    self.to(Beat::Balloons);
                }
            }
            Beat::Balloons => {
                for k in self.pops(&self.props.balloons.clone()) {
                    if !self.popped[k] {
                        self.popped[k] = true;
                        let n = self.popped.iter().filter(|&&p| p).count();
                        self.say_now(["pop.1", "pop.2", "pop.3"][n - 1]);
                        self.quiet = 0.0;
                    }
                }
                if self.popped.iter().all(|&p| p) {
                    self.say("trail.1");
                    self.say("trail.2");
                    self.drift_t = self.time;
                    self.drift_gone = [false; level::DRIFTERS];
                    for b in self.props.drifters {
                        self.sim.show_prop(b);
                    }
                    self.drift(0.0);
                    self.to(Beat::Drift);
                }
            }
            Beat::Drift => {
                if near(level::DRIFT_SPOT) && !self.told.contains(&"drift.1") {
                    self.told.push("drift.1");
                    self.queue.retain(|l| l.id != "trail.2");
                    self.say("drift.1");
                }
                let pops = self.pops(&self.props.drifters.clone());
                for k in pops {
                    self.drift_gone[k] = true;
                    self.drift_pops += 1;
                    self.quiet = 0.0;
                }
                if self.drift_pops as usize >= level::DRIFT_WANTED {
                    self.say_now("drift.done");
                    self.say("drift.next");
                    self.to(Beat::Ledge);
                }
            }
            Beat::Ledge => {
                // A player who roped the case from down the trail has no
                // need of being shown it, nor told how.
                let roped = self.sim.roped(self.props.case);
                if roped {
                    self.queue
                        .retain(|l| !matches!(l.id, "ledge.1" | "rope.2" | "rope.3"));
                }
                if near(level::LEDGE_SPOT) && !self.told.contains(&"ledge.1") {
                    self.told.push("ledge.1");
                    self.queue.retain(|l| l.id != "drift.next");
                    if !roped {
                        for id in ["ledge.1", "rope.2", "rope.3"] {
                            self.say(id);
                        }
                    }
                }
                self.haul(dt);
            }
            Beat::Birds => {
                let pops = self.pops(&self.props.birds.clone());
                for k in pops {
                    self.bird_gone[k] = true;
                    self.bird_pops += 1;
                    self.say_now(
                        ["bird.1", "bird.2", "bird.3"][(self.bird_pops as usize - 1).min(2)],
                    );
                    self.quiet = 0.0;
                }
                if self.bird_pops as usize >= level::BIRDS_WANTED {
                    self.say("bell.1");
                    self.to(Beat::Bell);
                }
            }
            Beat::Bell => {
                let bell = self.props.bell;
                let rung = self
                    .sim
                    .events
                    .iter()
                    .any(|e| matches!(*e, Event::ArrowHit { hit: Some(h), .. } if h == bell));
                if rung && self.ending.is_none() {
                    self.events.push(GameEvent::BellRung { at: level::BELL });
                    self.say_now("bell.rung");
                    self.quiet = 0.0;
                }
                // Once she has said so, the program ends.
                if self.said.contains(&"bell.rung")
                    && self.saying.is_none()
                    && self.queue.is_empty()
                {
                    self.end_program();
                }
            }
            Beat::Reveal => {
                if self.said.contains(&"reveal.3") {
                    self.to(Beat::Lunch);
                }
            }
            Beat::Lunch => {
                if level::in_cafe(head) {
                    self.say_now("cook.hail");
                    self.to(Beat::Serve);
                }
            }
            // Lunch's own frame moves these on (`lunch`).
            Beat::Serve | Beat::Eat | Beat::DayDone | Beat::Tentacles | Beat::Climb => {}
        }
        self.drift(dt);
        self.birds();
        self.aim();
        self.gloves(dt);
        self.guide_shot();
    }

    /// Which of `marks` (balloons) popped this frame, by their place in
    /// it.
    fn pops(&self, marks: &[usize]) -> Vec<usize> {
        self.sim
            .events
            .iter()
            .filter_map(|e| match *e {
                Event::Pop { balloon, .. } => marks.iter().position(|&b| b == balloon),
                _ => None,
            })
            .collect()
    }

    /// The drifting balloons: across the meadow on the wind, west to
    /// east, one after another, back round to the west end when they
    /// reach the east. A popped one comes back as it would have come
    /// round; once the meadow is done, none comes back.
    fn drift(&mut self, _dt: f32) {
        if !self.program || !matches!(self.beat, Beat::Drift | Beat::Ledge) {
            return;
        }
        let (x0, x1) = level::DRIFT_X;
        let span = x1 - x0;
        let t = self.time - self.drift_t;
        let n = level::DRIFTERS;
        let done = self.beat != Beat::Drift;
        for k in 0..n {
            let b = self.props.drifters[k];
            let along = (t * level::DRIFT_SPEED + span * k as f32 / n as f32) % span;
            let x = x0 + along;
            let wrapped = x < self.drift_x[k];
            self.drift_x[k] = x;
            if wrapped {
                if done {
                    self.drift_gone[k] = true;
                    if !self.sim.is_stashed(b) {
                        self.sim.vanish(b);
                    }
                    continue;
                }
                if self.drift_gone[k] {
                    self.drift_gone[k] = false;
                    self.sim.show_prop(b);
                }
            }
            let phase = 1.9 * k as f32;
            let (ya, yb) = level::DRIFT_Y;
            let y = ya + (yb - ya) * (0.5 + 0.5 * (0.37 * t + phase).sin());
            let z = level::DRIFT_Z + 2.5 * (0.21 * t + 2.3 * phase).sin();
            let v = Vec3::new(
                level::DRIFT_SPEED,
                (yb - ya) * 0.5 * 0.37 * (0.37 * t + phase).cos(),
                2.5 * 0.21 * (0.21 * t + 2.3 * phase).cos(),
            );
            self.sim.steer_balloon(b, Some(Vec3::new(x, y, z)), v);
        }
    }

    /// The paper birds: out of the case and up to their circle, round it,
    /// and, once three are down, off up and away.
    fn birds(&mut self) {
        if !self.program || !matches!(self.beat, Beat::Birds | Beat::Bell) {
            return;
        }
        let t = self.time - self.birds_t;
        let away = self.beat != Beat::Birds;
        let from = self.birds_from;
        // Where bird `k` is `t` after the case burst, `s` into its going.
        let place = |k: usize, t: f32, s: Option<f32>| {
            let angle = TAU * k as f32 / level::BIRDS as f32 + BIRDS_TURN * t;
            let (ya, yb) = level::BIRDS_Y;
            let y = ya + (yb - ya) * (0.5 + 0.5 * (0.6 * t + 1.3 * k as f32).sin());
            let ring = level::BIRDS_AROUND
                + Vec3::new(
                    level::BIRDS_RADIUS * angle.cos(),
                    y,
                    level::BIRDS_RADIUS * angle.sin(),
                );
            let u = (t / BIRDS_OUT_SECS).clamp(0.0, 1.0);
            let at = from.lerp(ring, ease(u)) + Vec3::Y * 2.0 * (PI * u).sin();
            match s {
                Some(s) => at + Vec3::new(-0.5, 1.0, -1.0) * s * s * 1.5,
                None => at,
            }
        };
        const H: f32 = 0.01;
        for k in 0..level::BIRDS {
            let b = self.props.birds[k];
            if self.bird_gone[k] || self.sim.is_stashed(b) {
                continue;
            }
            let s = away.then_some(self.beat_t);
            if s.is_some_and(|s| s > 6.0) {
                self.sim.vanish(b);
                self.bird_gone[k] = true;
                continue;
            }
            let at = place(k, t, s);
            let v = (place(k, t + H, s.map(|s| s + H)) - at) / H;
            self.sim.steer_balloon(b, Some(at), v);
        }
    }

    /// The case on the line: hauled down off the rock and in to the feet
    /// of whoever hauled it, it bursts open and the birds fly out.
    fn haul(&mut self, dt: f32) {
        let case = self.props.case;
        let head = self.sim.head().position;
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
        if self.sim.is_stashed(case) {
            return;
        }
        let at = self.sim.prop_pose(case).position;
        let landed = at.y < level::CASE_HALF + 0.15 && self.sim.prop_velocity(case).length() < 0.6;
        let to_feet = Vec3::new(at.x - head.x, 0.0, at.z - head.z).length();
        self.case_down = if landed { self.case_down + dt } else { 0.0 };
        if self.case_down > 1.5 && to_feet >= HAULED_IN {
            self.react("rope.short");
        }
        if landed && to_feet < HAULED_IN {
            self.sim.unrope(case);
            self.sim.vanish(case);
            self.birds_from = at;
            self.birds_t = self.time;
            self.bird_gone = [false; level::BIRDS];
            for b in self.props.birds {
                self.sim.steer_balloon(b, Some(at), Vec3::ZERO);
                self.sim.show_prop(b);
            }
            self.events.push(GameEvent::BirdsOut { at });
            self.say_now("rope.done");
            self.say("birds.1");
            self.to(Beat::Birds);
        }
    }

    /// The draw, minded: an arrow loosed short of a full draw (the hand
    /// short of the chin), or pulls that differ shot to shot, and the
    /// guide says so, now and then, while nothing else is being said. A
    /// full draw every time flies the same way every time, so only the
    /// aim is left to learn.
    fn mind_the_draw(&mut self) {
        let full = vp_sim::model::DRAW_MAX;
        if self
            .sim
            .events
            .iter()
            .any(|e| matches!(e, Event::Loose { .. }))
            && self.time - self.draw_told_at >= DRAW_TELL_EVERY
            && let Some(&last) = self.draws.back()
        {
            let (lo, hi) = self
                .draws
                .iter()
                .fold((f32::MAX, 0.0f32), |(lo, hi), d| (lo.min(*d), hi.max(*d)));
            let varied = self.draws.len() >= DRAWS_KEPT && hi - lo > DRAW_SPREAD * full;
            self.draw_due = if last < DRAW_SHORT * full {
                Some(if self.draw_told.is_multiple_of(2) {
                    "draw.short"
                } else {
                    "draw.short2"
                })
            } else if varied {
                Some("draw.vary")
            } else {
                None
            };
        }
        // Said in the next quiet moment, while it still means the shot
        // just made.
        if let Some(id) = self.draw_due
            && self.saying.is_none()
            && self.queue.is_empty()
        {
            self.draw_due = None;
            if self.sim.time() - self.loosed_at < 6.0 {
                self.draw_told_at = self.time;
                self.draw_told += 1;
                self.say(id);
            }
        }
    }

    /// The quiet help for a player who keeps missing (`MISS_ASSIST`): the
    /// marks are whatever the beat wants hit.
    fn aim(&mut self) {
        let before = self.misses;
        for e in &self.sim.events {
            match *e {
                Event::Loose { draw, .. } => {
                    self.misses += 1;
                    self.loosed += 1;
                    self.loosed_at = self.sim.time();
                    self.draws.push_back(draw);
                    if self.draws.len() > DRAWS_KEPT {
                        self.draws.pop_front();
                    }
                }
                Event::Pop { .. } => self.misses = 0,
                Event::ArrowHit { hit: Some(t), .. }
                    if t == self.props.case || t == self.props.bell =>
                {
                    self.misses = 0
                }
                _ => {}
            }
        }
        self.mind_the_draw();
        // Three arrows gone at the first balloons and the third has had
        // time to land: closer is allowed.
        if self.misses >= 3 && self.beat == Beat::Balloons && self.sim.time() - self.loosed_at > 1.2
        {
            self.react("hint.closer");
        }
        if self.misses != before
            || self.time < 0.1
            || self.events.iter().any(|e| matches!(e, GameEvent::Beat(_)))
        {
            let cone = (MISS_ASSIST * self.misses as f32).min(MISS_ASSIST_MOST);
            let rope = self.sim.tuning.rope_assist;
            let p = &self.props;
            let marks: Vec<usize> = p
                .balloons
                .iter()
                .chain(&p.drifters)
                .chain(&p.birds)
                .copied()
                .collect();
            for m in marks {
                self.sim.set_aim_assist(m, cone);
            }
            let case = if cone > 0.0 { cone + rope } else { 0.0 };
            self.sim.set_aim_assist(p.case, case);
            self.sim.set_aim_assist(p.bell, BELL_ASSIST + cone);
        }
    }

    /// An open hand held at the case, as if to call it with the gloves:
    /// she says it wants a rope, once.
    fn gloves(&mut self, dt: f32) {
        // Not with the bow up: a hand that has just loosed at the thing
        // is pointing at it too.
        if self.told_heavy
            || self.beat != Beat::Ledge
            || self.sim.time() - self.loosed_at < 2.0
            || self.sim.nocked_on(self.props.bow).is_some()
        {
            self.pointing = 0.0;
            return;
        }
        let heavy = self.props.case;
        let at = self.sim.prop_pose(heavy).position;
        let range = self.sim.tuning.pull_range;
        // A hand hauling on a line to it is not trying the gloves, open
        // between pulls as it is.
        let roped = self.sim.roped(heavy);
        let pointing = !roped
            && self.sim.hand_views().iter().any(|h| {
                let Some(t) = h.target else { return false };
                if h.holding || h.trigger > 0.3 {
                    return false;
                }
                let to = at - t.position;
                let d = to.length();
                d > 0.6
                    && d < range
                    && (t.rotation * Vec3::NEG_Z).angle_between(to / d) < POINT_CONE
            });
        self.pointing = if pointing { self.pointing + dt } else { 0.0 };
        if self.pointing > POINT_SECS {
            self.told_heavy = true;
            self.interject("gloves.heavy");
        }
    }

    /// An arrow through the guide's projection: she has a word for it.
    fn guide_shot(&mut self) {
        if !self.program {
            return;
        }
        let g = self.guide();
        let hit = self.sim.events.iter().any(|e| {
            matches!(*e, Event::ArrowHit { arrow, .. }
            if {
                let p = self.sim.prop_pose(arrow).position;
                let flat = Vec2::new(p.x - g.at.x, p.z - g.at.z).length();
                flat < 0.5 && p.y < g.at.y + 2.0
            })
        });
        if hit {
            self.react("guide.hey");
        }
    }

    /// A plain arrow in the case: she says which arrow that was.
    fn plain_arrow_in(&mut self, mark: usize) {
        let plain = self.sim.events.iter().any(|e| {
            matches!(*e, Event::ArrowHit { arrow, hit: Some(h) }
                if h == mark && self.props.arrows.contains(&arrow))
        });
        if plain && !self.sim.roped(mark) {
            self.react("rope.plain");
        }
    }

    /// What the watch says there is to do.
    pub fn objective(&self) -> &'static str {
        let head = self.sim.head().position;
        let far = |spot: Vec3| Vec2::new(head.x - spot.x, head.z - spot.z).length() > AT_STOP;
        match self.beat {
            Beat::Drift if far(level::DRIFT_SPOT) && self.drift_pops == 0 => {
                "Follow the flags to the meadow."
            }
            Beat::Ledge if far(level::LEDGE_SPOT) && !self.sim.roped(self.props.case) => {
                "Follow the flags to the big rock."
            }
            Beat::Serve if !self.lunch.tray_taken => "Take a tray from the end of the counter.",
            Beat::Climb => self.climb.stage.objective(),
            b => b.objective(),
        }
    }

    // -----------------------------------------------------------------
    // Lunch.
    // -----------------------------------------------------------------

    /// The cafeteria as it is before anyone comes: food in each pan.
    fn set_lunch(&mut self) {
        for h in [LEFT, RIGHT] {
            for b in std::mem::take(&mut self.lunch.hand[h]) {
                self.sim.untuck(b);
            }
        }
        for &b in self.props.bits.iter().flatten() {
            self.sim.put_back(b);
        }
        self.lunch.next_bit = [level::PAN_FILL; level::FOODS];
    }

    /// Whether prop `i` lies on the tray: over it and resting there.
    fn on_tray(&self, i: usize) -> bool {
        let tray = self.sim.prop_pose(self.props.tray);
        let local = tray.inverse().apply(self.sim.prop_pose(i).position);
        let h = level::TRAY_HALF;
        local.x.abs() < h.x + 0.01
            && local.z.abs() < h.z + 0.01
            && local.y > 0.0
            && local.y < 0.12
            && !self.held(i)
    }

    /// Where bit `b` is, if it is about: in the world, in no hand.
    fn loose(&self, b: usize) -> Option<Vec3> {
        (!self.sim.is_stashed(b) && self.sim.tucked(b).is_none())
            .then(|| self.sim.prop_pose(b).position)
    }

    /// The cafeteria a frame at a time: food scooped up and let go of,
    /// pans filled again, what is on the tray and the floor, what is
    /// eaten.
    fn lunch(&mut self, dt: f32) {
        let head = self.sim.head();
        let events = self.sim.events.clone();
        for e in events {
            if let Event::Grab { prop, .. } = e
                && prop == self.props.tray
                && !self.lunch.tray_taken
            {
                self.lunch.tray_taken = true;
                if self.beat == Beat::Serve {
                    self.say_now("cook.tray");
                }
            }
        }
        self.handfuls(dt);
        self.fill_pans(dt);
        // What is on the tray, and on the floor.
        let mut on_floor = 0;
        for f in Food::ALL {
            let k = f.index();
            for &b in &self.props.bits[k] {
                let Some(at) = self.loose(b) else {
                    continue;
                };
                if !self.lunch.served[k]
                    && self.on_tray(b)
                    && self.sim.prop_velocity(b).length() < 0.4
                {
                    self.lunch.served[k] = true;
                    self.quiet = 0.0;
                }
                if at.y < 0.08 {
                    on_floor += 1;
                }
            }
        }
        self.lunch.on_floor = on_floor;
        if on_floor >= MESS && level::in_cafe(head.position) {
            self.react("cook.splat");
        }
        if self.beat == Beat::Serve && self.lunch.served.iter().all(|&s| s) {
            self.say_now("cook.done");
            self.to(Beat::Eat);
        }
        // A handful brought to the mouth.
        let mouth = head.apply(Vec3::new(0.0, -0.08, -0.07));
        let seated = (0..level::TABLES.len()).any(|k| {
            let s = level::seat(k);
            Vec2::new(head.position.x - s.x, head.position.z - s.z).length() < SEATED
        });
        for h in [LEFT, RIGHT] {
            let near = self.lunch.hand[h]
                .iter()
                .any(|&b| (self.sim.prop_pose(b).position - mouth).length() < MOUTH_REACH);
            if !near {
                continue;
            }
            if !(self.beat == Beat::Eat && seated) {
                if matches!(self.beat, Beat::Serve | Beat::Eat) {
                    self.react("cook.early");
                }
                continue;
            }
            let bits = std::mem::take(&mut self.lunch.hand[h]);
            let f = self.mostly(&bits);
            for b in bits {
                self.sim.vanish(b);
            }
            self.lunch.bites += 1;
            self.quiet = 0.0;
            self.events.push(GameEvent::Bite { food: f, at: mouth });
            match self.lunch.bites {
                1 => self.say_now("eat.1"),
                2 => self.say_now("eat.2"),
                BITES => {
                    self.say_now("done.1");
                    self.say("done.2");
                    self.done_at = Some(self.time);
                    self.to(Beat::DayDone);
                }
                _ => {}
            }
        }
    }

    /// The food most of bits `bits` are.
    fn mostly(&self, bits: &[usize]) -> Food {
        let mut n = [0; level::FOODS];
        for &b in bits {
            if let Some(f) = self.props.food(b) {
                n[f.index()] += 1;
            }
        }
        let k = (0..level::FOODS).max_by_key(|&k| n[k]).unwrap_or(0);
        Food::ALL[k]
    }

    /// The hands and the food: a hand closing over food gathers what is
    /// under it into a handful, and so does a palm turned up and lifted
    /// under it (a scoop); a handful stays while the hand is closed or its
    /// palm up, and is let go of, moving as the hand was, when it opens
    /// and turns over.
    fn handfuls(&mut self, dt: f32) {
        let views = self.sim.hand_views();
        for h in [LEFT, RIGHT] {
            if views[h].target.is_none() {
                self.lunch.palm_was[h] = None;
                self.let_go_of_food(h, 0.0);
                continue;
            }
            let pose = self.sim.hand_pose(h);
            let palm = self.sim.palm(h);
            let v = match self.lunch.palm_was[h] {
                Some(was) if dt > 0.0 => (palm - was) / dt,
                _ => Vec3::ZERO,
            };
            self.lunch.palm_was[h] = Some(palm);
            // The hand's frame has its palm down.
            let up = (pose.rotation * Vec3::NEG_Y).y;
            let was = self.lunch.closed[h];
            let closed = views[h].grip > if was { 0.35 } else { 0.6 };
            self.lunch.closed[h] = closed;
            if self.lunch.hand[h].is_empty() {
                // A hand closing over food on the tray took the tray, as
                // the playground's hands take what is nearest: it meant
                // the food, if the food was nearer it than the rim.
                if closed && !was && self.sim.holding(h) == Some(self.props.tray) {
                    let l = self.sim.prop_pose(self.props.tray).inverse().apply(palm);
                    let half = level::TRAY_HALF;
                    let to_rim = (half.x - l.x.abs()).min(half.z - l.z.abs());
                    if self.food_within(palm).is_some_and(|d| d < to_rim) {
                        self.sim.let_go(h);
                    }
                }
                if self.sim.holding(h).is_some() {
                    continue;
                }
                // Closing over it, or lifting it on a palm turned up.
                let closing = closed && !was;
                let lifting = !closed && up > 0.6 && v.y > 0.2;
                if closing || lifting {
                    self.gather(h, pose, palm);
                }
            } else if !closed && up < 0.3 {
                self.let_go_of_food(h, v.length());
            }
        }
    }

    /// Hand `h` (at `pose`, its palm at `palm`) gathers the loose food
    /// about its palm into a handful: under a closing hand, or about a
    /// palm turned up and lifted out of it. (A hand cannot get under food
    /// lying on something; the back of it rests on the food. So a palm
    /// lifted low in it takes what is about it.)
    fn gather(&mut self, h: usize, pose: Pose, palm: Vec3) {
        let mut near: Vec<(f32, usize)> = self
            .props
            .bits
            .iter()
            .flatten()
            .filter_map(|&b| {
                let at = self.loose(b)?;
                let d = (at - palm).length();
                (d < SCOOP_REACH).then_some((d, b))
            })
            .collect();
        if near.is_empty() {
            return;
        }
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.truncate(HANDFUL);
        // Drawn in close to the palm, a little apart, as a handful sits.
        let middle = vp_sim::GRAB_POINT + Vec3::NEG_Y * 0.012;
        let to_hand = pose.inverse();
        let bits: Vec<usize> = near.iter().map(|&(_, b)| b).collect();
        for &b in &bits {
            let local = to_hand.then(self.sim.prop_pose(b));
            let off = (local.position - middle) * 0.6;
            let off = off.clamp_length_max(0.035);
            self.sim.tuck(b, h, Pose::new(middle + off, local.rotation));
        }
        let f = self.mostly(&bits);
        self.events.push(GameEvent::Scoop {
            food: f,
            n: bits.len(),
            at: palm,
        });
        self.lunch.hand[h] = bits;
        if !self.lunch.tray_taken && self.beat == Beat::Serve {
            self.react("cook.notray");
        }
    }

    /// How far the nearest loose food within a scoop of `palm` is.
    fn food_within(&self, palm: Vec3) -> Option<f32> {
        self.props
            .bits
            .iter()
            .flatten()
            .filter_map(|&b| self.loose(b).map(|at| (at - palm).length()))
            .filter(|&d| d < SCOOP_REACH)
            .min_by(f32::total_cmp)
    }

    /// Hand `h` lets its handful go, moving at `speed`.
    fn let_go_of_food(&mut self, h: usize, speed: f32) {
        let bits = std::mem::take(&mut self.lunch.hand[h]);
        if bits.is_empty() {
            return;
        }
        let f = self.mostly(&bits);
        let at = self.sim.palm(h);
        for b in bits {
            self.sim.untuck(b);
        }
        self.events.push(GameEvent::Splat {
            food: f,
            at,
            hard: speed > THROWN,
        });
    }

    /// Fills a pan that wants it with another bit of its food, one at a
    /// time, while no hand is in it: one out of sight if there is one,
    /// or else one lying about somewhere other than on the tray.
    fn fill_pans(&mut self, dt: f32) {
        self.lunch.fill_in -= dt;
        if self.lunch.fill_in > 0.0 {
            return;
        }
        let hands: Vec<Vec3> = [LEFT, RIGHT]
            .into_iter()
            .filter(|&h| self.sim.hand_views()[h].target.is_some())
            .map(|h| self.sim.palm(h))
            .collect();
        for f in Food::ALL {
            let k = f.index();
            let pan = level::pan_spot(f);
            if hands.iter().any(|p| (*p - pan).length() < 0.3) {
                continue;
            }
            let pool = self.props.bits[k];
            let in_pan = pool
                .iter()
                .filter(|&&b| self.loose(b).is_some_and(|at| level::in_pan_of(f, at)))
                .count();
            if in_pan >= level::PAN_FILL {
                continue;
            }
            let free = |g: &Self, b: usize| {
                g.sim.is_stashed(b)
                    || g.loose(b)
                        .is_some_and(|at| !level::in_pan_of(f, at) && !g.on_tray(b))
            };
            let start = self.lunch.next_bit[k];
            let pick = (0..level::BITS)
                .map(|j| (start + j) % level::BITS)
                .filter(|&n| free(self, pool[n]))
                .min_by_key(|&n| {
                    (
                        !self.sim.is_stashed(pool[n]),
                        (n + level::BITS - start) % level::BITS,
                    )
                });
            let Some(n) = pick else {
                continue;
            };
            self.lunch.next_bit[k] = (n + 1) % level::BITS;
            let turn = vp_sim::Quat::from_rotation_y(2.399 * (n + in_pan) as f32);
            self.sim.place_prop(
                pool[n],
                Pose::new(level::in_pan(f, n + in_pan, 0.05), turn),
                Vec3::ZERO,
            );
            self.lunch.fill_in = 0.12;
        }
    }

    /// The day, once it is done and said: what the end card reads from.
    pub fn day_report(&self) -> Option<DayReport> {
        if self.beat != Beat::DayDone || self.saying.is_some() || !self.queue.is_empty() {
            return None;
        }
        Some(DayReport {
            secs: (self.done_at.unwrap_or(self.time) - self.touchdown.unwrap_or(0.0)).max(0.0),
            arrows: self.loosed,
            targets: self.targets(),
            tidy_x: self.tidy,
            bites: self.lunch.bites,
            on_floor: self.lunch.on_floor,
        })
    }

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
                    total: lines::hold(l),
                });
                self.events.push(GameEvent::Said(l));
                self.said.push(l.id);
                self.quiet = 0.0;
            } else {
                self.quiet += dt;
                if self.quiet > HINT_AFTER
                    && let Some(id) = if self.beat == Beat::Climb {
                        self.climb.stage.hint()
                    } else {
                        self.beat.hint()
                    }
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
    /// ([`Beat::spot`]); a beat in the program has the program running.
    pub fn skip_to(&mut self, beat: Beat) {
        self.queue.clear();
        self.saying = None;
        // Out of Deck 6: its gun stays in the Yard, on its stand.
        if self.beat == Beat::Climb && beat != Beat::Climb {
            self.start_climb();
        }
        let p = self.props.clone();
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
        if beat.in_program() {
            self.program = true;
            self.program_t = self.time - 10.0;
            self.gate_open = false;
            self.gate = 0.0;
            self.sim.fix_prop(p.gate, level::gate_pose(0.0));
            self.sim.fix_prop(p.bell, Pose::at(level::BELL));
            if beat <= Beat::Ledge {
                self.sim.show_prop(p.case);
            }
        }
        if beat > Beat::Balloons {
            self.popped = [true; 3];
        }
        if beat == Beat::Balloons {
            for b in p.balloons {
                self.sim.show_prop(b);
            }
        }
        if beat == Beat::Drift {
            self.drift_t = self.time;
            for b in p.drifters {
                self.sim.show_prop(b);
            }
        }
        if beat > Beat::Drift {
            self.drift_pops = level::DRIFT_WANTED as u32;
        }
        if beat == Beat::Birds {
            self.birds_t = self.time - BIRDS_OUT_SECS;
            self.birds_from = level::CASE_SPOT;
            for b in p.birds {
                self.sim.show_prop(b);
            }
        }
        if beat > Beat::Birds {
            self.bird_pops = level::BIRDS_WANTED as u32;
        }
        if beat > Beat::Bell {
            self.ended = true;
            self.program = false;
            self.sim.vanish(p.bow);
        }
        self.door_open = match beat {
            Beat::FindDeck => false,
            b if b.in_program() => false,
            _ => self.ended,
        };
        self.door = if self.door_open { 1.0 } else { 0.0 };
        self.sim.fix_prop(p.door, level::door_pose(self.door));
        if beat >= Beat::Eat {
            self.lunch.tray_taken = true;
            self.lunch.served = [true; level::FOODS];
        }
        if beat >= Beat::DayDone {
            self.lunch.bites = BITES;
            self.done_at.get_or_insert(self.time);
        }
        if beat == Beat::Tentacles {
            // Nothing of the day comes along into Deck 5: what is in the
            // hands is put down where it was.
            for h in [LEFT, RIGHT] {
                if let Some(p) = self.sim.holding(h) {
                    self.sim.vanish(p);
                }
            }
            self.tentacles = [None, None];
            self.mine = mine::Mine::default();
            for id in ["deck5.1", "deck5.2", "deck5.3"] {
                self.say(id);
            }
        }
        if beat == Beat::Climb {
            for h in [LEFT, RIGHT] {
                if let Some(p) = self.sim.holding(h) {
                    self.sim.vanish(p);
                }
            }
            self.tentacles = [None, None];
            self.start_climb();
            for id in ["deck6.1", "deck6.2", "deck6.3"] {
                self.say(id);
            }
        }
        self.waypoint_t = -1.0;
        self.beat = beat;
        self.beat_t = 0.0;
        self.quiet = 0.0;
    }
}

/// A door's ease: slow off its stop and slow onto the other.
fn ease(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}
