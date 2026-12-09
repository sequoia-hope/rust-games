//! The river: the log hauled into the mouth of the cut saves the hut; left
//! alone, the hut goes under and the form puts it all back.

mod common;

use common::*;
use hd_sim::level::{self, HAUL_SPOT};
use hd_sim::vp_sim::{HitKind, RIGHT, Tuning, Vec3};
use hd_sim::{Beat, Chapter, FLOOD_SECS, Game, GameEvent, WEDGE_HAUL};

const EAST: f32 = std::f32::consts::FRAC_PI_2;

fn at_the_river() -> (Game, Hands) {
    let mut g = Game::chapter(Tuning::default(), Chapter::Deck7);
    g.skip_to(Beat::River);
    let mut h = Hands::at(HAUL_SPOT, EAST);
    h.run(&mut g, 0.5);
    (g, h)
}

/// A rope arrow from the eyes into the log.
fn rope_the_log(h: &mut Hands, g: &mut Game) {
    let log = g.props.log;
    let from = h.head().position + Vec3::new(0.5, -0.1, 0.0);
    let target = g.sim.prop_pose(log).position + Vec3::Y * 0.1;
    assert!(g.sim.shoot(HitKind::RopeArrow, from, aim(from, target)));
    h.run(g, 1.0);
    assert!(g.sim.roped(log), "the rope arrow is in the log");
}

#[test]
fn the_log_hauled_into_the_mouth_saves_the_hut() {
    let (mut g, mut h) = at_the_river();
    let log = g.props.log;
    let start = g.sim.prop_pose(log).position;
    rope_the_log(&mut h, &mut g);
    assert_eq!(g.beat(), Beat::Hauling);
    assert!(h.said("river.attached"));
    let mut hauls = 0;
    while !g.lodged() && hauls < 80 {
        let at = g.sim.prop_pose(log).position;
        let back = (h.head().position - at).normalize() * 0.45;
        // The line comes off as the water takes the log in.
        if !h.haul(&mut g, RIGHT, back) {
            break;
        }
        h.run(&mut g, 0.2);
        hauls += 1;
    }
    h.run(&mut g, 1.5);
    assert!(g.lodged(), "lodged after {hauls} hauls");
    assert!(hauls >= 8, "a tree takes some hauling: {hauls}");
    assert!(h.saw(|e| matches!(e, GameEvent::Lodged)));
    assert_eq!(g.beat(), Beat::Saved);
    let at = g.sim.prop_pose(log).position;
    assert!(
        (at - level::MOUTH).length() < 0.05,
        "across the mouth: {at}"
    );
    assert!((start - at).length() > 5.0, "it came across the river");
    assert!(!g.sim.roped(log), "the line is off it");
    // The hollow drains, and stays drained.
    let high = g.flood();
    h.run(&mut g, 40.0);
    assert!(g.flood() < high.max(0.01));
    assert_eq!(g.flood(), 0.0);
    assert_eq!(g.beat(), Beat::Saved);
    assert!(h.said("saved.1"));
}

#[test]
fn left_alone_the_hut_goes_under_and_the_form_puts_it_back() {
    let (mut g, mut h) = at_the_river();
    let log = g.props.log;
    // Half a job: the line on, the log hauled off the gravel, then nothing.
    rope_the_log(&mut h, &mut g);
    for _ in 0..7 {
        let at = g.sim.prop_pose(log).position;
        h.haul(&mut g, RIGHT, (h.head().position - at).normalize() * 0.45);
    }
    let moved = g.sim.prop_pose(log).position;
    assert!((moved - level::LOG_START).length() > 0.3);
    h.run(&mut g, FLOOD_SECS + 5.0);
    assert_eq!(g.beat(), Beat::Lost);
    assert_eq!(g.flood(), 1.0);
    assert!(h.said("lost.1"));
    assert!(
        (level::hollow_water(g.flood()) - level::HUT.y).abs() < 1e-4,
        "the water is at the hut's floor"
    );
    // Signed: the river as it was, the story back at the arch.
    g.reconstitute();
    assert!(g.events.contains(&GameEvent::Reconstituted));
    assert_eq!(g.beat(), Beat::Incident);
    assert_eq!(g.flood(), 0.0);
    let back = g.sim.prop_pose(log).position;
    assert!(
        (back - level::LOG_START).length() < 0.05,
        "the log is back across the water: {back}"
    );
    assert!(!g.sim.roped(log));
    // Signing twice does nothing more.
    g.reconstitute();
    assert_eq!(g.beat(), Beat::Incident);
}

