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
    // Side by side, each on a thread of its own: one after the other is
    // four minutes of a busy machine's five (nextest's limit).
    let play = || {
        let mut b = arrival(3.0);
        run(&mut b, script);
        (b.play.time, format!("{:?}", b.counts), b.observe())
    };
    let (a, b) = std::thread::scope(|s| {
        let a = s.spawn(play);
        let b = s.spawn(play);
        (a.join().expect("a run"), b.join().expect("a run"))
    });
    assert_eq!(a.0, b.0);
    assert_eq!(a.1, b.1);
    assert_eq!(a.2, b.2);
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

/// Day two: from the day's card (or the menu, from anywhere in day one)
/// to Deck 5, where the arms are tentacles that sag and swing.
#[test]
fn day_two_is_deck_five_and_the_arms_are_tentacles() {
    let pick = |b: &mut Body, text: &str| {
        let menu = b.play.menu.as_ref().expect("a panel");
        let k = menu
            .rows
            .iter()
            .position(|r| r.text == text)
            .unwrap_or_else(|| panic!("no row {text:?} in {:?}", menu.rows))
            + 1;
        b.act(&format!("pick {k}")).expect("picked");
    };
    let check = |b: &mut Body| {
        assert_eq!(b.play.game.beat(), Beat::Tentacles);
        assert!(hd_sim::level::in_deck5(b.eye().position));
        b.run(2.0);
        let g = &b.play.game;
        for h in [LEFT, RIGHT] {
            let t = g.tentacles()[h].as_ref().expect("a tentacle");
            let hand = g.sim.hand_views()[h].pose.expect("tracked").position;
            // It sags below the hand, and no further off than it is long.
            assert!(t.tip().y < hand.y - 0.1, "tip {} hand {}", t.tip(), hand);
            assert!(t.tip().distance(hand) < hd_sim::tentacle::REACH + 0.1);
        }
        let before = g.tentacles()[LEFT].as_ref().expect("left").tip();
        b.act("swing both").expect("swung");
        let after = b.play.game.tentacles()[LEFT].as_ref().expect("left").tip();
        assert!(before.distance(after) > 0.01, "it moved: {before} {after}");
        assert!(b.observe().contains("YOUR LEFT ARM: a tentacle"));
    };
    // From the day's card.
    let mut b = arrival(0.6);
    let refused = run(&mut b, include_str!("../../../playtests/arrival.txt"));
    assert!(refused.is_empty(), "{refused:#?}");
    pick(&mut b, "On to Deck 5");
    check(&mut b);
    // From the menu, in the shuttle on the way down.
    let mut b = arrival(0.6);
    b.act("menu").expect("the menu");
    pick(&mut b, "Skip to Deck 5 (tentacles)");
    check(&mut b);
}

