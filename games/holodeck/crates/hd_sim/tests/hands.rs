//! The whole of it with hands alone: every arrow from the quiver, nocked,
//! drawn and loosed, every haul a hand on the line. Nothing here calls the
//! simulation's shortcuts.

mod common;

use common::*;
use hd_sim::level::{self, HAUL_SPOT, START};
use hd_sim::vp_sim::room::PropKind;
use hd_sim::vp_sim::{LEFT, RIGHT, Tuning, Vec3, model::Model};
use hd_sim::{Beat, Chapter, Game};

fn take_bow(h: &mut Hands, g: &mut Game) -> usize {
    let bow = g.props.bow;
    h.take(g, LEFT, bow);
    bow
}

#[test]
fn the_deck_is_played_through_with_the_bow_in_hand() {
    let mut g = Game::chapter(Tuning::default(), Chapter::Deck7);
    let mut h = Hands::at(START, 0.0);
    h.run(&mut g, 0.3);
    let bow = take_bow(&mut h, &mut g);
    assert_eq!(g.beat(), Beat::Balloons);
    for k in 0..3 {
        let arrow = h.quiver(&mut g, false);
        assert_eq!(g.sim.prop_kind(arrow), PropKind::Model(Model::Arrow));
        let target = g.sim.prop_pose(g.props.balloons[k]).position;
        h.loose_at(&mut g, bow, arrow, target);
        h.run(&mut g, 0.8);
        assert!(
            g.popped(k),
            "balloon {k} popped by an arrow from the string"
        );
    }
    assert_eq!(g.beat(), Beat::Haul);
    // The rope arrow: the bow hand's button at the quiver.
    let arrow = h.quiver(&mut g, true);
    assert_eq!(g.sim.prop_kind(arrow), PropKind::Model(Model::RopeArrow));
    let case = g.props.case;
    let target = g.sim.prop_pose(case).position;
    h.loose_at(&mut g, bow, arrow, target);
    h.run(&mut g, 0.8);
    assert!(g.sim.roped(case), "the rope arrow is in the case");
    // Hauling: the bow goes over the shoulder as its hand takes the line,
    // and the two hands go hand over hand.
    for k in 0..40 {
        if g.beat() != Beat::Haul {
            break;
        }
        let at = g.sim.prop_pose(case).position;
        let back = (h.head().position - at).normalize() * 0.4;
        let hand = if k % 2 == 0 { RIGHT } else { LEFT };
        if !h.haul(&mut g, hand, back) {
            break;
        }
        h.run(&mut g, 0.2);
    }
    h.run(&mut g, 1.0);
    assert_eq!(g.beat(), Beat::Rule, "the case came to the pad");
    assert!(g.has_bow(), "the bow was slung, not dropped");
}

#[test]
fn the_log_is_roped_from_the_bank_with_an_arrow_from_the_string() {
    let mut g = Game::chapter(Tuning::default(), Chapter::Deck7);
    let mut h = Hands::at(START, 0.0);
    let bow = take_bow(&mut h, &mut g);
    g.skip_to(Beat::River);
    h.stand(&mut g, HAUL_SPOT, std::f32::consts::FRAC_PI_2);
    h.run(&mut g, 0.3);
    assert!(g.has_bow(), "it came out with us");
    let log = g.props.log;
    let arrow = h.quiver(&mut g, true);
    let target = g.sim.prop_pose(log).position + Vec3::Y * 0.1;
    h.loose_at(&mut g, bow, arrow, target);
    h.run(&mut g, 1.2);
    assert!(g.sim.roped(log), "eight metres of river, one arrow");
    assert_eq!(g.beat(), Beat::Hauling);
    for _ in 0..80 {
        if g.lodged() {
            break;
        }
        let at = g.sim.prop_pose(log).position;
        let back = (h.head().position - at).normalize() * 0.45;
        if !h.haul(&mut g, RIGHT, back) {
            break;
        }
        h.run(&mut g, 0.2);
    }
    h.run(&mut g, 1.5);
    assert!(g.lodged());
    assert_eq!(g.beat(), Beat::Saved);
    // The hand that reached for the line beside the bow took the line:
    // the bow never left the other.
    assert_eq!(g.sim.holding(LEFT), Some(bow));
}

