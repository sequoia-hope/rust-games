//! A play-test by computation: at every step of both story games and in
//! the hub, a player stands where the step is done and looks at what it
//! has them look at, aim at or reach for, and no text panel may be in the
//! way.
//!
//! The owner's report from the headset (2026-12-08): "when I have to shoot
//! the rope arrow that becomes a zip line, the instructions were right in
//! front of my face", and: "if a character is expected to stand in one
//! location and shoot at another location, then you can render that and
//! see if there's something in the way. It can be computed."
//!
//! So each step below says where the player stands (a few plausible
//! spots), and what they look at there (the game's own objective marker,
//! a fire to light an arrow in, a padlock, a drone as it flies). The real
//! game is driven to that step (`Play::update` with scripted controllers:
//! the bow or the pistol is really taken, which starts the run; the
//! objectives before the step are marked done with the staging the picture
//! tool uses), its character says the step's line, and the head turns to
//! the target from wherever it was looking when the line began. Then every
//! panel the frame draws (`vp_quest::panels::shown`) is checked against
//! two rules:
//!
//! 1. **The sight line.** No part of a panel nearer than the target may be
//!    within [`CONE`] degrees of the line from the eyes to the target.
//! 2. **The hands.** No panel may be between the eyes and the hands'
//!    working space (`panels::HANDS_*`), and the wrist guide must not show
//!    while the hands are at work.
//!
//! The menu is left out: it is opened on purpose and closed the same way.

use glam::{Quat, Vec3};
use pk_xr::touch::Touch;
use vp_quest::panels::{self, Shown};
use vp_quest::play::{Controls, Play, to_xr};
use vp_sim::area::{
    BOW_ORIGIN, BOW_START_SPOT, BOW_STATION, EXIT_PORTALS, FIELD_Y, GUN_ORIGIN, GUN_START_SPOT,
    GUN_STATION, PORTAL_SPOT, PORTAL_STATION, PORTALS,
};
use vp_sim::bow_area::{
    BEACON_POSITIONS, BRAZIER_FIRE_POS, FIELD_FIRE_POS, LANDING_BEACONS, MID_FIRE_POS,
    ZIPLINE_END_POST, ZIPLINE_START_POST,
};
use vp_sim::gun_area::{COOLANT_VALVE_AT, POWER_LEVER_AT};
use vp_sim::minigame::{MinigameId, MinigameState};
use vp_sim::model::{self, Model};
use vp_sim::room::PropKind;
use vp_sim::script::FRAME;
use vp_sim::{GRAB_POINT, HandInput, LEFT, Pose, RIGHT, Tuning, facing};

/// How far off the line of sight a panel's nearest edge must be, degrees.
///
/// Why 12: the head is not a pointer. A player aims with the eyes, and the
/// head settles within about 10° of the target; a drawn bow's riser and
/// the arrow hand take up some 8° around the line of sight; and an arrow
/// is aimed above a far target, a pistol led ahead of a drone, by a few
/// degrees more. Text within 12° of the target is, for some of those
/// players, on it. It is measured from the panel's edge, so a wide panel
/// gets no closer than a small one.
const CONE: f32 = 12.0;

/// The heights of the eyes the steps are played at, m: a short adult or a
/// tall child, the 1.6 m the scripts and pictures use, a tall adult.
const HEIGHTS: [f32; 3] = [1.45, 1.6, 1.8];

/// How long the head looks where it did when the line began, and then at
/// the target before the panels are checked, in frames: half a second,
/// and a second and a quarter (the time to turn, raise the bow and draw:
/// a panel that was in the way has had time to get out of it).
const BEFORE: usize = 36;
const SETTLE: usize = 90;
/// The frames at the end of [`SETTLE`] that are checked, every twelfth:
/// the last half second.
const CHECKED: usize = 36;

/// Only panels this near the eyes count, m: farther ones are another
/// area's (the games are 120 m apart).
const NEAR: f32 = 60.0;

/// What the hands are doing while the player looks at a target.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hands {
    /// At the sides.
    Rest,
    /// The right hand goes to the target (or as far toward it as an arm
    /// reaches), empty.
    Reach,
    /// The bow held out in the left hand along the line of sight, the
    /// right hand back at the string.
    Bow,
    /// The pistol held out in the right hand along the line of sight.
    Pistol,
}

