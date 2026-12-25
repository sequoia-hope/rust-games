//! Whole runs of the headset's game, ridden by a scripted player on a
//! desktop: what the body's controls can do, and how calm the view stays.
//!
//! `snowboarding-quest-play [course=all|crystal|timber|avalanche|pipe]
//! [mode=time|race|trick] [style=body|sticks|idle] [view=ride|chase]
//! [hz=72] [skill=0.85] [<tuning name>=<number> …]`
//!
//! One line a run: whether it finished, its time, score and crashes, the
//! fastest the view turned, and the hardest the floor heaved under the
//! player. Exits 1 if a run did not finish.

use std::collections::BTreeMap;

use sb_quest::pilot::{Pilot, Style, ride};
use sb_quest::play::{Play, Setup, View};
use sb_quest::tuning::Tuning;
use sb_sim::course::CourseId;
use sb_sim::race::Mode;

fn main() -> Result<(), String> {
    let o: BTreeMap<String, String> = std::env::args()
        .skip(1)
        .filter_map(|a| a.split_once('=').map(|(k, v)| (k.into(), v.into())))
        .collect();
    let known = ["course", "mode", "style", "view", "hz", "skill"];
    let (tuning, unknown) = Tuning::with(
        o.iter()
            .filter(|(k, _)| !known.contains(&k.as_str()))
            .map(|(k, v)| (k.as_str(), v.as_str())),
    );
    if !unknown.is_empty() {
        return Err(format!(
            "not an option or a number of the tuning: {} (tuning: {})",
            unknown.join(", "),
            Tuning::NAMES.join(", ")
        ));
    }
    let get = |k: &str, d: &str| o.get(k).cloned().unwrap_or_else(|| d.to_string());
    let courses: Vec<CourseId> = match get("course", "all").as_str() {
        "all" => CourseId::ALL.to_vec(),
        k => vec![CourseId::from_key(k).ok_or(format!("no course {k}"))?],
    };
    let mode = Mode::from_key(&get("mode", "time")).ok_or("mode is time, race or trick")?;
    let style = Style::parse(&get("style", "body")).ok_or("style is body, sticks or idle")?;
    let view = View::parse(&get("view", "ride")).ok_or("view is ride or chase")?;
    let hz: f32 = get("hz", "72").parse().map_err(|_| "hz is a number")?;
    let skill: f32 = get("skill", "0.85")
        .parse()
        .map_err(|_| "skill is a number")?;

    let mut failed = false;
    for course in courses {
        let setup = Setup {
            course,
            mode,
            view,
            ..Setup::default()
        };
        let mut play = Play::new(tuning, setup);
        let seed = play.session.course.seed ^ 0x51;
        let mut pilot = Pilot::new(style, skill, seed);
        let r = ride(&mut play, &mut pilot, hz, 600.0);
        println!(
            "{:<16} {:<6} {} time {:>7} score {:>5} tricks {:>2} crashes {:>2} top {:>4.0} km/h | view: peak turn {:>4.0}°/s, {:>4.1}% of the run over 29°/s, vignette {:.2} | floor: riding peak {:>5.1} m/s², {:>4.1}% over 1 g; hardest landing {:>5.1} m/s²",
            course.name(),
            format!("{style:?}").to_lowercase(),
            if r.finished {
                "finished"
            } else {
                "DID NOT FINISH"
            },
            sb_quest::play::clock(r.time),
            r.score,
            r.tricks,
            r.crashes,
            r.top_speed * 3.6,
            r.peak_turn.to_degrees(),
            r.turning_share * 100.0,
            r.peak_vignette,
            r.peak_heave_riding,
            r.heave_share * 100.0,
            r.peak_heave,
        );
        failed |= !r.finished && style != Style::Idle;
    }
    if failed {
        return Err("a run did not finish".into());
    }
    Ok(())
}