#[test]
fn the_water_waits_while_she_explains_then_rises_evenly() {
    let mut g = Game::chapter(Tuning::default(), Chapter::Deck7);
    g.skip_to(Beat::Incident);
    let mut h = Hands::at(level::START, 0.0);
    h.run(&mut g, 30.0);
    let a = g.flood();
    h.run(&mut g, 30.0);
    let b = g.flood();
    assert!(a > 0.0 && a < 0.2, "rising, slowly: {a}");
    assert!(
        ((b - a) - 30.0 / FLOOD_SECS).abs() < 0.01,
        "evenly: {a} {b}"
    );
    assert!(!g.lodged());
}

#[test]
fn the_same_hands_give_the_same_river() {
    let run = || {
        let (mut g, mut h) = at_the_river();
        rope_the_log(&mut h, &mut g);
        for _ in 0..6 {
            let at = g.sim.prop_pose(g.props.log).position;
            h.haul(&mut g, RIGHT, (h.head().position - at).normalize() * 0.45);
        }
        (g.sim.state_hash(), g.flood().to_bits())
    };
    assert_eq!(run(), run());
}

#[test]
fn a_log_let_go_upstream_is_carried_down_into_the_mouth() {
    let mut g = Game::chapter(Tuning::default(), Chapter::Deck7);
    g.skip_to(Beat::River);
    // From well upstream of the mouth: the log comes to the bank there.
    let spot = Vec3::new(HAUL_SPOT.x, HAUL_SPOT.y, -1.0);
    let mut h = Hands::at(spot, EAST);
    h.run(&mut g, 0.5);
    let log = g.props.log;
    rope_the_log(&mut h, &mut g);
    for _ in 0..9 {
        let at = g.sim.prop_pose(log).position;
        h.haul(&mut g, RIGHT, (h.head().position - at).normalize() * 0.45);
        h.run(&mut g, 0.2);
    }
    let at = g.sim.prop_pose(log).position;
    assert!(
        level::in_river(at) && !g.lodged(),
        "afloat, mid river: {at}"
    );
    // A second line from the mouth takes the first one's place, and the
    // log swings down on it into the mouth's reach.
    h.stand(&mut g, HAUL_SPOT + Vec3::Z * 1.0, EAST);
    rope_the_log(&mut h, &mut g);
    assert_eq!(g.sim.rope_count(), 1, "one line to a thing");
    for _ in 0..40 {
        if g.lodged() {
            break;
        }
        let at = g.sim.prop_pose(log).position;
        h.haul(&mut g, RIGHT, (h.head().position - at).normalize() * 0.45);
        h.run(&mut g, 0.2);
    }
    h.run(&mut g, 1.5);
    assert!(
        g.lodged(),
        "lodged from {:?}",
        g.sim.prop_pose(log).position
    );
}

#[test]
fn a_log_adrift_stops_at_the_boom() {
    let (mut g, mut h) = at_the_river();
    let log = g.props.log;
    // Pulled off the gravel from far downstream, then left.
    h.stand(&mut g, Vec3::new(HAUL_SPOT.x, HAUL_SPOT.y, 13.0), EAST);
    rope_the_log(&mut h, &mut g);
    for _ in 0..5 {
        let at = g.sim.prop_pose(log).position;
        h.haul(&mut g, RIGHT, (h.head().position - at).normalize() * 0.45);
    }
    assert!(g.afloat());
    // The line let go of: a fresh arrow into the bed takes none of it, so
    // cut it the way the game does when the log is put back.
    h.run(&mut g, 60.0);
    let at = g.sim.prop_pose(log).position;
    assert!(
        at.z < level::BOOM_Z + 0.2,
        "the boom holds what floats down: {at}"
    );
    assert!(level::in_river(at));
}

#[test]
fn ines_calls_up_as_the_water_rises_and_takes_to_the_roof() {
    let (mut g, mut h) = at_the_river();
    assert_eq!(g.surveyor().at, level::SURVEYOR, "on her porch to begin");
    let mut heard = Vec::new();
    for _ in 0..(FLOOD_SECS as usize + 10) {
        h.run(&mut g, 1.0);
        for id in ["ines.water", "ines.step", "ines.roof"] {
            if h.said(id) && !heard.iter().any(|(i, _)| *i == id) {
                heard.push((id, g.flood()));
            }
        }
        if g.beat() == Beat::Lost {
            break;
        }
    }
    let ids: Vec<_> = heard.iter().map(|(i, _)| *i).collect();
    assert_eq!(ids, ["ines.water", "ines.step", "ines.roof"], "{heard:?}");
    assert!(heard[0].1 < 0.3 && heard[2].1 < 0.95, "{heard:?}");
    let up = g.surveyor();
    assert!(up.on_roof && up.at.y > level::HUT.y + 1.9, "{up:?}");
    // Signed for: she is back on the porch, and calls again next time.
    g.reconstitute();
    assert!(!g.surveyor().on_roof);
}