#[test]
fn the_gloves_fetch_small_things_and_refuse_the_heavy() {
    // The bow comes to an open hand that flicks at it...
    let mut g = Game::chapter(Tuning::default(), Chapter::Deck7);
    let mut h = Hands::at(level::START, 0.0);
    h.run(&mut g, 0.3);
    let bow = g.sim.prop_pose(g.props.bow).position;
    let from = h.point(0.25, 1.2, 0.35);
    let aim = hd_sim::vp_sim::Pose::new(from, toward(bow - from));
    h.pose[RIGHT] = aim;
    h.run(&mut g, 0.4);
    assert!(
        g.sim.hand_views()[RIGHT].beam_to.is_some(),
        "the bow is aimed at"
    );

    // ...and the log, across the river, does not: she says why, once.
    let mut g = Game::chapter(Tuning::default(), Chapter::Deck7);
    g.skip_to(Beat::River);
    let mut h = Hands::at(HAUL_SPOT, std::f32::consts::FRAC_PI_2);
    let log = g.sim.prop_pose(g.props.log).position;
    let from = h.point(0.25, 1.2, 0.35);
    assert!(
        (log - from).length() < g.sim.tuning.pull_range,
        "in the gloves' range"
    );
    h.pose[RIGHT] = hd_sim::vp_sim::Pose::new(from, toward(log - from));
    h.run(&mut g, 2.0);
    assert!(g.sim.hand_views()[RIGHT].beam_to.is_none());
    assert!((g.sim.prop_pose(g.props.log).position - level::LOG_START).length() < 0.05);
    let told = h
        .game_events
        .iter()
        .filter(|e| matches!(e, hd_sim::GameEvent::Said(l) if l.id == "gloves.heavy"))
        .count();
    assert_eq!(told, 1);
}

/// A point `degrees` to the right of `target` as seen from `eye`.
fn beside(eye: Vec3, target: Vec3, degrees: f32) -> Vec3 {
    let to = target - eye;
    eye + hd_sim::vp_sim::Quat::from_rotation_y(-degrees.to_radians()) * to
}

#[test]
fn a_first_arrow_wide_of_a_balloon_misses_and_the_ones_after_are_helped() {
    let mut g = Game::chapter(Tuning::default(), Chapter::Deck7);
    let mut h = Hands::at(START, 0.0);
    h.run(&mut g, 0.3);
    let bow = take_bow(&mut h, &mut g);
    let eye = h.head().position;
    // The far balloon, four degrees wide every time: no help for the
    // first arrow, a little more for each after it.
    let balloon = g.sim.prop_pose(g.props.balloons[2]).position;
    let wide = beside(eye, balloon, 4.0);
    let mut shots = 0;
    while !g.popped(2) && shots < 6 {
        let arrow = h.quiver(&mut g, false);
        h.loose_at(&mut g, bow, arrow, wide);
        h.run(&mut g, 0.8);
        shots += 1;
    }
    assert!(
        g.popped(2) && (3..=4).contains(&shots),
        "popped on shot {shots}"
    );
    // A hit wipes the slate: the next wide arrow misses again.
    let next = g.sim.prop_pose(g.props.balloons[1]).position;
    let arrow = h.quiver(&mut g, false);
    h.loose_at(&mut g, bow, arrow, beside(eye, next, 6.0));
    h.run(&mut g, 0.8);
    assert!(!g.popped(1));
}

