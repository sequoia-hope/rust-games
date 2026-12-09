//! A play-test by computation, in the manner of the playground's
//! (`vp_quest/tests/sightlines.rs`): at every beat of both chapters a
//! player stands where the beat is played and looks at what it has them
//! look at, aim at or reach for, and no text may be in the way.
//!
//! Each step says where the player may stand (a few plausible places) and
//! what they look at there: the game's own marker and its task points
//! (`Play::task_points`), and what a person would look at besides (a
//! window on the way down, whoever is speaking, the door they are going
//! to, the watch on their own wrist). The real game is put at the beat
//! (`Play::skip_to`), its line is said (`Game::repeat`: the beat's own
//! instruction), and the head turns to the target from where it was
//! looking when the line began. Then every panel that shows by itself
//! (`hud::shown`: the subtitle, the wrist's) is held to two rules:
//!
//! 1. **The sight line.** No part of a panel nearer than the target may
//!    be within [`CONE`] degrees of the line from the eyes to the target.
//! 2. **The hands.** No panel may be between the eyes and the hands'
//!    working space, and the wrist's panel shows only for a wrist that is
//!    being read.
//!
//! The menu, the form and the day's cards are left out: they are opened
//! to be pointed at, and shut the same way.

use glam::{Quat, Vec3};
use hd_quest::body::toward;
use hd_quest::hud;
use hd_quest::play::Play;
use hd_sim::level::{self, *};
use hd_sim::{Beat, Chapter};
use pk_xr::touch::Touch;
use vp_quest::play::{Controls, to_xr};
use vp_sim::{HandInput, LEFT, Pose, Tuning, facing};

/// How far off the line of sight a panel's nearest edge must be, degrees
/// (the playground's rule, and its reasons).
const CONE: f32 = 12.0;
/// The heights of the eyes each step is played at, m.
const HEIGHTS: [f32; 3] = [1.45, 1.6, 1.8];
const FRAME: f32 = 1.0 / 72.0;
/// How long the head looks ahead once the line begins, then at the
/// target before the panels are checked, in frames; and how many frames
/// at the end are checked (every twelfth).
const BEFORE: usize = 36;
const SETTLE: usize = 90;
const CHECKED: usize = 36;

/// What the hands do while the player looks.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hands {
    /// At the sides.
    Rest,
    /// The right hand goes to the target, or as far toward it as an arm
    /// reaches.
    Reach,
    /// A bow held out in the left hand along the line of sight, the right
    /// hand back at the string.
    Bow,
    /// The left wrist turned up to the eyes: its panel is what is read,
    /// so only the other panels are checked against it.
    Wrist,
}

struct Look {
    what: String,
    at: Vec3,
    hands: Hands,
}

fn look(what: &str, at: Vec3, hands: Hands) -> Look {
    Look {
        what: what.into(),
        at,
        hands,
    }
}

