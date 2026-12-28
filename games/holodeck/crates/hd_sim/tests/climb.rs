//! Deck 6 with hands alone: up the holds, a fall, over the top, and the
//! line gun's two plates to the summit.

mod common;

use common::*;
use hd_sim::climb::{ClimbEvent, Stage};
use hd_sim::vp_sim::model::Model;
use hd_sim::vp_sim::{LEFT, Pose, Quat, RIGHT, Vec3, facing};
use hd_sim::{Beat, Game, GameEvent, level};

/// At the foot of the first step, an arm from its holds.
fn at_the_wall() -> (Game, Hands) {
    let (mut g, mut h) = at(Beat::Climb);
    let foot = Vec3::new(level::DECK6.x, 0.0, level::STEPS[0].0 + 0.45);
    h.walk(&mut g, foot, 1.0);
    (g, h)
}

/// Hand `hand` onto the grip point `at` and shut.
fn grip(h: &mut Hands, g: &mut Game, hand: usize, at: Vec3) {
    h.grip[hand] = 0.0;
    h.run(g, 0.05);
    let to = h.grabbing(at);
    h.glide(g, hand, to, 0.25);
    h.grip[hand] = 1.0;
    h.run(g, 0.08);
}

/// The held hand pulled down to `up` over the feet (the body rises).
fn pull_down(h: &mut Hands, g: &mut Game, hand: usize, up: f32) {
    for _ in 0..90 {
        let now = h.pose[hand].position.y - h.feet.y;
        if now <= up + 0.005 {
            break;
        }
        h.pose[hand].position.y -= (now - up).min(0.02);
        h.frame(g);
    }
}

/// Where a hand takes hold `k`: just off its face.
fn at_hold(k: usize) -> Vec3 {
    level::hold(k) + Vec3::Z * (level::HOLD_HALF.z + 0.03)
}

/// Up the holds, hand over hand, as far as hold `to`. Returns the hand on
/// it.
fn climb_to(h: &mut Hands, g: &mut Game, to: usize) -> usize {
    let mut hand = LEFT;
    for k in 0..=to {
        hand = if k.is_multiple_of(2) { LEFT } else { RIGHT };
        // Within reach: no higher than a hand goes over the feet.
        let reach = level::hold(k).y - h.feet.y;
        assert!(reach < 2.1, "hold {k} is {reach} m over the feet");
        grip(h, g, hand, at_hold(k));
        assert!(g.climb().holds(hand), "took hold {k}");
        h.grip[1 - hand] = 0.0;
        pull_down(h, g, hand, 1.05);
    }
    hand
}

fn climb_events(h: &Hands) -> Vec<ClimbEvent> {
    h.game_events
        .iter()
        .filter_map(|e| match e {
            GameEvent::Climb(c) => Some(*c),
            _ => None,
        })
        .collect()
}

/// Over the top of the first step from the foot of it.
fn over_the_top(h: &mut Hands, g: &mut Game) {
    let hand = climb_to(h, g, level::HOLDS - 1);
    let other = 1 - hand;
    let lip = Vec3::new(
        level::DECK6.x + if other == LEFT { -0.2 } else { 0.2 },
        level::STEPS[0].2,
        level::STEPS[0].0 + 0.05,
    );
    grip(h, g, other, lip);
    assert!(g.climb().holds(other), "took the lip");
    h.grip[hand] = 0.0;
    pull_down(h, g, other, 0.85);
    h.grip[other] = 0.0;
    h.run(g, 0.3);
}