/// Deck 5's belt, played with the tentacles: shiny rocks taken off it as
/// they pass and dropped in the bins, a shift to its end, and another.
#[test]
fn a_shift_at_the_belt_sorts_rocks_and_ends_on_a_card() {
    use hd_sim::mine::{self, Where};
    let mut b = arrival(0.6);
    b.act("menu").expect("the menu");
    let row = |b: &Body, text: &str| {
        b.play
            .menu
            .as_ref()
            .and_then(|m| m.rows.iter().position(|r| r.text == text))
            .map(|k| k + 1)
    };
    let k = row(&b, "Skip to Deck 5 (tentacles)").expect("the skip");
    b.act(&format!("pick {k}")).expect("picked");
    b.run(20.0);
    assert!(b.play.game.mine().shift.is_some(), "the belt runs");
    let mut tries = 0;
    let mut quickest = mine::PACE_FIRST;
    while b.play.game.mine().running() && tries < 80 {
        let me = b.eye().position;
        let m = b.play.game.mine();
        quickest = quickest.max(m.pace);
        let speed = mine::BELT_SPEED * m.pace;
        let next = m
            .rocks
            .iter()
            .filter(|r| r.place == Where::Belt)
            .map(|r| ((r.at - me).dot(mine::belt_way()), r.id, r.ore))
            .filter(|(rel, _, _)| *rel > -1.2 && *rel < 0.2)
            .max_by(|a, b| a.0.total_cmp(&b.0));
        let Some((rel, id, ore)) = next else {
            b.run(0.3);
            continue;
        };
        tries += 1;
        // Wait for it to come near, then take it with the nearer arm,
        // and put it in its bin: ore on the right, slag on the left.
        if rel < -0.45 {
            b.run((-0.45 - rel) / speed);
        }
        let h = if rel < -0.1 { "left" } else { "right" };
        let bin = if ore { "right-bin" } else { "left-bin" };
        let got = b.act(&format!("slap {h} rock-{id} 0.6")).expect("slapped");
        if got.contains("comes up stuck") {
            b.act(&format!("bin {h} {bin}")).expect("binned");
        } else {
            b.act(&format!("ease {h}")).expect("eased");
        }
    }
    b.run(20.0);
    let m = b.play.game.mine();
    assert!(m.done(), "the shift ends");
    assert!(m.tally.ore >= 3 && m.tally.slag >= 3, "only {:?}", m.tally);
    assert!(m.tally.wrong <= 1, "{:?}", m.tally);
    assert!(
        quickest > mine::PACE_FIRST,
        "sorting never quickened the belt"
    );
    assert!(b.observe().contains("the shift is over"));
    // Its card comes up by itself, with another shift and a way out.
    let card = b.play.menu.as_ref().expect("the shift's card");
    assert_eq!(card.title, "SHIFT OVER");
    assert!(row(&b, "Leave Deck 5").is_some());
    let again = row(&b, "Run the belt again").expect("another shift on the card");
    b.act(&format!("pick {again}")).expect("picked");
    assert!(b.play.game.mine().running());
    assert_eq!(b.play.game.mine().tally, Default::default());
    // And out of Deck 5 from the menu, at any time.
    b.act("menu").expect("the menu");
    let out = row(&b, "Leave Deck 5").expect("a way out on the menu");
    b.act(&format!("pick {out}")).expect("picked");
    assert_eq!(b.play.game.beat(), hd_sim::Beat::DayDone);
    assert!(b.play.game.tentacles().iter().all(Option::is_none));
}

/// Deck 6, the Yard, by its script: hand over hand up the holds, the
/// fall she asks for, over the top, and the line gun to the summit and
/// its card.
#[test]
fn the_yard_is_climbed_fallen_off_and_topped_by_the_line() {
    use hd_sim::climb::Stage;
    let mut b = arrival(1.0);
    let heard = listen(&mut b);
    b.act("menu").expect("the menu");
    let k = b
        .play
        .menu
        .as_ref()
        .and_then(|m| {
            m.rows
                .iter()
                .position(|r| r.text == "Skip to Deck 6 (climbing)")
        })
        .expect("the skip")
        + 1;
    b.act(&format!("pick {k}")).expect("picked");
    assert!(hd_sim::level::in_deck6(b.eye().position));
    let refused = run(&mut b, include_str!("../../../playtests/deck6.txt"));
    assert!(refused.is_empty(), "{refused:#?}");
    let g = &b.play.game;
    assert_eq!(g.beat(), Beat::Climb);
    assert_eq!(g.climb().stage, Stage::Done);
    let t = g.climb().tally;
    assert_eq!(
        t.falls, 0,
        "the drop she asked for is not counted as a fall"
    );
    assert_eq!(t.hooks, 2);
    assert!(hd_sim::level::on_summit(b.eye().position));
    let heard = heard.borrow();
    for id in [
        "deck6.1",
        "deck6.letgo",
        "deck6.fell",
        "deck6.top",
        "deck6.over",
        "deck6.gun",
        "deck6.refused",
        "deck6.hooked",
        "deck6.next",
        "deck6.done",
    ] {
        assert!(heard.contains(&id), "{id} was not said: {heard:?}");
    }
    assert!(!heard.contains(&"deck6.early"));
    let card = b.play.menu.as_ref().expect("the climb's card");
    assert_eq!(card.title, "TOP OF THE YARD");
    // And down again by the card: the gun is back on its stand.
    let again = card
        .rows
        .iter()
        .position(|r| r.text == "Climb it again")
        .expect("again")
        + 1;
    b.act(&format!("pick {again}")).expect("picked");
    b.run(1.0);
    assert_eq!(b.play.game.climb().stage, Stage::Wall);
    assert!(b.eye().position.y < 2.0, "back on the ground");
    assert!(b.play.game.sim.holding(RIGHT).is_none());
}
