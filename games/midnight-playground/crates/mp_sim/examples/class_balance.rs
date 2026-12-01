//! Car-class balance survey (ROADMAP M15, WORLD.md 8.1): every car in the
//! garage races every race level against its class-matched AI field (the
//! menu's class-match setting), driven by the autopilot at a sweep of paces.
//! A pace is a fraction of the track's speed profile, so the sweep stands in
//! for drivers of different skill, and the best finish over it for what the
//! car can do in good hands.
//!
//!   cargo run --release -p mp_sim --example class_balance -- [--seeds N] [--paces 0.85,0.93,1.0]
//!       [--car KIND] [--level ID] [--physics player|all] [--no-match]
//!
//! Prints one CSV row per (car, level, seed, pace) to stdout; run from the
//! game's folder (Seaside reads `assets/seaside/survey.bin`). `--no-match`
//! races the level's own field instead; `BAL_TRACE=1` prints the player's
//! progress every two seconds to stderr. DECISIONS D1257 has the method and
//! the calibration it gave `CarClass::ai_pace`.

use std::sync::Arc;

use mp_levels::{SeasideData, levels, seaside};
use mp_sim::autopilot::autopilot_at;
use mp_sim::input::{Input, InputFrame, RESET};
use mp_sim::model::Physics;
use mp_sim::physics::{CAR_SPECS, PhysEvent, car_class};
use mp_sim::race::{LevelRuntime, RaceOpts, SimEvent, SimState, results, step};
use mp_track::{Level, Mode};

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1).cloned())
}

fn load(mut l: Level) -> Level {
    if l.id == "seaside" {
        let bytes = std::fs::read("assets/seaside/survey.bin").expect("seaside survey");
        seaside::prepare(
            &mut l,
            Arc::new(SeasideData::parse(&bytes).expect("survey")),
        );
    }
    l
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let seeds: u32 = arg(&args, "--seeds").map_or(3, |s| s.parse().expect("--seeds"));
    let paces: Vec<f64> = arg(&args, "--paces")
        .unwrap_or_else(|| "0.85,0.93,1.0,1.06".into())
        .split(',')
        .map(|p| p.parse().expect("--paces"))
        .collect();
    let physics = match arg(&args, "--physics").as_deref() {
        Some("player") => Physics::Player,
        Some("all") => Physics::All,
        _ => Physics::Arcade,
    };
    let only_level = arg(&args, "--level");
    let only_car = arg(&args, "--car");
    let trace = std::env::var_os("BAL_TRACE").is_some();
    let class_match = !args.iter().any(|a| a == "--no-match");

    println!(
        "car,class,pi,level,seed,pace,place,field,time,winner_time,best_rival,median_rival,walls,resets,finished,top_kmh"
    );
    for l in levels() {
        if l.mode != Mode::Race || l.open {
            continue;
        }
        if only_level.as_deref().is_some_and(|o| o != l.id) {
            continue;
        }
        let id = l.id;
        let lr = LevelRuntime::new(load(l)).expect("level");
        let t = Arc::clone(&lr.track);
        for (car, spec) in CAR_SPECS.iter() {
            if only_car.as_deref().is_some_and(|o| o != *car) {
                continue;
            }
            let class = car_class(car);
            for seed in 1..=seeds {
                for &pace in &paces {
                    let mut st = SimState::new(
                        &lr,
                        RaceOpts {
                            car,
                            seed,
                            pursuit: false,
                            heat: 1.0,
                            physics,
                        },
                    );
                    if class_match {
                        st.match_rivals_to_class(&lr, class);
                    }
                    let sim = physics != Physics::Arcade;
                    let limit = 15 * 60 * 120;
                    let mut ev = Vec::new();
                    let (mut walls, mut resets) = (0u32, 0u32);
                    let mut top: f64 = 0.0;
                    loop {
                        let mut inp = Input::default();
                        autopilot_at(&mut inp, &st.players[0].v, &t, pace);
                        let mut frame = InputFrame::quantise(&inp);
                        if sim && st.players[0].rules.stuck.is_some_and(|s| s > 3.0) {
                            frame.flags |= RESET;
                        }
                        step(&lr, &mut st, &[frame], &mut ev);
                        for e in &ev {
                            match e {
                                SimEvent::Reset { .. } => resets += 1,
                                SimEvent::Phys {
                                    e: PhysEvent::Impact { .. },
                                    ..
                                } => walls += 1,
                                _ => {}
                            }
                        }
                        ev.clear();
                        top = top.max(st.players[0].v.speed);
                        if trace && st.tick.is_multiple_of(240) {
                            let v = &st.players[0].v;
                            eprintln!(
                                "{car} t {:.0} s {:.0} v {:.0} gear {} on_ground {}",
                                st.race.time,
                                v.s,
                                v.speed * 3.6,
                                st.players[0].phys.gear,
                                v.on_ground
                            );
                        }
                        if st.players[0].rules.reported || st.tick >= limit {
                            break;
                        }
                    }
                    let rows = results(&st);
                    let me = rows.iter().find(|r| r.player).expect("player row");
                    let mut rivals: Vec<f64> =
                        rows.iter().filter(|r| !r.player).map(|r| r.time).collect();
                    rivals.sort_by(|a, b| a.total_cmp(b));
                    let winner = rows.iter().map(|r| r.time).fold(f64::INFINITY, f64::min);
                    let best = rivals.first().copied().unwrap_or(f64::NAN);
                    let median = rivals.get(rivals.len() / 2).copied().unwrap_or(f64::NAN);
                    println!(
                        "{car},{class:?},{},{id},{seed},{pace},{},{},{:.3},{:.3},{:.3},{:.3},{walls},{resets},{},{:.0}",
                        spec.pi(),
                        me.place,
                        rows.len(),
                        me.time,
                        winner,
                        best,
                        median,
                        !me.estimated,
                        top * 3.6
                    );
                }
            }
        }
    }
}