/// The gun in the right hand, aimed at `target` and fired; then until the
/// line has set its rider down.
fn hook(h: &mut Hands, g: &mut Game, target: Vec3) {
    let gun = g.props.gun;
    if g.sim.holding(RIGHT) != Some(gun) {
        h.take(g, RIGHT, gun);
        h.grip[RIGHT] = 0.0;
    }
    let from = h.head().position + facing(h.yaw) * Vec3::new(0.2, -0.3, -0.4);
    let d = (target - from).normalize();
    let r = facing(d.x.atan2(-d.z)) * Quat::from_rotation_x(d.y.asin());
    let grip = Model::Harpoon.grip(RIGHT).unwrap();
    h.glide(g, RIGHT, Pose::new(from, r).then(grip.inverse()), 0.5);
    h.run(g, 0.3);
    for _ in 0..4 {
        let p = g.sim.prop_pose(gun);
        let mouth = p.apply(hd_sim::vp_sim::model::HARPOON_MUZZLE);
        let t = (target - mouth).length() / 40.0;
        let want = (target + Vec3::Y * 4.9 * t * t - mouth).normalize();
        let turn = Quat::from_rotation_arc(p.rotation * Vec3::NEG_Z, want);
        let c = h.pose[RIGHT];
        h.pose[RIGHT] = Pose::new(c.position, turn * c.rotation);
        h.run(g, 0.3);
    }
    assert_eq!(g.sim.holding(RIGHT), Some(gun), "the gun stays in hand");
    h.trigger[RIGHT] = 1.0;
    h.run(g, 0.1);
    h.trigger[RIGHT] = 0.0;
    h.run(g, 6.0);
}

#[test]
fn a_hand_on_a_hold_lifts_the_body_as_it_is_pulled_down() {
    let (mut g, mut h) = at_the_wall();
    assert!(!g.climb().off_the_ground());
    grip(&mut h, &mut g, LEFT, at_hold(1));
    assert!(g.climb().holds(LEFT));
    let was = h.feet.y;
    pull_down(&mut h, &mut g, LEFT, 0.9);
    let rose = h.feet.y - was;
    let want = level::hold(1).y - 0.9;
    assert!((rose - want).abs() < 0.1, "rose {rose}, wanted {want}");
    assert!(g.climb().off_the_ground());
    assert!(!g.may_teleport(), "nobody teleports off a wall");
    // The hand is where it closed: on the hold.
    let palm = g.sim.palm(LEFT);
    assert!(
        (palm - level::hold(1)).length() < 0.3,
        "the hand is {} from its hold",
        (palm - level::hold(1)).length()
    );
}

#[test]
fn a_hand_shut_on_nothing_holds_nothing() {
    let (mut g, mut h) = at(Beat::Climb);
    h.grip = [1.0; 2];
    h.run(&mut g, 0.3);
    assert!(!g.climb().holds(LEFT) && !g.climb().holds(RIGHT));
    let to = h.hand(0.25, 0.5, 0.2);
    h.glide(&mut g, RIGHT, to, 0.4);
    assert!(h.feet.y.abs() < 1e-4, "the body stayed down");
}

#[test]
fn letting_go_is_a_fall_to_the_ground_and_nothing_worse() {
    let (mut g, mut h) = at_the_wall();
    let hand = climb_to(&mut h, &mut g, 5);
    assert_eq!(
        g.climb().stage,
        Stage::LetGo,
        "past the band: told to let go"
    );
    assert!(h.said("deck6.letgo"));
    let high = h.feet.y;
    assert!(high > 1.5, "the feet are {high} m up");
    h.grip[hand] = 0.0;
    h.run(&mut g, 0.2);
    assert!(g.climb().falling(), "in the air");
    assert!(h.feet.y < high && h.feet.y > 0.0);
    h.run(&mut g, 1.5);
    assert!(h.feet.y.abs() < 1e-3, "down on the ground: {}", h.feet.y);
    assert!(!g.climb().off_the_ground());
    let fell = climb_events(&h)
        .into_iter()
        .find_map(|e| match e {
            ClimbEvent::Fell { fell, .. } => Some(fell),
            _ => None,
        })
        .expect("a fall");
    assert!((fell - high).abs() < 0.05, "fell {fell} from {high}");
    assert_eq!(
        g.climb().tally.falls,
        0,
        "the drop she asked for is not counted"
    );
    assert_eq!(g.climb().stage, Stage::Top);
    assert!(g.may_teleport());
}

