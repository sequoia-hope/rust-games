//! Whole runs of both chapters by a scripted body (`hd_quest::body`),
//! through the controller inputs a headset gives: the scripts in
//! `playtests/`. `expert`, `fumbler` and `idle` are the Deck 7 chapter's;
//! `arrival` and `arrival-fumbler` are Level 1's, from the shuttle.

use hd_quest::body::Body;
use hd_quest::play::Play;
use hd_sim::{Beat, Chapter};
use vp_sim::{LEFT, Pose, RIGHT, Tuning, Vec3, facing};

/// The first chapter's player: Deck 7 with the Rule running, from the
/// guide's welcome (`new chapter=deck7`).
fn body(skill: f32) -> Body {
    let mut play = Play::chapter(Tuning::default(), Chapter::Deck7);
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

/// Level 1's player: the whole game from the shuttle's cabin (`new`).
fn arrival(skill: f32) -> Body {
    let mut b = Body::new(Play::new(Tuning::default()), skill, 1);
    b.run(0.5);
    b
}

/// The ids of the lines a run hears, as they begin.
fn listen(b: &mut Body) -> std::rc::Rc<std::cell::RefCell<Vec<&'static str>>> {
    let heard = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let sink = heard.clone();
    b.on_frame = Some(Box::new(move |play: &Play, _| {
        for e in &play.game.events {
            if let hd_sim::GameEvent::Said(l) = e {
                sink.borrow_mut().push(l.id);
            }
        }
    }));
    heard
}

#[test]
fn a_new_arrival_gets_from_the_shuttle_to_the_end_of_day_one() {
    let mut b = arrival(0.6);
    let heard = listen(&mut b);
    let refused = run(&mut b, include_str!("../../../playtests/arrival.txt"));
    assert_eq!(refused, Vec::<String>::new());
    let g = &b.play.game;
    assert_eq!(g.beat(), Beat::DayDone);
    let beats: Vec<Beat> = b.counts.beats.iter().map(|&(beat, _)| beat).collect();
    assert_eq!(
        beats,
        [
            Beat::Descent,
            Beat::Disembark,
            Beat::SignIn,
            Beat::Watch,
            Beat::FindDeck,
            Beat::Arrive,
            Beat::Balloons,
            Beat::DayDone,
        ]
    );
    // Signed with an X first time, the watch on the wrist it was pressed
    // to, three arrows for three balloons.
    assert!(g.signed());
    assert_eq!(g.watch(), Some(LEFT));
    let day = g.day_report().expect("the day is done and said");
    assert!(
        day.tidy_x && day.balloons == 3 && day.arrows == 3,
        "{day:?}"
    );
    {
        let heard = heard.borrow();
        assert!(heard.contains(&"desk.signed"), "{heard:?}");
        assert!(!heard.contains(&"desk.mark") && !heard.contains(&"desk.dropped"));
        // Not a hint in the whole day, and not a word of the Rule.
        assert!(!heard.iter().any(|id| id.starts_with("hint.")), "{heard:?}");
        assert!(!heard.iter().any(|id| id.starts_with("rule.")), "{heard:?}");
    }
    assert!(!g.rule_runs());
    // In the deck, which is a room of grid again, its door open.
    assert!(hd_sim::level::in_deck(b.eye().position));
    assert!(g.door() > 0.99 && !b.play.program_runs());
    // The day's card: what was done, and what next.
    let card = b.play.menu.as_ref().expect("the day's card");
    assert_eq!(card.title, "DAY ONE: DONE");
    let body = card.body();
    assert!(
        body.contains("Signed in: with an X.") && body.contains("Balloons: 3 of 3, with 3 arrows."),
        "{body}"
    );
    // "Carry on to the rope lesson" goes on into the first chapter, where
    // the Rule runs.
    let carry = card
        .rows
        .iter()
        .position(|r| r.text == "Carry on to the rope lesson")
        .expect("a way on");
    b.act(&format!("pick {}", carry + 1)).expect("picked");
    assert_eq!(b.play.game.beat(), Beat::Haul);
    assert!(b.play.game.rule_runs());
    assert!(b.play.menu.is_none());
}

