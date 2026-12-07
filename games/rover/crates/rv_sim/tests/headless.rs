//! Headless stepping: determinism, resets and the observation's contract.

use rv_sim::{Action, Config, Observation, Sim, SteerMode};

/// A fixed, varied action sequence.
fn actions(n: usize) -> Vec<Action> {
    (0..n)
        .map(|i| {
            let t = i as f32 / 240.0;
            if i % 600 < 300 {
                Action::drive((t * 0.7).sin(), (t * 1.3).cos())
            } else {
                Action::Wheels {
                    speed: [0.8, 0.2, (t * 2.0).sin(), 0.5],
                    steer: [0.3, 0.3, -0.3, -0.3],
                }
            }
        })
        .collect()
}

fn run(mode: SteerMode, acts: &[Action]) -> (u64, Observation) {
    let mut s = Sim::new(Config::default());
    s.set_mode(mode);
    for &a in acts {
        s.step(a);
    }
    (s.state_hash(), s.observe())
}

#[test]
fn the_same_actions_give_the_same_bits() {
    let acts = actions(1500);
    for mode in SteerMode::ALL {
        let (h1, o1) = run(mode, &acts);
        let (h2, o2) = run(mode, &acts);
        assert_eq!(h1, h2, "{mode:?}");
        assert_eq!(o1.to_vec(), o2.to_vec());
    }
}

#[test]
fn a_different_action_gives_a_different_state() {
    let acts = actions(600);
    let mut other = acts.clone();
    other[100] = Action::drive(-1.0, 0.0);
    assert_ne!(
        run(SteerMode::Skid, &acts).0,
        run(SteerMode::Skid, &other).0
    );
}

#[test]
fn reset_is_a_new_sim() {
    let mut s = Sim::new(Config::default());
    let fresh = s.state_hash();
    for &a in &actions(500) {
        s.step(a);
    }
    assert_ne!(s.state_hash(), fresh);
    s.reset();
    assert_eq!(s.state_hash(), fresh);
    assert_eq!(s.steps(), 0);
    // And it runs the same afterwards.
    let acts = actions(300);
    for &a in &acts {
        s.step(a);
    }
    assert_eq!(s.state_hash(), run(SteerMode::Skid, &acts).0);
}

#[test]
fn time_advances_by_the_fixed_step() {
    let mut s = Sim::new(Config::default());
    let o = s.step_n(Action::default(), 240);
    assert_eq!(s.steps(), 240);
    assert!((o.time - 1.0).abs() < 1e-5);
}

#[test]
fn observations_are_finite_and_in_range() {
    let mut s = Sim::new(Config::default());
    s.set_mode(SteerMode::FourWheel);
    let travel = s.config().suspension.travel;
    let lock = s.config().steering.max_angle * 1.2;
    for chunk in actions(2400).chunks(24) {
        for &a in chunk {
            s.step(a);
        }
        let o = s.observe();
        assert!(o.to_vec().iter().all(|x| x.is_finite()), "{o:?}");
        for w in 0..4 {
            assert!(
                (-0.005..=travel + 0.005).contains(&o.suspension[w]),
                "{o:?}"
            );
            assert!(o.steer_angle[w].abs() <= lock, "{o:?}");
            assert!(o.wheel_load[w] >= 0.0);
        }
    }
}

#[test]
fn a_config_change_reaches_the_physics() {
    let mut fast = Config::default();
    fast.drive.max_speed *= 1.5;
    let mut a = Sim::new(Config::default());
    let mut b = Sim::new(fast);
    let oa = a.step_n(Action::drive(1.0, 0.0), 720);
    let ob = b.step_n(Action::drive(1.0, 0.0), 720);
    assert!(
        ob.forward_speed() > 1.3 * oa.forward_speed(),
        "{} vs {}",
        ob.forward_speed(),
        oa.forward_speed()
    );
}

#[test]
fn the_world_has_something_to_draw() {
    let s = Sim::new(Config::default());
    let meshes = s.static_meshes();
    assert!(meshes.len() > 8);
    for m in &meshes {
        assert!(!m.indices.is_empty());
        assert!(m.indices.iter().all(|&i| (i as usize) < m.positions.len()));
    }
}

#[test]
fn the_pad_is_finite_everywhere() {
    // The bump field's far edges were NaN once: sin(π) is a hair negative in
    // f32, and its fractional power is NaN.
    let sim = Sim::new(Config::default());
    for m in sim.static_meshes() {
        for p in &m.positions {
            assert!(p.iter().all(|x| x.is_finite()), "{:?}: {p:?}", m.surface);
        }
    }
}