#[test]
fn a_fall_takes_as_long_as_a_fall_does() {
    let (mut g, mut h) = at_the_wall();
    let hand = climb_to(&mut h, &mut g, 5);
    let high = h.feet.y;
    h.grip[hand] = 0.0;
    let mut t = 0.0;
    while h.feet.y > 1e-3 {
        h.frame(&mut g);
        t += FRAME;
        assert!(t < 3.0);
    }
    let free = (2.0 * high / 9.81).sqrt();
    assert!(
        (t - free).abs() < 0.12,
        "{t} s for {high} m ({free} s free)"
    );
}

#[test]
fn the_top_is_got_over_by_its_lip() {
    let (mut g, mut h) = at_the_wall();
    over_the_top(&mut h, &mut g);
    let top = level::STEPS[0].2;
    assert!((h.feet.y - top).abs() < 1e-3, "on the step: {}", h.feet.y);
    assert!(h.feet.z < level::STEPS[0].0, "in from its edge");
    assert!(!g.climb().off_the_ground());
    assert_eq!(g.climb().stage, Stage::Gun);
    hear_out(&mut h, &mut g);
    assert!(h.said("deck6.gun"));
    assert!(
        climb_events(&h)
            .iter()
            .any(|e| matches!(e, ClimbEvent::ToppedOut { .. }))
    );
    h.run(&mut g, 1.0);
    assert!((h.feet.y - top).abs() < 1e-3, "and stays there");
}

#[test]
fn walking_off_an_edge_is_a_fall() {
    let (mut g, mut h) = at_the_wall();
    over_the_top(&mut h, &mut g);
    let off = Vec3::new(h.feet.x, h.feet.y, level::STEPS[0].0 + 0.6);
    h.walk(&mut g, off, 0.8);
    h.run(&mut g, 2.0);
    assert!(h.feet.y.abs() < 1e-3, "on the ground: {}", h.feet.y);
    assert!(g.climb().tally.longest > 4.0);
}

#[test]
fn nobody_teleports_up_a_step() {
    let (mut g, mut h) = at(Beat::Climb);
    let top = Vec3::new(level::DECK6.x, level::STEPS[0].2, level::STEPS[0].0 - 1.0);
    for z in [-3.6, -3.0, -2.0, 0.0, 3.0] {
        h.stand(&mut g, Vec3::new(level::DECK6.x, 0.0, z), 0.0);
        h.run(&mut g, 0.1);
        let eye = h.head().position;
        for reach in [1.2, 1.8, 2.3] {
            for k in 0..=40 {
                let a = (k as f32 * 2.25).to_radians();
                let dir = Vec3::new(0.0, a.sin(), -a.cos());
                let from = h.feet + Vec3::new(0.0, reach, -0.3);
                let arc = g.sim.teleport_arc_seen(eye, from, dir);
                if let Some(l) = arc.landing.filter(|l| l.ok()) {
                    assert!(
                        !(g.may_land(l.at) && l.at.y > 1.0),
                        "an arc from z={z} lands at {}",
                        l.at
                    );
                }
            }
        }
    }
    // The ground is still open to an arc.
    assert!(
        h.teleport(&mut g, Vec3::new(level::DECK6.x + 4.0, 0.0, 2.0))
            .is_some()
    );
    let _ = top;
}