#[test]
fn a_rope_arrow_all_but_on_the_case_finds_it_and_a_plain_arrow_does_not() {
    let mut g = Game::chapter(Tuning::default(), Chapter::Deck7);
    g.skip_to(Beat::Haul);
    let mut h = Hands::at(START, 0.0);
    h.run(&mut g, 0.3);
    let bow = take_bow(&mut h, &mut g);
    let eye = h.head().position;
    let case = g.sim.prop_pose(g.props.case).position;
    // 5.5 degrees wide of its middle is clear of the case itself.
    let wide = beside(eye, case, 5.5);
    let arrow = h.quiver(&mut g, false);
    h.loose_at(&mut g, bow, arrow, wide);
    h.run(&mut g, 0.8);
    assert!(!g.sim.roped(g.props.case));
    // One miss on the slate: a rope arrow has its own cone and that.
    let arrow = h.quiver(&mut g, true);
    h.loose_at(&mut g, bow, arrow, beside(eye, case, 4.2));
    h.run(&mut g, 0.8);
    assert!(g.sim.roped(g.props.case), "the rope arrow found the case");
}

#[test]
fn a_plain_arrow_in_the_case_is_called_what_it_is_once() {
    let mut g = Game::chapter(Tuning::default(), Chapter::Deck7);
    g.skip_to(Beat::Haul);
    let mut h = Hands::at(START, 0.0);
    h.run(&mut g, 0.3);
    let bow = take_bow(&mut h, &mut g);
    let case = g.sim.prop_pose(g.props.case).position;
    for _ in 0..2 {
        let arrow = h.quiver(&mut g, false);
        h.loose_at(&mut g, bow, arrow, case);
        h.run(&mut g, 1.0);
    }
    assert!(!g.sim.roped(g.props.case));
    let told = h
        .game_events
        .iter()
        .filter(|e| matches!(e, hd_sim::GameEvent::Said(l) if l.id == "rope.plain"))
        .count();
    assert_eq!(told, 1);
}

#[test]
fn an_arrow_through_the_guide_goes_in_the_file() {
    let mut g = Game::chapter(Tuning::default(), Chapter::Deck7);
    g.skip_to(Beat::Balloons);
    let mut h = Hands::at(START, 0.0);
    h.run(&mut g, 0.3);
    let bow = take_bow(&mut h, &mut g);
    let arrow = h.quiver(&mut g, false);
    let guide = g.guide().at + Vec3::Y * 1.1;
    h.loose_at(&mut g, bow, arrow, guide);
    h.run(&mut g, 1.0);
    assert!(h.said("guide.hey"));
}

#[test]
fn a_squeeze_of_the_bow_hand_beside_the_line_is_not_a_wish_to_drop_the_bow() {
    let mut g = Game::chapter(Tuning::default(), Chapter::Deck7);
    g.skip_to(Beat::Haul);
    let mut h = Hands::at(START, 0.0);
    h.run(&mut g, 0.3);
    let bow = take_bow(&mut h, &mut g);
    let arrow = h.quiver(&mut g, true);
    let case = g.sim.prop_pose(g.props.case).position;
    h.loose_at(&mut g, bow, arrow, case);
    h.run(&mut g, 0.8);
    assert!(g.sim.roped(g.props.case));
    let tail = g
        .sim
        .rope_views()
        .into_iter()
        .find_map(|r| r.tail)
        .expect("the line's loose end");
    // The bow hand closes a hand's breadth wide of the line, and holds.
    let wide = h.grabbing(tail + Vec3::new(-0.4, 0.0, 0.0));
    h.grip[LEFT] = 0.0;
    h.glide(&mut g, LEFT, wide, 0.3);
    h.grip[LEFT] = 1.0;
    h.run(&mut g, 1.2);
    assert_eq!(g.sim.holding(LEFT), Some(bow), "a miss, not a drop");
    // Well away from any line, the same squeeze is what she said it was.
    h.grip[LEFT] = 0.0;
    let away = h.grabbing(tail + Vec3::new(-1.1, -0.2, 0.3));
    h.glide(&mut g, LEFT, away, 0.3);
    h.grip[LEFT] = 1.0;
    h.run(&mut g, 1.2);
    assert_eq!(g.sim.holding(LEFT), None, "squeezed and held: put down");
}