/// What the player looks at.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Target {
    /// A fixed point of the level.
    Point(Vec3),
    /// The game's objective marker (`Sim::objective_marker`), wherever the
    /// step puts it.
    Marker,
    /// Drone `k` of the wave in the air, followed as it flies.
    Drone(usize),
    /// The carrier's weak point `k`.
    WeakPoint(usize),
    /// Prop `k` of the area (a padlock on its hasp).
    Prop(usize),
}

#[derive(Clone, Copy, Debug)]
struct Look {
    what: &'static str,
    target: Target,
    hands: Hands,
}

const fn look(what: &'static str, target: Target, hands: Hands) -> Look {
    Look {
        what,
        target,
        hands,
    }
}

/// Which area a step is in, and how far into its game.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    Hub,
    /// Beacon Ridge: 0 before the bow is taken, then with that many
    /// objectives less one done (1: the watchtower beacon is next).
    Ridge(usize),
    /// Relay Depot, the same; `wave` is the wave in the air.
    Depot(usize, u32),
}

struct Step {
    name: &'static str,
    stage: Stage,
    /// Where the player may stand for it: a name and the feet, in the
    /// area's own frame (from its start spot).
    stands: Vec<(&'static str, Vec3)>,
    looks: Vec<Look>,
}

/// A player in the world: the game, where the feet are and how high the
/// eyes.
struct Player {
    play: Play,
    feet: Vec3,
    height: f32,
}

/// The turn that looks from `from` at `to` (-Z along the way, level
/// across).
fn toward(from: Vec3, to: Vec3) -> Quat {
    let d = (to - from).normalize_or(Vec3::NEG_Z);
    facing(d.x.atan2(-d.z)) * Quat::from_rotation_x(d.y.clamp(-1.0, 1.0).asin())
}

impl Player {
    fn eye(&self) -> Vec3 {
        self.feet + Vec3::Y * self.height
    }

    /// One frame: the head turned `look` (in the world), the hands (in
    /// their own frames, in the world) as given.
    fn frame(&mut self, look: Quat, hands: [Option<(Pose, f32)>; 2]) {
        let rig = self.play.rig.inverse();
        let head = rig.then(Pose::new(self.eye(), look));
        let mut t = Touch::default();
        for (h, x) in hands.into_iter().enumerate() {
            if let Some((p, grip)) = x {
                let world = HandInput::from_hand(h, p, grip).pose.expect("posed");
                t.hands[h].pose = Some(to_xr(rig.then(world)));
                t.hands[h].squeeze = grip;
            }
        }
        self.play.update(FRAME, &Controls::default(), &t, head);
    }

    /// Stands at `feet`, the eyes `height` up, facing -Z.
    fn stand(&mut self, feet: Vec3, height: f32) {
        self.feet = feet;
        self.height = height;
        let head = Pose::at(Vec3::Y * height);
        self.play.stand(feet, 0.0, head);
    }

    /// The hands at the sides, open: a bow or a pistol taken stays in its
    /// hand with the grip let go.
    fn rest(&self) -> [Option<(Pose, f32)>; 2] {
        let eye = self.eye();
        let r = facing(0.0);
        [
            Some((Pose::new(eye + Vec3::new(-0.25, -0.6, -0.15), r), 0.0)),
            Some((Pose::new(eye + Vec3::new(0.25, -0.6, -0.15), r), 0.0)),
        ]
    }

    /// The hands for `hands`, the eyes on `target`.
    fn hands(&self, hands: Hands, target: Vec3) -> [Option<(Pose, f32)>; 2] {
        let eye = self.eye();
        let aim = toward(eye, target);
        let mut out = self.rest();
        match hands {
            Hands::Rest => {}
            Hands::Reach => {
                // From the right shoulder, as far as an arm goes.
                let shoulder = eye + facing(aim_yaw(eye, target)) * Vec3::new(0.18, -0.2, 0.0);
                let to = target - shoulder;
                let palm = shoulder + to.clamp_length_max(0.65);
                let r = facing(aim_yaw(eye, target));
                out[RIGHT] = Some((Pose::new(palm - r * GRAB_POINT, r), 0.0));
            }
            Hands::Bow => {
                // As `vp_sim`'s archery tests hold it: 0.55 m out, a
                // little under the eyes; the right hand at the string,
                // drawn.
                let bow = Pose::new(eye - Vec3::Y * 0.1 + aim * Vec3::new(0.0, 0.0, -0.55), aim);
                let grip = Model::Bow.grip(LEFT).expect("a bow has a grip");
                out[LEFT] = Some((bow.then(grip.inverse()), 0.0));
                let arrow = Model::Arrow.grip(RIGHT).expect("an arrow has a grip");
                out[RIGHT] = Some((bow.then(model::nocked(0.45)).then(arrow.inverse()), 0.0));
            }
            Hands::Pistol => {
                let gun = Pose::new(eye - Vec3::Y * 0.12 + aim * Vec3::new(0.0, 0.0, -0.5), aim);
                let grip = Model::Pistol.grip(RIGHT).expect("a pistol has a grip");
                // The grip let go: the pistol stays in hand (a squeeze
                // would drop it).
                out[RIGHT] = Some((gun.then(grip.inverse()), 0.0));
            }
        }
        out
    }