struct Step {
    chapter: Chapter,
    beat: Beat,
    /// Where the player may stand: a name, the feet, the way they face
    /// when the line begins.
    stands: Vec<(&'static str, Vec3, f32)>,
    /// What they look at from there, given the game at that beat.
    looks: fn(&Play) -> Vec<Look>,
}

/// The game's own points for the beat: its marker and what the subtitle
/// is told to keep off.
fn tasks(play: &Play, hands: Hands) -> Vec<Look> {
    let mut out: Vec<Look> = play
        .task_points()
        .into_iter()
        .enumerate()
        .map(|(k, at)| look(&format!("task point {k}"), at, hands))
        .collect();
    if let Some(at) = play.marker() {
        out.push(look("the marker", at, hands));
        out.push(look("the marker's chevron", at + Vec3::Y * 0.6, hands));
    }
    out
}

fn prop(play: &Play, k: usize) -> Vec3 {
    play.game.sim.prop_pose(k).position
}

const SPEAKER_UP: Vec3 = Vec3::new(0.0, 1.5, 0.0);

fn arch() -> Vec3 {
    Vec3::new(THRESHOLD_X, 1.3, 0.5 * (ARCH_Z.0 + ARCH_Z.1))
}

fn guide(play: &Play) -> Look {
    look("the guide", play.game.guide().at + SPEAKER_UP, Hands::Rest)
}

fn steps() -> Vec<Step> {
    use std::f32::consts::{FRAC_PI_2, PI};
    let cabin = CABIN_START;
    let east = FRAC_PI_2;
    let west = -FRAC_PI_2;
    let south = PI;
    let bank = HAUL_SPOT;
    let deck = vec![
        ("the start", START, 0.0),
        ("the room's middle", Vec3::new(-0.6, 0.0, 0.6), 0.0),
        ("by the arch", CHECKPOINT, west),
    ];
    vec![
        Step {
            chapter: Chapter::Arrival,
            beat: Beat::Descent,
            stands: vec![
                ("the cabin", cabin, south),
                (
                    "at the hatch",
                    Vec3::new(CABIN.x, CABIN.y, CABIN.z + 1.2),
                    south,
                ),
                (
                    "at the left window",
                    Vec3::new(CABIN.x + 0.5, CABIN.y, CABIN.z),
                    east,
                ),
                (
                    "at the right window",
                    Vec3::new(CABIN.x - 0.5, CABIN.y, CABIN.z),
                    west,
                ),
            ],
            looks: |play| {
                let window =
                    hatch_pose(0.0).apply(Vec3::new(HATCH_WINDOW.0.x, HATCH_WINDOW.0.y, 0.0));
                let side = |s: f32| {
                    Vec3::new(
                        CABIN.x + s * CABIN_HALF.x,
                        CABIN.y + 0.5 * (SHUTTLE_WINDOW_Y.0 + SHUTTLE_WINDOW_Y.1),
                        CABIN.z,
                    )
                };
                let mut out = tasks(play, Hands::Rest);
                out.extend([
                    look("the hatch's window", window, Hands::Rest),
                    look(
                        "the pavilion through the hatch",
                        window + Vec3::new(0.0, -6.0, 20.0),
                        Hands::Rest,
                    ),
                    look("the left window", side(1.0), Hands::Rest),
                    look(
                        "the land through the left window",
                        side(1.0) + Vec3::new(30.0, -8.0, 6.0),
                        Hands::Rest,
                    ),
                    look(
                        "the left window's sill",
                        side(1.0) - Vec3::Y * 0.5,
                        Hands::Reach,
                    ),
                    look("the right window", side(-1.0), Hands::Rest),
                    look(
                        "the land through the right window",
                        side(-1.0) + Vec3::new(-30.0, -8.0, 6.0),
                        Hands::Rest,
                    ),
                    look(
                        "the intercom",
                        hd_quest::sound::speaker_pos(
                            &play.game,
                            hd_sim::lines::Speaker::Pilot,
                            play.head,
                        ),
                        Hands::Rest,
                    ),
                ]);
                out
            },
        },
        Step {
            chapter: Chapter::Arrival,
            beat: Beat::Disembark,
            stands: vec![
                ("the cabin", cabin, south),
                (
                    "the ramp's foot",
                    Vec3::new(CABIN.x, 0.0, CABIN.z + CABIN_HALF.y + 1.8),
                    south,
                ),
                ("the path", Vec3::new(4.0, 0.0, -25.0), south),
                ("the pad's edge", Vec3::new(8.0, 0.0, -29.0), 2.6),
            ],
            looks: |play| {
                let doors = Vec3::new(0.5 * (DOORS_X.0 + DOORS_X.1), 1.3, ATRIUM.0.y);
                let mut out = tasks(play, Hands::Rest);
                out.extend([
                    look("the glass doors", doors, Hands::Rest),
                    look("the doors' foot", doors - Vec3::Y * 1.2, Hands::Rest),
                    look("the pavilion's roof", doors + Vec3::Y * 5.0, Hands::Rest),
                    look(
                        "the ramp",
                        Vec3::new(CABIN.x, 0.1, CABIN.z + CABIN_HALF.y + 0.8),
                        Hands::Rest,
                    ),
                ]);
                out
            },
        },
        Step {
            chapter: Chapter::Arrival,
            beat: Beat::SignIn,
            stands: vec![
                ("in the doors", Vec3::new(4.0, 0.0, -20.8), south),
                ("the atrium", Vec3::new(5.5, 0.0, -16.5), south),
                ("the desk", SIGN_SPOT, SIGN_YAW),
                (
                    "the desk, a step left",
                    SIGN_SPOT + Vec3::new(0.35, 0.0, -0.1),
                    SIGN_YAW,
                ),
            ],
            looks: |play| {
                let mut out = tasks(play, Hands::Reach);
                out.extend([
                    look("the clerk", CLERK + SPEAKER_UP, Hands::Rest),
                    look("the pen", prop(play, play.game.props.pen), Hands::Reach),
                    look("the sheet", SHEET.center, Hands::Reach),
                    look(
                        "the sheet's near edge",
                        SHEET.at(glam::Vec2::new(0.0, -0.1), 0.0),
                        Hands::Reach,
                    ),
                    look(
                        "the desk's sign",
                        Vec3::new(DESK.x, 0.5 * DESK_TOP, DESK.z - DESK_HALF.z),
                        Hands::Rest,
                    ),
                ]);
                out
            },
        },
        Step {
            chapter: Chapter::Arrival,
            beat: Beat::Watch,
            stands: vec![
                ("the desk", SIGN_SPOT, SIGN_YAW),
                (
                    "the desk, a step right",
                    SIGN_SPOT + Vec3::new(-0.35, 0.0, -0.1),
                    SIGN_YAW,
                ),
            ],
            looks: |play| {
                let mut out = tasks(play, Hands::Reach);
                out.extend([
                    look("the clerk", CLERK + SPEAKER_UP, Hands::Rest),
                    look("the watch on the desk", WATCH_SPOT, Hands::Reach),
                    look("the sheet", SHEET.center, Hands::Rest),
                    // Putting it on: both hands together before the chest.
                    look(
                        "a wrist held out",
                        play.head.position
                            + facing(play.head.yaw()) * Vec3::new(-0.08, -0.38, -0.32),
                        Hands::Reach,
                    ),
                ]);
                out
            },
        },
        Step {
            chapter: Chapter::Arrival,
            beat: Beat::FindDeck,
            stands: vec![
                ("the desk", SIGN_SPOT, SIGN_YAW),
                ("the atrium's south end", Vec3::new(7.0, 0.0, -8.0), south),
                ("the concourse", Vec3::new(8.5, 0.0, -3.0), south),
                ("before the door", Vec3::new(6.2, 0.0, 1.0), west),
            ],
            looks: |play| {
                let mut out = tasks(play, Hands::Rest);
                if let Some(way) = play.game.waypoint() {
                    out.push(look(
                        "the way the arrow points",
                        way.at + Vec3::Y * 1.2,
                        Hands::Rest,
                    ));
                    out.push(look("the floor that way", way.at, Hands::Rest));
                }
                out.extend([
                    look("Deck 7's door", door_pose(0.0).position, Hands::Rest),
                    look("the watch", Vec3::ZERO, Hands::Wrist),
                    look("the clerk", CLERK + SPEAKER_UP, Hands::Rest),
                ]);
                out
            },
        },
        Step {
            chapter: Chapter::Arrival,
            beat: Beat::Arrive,
            stands: deck.clone(),
            looks: |play| {
                let mut out = tasks(play, Hands::Reach);
                out.extend([
                    look("the bow", prop(play, play.game.props.bow), Hands::Reach),
                    look("the bench", BENCH + Vec3::Y * BENCH_HALF.y, Hands::Reach),
                    guide(play),
                    look("the watch", Vec3::ZERO, Hands::Wrist),
                ]);
                out
            },
        },
        Step {
            chapter: Chapter::Arrival,
            beat: Beat::Balloons,
            stands: deck.clone(),
            looks: |play| {
                let mut out = tasks(play, Hands::Bow);
                out.extend(
                    BALLOONS
                        .iter()
                        .enumerate()
                        .map(|(k, &b)| look(&format!("balloon {k}"), b, Hands::Bow)),
                );
                out.push(guide(play));
                out.push(look(
                    "the range beyond the balloons",
                    Vec3::new(0.0, 0.5, -26.0),
                    Hands::Bow,
                ));
                out
            },
        },
        Step {
            chapter: Chapter::Arrival,
            beat: Beat::DayDone,
            stands: deck.clone(),
            looks: |play| {
                let mut out = tasks(play, Hands::Rest);
                out.extend([guide(play), look("the way out", arch(), Hands::Rest)]);
                out
            },
        },
        Step {
            chapter: Chapter::Deck7,
            beat: Beat::Arrive,
            stands: deck.clone(),
            looks: |play| {
                let mut out = tasks(play, Hands::Reach);
                out.extend([
                    look("the bow", prop(play, play.game.props.bow), Hands::Reach),
                    guide(play),
                ]);
                out
            },
        },
        Step {
            chapter: Chapter::Deck7,
            beat: Beat::Balloons,
            stands: deck.clone(),
            looks: |play| {
                let mut out = tasks(play, Hands::Bow);
                out.extend(
                    BALLOONS
                        .iter()
                        .enumerate()
                        .map(|(k, &b)| look(&format!("balloon {k}"), b, Hands::Bow)),
                );
                out.push(guide(play));
                out
            },
        },
        Step {
            chapter: Chapter::Deck7,
            beat: Beat::Haul,
            stands: deck.clone(),
            looks: |play| {
                let mut out = tasks(play, Hands::Bow);
                out.extend([
                    look("the case", prop(play, play.game.props.case), Hands::Bow),
                    look("the pad", PAD, Hands::Rest),
                    // The reel on the belt, where the line is taken.
                    look(
                        "the line at the hip",
                        play.head.position + facing(play.head.yaw()) * Vec3::new(0.1, -0.62, -0.3),
                        Hands::Reach,
                    ),
                    guide(play),
                ]);
                out
            },
        },
        Step {
            chapter: Chapter::Deck7,
            beat: Beat::Rule,
            stands: vec![
                ("the start", START, 0.0),
                ("at the stand", Vec3::new(2.2, 0.0, 2.3), east),
                ("by the arch", CHECKPOINT, east),
            ],
            looks: |play| {
                let mut out = tasks(play, Hands::Reach);
                out.extend([
                    look(
                        "the canister",
                        prop(play, play.game.props.canister),
                        Hands::Reach,
                    ),
                    look("the arch", arch(), Hands::Rest),
                    guide(play),
                ]);
                out
            },
        },
        Step {
            chapter: Chapter::Deck7,
            beat: Beat::Return,
            stands: vec![
                ("the concourse", Vec3::new(6.0, 0.0, 1.0), west),
                ("the meadow", Vec3::new(12.0, 0.0, 2.0), west),
                ("by the arch", CHECKPOINT, west),
            ],
            looks: |play| {
                let mut out = tasks(play, Hands::Rest);
                out.extend([look("the arch", arch(), Hands::Rest), guide(play)]);
                out
            },
        },
        Step {
            chapter: Chapter::Deck7,
            beat: Beat::Incident,
            stands: vec![
                ("the start", START, 0.0),
                ("by the arch", CHECKPOINT, east),
                ("the concourse", Vec3::new(6.0, 0.0, 1.0), east),
            ],
            looks: |play| {
                let mut out = tasks(play, Hands::Rest);
                out.extend([
                    look("the arch", arch(), Hands::Rest),
                    look("the bow", prop(play, play.game.props.bow), Hands::Reach),
                    look("the bank", HAUL_SPOT + Vec3::Y, Hands::Rest),
                    look("Ines", SURVEYOR + SPEAKER_UP, Hands::Rest),
                ]);
                out
            },
        },
        Step {
            chapter: Chapter::Deck7,
            beat: Beat::River,
            stands: vec![
                ("the bank", bank, east),
                ("the bank, upstream", bank + Vec3::new(0.0, 0.0, -2.5), east),
                ("the meadow", Vec3::new(13.0, 0.0, 3.0), east),
            ],
            looks: |play| {
                let mut out = tasks(play, Hands::Bow);
                out.extend([
                    look("the log", prop(play, play.game.props.log), Hands::Bow),
                    look("the cut's mouth", MOUTH, Hands::Rest),
                    look("Ines", SURVEYOR + SPEAKER_UP, Hands::Rest),
                    look("the hut", HUT + Vec3::Y, Hands::Rest),
                ]);
                out
            },
        },
        Step {
            chapter: Chapter::Deck7,
            beat: Beat::Hauling,
            stands: vec![
                ("the bank", bank, east),
                (
                    "the bank, by the mouth",
                    bank + Vec3::new(0.0, 0.0, 1.0),
                    east,
                ),
            ],
            looks: |play| {
                let mut out = tasks(play, Hands::Reach);
                out.extend([
                    look("the log", prop(play, play.game.props.log), Hands::Rest),
                    look("the cut's mouth", MOUTH, Hands::Rest),
                    look(
                        "the line at the hip",
                        play.head.position + facing(play.head.yaw()) * Vec3::new(0.1, -0.62, -0.3),
                        Hands::Reach,
                    ),
                    look("Ines", SURVEYOR + SPEAKER_UP, Hands::Rest),
                ]);
                out
            },
        },
        Step {
            chapter: Chapter::Deck7,
            beat: Beat::Saved,
            stands: vec![("the bank", bank, east)],
            looks: |play| {
                let mut out = tasks(play, Hands::Rest);
                out.extend([
                    look("Ines", SURVEYOR + SPEAKER_UP, Hands::Rest),
                    look("the log in the mouth", MOUTH, Hands::Rest),
                ]);
                out
            },
        },
        Step {
            chapter: Chapter::Deck7,
            beat: Beat::Lost,
            stands: vec![("the bank", bank, east)],
            looks: |play| {
                let mut out = tasks(play, Hands::Rest);
                out.push(look("the hut", HUT + Vec3::Y, Hands::Rest));
                out
            },
        },
    ]
}

/// The controllers in the tracking space for hand poses (hand frame) in
/// the world.
fn touch(play: &Play, hands: [Pose; 2]) -> Touch {
    let mut t = Touch::default();
    for (h, p) in hands.into_iter().enumerate() {
        let world = HandInput::from_hand(h, p, 0.0).pose.expect("posed");
        t.hands[h].pose = Some(to_xr(play.rig.inverse().then(world)));
    }
    t
}

/// The hands for `how`, the eyes at `eye` facing `yaw`, looking at `at`.
fn hands(how: Hands, eye: Vec3, yaw: f32, at: Vec3) -> [Pose; 2] {
    let body = facing(yaw);
    let rest = |side: f32| Pose::new(eye + body * Vec3::new(side * 0.22, -0.55, -0.38), body);
    let dir = (at - eye).normalize_or(body * Vec3::NEG_Z);
    match how {
        Hands::Rest => [rest(-1.0), rest(1.0)],
        Hands::Reach => {
            let shoulder = eye + body * Vec3::new(0.18, -0.22, 0.0);
            let to = at - shoulder;
            let hand = shoulder + to.normalize_or(dir) * to.length().min(0.62);
            [rest(-1.0), Pose::new(hand, toward(to))]
        }
        Hands::Bow => {
            let aim = toward(dir);
            [
                Pose::new(eye + dir * 0.55 - Vec3::Y * 0.06, aim),
                Pose::new(eye - dir * 0.04 + body * Vec3::new(0.09, -0.08, 0.0), aim),
            ]
        }
        // The back of the left wrist turned up to the eyes (the picture
        // tool's pose).
        Hands::Wrist => [
            Pose::new(
                eye + body * Vec3::new(-0.05, -0.35, -0.32),
                body * Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2),
            ),
            rest(1.0),
        ],
    }
}

