//! Deck 7's lessons, played through with scripted hands: the bow, the
//! balloons, the rope arrow and the case, the Rule, and the power going.

mod common;

use common::*;
use hd_sim::level::START;
use hd_sim::vp_sim::{HitKind, LEFT, RIGHT, Tuning, Vec3};
use hd_sim::{Beat, Chapter, Game, GameEvent};

/// Takes the bow from the bench with the left hand.
fn take_bow(h: &mut Hands, g: &mut Game) {
    let bow = g.props.bow;
    h.take(g, LEFT, bow);
    h.grip[LEFT] = 0.0;
    let rest = h.hand(-0.3, 1.1, 0.3);
    h.glide(g, LEFT, rest, 0.3);
    assert!(
        g.has_bow(),
        "the bow stays in the hand with the grip let go"
    );
}

/// Pops the lesson's balloons with arrows loosed from the eyes.
fn pop_balloons(h: &mut Hands, g: &mut Game) {
    for k in 0..3 {
        let b = g.props.balloons[k];
        let from = h.head().position + Vec3::new(0.0, -0.1, -0.5);
        // Where it will be when the arrow gets there is near enough where
        // it is: it only bobs.
        let target = g.sim.prop_pose(b).position;
        assert!(g.sim.shoot(HitKind::Arrow, from, aim(from, target)));
        h.run(g, 0.6);
        assert!(g.popped(k), "balloon {k} popped");
    }
}

/// Ropes prop `p` from the eyes and hauls it in with the right hand until
/// `done`, or 60 hauls.
fn rope_and_haul(h: &mut Hands, g: &mut Game, p: usize, done: impl Fn(&Game) -> bool) {
    let from =
        h.head().position + Vec3::new(0.0, -0.1, 0.0) + h.head().rotation * Vec3::NEG_Z * 0.5;
    let target = g.sim.prop_pose(p).position;
    assert!(g.sim.shoot(HitKind::RopeArrow, from, aim(from, target)));
    h.run(g, 0.8);
    assert!(g.sim.roped(p), "the rope arrow is in");
    for _ in 0..60 {
        if done(g) {
            return;
        }
        let at = g.sim.prop_pose(p).position;
        let back = (h.head().position - at).normalize() * 0.45;
        if !h.haul(g, RIGHT, back) {
            break;
        }
        h.run(g, 0.25);
    }
    h.run(g, 1.0);
    assert!(done(g), "hauled in");
}

/// Plays Deck 7 through to the moment the power goes.
fn to_the_incident(h: &mut Hands, g: &mut Game) {
    take_bow(h, g);
    assert_eq!(g.beat(), Beat::Balloons);
    pop_balloons(h, g);
    assert_eq!(g.beat(), Beat::Haul);
    let case = g.props.case;
    assert!(!g.sim.is_stashed(case), "the deck made the case");
    rope_and_haul(h, g, case, |g| g.beat() == Beat::Rule);
    // The canister, out through the arch.
    let can = g.props.canister;
    h.stand(g, Vec3::new(2.2, 0.0, 2.5), 0.0);
    h.take(g, RIGHT, can);
    h.stand(g, Vec3::new(2.4, 0.0, 1.0), std::f32::consts::FRAC_PI_2);
    h.run(g, 0.3);
    assert!(!g.sim.is_stashed(can), "inside, it is the deck's and whole");
    h.stand(g, Vec3::new(4.8, 0.0, 1.0), std::f32::consts::FRAC_PI_2);
    h.run(g, 0.3);
    assert!(g.sim.is_stashed(can), "unmade at the threshold");
    assert!(h.saw(|e| matches!(e, GameEvent::Dissolved { prop, .. } if *prop == can)));
    assert_eq!(g.beat(), Beat::Return);
    h.grip[RIGHT] = 0.0;
    // The bow went out in the other hand: the Rule took it too.
    assert!(!g.has_bow());
    assert!(h.saw(|e| matches!(e, GameEvent::Dissolved { prop, .. } if *prop == g.props.bow)));
}

#[test]
fn the_lessons_run_from_the_bow_to_the_rule() {
    let mut g = Game::chapter(Tuning::default(), Chapter::Deck7);
    let mut h = Hands::at(START, 0.0);
    h.run(&mut g, 0.5);
    assert!(h.said("arrive.1"));
    take_bow(&mut h, &mut g);
    assert_eq!(g.beat(), Beat::Balloons);
    for k in 0..3 {
        assert!(!g.sim.is_stashed(g.props.balloons[k]), "balloon {k} made");
    }
    pop_balloons(&mut h, &mut g);
    assert_eq!(g.beat(), Beat::Haul);
    let case = g.props.case;
    rope_and_haul(&mut h, &mut g, case, |g| g.beat() == Beat::Rule);
    assert!(h.said("rope.attached") && h.said("rope.done"));
    assert!(!g.sim.is_stashed(g.props.canister), "the canister is made");
}