    /// Takes prop `p` from where it lies with hand `h`, reaching down on
    /// it from above (as `vp_sim::guide`'s test takes the bow).
    fn take(&mut self, h: usize, p: usize) {
        let c = self.play.sim.prop_pose(p).position;
        let r = facing(0.0);
        let look = toward(self.eye(), c);
        let over = |up: f32| Pose::new(c + Vec3::Y * up - r * GRAB_POINT, r);
        for (up, grip, n) in [(0.14, 0.0, 4), (0.03, 0.0, 10), (0.03, 1.0, 6)] {
            for _ in 0..n {
                let mut hands = self.rest();
                hands[h] = Some((over(up), grip));
                self.frame(look, hands);
            }
        }
        assert_eq!(
            self.play.sim.holding(h),
            Some(p),
            "hand {h} takes the {}",
            self.play.sim.prop_kind(p).name()
        );
    }
}

/// The yaw from `from` to `to`.
fn aim_yaw(from: Vec3, to: Vec3) -> f32 {
    let d = to - from;
    d.x.atan2(-d.z)
}

/// The area's start spot, and its game.
fn area(stage: Stage) -> (Vec3, Option<MinigameId>) {
    match stage {
        Stage::Hub => (PORTAL_SPOT, None),
        Stage::Ridge(_) => (BOW_START_SPOT, Some(MinigameId::Bow)),
        Stage::Depot(..) => (GUN_START_SPOT, Some(MinigameId::Gun)),
    }
}

/// The first prop of `station` of kind `kind`.
fn prop_of(play: &Play, station: usize, kind: PropKind) -> usize {
    play.sim
        .props_of(station)
        .into_iter()
        .find(|&i| play.sim.prop_kind(i) == kind && !play.sim.is_stashed(i))
        .unwrap_or_else(|| panic!("station {station} has a {kind:?}"))
}

/// The game driven to `stage`, the player at the area's start.
fn staged(stage: Stage) -> Player {
    let mut play = Play::new(Tuning::default());
    let head = Pose::at(Vec3::Y * 1.6);
    let station = match stage {
        Stage::Hub => PORTAL_STATION,
        Stage::Ridge(_) => BOW_STATION,
        Stage::Depot(..) => GUN_STATION,
    };
    play.go_to(station, head);
    let mut p = Player {
        play,
        feet: area(stage).0,
        height: 1.6,
    };
    p.stand(area(stage).0, 1.6);
    // Arriving: the character's welcome begins.
    for _ in 0..4 {
        let hands = p.rest();
        p.frame(facing(0.0), hands);
    }
    match stage {
        Stage::Hub => {}
        Stage::Ridge(n) => {
            let view = p.play.sim.minigame_view(MinigameId::Bow);
            assert_eq!(view.state, MinigameState::Intro, "Maren's welcome");
            if n > 0 {
                let bow = prop_of(&p.play, BOW_STATION, PropKind::Model(Model::Bow));
                p.take(LEFT, bow);
                let hands = p.rest();
                p.frame(facing(0.0), hands);
                let view = p.play.sim.minigame_view(MinigameId::Bow);
                assert_eq!(view.state, MinigameState::Playing, "the bow starts it");
                p.play.sim.stage_bow_run(n - 1);
            }
        }
        Stage::Depot(n, wave) => {
            let view = p.play.sim.minigame_view(MinigameId::Gun);
            assert_eq!(view.state, MinigameState::Intro, "Tinker-7's welcome");
            if n > 0 {
                let gun = prop_of(&p.play, GUN_STATION, PropKind::Model(Model::Pistol));
                p.take(RIGHT, gun);
                let hands = p.rest();
                p.frame(facing(0.0), hands);
                let view = p.play.sim.minigame_view(MinigameId::Gun);
                assert_eq!(view.state, MinigameState::Playing, "the pistol starts it");
                p.play.sim.stage_gun_run(n - 1);
                if wave != p.play.sim.minigame_view(MinigameId::Gun).wave {
                    p.play.sim.stage_gun_wave(wave);
                }
            }
        }
    }
    p
}

/// Where `target` is now, if it is there.
fn place(p: &Player, target: Target) -> Option<Vec3> {
    let sim = &p.play.sim;
    match target {
        Target::Point(at) => Some(at),
        Target::Marker => sim.objective_marker(),
        Target::Drone(k) => sim.drone_views().get(k).map(|d| d.pose.position),
        Target::WeakPoint(k) => sim
            .drone_views()
            .iter()
            .find(|d| d.is_carrier)
            .and_then(|d| d.weak_points.get(k).copied()),
        Target::Prop(k) => Some(sim.prop_pose(k).position),
    }
}

/// The nearest a panel came to a line of sight, and where.
struct Closest {
    panel: &'static str,
    gap: f32,
    case: String,
}

/// One thing in the way.
#[derive(Clone, Debug)]
struct Flag {
    step: &'static str,
    look: &'static str,
    panel: &'static str,
    /// What is wrong: within the cone (and how far off the line, degrees),
    /// or between the eyes and the hands.
    gap: Option<f32>,
    /// Where and how it was found (the worst case of its kind).
    case: String,
    /// In how many of the cases tried.
    count: usize,
}

/// The panels in the way of `target` (or of the hands) this frame: each
/// with how far off the line of sight it is, `None` for the hands' rule.
/// `closest` keeps the nearest any panel came to a line of sight, by
/// panel, for the report of a run that passes.
fn in_the_way(
    p: &Player,
    target: Vec3,
    case: &str,
    closest: &mut Vec<Closest>,
) -> Vec<(&'static str, Option<f32>)> {
    let eye = p.eye();
    let head = Pose::new(eye, toward(eye, target));
    let mut out = Vec::new();
    for Shown { index, name, quad } in panels::shown(&p.play) {
        if index == vp_quest::hud::MENU_PANEL || (quad.nearest(eye) - eye).length() > NEAR {
            continue;
        }
        if let Some(gap) = quad.off_sight_line(eye, target) {
            match closest.iter_mut().find(|c| c.panel == name) {
                Some(c) if c.gap <= gap => {}
                Some(c) => (c.gap, c.case) = (gap, case.to_string()),
                None => closest.push(Closest {
                    panel: name,
                    gap,
                    case: case.to_string(),
                }),
            }
            if gap < CONE {
                out.push((name, Some(gap)));
            }
        }
        if quad.between_eyes_and_hands(head) {
            out.push((name, None));
        }
    }
    if p.play.wrist.shown.is_some() {
        out.push(("wrist guide (showing while the hands work)", None));
    }
    out
}

/// Plays `step` from every stand, at every height, each look from every
/// way the head might have been turned when the line began, and returns
/// what was in the way.
fn play_step(step: &Step, closest: &mut Vec<Closest>) -> Vec<Flag> {
    let (origin, game) = area(step.stage);
    let mut flags: Vec<Flag> = Vec::new();
    for &(stand, local) in &step.stands {
        let mut p = staged(step.stage);
        for height in HEIGHTS {
            p.stand(origin + local, height);
            // The character comes to this part of the area and says so.
            for _ in 0..4 {
                let hands = p.rest();
                p.frame(facing(0.0), hands);
            }
            for (k, l) in step.looks.iter().enumerate() {
                // Where the head was turned when the line began: already
                // on the target, the way the area faces, at the speaker,
                // or at the step's target before this one.
                let mut before: Vec<(String, Option<Target>)> =
                    vec![("on it".into(), None), ("ahead".into(), None)];
                let speaker = game.and_then(|id| {
                    let who = id.guide_character();
                    p.play
                        .sim
                        .character_views()
                        .into_iter()
                        .find(|c| c.id == who)
                        .map(|c| c.pose.position + Vec3::Y * 1.5)
                });
                if let Some(at) = speaker {
                    before.push(("at the speaker".into(), Some(Target::Point(at))));
                }
                if step.looks.len() > 1 {
                    let other = &step.looks[(k + step.looks.len() - 1) % step.looks.len()];
                    before.push((format!("at {}", other.what), Some(other.target)));
                }
                for (b, (from, first)) in before.into_iter().enumerate() {
                    let Some(at) = place(&p, l.target) else {
                        panic!("{}: nothing to look at for {}", step.name, l.what);
                    };
                    // A new line: its panel starts afresh. (And the drones
                    // never get the shield down: a stun would restart
                    // their wave under the test.)
                    p.play.subtitle = Default::default();
                    if let Some(id) = game {
                        p.play.sim.repeat_guide(id);
                        p.play.sim.set_shield(3);
                    }
                    let eye = p.eye();
                    let first = match (b, first) {
                        (0, _) => toward(eye, at),
                        (_, Some(t)) => toward(eye, place(&p, t).unwrap_or(at)),
                        _ => facing(0.0),
                    };
                    for _ in 0..BEFORE {
                        let hands = p.rest();
                        p.frame(first, hands);
                    }
                    for f in 0..SETTLE {
                        let Some(at) = place(&p, l.target) else { break };
                        let hands = p.hands(l.hands, at);
                        p.frame(toward(p.eye(), at), hands);
                        if f + CHECKED < SETTLE || !(SETTLE - 1 - f).is_multiple_of(12) {
                            continue;
                        }
                        let Some(at) = place(&p, l.target) else { break };
                        let case =
                            format!("{stand}, eyes {height} m, looking {from} when the line began");
                        let seen = format!("{} / looking at {}: {case}", step.name, l.what);
                        for (panel, gap) in in_the_way(&p, at, &seen, closest) {
                            let case = case.clone();
                            match flags.iter_mut().find(|x| {
                                x.look == l.what
                                    && x.panel == panel
                                    && x.gap.is_some() == gap.is_some()
                            }) {
                                Some(x) => {
                                    x.count += 1;
                                    if let (Some(g), Some(worst)) = (gap, x.gap)
                                        && g < worst
                                    {
                                        x.gap = gap;
                                        x.case = case;
                                    }
                                }
                                None => flags.push(Flag {
                                    step: step.name,
                                    look: l.what,
                                    panel,
                                    gap,
                                    case,
                                    count: 1,
                                }),
                            }
                        }
                    }
                    if let Some(game) = game {
                        assert!(
                            p.play.sim.dialogue_line().is_some(),
                            "{}: the line was still being said when the panels were checked ({stand}, {height}, {}, {from}; {:?}; {:?})",
                            step.name,
                            l.what,
                            p.play.sim.minigame_view(game),
                            p.play.notices
                        );
                    }
                    // No scripted hand pressed its way out of the step.
                    assert_eq!(
                        vp_sim::area::area_of(p.play.head.position),
                        vp_sim::area::area_of(origin),
                        "{}: still in its area",
                        step.name
                    );
                }
            }
        }
    }
    flags
}

/// The report of `flags`, one line each.
fn report(flags: &[Flag]) -> String {
    flags
        .iter()
        .map(|f| {
            let how = match f.gap {
                Some(g) => format!(
                    "{g:.1} deg off the line of sight ({:.1} inside the {CONE} deg cone)",
                    CONE - g
                ),
                None => "between the eyes and the hands".to_string(),
            };
            format!(
                "  {} / looking at {}: {} is {how}; worst: {} ({} checks)",
                f.step, f.look, f.panel, f.case, f.count
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn check(steps: &[Step]) {
    let mut closest = Vec::new();
    let flags: Vec<Flag> = steps
        .iter()
        .flat_map(|s| play_step(s, &mut closest))
        .collect();
    // For a run with `--no-capture`: how near each panel came.
    for c in &closest {
        println!(
            "{}: never nearer than {:.1} deg to a line of sight ({})",
            c.panel, c.gap, c.case
        );
    }
    assert!(
        flags.is_empty(),
        "text in the way of what the player is doing:\n{}",
        report(&flags)
    );
}

/// The stands of a step: `at` and a pace to either side of it (0.35 m, as
/// far as a player shuffles without meaning to).
fn around(name: &'static str, at: Vec3) -> Vec<(&'static str, Vec3)> {
    vec![
        (name, at),
        ("a pace left of it", at - Vec3::X * 0.35),
        ("a pace right of it", at + Vec3::X * 0.35),
    ]
}

/// Beacon Ridge's steps. Places are from its start spot: the watchtower
/// deck round (0, 0), the mid-ridge from the bridge's end (z -8.8) to the
/// cliff's edge (z -20.8), the landing field below it round (0, -41).
fn ridge_steps() -> Vec<Step> {
    let local = |world: Vec3| world - BOW_ORIGIN;
    let start = Vec3::ZERO;
    // Within an arm of the brazier, and of each fire pit: where an arrow
    // is lit.
    let by = |fire: Vec3, floor: f32| Vec3::new(local(fire).x + 0.4, floor, local(fire).z + 0.45);
    let field = |x: f32, z: f32| Vec3::new(x, FIELD_Y, z);
    vec![
        Step {
            name: "Beacon Ridge: pick up the bow",
            stage: Stage::Ridge(0),
            stands: around("the start", start),
            looks: vec![look("the bow on the bench", Target::Marker, Hands::Reach)],
        },
        Step {
            name: "Beacon Ridge: light the watchtower beacon",
            stage: Stage::Ridge(1),
            stands: [
                around("the start", start),
                vec![("by the brazier", by(BRAZIER_FIRE_POS, 0.0))],
            ]
            .concat(),
            looks: vec![
                look("the brazier", Target::Point(BRAZIER_FIRE_POS), Hands::Reach),
                look("the watchtower beacon", Target::Marker, Hands::Bow),
            ],
        },
        Step {
            name: "Beacon Ridge: lower the drawbridge",
            stage: Stage::Ridge(2),
            stands: around("the start", start),
            looks: vec![look(
                "the top of the raised bridge",
                Target::Marker,
                Hands::Bow,
            )],
        },
        Step {
            name: "Beacon Ridge: light the mid-ridge beacon",
            stage: Stage::Ridge(3),
            stands: vec![
                ("off the bridge", Vec3::new(0.0, 0.0, -9.6)),
                ("by the fire pit", by(MID_FIRE_POS, 0.0)),
                ("the middle of the mid-ridge", Vec3::new(0.0, 0.0, -13.0)),
            ],
            looks: vec![
                look("the fire pit", Target::Point(MID_FIRE_POS), Hands::Reach),
                look("the beacon on its pillar", Target::Marker, Hands::Bow),
            ],
        },
        Step {
            // The step the owner hit.
            name: "Beacon Ridge: rope arrow down to the landing field (the zip line)",
            stage: Stage::Ridge(4),
            stands: vec![
                // Where `vp_sim`'s playthrough shoots it from.
                (
                    "the cliff's edge, right of the line's post",
                    Vec3::new(1.0, 0.0, -19.6),
                ),
                (
                    "the cliff's edge, left of the line's post",
                    Vec3::new(-1.0, 0.0, -19.6),
                ),
                ("a few steps back from the edge", Vec3::new(0.7, 0.0, -18.2)),
            ],
            looks: vec![
                look("the post on the landing field", Target::Marker, Hands::Bow),
                look(
                    "the line's post at the cliff",
                    Target::Point(ZIPLINE_START_POST),
                    Hands::Reach,
                ),
            ],
        },
        Step {
            name: "Beacon Ridge: light the landing beacons",
            stage: Stage::Ridge(5),
            stands: vec![
                // One metre past the line's far post.
                (
                    "where the ride lands",
                    field(0.0, local(ZIPLINE_END_POST).z - 1.0),
                ),
                ("by the field's fire pit", by(FIELD_FIRE_POS, FIELD_Y)),
                ("the head of the strip", field(0.0, -37.0)),
            ],
            looks: vec![
                look(
                    "the field's fire pit",
                    Target::Point(FIELD_FIRE_POS),
                    Hands::Reach,
                ),
                look(
                    "the left landing beacon",
                    Target::Point(BEACON_POSITIONS[LANDING_BEACONS[0]] + Vec3::Y * 0.6),
                    Hands::Bow,
                ),
                look(
                    "the right landing beacon",
                    Target::Point(BEACON_POSITIONS[LANDING_BEACONS[1]] + Vec3::Y * 0.6),
                    Hands::Bow,
                ),
            ],
        },
        Step {
            name: "Beacon Ridge: leave by the door",
            stage: Stage::Ridge(0),
            stands: around("the start", start),
            looks: vec![look(
                "the exit door",
                Target::Point(EXIT_PORTALS[0].arch + Vec3::Y * 1.1),
                Hands::Rest,
            )],
        },
    ]
}

/// Relay Depot's steps. Places are from its start spot: the workbench is
/// 1.2 m ahead of it, the cabinets 2.8 m to either side and 2.3 m ahead,
/// the courtyard beyond.
fn depot_steps() -> Vec<Step> {
    let play = Play::new(Tuning::default());
    let padlocks: Vec<usize> = play
        .sim
        .props_of(GUN_STATION)
        .into_iter()
        .filter(|&i| play.sim.prop_kind(i) == PropKind::Model(Model::Padlock))
        .collect();
    assert_eq!(padlocks.len(), 2, "two padlocks");
    let pistol = prop_of(&play, GUN_STATION, PropKind::Model(Model::Pistol));
    let local = |world: Vec3| world - GUN_ORIGIN;
    let start = Vec3::ZERO;
    // In the courtyard past the workbench, and off to its left, more than
    // a subtitle's distance from Tinker-7.
    let courtyard = vec![
        ("the start", start),
        ("a pace left of it", start - Vec3::X * 0.35),
        ("a pace right of it", start + Vec3::X * 0.35),
        (
            "the courtyard, past the workbench",
            Vec3::new(0.0, 0.0, -4.5),
        ),
        ("the courtyard's left side", Vec3::new(-3.0, 0.0, -5.0)),
    ];
    let wave = |name: &'static str, n: usize, wave: u32, drones: usize| Step {
        name,
        stage: Stage::Depot(n, wave),
        stands: courtyard.clone(),
        looks: [
            look("a drone (the first)", Target::Drone(0), Hands::Pistol),
            look("a drone (the second)", Target::Drone(1), Hands::Pistol),
            look("a drone (the third)", Target::Drone(2), Hands::Pistol),
        ][..drones]
            .to_vec(),
    };
    vec![
        Step {
            name: "Relay Depot: pick up the pistol",
            stage: Stage::Depot(0, 0),
            stands: around("the start", start),
            looks: vec![look(
                "the pistol on the workbench",
                Target::Prop(pistol),
                Hands::Reach,
            )],
        },
        Step {
            name: "Relay Depot: shoot the padlocks",
            stage: Stage::Depot(1, 1),
            stands: around("the start", start),
            looks: vec![
                look(
                    "the supply locker's padlock",
                    Target::Prop(padlocks[0]),
                    Hands::Pistol,
                ),
                look(
                    "the breaker cabinet's padlock",
                    Target::Prop(padlocks[1]),
                    Hands::Pistol,
                ),
            ],
        },
        Step {
            name: "Relay Depot: restore power",
            stage: Stage::Depot(2, 1),
            stands: vec![
                // An arm's length in front of the cabinet, and of the valve.
                (
                    "in front of the breaker cabinet",
                    Vec3::new(local(POWER_LEVER_AT).x, 0.0, local(POWER_LEVER_AT).z + 0.9),
                ),
                (
                    "in front of the coolant valve",
                    Vec3::new(
                        local(COOLANT_VALVE_AT).x,
                        0.0,
                        local(COOLANT_VALVE_AT).z + 0.75,
                    ),
                ),
                ("the start", start),
            ],
            looks: vec![
                look(
                    "the breaker lever",
                    Target::Point(POWER_LEVER_AT),
                    Hands::Reach,
                ),
                look(
                    "the coolant valve",
                    Target::Point(COOLANT_VALVE_AT),
                    Hands::Reach,
                ),
            ],
        },
        wave("Relay Depot: the first wave of drones", 3, 1, 2),
        wave("Relay Depot: the second wave of drones", 3, 2, 3),
        Step {
            name: "Relay Depot: the carrier drone",
            stage: Stage::Depot(4, 3),
            stands: courtyard.clone(),
            looks: vec![
                look("the carrier", Target::Drone(0), Hands::Pistol),
                look(
                    "the carrier's first weak point",
                    Target::WeakPoint(0),
                    Hands::Pistol,
                ),
                look(
                    "the carrier's third weak point",
                    Target::WeakPoint(2),
                    Hands::Pistol,
                ),
                look("an escort drone", Target::Drone(1), Hands::Pistol),
                look("the other escort drone", Target::Drone(2), Hands::Pistol),
            ],
        },
        Step {
            name: "Relay Depot: leave by the door",
            stage: Stage::Depot(0, 0),
            stands: around("the start", start),
            looks: vec![look(
                "the exit door",
                Target::Point(EXIT_PORTALS[1].arch + Vec3::Y * 1.1),
                Hands::Rest,
            )],
        },
    ]
}

/// The hub's portal alcove: a button on each pedestal, a portal behind
/// each.
fn hub_steps() -> Vec<Step> {
    vec![Step {
        name: "The hub: choose a game",
        stage: Stage::Hub,
        stands: around("the portal spot", Vec3::ZERO),
        looks: vec![
            look(
                "Beacon Ridge's button",
                Target::Point(PORTALS[0].button),
                Hands::Reach,
            ),
            look(
                "Relay Depot's button",
                Target::Point(PORTALS[1].button),
                Hands::Reach,
            ),
            look(
                "Beacon Ridge's portal",
                Target::Point(PORTALS[0].arch + Vec3::Y * 1.1),
                Hands::Rest,
            ),
            look(
                "Relay Depot's portal",
                Target::Point(PORTALS[1].arch + Vec3::Y * 1.1),
                Hands::Rest,
            ),
        ],
    }]
}

/// The steps of `steps` whose names have one of `parts` in them: a game is
/// checked a few steps to a test, so that no test is a slow one and they
/// run side by side.
fn some(steps: Vec<Step>, parts: &[&str]) -> Vec<Step> {
    let picked: Vec<Step> = steps
        .into_iter()
        .filter(|s| parts.iter().any(|p| s.name.contains(p)))
        .collect();
    assert_eq!(picked.len(), parts.len(), "each of {parts:?} names a step");
    picked
}

#[test]
fn no_text_is_in_the_way_on_beacon_ridges_watchtower_and_mid_ridge() {
    check(&some(
        ridge_steps(),
        &["the bow", "watchtower", "drawbridge", "mid-ridge"],
    ));
}

/// The step the owner hit in the headset on 2026-12-08, and the one after
/// it.
#[test]
fn no_text_is_in_the_way_of_the_zip_line_shot_or_on_the_landing_field() {
    check(&some(
        ridge_steps(),
        &["zip line", "landing beacons", "leave by the door"],
    ));
}

#[test]
fn no_text_is_in_the_way_of_relay_depots_pistol_padlocks_and_power() {
    check(&some(
        depot_steps(),
        &[
            "the pistol",
            "padlocks",
            "restore power",
            "leave by the door",
        ],
    ));
}

#[test]
fn no_text_is_in_the_way_of_relay_depots_drones() {
    check(&some(depot_steps(), &["first wave", "second wave"]));
}

#[test]
fn no_text_is_in_the_way_of_relay_depots_carrier() {
    check(&some(depot_steps(), &["carrier"]));
}

/// Every step of both games is in one of the tests above.
#[test]
fn every_step_is_checked() {
    assert_eq!(ridge_steps().len(), 4 + 3);
    assert_eq!(depot_steps().len(), 4 + 2 + 1);
}

#[test]
fn no_text_is_in_the_way_in_the_hub() {
    check(&hub_steps());
}

/// The model is the game's: each step's stands are in its area, on the
/// part of it the step is done from, and its game is at that step there.
#[test]
fn every_step_is_staged_where_the_game_has_it() {
    for step in ridge_steps().iter().chain(&depot_steps()) {
        let (origin, game) = area(step.stage);
        let id = game.expect("a game's step");
        for &(stand, local) in &step.stands {
            let mut p = staged(step.stage);
            p.stand(origin + local, 1.6);
            for _ in 0..4 {
                let hands = p.rest();
                p.frame(facing(0.0), hands);
            }
            // Every panel shows all of its text there (the objectives
            // panels are as tall as their lists, the subtitle as its line).
            for (k, t) in panels::panel_texts(&p.play).iter().enumerate() {
                assert!(
                    vp_quest::text::fits(&t.spec()),
                    "{}: {stand}: {} cuts its text short: {t:?}",
                    step.name,
                    panels::NAMES[k]
                );
            }
            let sim = &p.play.sim;
            assert_eq!(sim.area_of_head(), id.area(), "{}: {stand}", step.name);
            let done = match step.stage {
                Stage::Ridge(n) | Stage::Depot(n, _) => n.saturating_sub(1),
                Stage::Hub => 0,
            };
            let view = sim.minigame_view(id);
            assert_eq!(
                view.objectives.iter().filter(|o| o.done).count(),
                done,
                "{}: {stand}",
                step.name
            );
            // The feet are on the ground there: a teleport's arc dropped
            // on the spot lands at its height.
            let feet = origin + local;
            let land = sim
                .teleport_arc(feet + Vec3::Y * 1.0, Vec3::NEG_Y)
                .landing
                .unwrap_or_else(|| panic!("{}: {stand} is over nothing", step.name));
            assert!(
                (land.at.y - feet.y).abs() < 0.05,
                "{}: {stand} stands at {} but the ground is at {}",
                step.name,
                feet.y,
                land.at.y
            );
        }
    }
}