#[test]
fn a_first_day_fumbler_is_helped_through_day_one() {
    let mut b = arrival(3.0);
    let heard = listen(&mut b);
    let refused = run(
        &mut b,
        include_str!("../../../playtests/arrival-fumbler.txt"),
    );
    // The one thing the game would not have: walking off in the air.
    assert_eq!(refused.len(), 1, "{refused:#?}");
    assert!(refused[0].starts_with("go ahead 3"), "{refused:#?}");
    let g = &b.play.game;
    assert_eq!(g.beat(), Beat::DayDone);
    let heard = heard.borrow();
    // A scribble is not an X, and is told so; the X after it is one.
    assert!(heard.contains(&"desk.mark"), "{heard:?}");
    assert!(heard.contains(&"desk.signed"), "{heard:?}");
    // The watch dropped on the floor comes back to the desk, with a word.
    assert!(heard.contains(&"desk.dropped"), "{heard:?}");
    // It went on the other wrist this time: either will do.
    assert_eq!(g.watch(), Some(RIGHT));
    // Arrows missed, and the day's card says how many it took.
    let day = g.day_report().expect("the day is done and said");
    assert_eq!(day.balloons, 3);
    assert!(day.arrows > 3 && b.counts.hits == 3, "{day:?}");
    let card = b.play.menu.as_ref().expect("the day's card").body();
    assert!(
        card.contains(&format!("Balloons: 3 of 3, with {} arrows.", day.arrows)),
        "{card}"
    );
    // Slower than someone who knows the way, by the wandering.
    assert!(day.secs > 120.0, "{day:?}");
}

#[test]
fn day_one_plays_the_same_way_twice() {
    let script = include_str!("../../../playtests/arrival-fumbler.txt");
    let (mut a, mut b) = (arrival(3.0), arrival(3.0));
    run(&mut a, script);
    run(&mut b, script);
    assert_eq!(a.play.time, b.play.time);
    assert_eq!(a.counts, b.counts);
    assert_eq!(a.observe(), b.observe());
}

/// The day's card is the only thing that says the day is over, so it is
/// not left behind as the menu is. (Two of four blind players were
/// mid-teleport as it opened, never saw it, and went looking for lunch.)
#[test]
fn the_days_card_comes_along_and_can_be_had_again() {
    let mut b = arrival(0.6);
    let refused = run(&mut b, include_str!("../../../playtests/arrival.txt"));
    assert!(refused.is_empty(), "{refused:#?}");
    assert_eq!(b.play.menu.as_ref().map(|m| m.title), Some("DAY ONE: DONE"));
    // Out of the deck, well away from where it opened.
    b.act("go arch").expect("to the arch");
    b.act("go ahead 6").expect("on");
    let card = b.play.menu.as_ref().expect("the card came along");
    assert_eq!(card.title, "DAY ONE: DONE");
    let away = (card.pose.position - b.eye().position).length();
    assert!(away < 1.2, "in front of the player: {away} m");
    // Put away by choice, it is in the menu.
    let row = |b: &Body, text: &str| {
        let menu = b.play.menu.as_ref().expect("a panel");
        menu.rows
            .iter()
            .position(|r| r.text == text)
            .unwrap_or_else(|| panic!("no row {text:?} in {:?}", menu.rows))
            + 1
    };
    let stay = row(&b, "Stay a while");
    b.act(&format!("pick {stay}")).expect("picked");
    assert!(b.play.menu.is_none());
    b.act("menu").expect("the menu");
    let again = row(&b, "How the day went");
    b.act(&format!("pick {again}")).expect("picked");
    assert_eq!(b.play.menu.as_ref().map(|m| m.title), Some("DAY ONE: DONE"));
}