/// Every breach of the two rules in the steps `of` picks, as a line to
/// read.
fn findings(of: fn(&Step) -> bool) -> Vec<String> {
    let mut out = Vec::new();
    for step in steps().into_iter().filter(of) {
        for &(place, feet, yaw) in &step.stands {
            for height in HEIGHTS {
                // What there is to look at, from the game at that beat.
                let local = Pose::new(Vec3::Y * height, facing(0.0));
                let fresh = || {
                    let mut play = Play::chapter(Tuning::default(), step.chapter);
                    play.skip_to(step.beat, local);
                    play.stand(feet, yaw, local);
                    play.update(FRAME, &Controls::default(), &Touch::default(), local);
                    play
                };
                let looks = (step.looks)(&fresh());
                for l in looks {
                    let mut play = fresh();
                    play.game.repeat();
                    let eye = play.rig.apply(local.position);
                    let mut target = l.at;
                    for k in 0..BEFORE + SETTLE {
                        let pose = hands(l.hands, eye, yaw, target);
                        if l.hands == Hands::Wrist {
                            // The watch is where the wrist is.
                            target = pose[LEFT].apply(level::WRIST);
                        }
                        let world = if k < BEFORE {
                            facing(yaw)
                        } else {
                            toward(target - eye)
                        };
                        let head = Pose::new(local.position, play.rig.rotation.inverse() * world);
                        let t = touch(&play, pose);
                        play.update(FRAME, &Controls::default(), &t, head);
                        let settled = k + CHECKED >= BEFORE + SETTLE && k % 12 == 0;
                        if !settled {
                            continue;
                        }
                        let said = play.game.saying().map_or("no line", |s| s.line.id);
                        for p in hud::shown(&play) {
                            let reading = l.hands == Hands::Wrist && p.name == "wrist panel";
                            let at = format!(
                                "{:?} {:?}, {place}, eyes {height}, looking at {} ({said}): the {}",
                                step.chapter, step.beat, l.what, p.name
                            );
                            if p.name == "wrist panel" && !reading {
                                out.push(format!("{at} shows with the hands at work"));
                            }
                            if reading {
                                continue;
                            }
                            if let Some(off) = p.quad.off_sight_line(play.head.position, target)
                                && off < CONE
                            {
                                out.push(format!("{at} is {off:.1} degrees off the line of sight"));
                            }
                            if p.quad.between_eyes_and_hands(play.head) {
                                out.push(format!("{at} is between the eyes and the hands"));
                            }
                        }
                    }
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

fn clear(of: fn(&Step) -> bool) {
    let found = findings(of);
    assert!(
        found.is_empty(),
        "{} findings:\n{}",
        found.len(),
        found.join("\n")
    );
}

// One rule, "no text is in the way of what a beat has the player look at
// or reach for", in five tests, so that each is done in well under a
// minute on a busy machine.

#[test]
fn no_text_is_in_the_way_on_the_way_down_or_out_of_the_shuttle() {
    clear(|s| s.chapter == Chapter::Arrival && s.beat <= Beat::Disembark);
}

#[test]
fn no_text_is_in_the_way_at_the_desk_or_on_the_way_to_the_deck() {
    clear(|s| {
        s.chapter == Chapter::Arrival && s.beat > Beat::Disembark && s.beat <= Beat::FindDeck
    });
}

#[test]
fn no_text_is_in_the_way_in_the_deck_on_day_one() {
    clear(|s| s.chapter == Chapter::Arrival && s.beat > Beat::FindDeck);
}

#[test]
fn no_text_is_in_the_way_in_the_deck_with_the_rule_running() {
    clear(|s| s.chapter == Chapter::Deck7 && s.beat <= Beat::Rule);
}

#[test]
fn no_text_is_in_the_way_at_the_arch_or_on_the_bank() {
    clear(|s| s.chapter == Chapter::Deck7 && s.beat > Beat::Rule);
}

#[test]
fn every_beat_of_both_chapters_is_looked_at_and_most_have_a_line_showing() {
    let steps = steps();
    use Beat::*;
    let arrival = [
        Descent, Disembark, SignIn, Watch, FindDeck, Arrive, Balloons, DayDone,
    ];
    let deck7 = [
        Arrive, Balloons, Haul, Rule, Return, Incident, River, Hauling, Saved, Lost,
    ];
    for (chapter, beats) in [
        (Chapter::Arrival, &arrival[..]),
        (Chapter::Deck7, &deck7[..]),
    ] {
        for &b in beats {
            assert!(
                steps.iter().any(|s| s.chapter == chapter && s.beat == b),
                "{chapter:?} {b:?} has no step"
            );
        }
    }
    // The subtitle really is up while the looks are checked: a test that
    // sees no panel finds nothing.
    let mut showing = 0;
    for step in &steps {
        let local = Pose::new(Vec3::Y * 1.6, facing(0.0));
        let mut play = Play::chapter(Tuning::default(), step.chapter);
        play.skip_to(step.beat, local);
        let (_, feet, yaw) = step.stands[0];
        play.stand(feet, yaw, local);
        play.game.repeat();
        for _ in 0..BEFORE + SETTLE {
            play.update(FRAME, &Controls::default(), &Touch::default(), local);
        }
        showing += usize::from(hud::shown(&play).iter().any(|p| p.name == "subtitle"));
    }
    assert!(
        showing >= steps.len() - 2,
        "{showing} of {} steps",
        steps.len()
    );
}