#[test]
fn ines_says_hello_to_whoever_comes_out_on_the_fair_day() {
    let mut g = Game::chapter(Tuning::default(), Chapter::Deck7);
    let mut h = Hands::at(level::START, 0.0);
    h.run(&mut g, 3.0);
    assert!(!h.said("ines.hello"), "not from inside the deck");
    h.feet = level::HAUL_SPOT;
    h.run(&mut g, 40.0);
    assert!(h.said("ines.hello"));
}

#[test]
fn the_log_is_wedged_in_the_gravel_until_it_is_hauled_off() {
    let (mut g, mut h) = at_the_river();
    let log = g.props.log;
    rope_the_log(&mut h, &mut g);
    let full = g.sim.rope_len(log).expect("a line on the log");
    let back = |g: &Game, h: &Hands| {
        (h.head().position - g.sim.prop_pose(log).position).normalize() * 0.45
    };
    // Two hauls are less than the gravel's hold: it rocks and stays.
    for _ in 0..2 {
        let b = back(&g, &h);
        h.haul(&mut g, RIGHT, b);
    }
    assert!(!g.afloat() && !h.saw(|e| matches!(e, GameEvent::Freed)));
    let at = g.sim.prop_pose(log).position;
    assert!(
        (at - level::LOG_START).length() < 0.35,
        "still on the gravel: {at}"
    );
    assert!(
        (g.sim.rope_len(log).unwrap() - full).abs() < 0.05,
        "no line is won from the gravel"
    );
    // Kept at, it comes off, and she says so.
    let mut hauls = 2;
    while !g.afloat() && hauls < 12 {
        let b = back(&g, &h);
        h.haul(&mut g, RIGHT, b);
        hauls += 1;
    }
    assert!(g.afloat(), "free after {hauls} hauls");
    assert!((hauls as f32) * 0.45 >= WEDGE_HAUL);
    assert!(h.saw(|e| matches!(e, GameEvent::Freed)));
    assert!(h.said("river.free"));
}

#[test]
fn the_river_takes_line_back_through_open_hands_and_none_from_a_closed_one() {
    let (mut g, mut h) = at_the_river();
    let log = g.props.log;
    rope_the_log(&mut h, &mut g);
    let full = g.sim.rope_len(log).unwrap();
    for _ in 0..7 {
        let b = (h.head().position - g.sim.prop_pose(log).position).normalize() * 0.45;
        h.haul(&mut g, RIGHT, b);
    }
    assert!(g.afloat() && !g.lodged());
    let won = g.sim.rope_len(log).unwrap();
    assert!(won < full - 1.0, "line won: {won} of {full}");
    // A hand closed on the line and held still: nothing is lost, and the
    // line pulls at it.
    let tail = g.sim.rope_views().into_iter().find_map(|r| r.tail).unwrap();
    h.grip[RIGHT] = 0.0;
    let on = h.grabbing(tail);
    h.glide(&mut g, RIGHT, on, 0.2);
    h.grip[RIGHT] = 1.0;
    h.run(&mut g, 0.1);
    let won = g.sim.rope_len(log).unwrap();
    h.run(&mut g, 2.0);
    assert_eq!(g.sim.rope_hand(log), Some(RIGHT));
    assert!((g.sim.rope_len(log).unwrap() - won).abs() < 0.02);
    assert!(g.strain()[RIGHT] > 0.1 && !g.slipping());
    // Let go: the river takes it, and she warns once.
    h.grip[RIGHT] = 0.0;
    h.run(&mut g, 2.5);
    let lost = g.sim.rope_len(log).unwrap();
    assert!(
        lost > won + 0.9 && lost <= full + 1e-3,
        "line taken back: {won} -> {lost} (of {full})"
    );
    assert!(h.said("river.slip"));
    assert_eq!(g.strain(), [0.0; 2]);
    // Never more than it had: left long enough, it is as it bit.
    h.run(&mut g, 20.0);
    assert!((g.sim.rope_len(log).unwrap() - full).abs() < 1e-3 || g.lodged());
}

#[test]
fn afterwards_ines_has_a_word_for_whoever_comes_down_and_for_a_stray_arrow() {
    let (mut g, mut h) = at_the_river();
    g.skip_to(Beat::Saved);
    h.run(&mut g, 0.5);
    assert!(g.report().is_some(), "nothing is left to say");
    assert!(!h.said("ines.thanks"), "not from the river bank");
    let ines = g.surveyor().at;
    let near = Vec3::new(ines.x + 4.0, level::GROUND_Y, ines.z);
    h.stand(&mut g, near, -EAST);
    h.run(&mut g, 1.0);
    assert!(h.said("ines.thanks"));
    // An arrow into the boards at her feet.
    let from = h.head().position + Vec3::new(-0.6, 0.0, 0.0);
    assert!(g.sim.shoot(HitKind::Arrow, from, aim(from, ines)));
    h.run(&mut g, 12.0);
    assert!(h.said("ines.hey"));
}
