//! Whole runs of the headset's game with a scripted player: every course
//! can be ridden from the menu to the results by a body alone (leaning,
//! crouching, squeezing) and on the sticks alone, and the view stays within
//! what the tuning promises all the way down.

use sb_quest::pilot::{Pilot, Report, Style, ride};
use sb_quest::play::{Play, Screen, Setup, View};
use sb_quest::tuning::Tuning;
use sb_sim::course::CourseId;
use sb_sim::race::Mode;

fn run(course: CourseId, mode: Mode, view: View, style: Style) -> (Play, Report) {
    let setup = Setup {
        course,
        mode,
        view,
        ..Setup::default()
    };
    let mut play = Play::new(Tuning::default(), setup);
    let mut pilot = Pilot::new(style, 0.85, play.session.course.seed ^ 0x51);
    let report = ride(&mut play, &mut pilot, 72.0, 400.0);
    (play, report)
}

#[test]
fn every_course_is_ridden_to_the_finish_by_a_body_and_by_the_sticks() {
    for course in CourseId::ALL {
        let mut times = Vec::new();
        for style in [Style::Body, Style::Sticks] {
            let (play, r) = run(course, Mode::TimeAttack, View::Ride, style);
            assert!(r.finished, "{course:?} by {style:?}: {r:?}");
            assert_eq!(play.screen, Screen::Results);
            assert!(
                r.crashes <= 2,
                "{course:?} by {style:?}: {} wipeouts",
                r.crashes
            );
            assert!(r.top_speed > 15.0);
            times.push(r.time);
        }
        // A body is as good a controller as the sticks: within a fifth.
        let ratio = times[0] / times[1];
        assert!(
            (0.8..1.2).contains(&ratio),
            "{course:?}: body {} s, sticks {} s",
            times[0],
            times[1]
        );
    }
}

#[test]
fn the_view_stays_calm_all_the_way_down() {
    let t = Tuning::default();
    for course in CourseId::ALL {
        for view in [View::Ride, View::Chase] {
            let (_, r) = run(course, Mode::TimeAttack, view, Style::Body);
            assert!(r.finished, "{course:?} {view:?}");
            // It never turns faster than the tuning lets it, and spends
            // little of the run turning at all.
            assert!(
                r.peak_turn <= t.turn_rate + 1e-3,
                "{course:?} {view:?}: {}",
                r.peak_turn
            );
            assert!(
                r.turning_share < 0.05,
                "{course:?} {view:?}: {}",
                r.turning_share
            );
            assert!(r.peak_vignette <= t.comfort + 1e-3);
            if view == View::Ride {
                // On the snow the floor is never thrown about: a kicker's
                // lip is the worst of it.
                assert!(
                    r.peak_heave_riding < 150.0,
                    "{course:?}: {} m/s²",
                    r.peak_heave_riding
                );
            }
        }
    }
}

#[test]
fn a_player_who_does_nothing_still_gets_down() {
    // No lean, no buttons after Start: the ride must not need skill to end.
    for course in CourseId::ALL {
        let setup = Setup {
            course,
            ..Setup::default()
        };
        let mut play = Play::new(Tuning::default(), setup);
        let mut starter = Pilot::new(Style::Idle, 0.0, 1);
        let r = ride(&mut play, &mut starter, 72.0, 400.0);
        assert!(r.finished, "{course:?}: {r:?}");
    }
}

#[test]
fn a_race_has_a_rival_and_a_place_and_the_pipe_is_for_tricks() {
    let (play, r) = run(CourseId::Timber, Mode::Race, View::Ride, Style::Body);
    assert!(r.finished);
    assert_eq!(play.session.entrants.len(), 2);
    assert!((1..=2).contains(&play.session.place(0)));
    let (play, r) = run(CourseId::Pipe, Mode::TimeAttack, View::Ride, Style::Body);
    assert_eq!(play.session.mode, Mode::TrickAttack);
    assert!(r.tricks >= 3 && r.score > 1000, "{r:?}");
    // A grab made with a squeezed grip is among them.
    assert!(
        play.session.player().tricks.iter().any(|t| [
            "Indy",
            "Mute",
            "Stalefish",
            "Nose",
            "Tail",
            "Melon",
            "Method",
            "Japan"
        ]
        .iter()
        .any(|g| t.name.contains(g))),
        "{:?}",
        play.session
            .player()
            .tricks
            .iter()
            .map(|t| &t.name)
            .collect::<Vec<_>>()
    );
}
