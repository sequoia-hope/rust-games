//! Whole runs of the day by a scripted body (`hd_quest::body`), through
//! the controller inputs a headset gives: the scripts in `playtests/`,
//! from the shuttle's cabin to lunch eaten. `arrival` is a player who
//! knows the way; `arrival-fumbler` misses, drops things and makes a mess
//! of lunch.

use hd_quest::body::Body;
use hd_quest::play::Play;
use hd_sim::Beat;
use vp_sim::{LEFT, RIGHT, Tuning};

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

/// The whole game from the shuttle's cabin (`new`).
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
fn a_new_arrival_gets_from_the_shuttle_to_lunch_eaten() {
    let mut b = arrival(0.6);
    let heard = listen(&mut b);
    let refused = run(&mut b, include_str!("../../../playtests/arrival.txt"));
    assert_eq!(refused, Vec::<String>::new());
    let g = &b.play.game;
    assert_eq!(g.beat(), Beat::DayDone);
    let beats: Vec<Beat> = b.counts.beats.iter().map(|&(beat, _)| beat).collect();
    use Beat::*;
    assert_eq!(
        beats,
        [
            Descent, Disembark, SignIn, Watch, FindDeck, Arrive, Balloons, Drift, Ledge, Birds,
            Bell, Reveal, Lunch, Serve, Eat, DayDone,
        ]
    );
    // Signed with an X first time, the watch on the wrist it was pressed
    // to; the range shot through; lunch eaten in three bites.
    assert!(g.signed());
    assert_eq!(g.watch(), Some(LEFT));
    let day = g.day_report().expect("the day is done and said");
    assert!(day.tidy_x && day.bites == 3, "{day:?}");
    assert!(day.targets >= 3 + 3 + 3, "{day:?}");
    {
        let heard = heard.borrow();
        assert!(heard.contains(&"desk.signed"), "{heard:?}");
        // Not a hint in the whole day.
        assert!(!heard.iter().any(|id| id.starts_with("hint.")), "{heard:?}");
    }
    // At a table in the cafeteria; the day's card up.
    assert!(hd_sim::level::in_cafe(b.eye().position));
    let card = b.play.menu.as_ref().expect("the day's card");
    assert_eq!(card.title, "DAY ONE: DONE");
    let body = card.body();
    assert!(
        body.contains("Signed in: with an X.") && body.contains("The bell: rung."),
        "{body}"
    );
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
    // Arrows missed, and food went on the floor; the cook had a word.
    let day = g.day_report().expect("the day is done and said");
    assert!(day.arrows > day.targets, "{day:?}");
    assert!(day.on_floor > 0, "{day:?}");
    assert!(heard.iter().any(|id| id.starts_with("cook.")), "{heard:?}");
    let card = b.play.menu.as_ref().expect("the day's card").body();
    assert!(card.contains("On the floor:"), "{card}");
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
/// not left behind as the menu is.
#[test]
fn the_days_card_comes_along_and_can_be_had_again() {
    let mut b = arrival(0.6);
    let refused = run(&mut b, include_str!("../../../playtests/arrival.txt"));
    assert!(refused.is_empty(), "{refused:#?}");
    assert_eq!(b.play.menu.as_ref().map(|m| m.title), Some("DAY ONE: DONE"));
    // Up from the table, well away from where it opened.
    b.act("go counter").expect("to the counter");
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
