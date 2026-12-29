//! The workshop as the simulation has it: Rover can drive about in it, the
//! door works, and the light baked for it is this level's.

use rv_sim::workshop::{self, light, mesh};
use rv_sim::{Action, Config, Level, SPOTS, Sim};

fn shop() -> Sim {
    Sim::in_level(Config::default(), Level::Workshop)
}

const HZ: usize = 240;

#[test]
fn every_spot_is_clear_and_rover_settles_on_its_wheels() {
    for s in SPOTS {
        let mut sim = Sim::in_level(Config::default(), s.level);
        sim.place(s.at[0], s.at[1], s.yaw);
        let o = sim.step_n(Action::default(), 2 * HZ);
        assert!(!o.rolled_over() && !o.belly_contact, "{}: {o:?}", s.name);
        assert!(o.wheel_contact.iter().all(|&c| c), "{}: {o:?}", s.name);
        let moved = (o.position[0] - s.at[0]).hypot(o.position[2] - s.at[1]);
        assert!(moved < 0.05, "{} pushed Rover {moved} m", s.name);
    }
}

#[test]
fn the_door_keeps_rover_in_until_it_opens() {
    let mut sim = shop();
    let o = sim.step_n(Action::drive(0.3, 0.0), 10 * HZ);
    assert!(o.position[2] > 0.0, "through a shut door: {o:?}");
    let mut sim = shop();
    sim.set_door(true);
    sim.step_n(Action::default(), 6 * HZ);
    assert_eq!(sim.door(), 1.0);
    let o = sim.step_n(Action::drive(0.6, 0.0), 8 * HZ);
    assert!(o.position[2] < -3.0, "out into the yard: {o:?}");
    assert!(!o.rolled_over());
}

#[test]
fn the_door_does_not_close_on_rover() {
    let mut sim = shop();
    sim.put_door(true);
    sim.place(workshop::DOOR_X, 0.0, 0.0);
    sim.set_door(false);
    let o = sim.step_n(Action::default(), 8 * HZ);
    assert!(sim.door_opening() && sim.door() > 0.95, "{}", sim.door());
    assert!(!o.rolled_over() && !o.belly_contact);
    // Out of its way, it shuts.
    sim.place(workshop::DOOR_X, 5.0, 0.0);
    sim.set_door(false);
    sim.step_n(Action::default(), 6 * HZ);
    assert_eq!(sim.door(), 0.0);
}

#[test]
fn rover_can_drive_through_to_the_lounge() {
    let mut sim = shop();
    sim.place(workshop::PASSAGE_X, 7.4, std::f32::consts::PI);
    let o = sim.step_n(Action::drive(0.4, 0.0), 4 * HZ);
    assert!(o.position[2] > workshop::PARTITION + 0.8, "{o:?}");
    assert!(!o.rolled_over());
}

#[test]
fn the_fence_and_the_gate_keep_rover_in() {
    for (x, z, yaw) in [
        (0.0, -20.0, 0.0f32),
        (workshop::yard::GATE_X, -20.0, 0.0),
        (13.0, -12.0, std::f32::consts::FRAC_PI_2),
        (-13.0, -8.5, -std::f32::consts::FRAC_PI_2),
    ] {
        let mut sim = shop();
        sim.place(x, z, yaw);
        for _ in 0..8 {
            let o = sim.step_n(Action::drive(0.5, 0.0), HZ);
            let [px, py, pz] = o.position;
            assert!(
                px.abs() < workshop::YARD_HALF && pz > workshop::YARD_Z[0] && py > -0.5,
                "out at {px} {py} {pz}"
            );
        }
    }
}

#[test]
fn the_same_actions_in_the_workshop_give_the_same_bits() {
    let run = || {
        let mut sim = shop();
        sim.set_door(true);
        for i in 0..5 * HZ {
            let t = i as f32 / HZ as f32;
            sim.step(Action::drive(0.8 * (t * 0.9).sin(), (t * 1.7).cos()));
        }
        sim.state_hash()
    };
    assert_eq!(run(), run());
}

#[test]
fn reset_keeps_the_level_and_shuts_the_door() {
    let mut sim = shop();
    let fresh = sim.state_hash();
    sim.set_door(true);
    sim.step_n(Action::drive(0.4, 0.2), HZ);
    sim.reset();
    assert_eq!(sim.level(), Level::Workshop);
    assert_eq!((sim.door(), sim.state_hash()), (0.0, fresh));
}

/// The floor's height as the clients stand on it is the colliders' own.
#[test]
fn the_floor_is_where_the_level_says() {
    let sim = {
        let mut s = shop();
        s.step(Action::default());
        s
    };
    // Off the yard's grid lines: a ray straight down one slips between its
    // triangles.
    for [x, z] in [
        [-1.4, 1.0],
        [2.2, 10.2],
        [-1.4, -6.1],
        [-3.1, -8.2],
        [0.6, -14.3],
    ] {
        let from = Level::Workshop.floor(x, z) + 0.5;
        let down = sim.clear([x, from, z], [0.0, -1.0, 0.0], 5.0);
        assert!((down - 0.5).abs() < 0.03, "({x}, {z}): {down}");
    }
}

#[test]
fn the_light_was_baked_for_this_level() {
    let m = mesh::LevelMesh::of(&workshop::parts());
    assert!(
        light::baked(&m).is_some() && light::baked_for() == Some(m.fingerprint()),
        "the level changed: cargo run --release -p rv_sim --example bake"
    );
}

#[test]
fn it_is_bright_out_dim_in_and_warm_in_the_lounge() {
    let [sx, sz] = workshop::START;
    let (yard, shop, lounge) = (
        light::probe(-1.0, -9.0),
        light::probe(sx, sz),
        light::probe(-1.6, 12.6),
    );
    assert!(yard.sun > 0.95 && yard.sky[1] > 0.8, "{yard:?}");
    assert!(shop.sky[1] < 0.4 && shop.sky[1] >= shop.sky[0], "{shop:?}");
    assert!(lounge.sky[0] < 0.1 && lounge.sun < 0.2, "{lounge:?}");
    assert!(lounge.lamps[0] > 2.0 * lounge.lamps[2], "{lounge:?}");
}

#[test]
fn the_mesh_is_whole() {
    for m in [mesh::level(), mesh::curtain(), mesh::land()] {
        assert!(m.indices.iter().all(|&i| (i as usize) < m.verts.len()));
        for t in m.indices.as_chunks::<3>().0 {
            let v = t.map(|i| m.verts[i as usize]);
            let e = |a: usize, b: usize| [0, 1, 2].map(|k| v[b].pos[k] - v[a].pos[k]);
            let (p, q) = (e(0, 1), e(0, 2));
            let n = [
                p[1] * q[2] - p[2] * q[1],
                p[2] * q[0] - p[0] * q[2],
                p[0] * q[1] - p[1] * q[0],
            ];
            let out: f32 = (0..3)
                .map(|k| n[k] * (v[0].normal[k] + v[1].normal[k] + v[2].normal[k]))
                .sum();
            assert!(out > -1e-9, "a triangle faces in: {v:?}");
        }
    }
}