#[test]
fn the_line_gun_takes_the_other_two_steps() {
    let (mut g, mut h) = at_the_wall();
    over_the_top(&mut h, &mut g);
    let anchors = level::yard_anchors();
    // Stand back from the next face and take the gun off its stand.
    let back = Vec3::new(level::DECK6.x + 1.0, level::STEPS[0].2, -5.0);
    h.walk(&mut g, back, 0.6);
    hook(&mut h, &mut g, anchors[1].plate);
    assert!(h.said("deck6.hooked"));
    assert!(
        (h.feet - anchors[1].stand).length() < 0.05,
        "set down at {} (the stand is {})",
        h.feet,
        anchors[1].stand
    );
    assert_eq!(g.climb().stage, Stage::Tower);
    assert!(g.sim.hooked().is_none(), "the hook let go");
    let back = Vec3::new(level::DECK6.x, level::STEPS[1].2, -9.0);
    h.walk(&mut g, back, 0.6);
    hook(&mut h, &mut g, anchors[2].plate);
    assert!((h.feet - anchors[2].stand).length() < 0.05);
    assert!(g.climb().done());
    assert!(h.said("deck6.done"));
    assert_eq!(g.climb().tally.hooks, 2);
    hear_out(&mut h, &mut g);
    // The card waits for a hand on the pennant.
    assert!(g.climb_report().is_none(), "no card over the view yet");
    let pole = level::PENNANT + Vec3::Y * 1.3;
    h.walk(&mut g, pole + Vec3::new(0.0, -1.3, 0.55), 1.0);
    let to = h.grabbing(pole + Vec3::Z * 0.03);
    h.glide(&mut g, LEFT, to, 0.4);
    h.run(&mut g, 0.3);
    let card = g.climb_report().expect("the climb's card");
    assert!(card.climbed > 3.5, "climbed {} m by hand", card.climbed);
}

#[test]
fn the_hook_comes_back_from_bare_rock() {
    let (mut g, mut h) = at_the_wall();
    over_the_top(&mut h, &mut g);
    let back = Vec3::new(level::DECK6.x + 1.0, level::STEPS[0].2, -5.0);
    h.walk(&mut g, back, 0.6);
    let bare = level::yard_anchors()[1].plate + Vec3::new(2.0, -1.5, 0.0);
    hook(&mut h, &mut g, bare);
    assert!(
        (h.feet.y - level::STEPS[0].2).abs() < 1e-3,
        "nobody went anywhere"
    );
    assert!(h.said("deck6.refused"));
    assert_eq!(g.climb().stage, Stage::Gun);
}

#[test]
fn the_yard_can_be_climbed_again() {
    let (mut g, mut h) = at_the_wall();
    over_the_top(&mut h, &mut g);
    let gun = g.props.gun;
    h.take(&mut g, RIGHT, gun);
    g.another_climb();
    h.stand(&mut g, level::YARD_SPOT, level::YARD_YAW);
    h.grip = [0.0; 2];
    h.run(&mut g, 0.5);
    assert_eq!(g.climb().stage, Stage::Wall);
    assert!(
        (g.sim.prop_pose(gun).position - level::gun_spot()).length() < 0.05,
        "the gun is at {}, its stand at {}",
        g.sim.prop_pose(gun).position,
        level::gun_spot()
    );
}

/// Whoever will not let go when asked is still told how a top is got
/// over, when a hand first takes the edge.
#[test]
fn the_edge_says_how_it_is_got_over() {
    let (mut g, mut h) = at_the_wall();
    let hand = climb_to(&mut h, &mut g, level::HOLDS - 1);
    assert!(!h.said("deck6.over"));
    let other = 1 - hand;
    let lip = Vec3::new(
        level::DECK6.x + if other == LEFT { -0.2 } else { 0.2 },
        level::STEPS[0].2,
        level::STEPS[0].0 + 0.05,
    );
    grip(&mut h, &mut g, other, lip);
    h.run(&mut g, 0.5);
    assert!(
        h.said("deck6.over"),
        "told at the edge: {:?}",
        lines_said(&h)
    );
}