#[test]
fn what_the_deck_makes_is_unmade_at_the_threshold_and_made_again() {
    let mut g = Game::chapter(Tuning::default(), Chapter::Deck7);
    let mut h = Hands::at(START, 0.0);
    take_bow(&mut h, &mut g);
    let bow = g.props.bow;
    let home = hd_sim::level::BENCH;
    // Out through the arch with it, before any lesson says so.
    h.stand(
        &mut g,
        Vec3::new(2.4, 0.0, 1.0),
        std::f32::consts::FRAC_PI_2,
    );
    h.run(&mut g, 0.2);
    assert!(g.has_bow());
    h.stand(
        &mut g,
        Vec3::new(5.0, 0.0, 1.0),
        std::f32::consts::FRAC_PI_2,
    );
    h.run(&mut g, 0.2);
    assert!(g.sim.is_stashed(bow), "the bow is unmade outside");
    assert!(!g.has_bow());
    h.run(&mut g, hd_sim::REMAKE + 0.5);
    assert!(!g.sim.is_stashed(bow), "and made again");
    let at = g.sim.prop_pose(bow).position;
    assert!(
        (at - home).length() < 0.8,
        "on its bench, not where it went: {at}"
    );
    assert!(h.said("rule.early"));
}

#[test]
fn after_the_power_goes_the_bow_comes_out_whole() {
    let mut g = Game::chapter(Tuning::default(), Chapter::Deck7);
    let mut h = Hands::at(START, 0.0);
    to_the_incident(&mut h, &mut g);
    // Back inside; she finishes, and the lights go.
    h.stand(&mut g, START, 0.0);
    h.run(&mut g, 40.0);
    assert_eq!(g.beat(), Beat::Incident);
    assert!(!g.power());
    assert!(h.saw(|e| matches!(e, GameEvent::PowerLost)));
    // Nobody standing in the deck was told to pop back inside it.
    assert!(h.said("rule.gone") && h.said("rule.3") && !h.said("rule.4"));
    // The bow is back on its bench: take it again.
    assert!(!g.sim.is_stashed(g.props.bow));
    take_bow(&mut h, &mut g);
    // Out with the bow.
    h.stand(
        &mut g,
        Vec3::new(5.0, 0.0, 1.0),
        std::f32::consts::FRAC_PI_2,
    );
    h.run(&mut g, 1.0);
    assert!(g.has_bow(), "it should not exist out here, and does");
    assert!(!g.sim.is_stashed(g.props.bow));
    assert_eq!(g.beat(), Beat::River);
    assert!(h.said("persist.1"));
    assert!(g.guide().presence < 1.0, "her projection is going");
    // An arrow loosed out here stays out here.
    let before = h.game_events.len();
    let from = h.head().position + Vec3::new(0.6, 0.0, 0.0);
    assert!(g.sim.shoot(HitKind::Arrow, from, Vec3::new(1.0, 0.1, 0.0)));
    h.run(&mut g, 1.5);
    assert!(
        !h.game_events[before..]
            .iter()
            .any(|e| matches!(e, GameEvent::Dissolved { .. })),
        "nothing is unmade with the power gone"
    );
}

/// The ids of the lines said, in order.
fn lines_said(h: &Hands) -> Vec<&'static str> {
    h.game_events
        .iter()
        .filter_map(|e| match e {
            GameEvent::Said(l) => Some(l.id),
            _ => None,
        })
        .collect()
}

#[test]
fn out_of_the_door_before_the_lesson_she_says_so_and_then_goes_on() {
    let mut g = Game::chapter(Tuning::default(), Chapter::Deck7);
    let mut h = Hands::at(START, 0.0);
    h.run(&mut g, 0.5);
    h.stand(
        &mut g,
        Vec3::new(8.0, 0.0, 1.0),
        std::f32::consts::FRAC_PI_2,
    );
    h.run(&mut g, 2.0);
    assert!(h.said("arrive.out"));
    assert_eq!(g.beat(), Beat::Arrive);
    // Her welcome was cut short: it is said again, and the rest follows.
    h.stand(&mut g, START, 0.0);
    h.run(&mut g, 30.0);
    let said = lines_said(&h);
    assert_eq!(
        said,
        ["arrive.1", "arrive.out", "arrive.1", "arrive.2", "arrive.3"]
    );
    // Once is enough.
    h.stand(
        &mut g,
        Vec3::new(8.0, 0.0, 1.0),
        std::f32::consts::FRAC_PI_2,
    );
    h.run(&mut g, 3.0);
    assert_eq!(lines_said(&h).len(), said.len());
}

#[test]
fn someone_who_runs_out_with_the_bow_hears_about_the_hut_before_the_log() {
    let mut g = Game::chapter(Tuning::default(), Chapter::Deck7);
    let mut h = Hands::at(START, 0.0);
    to_the_incident(&mut h, &mut g);
    h.stand(&mut g, START, 0.0);
    while g.beat() != Beat::Incident {
        h.run(&mut g, 0.25);
        assert!(g.time() < 200.0);
    }
    // Straight out, with her still on "oh".
    take_bow(&mut h, &mut g);
    h.stand(
        &mut g,
        Vec3::new(5.0, 0.0, 1.0),
        std::f32::consts::FRAC_PI_2,
    );
    h.run(&mut g, 30.0);
    let said = lines_said(&h);
    let at = |id: &str| said.iter().rposition(|&s| s == id).expect(id);
    assert!(at("persist.1") < at("incident.4"));
    assert!(at("incident.4") < at("river.1"));
    assert!(at("river.1") < at("persist.2"));
}
