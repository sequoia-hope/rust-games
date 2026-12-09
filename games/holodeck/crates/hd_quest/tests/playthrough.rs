//! Whole runs of the chapter by a scripted body (`hd_quest::body`), through
//! the controller inputs a headset gives: the scripts in `playtests/`.

use hd_quest::body::Body;
use hd_quest::play::Play;
use hd_sim::Beat;
use vp_sim::{Pose, Tuning, Vec3, facing};

fn body(skill: f32) -> Body {
    let mut play = Play::new(Tuning::default());
    play.skip_to(Beat::Arrive, Pose::new(Vec3::Y * 1.6, facing(0.0)));
    let mut b = Body::new(play, skill, 1);
    b.run(0.5);
    b
}

/// Does every verb of `script`; returns those the game refused.
fn run(b: &mut Body, script: &str) -> Vec<String> {
    let mut refused = Vec::new();
    for line in script.lines() {
        let verb = line.split('#').next().unwrap_or("").trim();
        if verb.is_empty() {
            continue;
        }
        if let Err(why) = b.act(verb) {
            refused.push(format!("{verb}: {why}"));
        }
    }
    refused
}

#[test]
fn a_player_who_knows_the_chapter_saves_the_hut() {
    let mut b = body(0.6);
    let refused = run(&mut b, include_str!("../../../playtests/expert.txt"));
    assert_eq!(b.play.game.beat(), Beat::Saved, "refused: {refused:#?}");
    // In good time, with water to spare, and every beat visited in order.
    assert!(b.play.time < 240.0, "{} s", b.play.time);
    let beats: Vec<Beat> = b.counts.beats.iter().map(|(beat, _)| *beat).collect();
    assert_eq!(
        beats,
        [
            Beat::Arrive,
            Beat::Balloons,
            Beat::Haul,
            Beat::Rule,
            Beat::Return,
            Beat::Incident,
            Beat::River,
            Beat::Hauling,
            Beat::Saved
        ]
    );
    // The day's report comes up once the talking is done, and offers the
    // chapter again.
    b.run(20.0);
    let card = b.play.menu.as_ref().expect("the day's report");
    assert_eq!(card.title, "DECK 7: FIRST DAY");
    let body = card.body();
    assert!(
        body.contains("Hut: dry") && body.contains("Lights out to log in: 1:"),
        "{body}"
    );
    // The bow never left the hand by accident on the way.
    assert!(b.play.game.has_bow());
    // What the script expects to fail, and nothing else: the glove on the
    // log, and hauling on a line that is already home.
    assert!(
        refused
            .iter()
            .all(|r| r.starts_with("call right log") || r.starts_with("pull")),
        "{refused:#?}"
    );
}

#[test]
fn a_player_who_lets_the_line_go_is_told_and_still_saves_the_hut() {
    let mut b = body(0.6);
    let heard = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let sink = heard.clone();
    b.on_frame = Some(Box::new(move |play: &Play, _| {
        for e in &play.game.events {
            if let hd_sim::GameEvent::Said(l) = e {
                sink.borrow_mut().push(l.id);
            }
        }
    }));
    run(&mut b, include_str!("../../../playtests/fumbler.txt"));
    let heard = heard.borrow();
    // One pull and a rest left the case on the floor short of them.
    assert!(heard.contains(&"rope.short"), "{heard:?}");
    assert!(heard.contains(&"river.free"), "{heard:?}");
    assert!(heard.contains(&"river.slip"), "{heard:?}");
    assert_eq!(b.play.game.beat(), Beat::Saved);
    // It cost hauls, not the hut, and the day's report says so.
    assert!(b.counts.hauls > 22, "{} hauls", b.counts.hauls);
    assert!(b.play.game.flood() < 0.4);
    b.run(20.0);
    let card = b.play.menu.as_ref().expect("the day's report").body();
    assert!(card.contains("Line the river took back"), "{card}");
}

#[test]
fn a_player_who_watches_the_water_loses_the_hut_and_signs_for_it() {
    let mut b = body(0.6);
    run(&mut b, include_str!("../../../playtests/idle.txt"));
    assert_eq!(b.play.game.beat(), Beat::Incident);
    // Minutes of nothing.
    for _ in 0..6 {
        if b.play.form.is_some() {
            break;
        }
        b.run(60.0);
    }
    assert_eq!(b.play.game.beat(), Beat::Lost);
    assert!(b.play.form.is_some(), "the form is up");
    assert_eq!(b.act("sign").as_deref(), Ok("You sign the form."));
    b.run(2.0);
    // Back at the arch, the water where it was.
    assert_ne!(b.play.game.beat(), Beat::Lost);
    assert!(b.play.game.flood() < 0.2);
    assert!(hd_sim::level::in_deck(b.eye().position));
}

#[test]
fn the_same_script_plays_the_same_way_twice() {
    let script = include_str!("../../../playtests/expert.txt");
    let (mut a, mut b) = (body(2.0), body(2.0));
    run(&mut a, script);
    run(&mut b, script);
    assert_eq!(a.play.time, b.play.time);
    assert_eq!(a.counts, b.counts);
    assert_eq!(a.observe(), b.observe());
}