/// With the gun, the ground is not the bottom of a climb again: a plate
/// on the first step's face is hooked from the yard floor.
#[test]
fn the_first_step_is_hooked_from_the_ground_once_the_gun_is_had() {
    let (mut g, mut h) = at_the_wall();
    over_the_top(&mut h, &mut g);
    let gun = g.props.gun;
    h.take(&mut g, RIGHT, gun);
    h.grip[RIGHT] = 0.0;
    for z in [-3.0, -1.6, 2.0] {
        // Off the edge, gun in hand.
        let off = Vec3::new(h.feet.x, h.feet.y, level::STEPS[0].0 + 0.8);
        h.walk(&mut g, off, 0.8);
        h.run(&mut g, 2.0);
        assert!(h.feet.y.abs() < 1e-3, "on the ground");
        assert_eq!(g.sim.holding(RIGHT), Some(gun), "the gun came down too");
        h.stand(&mut g, Vec3::new(level::DECK6.x + 1.5, 0.0, z), 0.0);
        h.run(&mut g, 0.2);
        let a = level::yard_anchors()[0];
        hook(&mut h, &mut g, a.plate);
        assert!(
            (h.feet - a.stand).length() < 0.05,
            "from z={z}: set down at {}",
            h.feet
        );
    }
}

/// A hook sent at the guide gets a word, not the lecture on plates.
#[test]
fn she_minds_being_shot_at() {
    let (mut g, mut h) = at_the_wall();
    over_the_top(&mut h, &mut g);
    hear_out(&mut h, &mut g);
    let her = g.guide().at + Vec3::Y * 1.2;
    let back = Vec3::new(level::DECK6.x + 1.0, level::STEPS[0].2, -5.0);
    h.walk(&mut g, back, 0.6);
    hook(&mut h, &mut g, her);
    assert!(h.said("deck6.me"), "{:?}", lines_said(&h));
    assert!(!h.said("deck6.refused"));
}

/// The top is got over with the hand still shut: the edge pulled down to
/// the waist is enough.
#[test]
fn a_pull_on_the_edge_goes_over_it() {
    let (mut g, mut h) = at_the_wall();
    let hand = climb_to(&mut h, &mut g, level::HOLDS - 1);
    let other = 1 - hand;
    let lip = Vec3::new(
        level::DECK6.x + if other == LEFT { -0.2 } else { 0.2 },
        level::STEPS[0].2,
        level::STEPS[0].0 + 0.05,
    );
    grip(&mut h, &mut g, other, lip);
    h.grip[hand] = 0.0;
    pull_down(&mut h, &mut g, other, 1.0);
    assert_eq!(h.grip[other], 1.0, "the hand never opened");
    let top = level::STEPS[0].2;
    assert!((h.feet.y - top).abs() < 1e-3, "on the step: {}", h.feet.y);
    assert!(h.feet.z < level::STEPS[0].0 - 0.2, "in from its edge");
    assert!(!g.climb().off_the_ground());
    h.run(&mut g, 1.0);
    assert!((h.feet.y - top).abs() < 1e-3, "and stays there, hand shut");
    h.grip[other] = 0.0;
    h.run(&mut g, 0.5);
    assert!((h.feet.y - top).abs() < 1e-3, "and with it open");
}

/// Whoever has fallen already is not asked to let go.
#[test]
fn nobody_is_asked_to_fall_twice() {
    let (mut g, mut h) = at_the_wall();
    let hand = climb_to(&mut h, &mut g, 3);
    assert_eq!(g.climb().stage, Stage::Wall);
    assert!(h.feet.y > 1.0, "{} m up", h.feet.y);
    h.grip[hand] = 0.0;
    h.run(&mut g, 2.0);
    assert_eq!(g.climb().tally.falls, 1);
    climb_to(&mut h, &mut g, 5);
    assert_eq!(g.climb().stage, Stage::Top, "on, not down again");
    assert!(h.said("deck6.on"));
    assert!(!h.said("deck6.letgo"));
}

/// A hook aimed at a plate the rock hides is told so, not lectured on
/// plates.
#[test]
fn a_plate_out_of_the_lines_way_is_said_to_be() {
    let (mut g, mut h) = at_the_wall();
    over_the_top(&mut h, &mut g);
    hear_out(&mut h, &mut g);
    hook(&mut h, &mut g, level::yard_anchors()[2].plate);
    assert!(
        (h.feet.y - level::STEPS[0].2).abs() < 1e-3,
        "not pulled anywhere"
    );
    assert!(h.said("deck6.far"), "{:?}", lines_said(&h));
    assert!(!h.said("deck6.refused"));
}
