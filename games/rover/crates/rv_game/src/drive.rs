//! The driver's seat: inputs to an [`Action`], and the simulation stepped
//! at its fixed rate from the frame's time.
//!
//! Keys: W/S or ↑/↓ throttle (Shift: crawl at a third), A/D or ←/→ steer,
//! Space holds still, M changes the steering mode, R back to the start,
//! 1–9 the spots, E the workshop's door, P pauses, F5 reads the config again (native).
//! Gamepad: right trigger forward, left trigger reverse (or the left stick
//! up and down), left stick steers, RB crawls; X changes the steering mode, A works the
//! door,
//! Back/Select starts over, Start pauses.

use bevy::prelude::*;
use pk_shell::gamepad::{PadFrame, button};
use rv_sim::{Action, Config, Level, Observation, RoverPose, SPOTS, Sim, SteerMode, spot_named};

use crate::Launch;

/// The simulation and its clock.
#[derive(Resource)]
pub struct Driver {
    pub sim: Sim,
    /// Unstepped time, s.
    acc: f32,
    pub paused: bool,
    /// The driver's inputs this frame (after smoothing), and what went in.
    pub throttle: f32,
    pub steer: f32,
    pub action: Action,
    /// The latest observation and pose, for the HUD and the scene.
    pub obs: Observation,
    pub pose: RoverPose,
    /// The last pose before this frame's steps, and how far through the
    /// next step the frame's time is: the scene draws between them.
    pub prev_pose: RoverPose,
    pub alpha: f32,
    /// A line for the HUD after something changed (a reload, a mode).
    pub notice: Option<(String, f32)>,
    pub spawn: usize,
}

impl Driver {
    fn new(cfg: Config, mode: SteerMode) -> Self {
        // The game starts at its first spot, the workshop, its door on the way
        // up.
        let mut sim = Sim::in_level(cfg, SPOTS[0].level);
        sim.set_door(true);
        sim.set_mode(mode);
        let obs = sim.observe();
        let pose = sim.pose();
        Self {
            sim,
            acc: 0.0,
            paused: false,
            throttle: 0.0,
            steer: 0.0,
            action: Action::default(),
            obs,
            pose,
            prev_pose: pose,
            alpha: 1.0,
            notice: None,
            spawn: 0,
        }
    }

    pub fn notify(&mut self, text: impl Into<String>) {
        self.notice = Some((text.into(), 3.0));
    }

    /// Puts Rover at one of [`SPOTS`], in its level.
    pub fn go_to(&mut self, i: usize) {
        let s = &SPOTS[i];
        if s.level != self.sim.level() {
            let mode = self.sim.mode();
            self.sim = Sim::in_level(self.sim.config().clone(), s.level);
            self.sim.set_mode(mode);
            self.sim.set_door(true);
        }
        self.sim.place(s.at[0], s.at[1], s.yaw);
        self.spawn = i;
        self.refresh();
        self.prev_pose = self.pose;
        self.notify(format!("{}: {}", s.name, s.what));
    }

    fn refresh(&mut self) {
        self.obs = self.sim.observe();
        self.pose = self.sim.pose();
    }

    /// A new simulation with `cfg`, Rover put back where it was.
    pub fn swap_config(&mut self, cfg: Config) {
        let o = self.obs;
        let mode = self.sim.mode();
        let up = self.sim.door_opening();
        self.sim = Sim::in_level(cfg, self.sim.level());
        self.sim.set_mode(mode);
        self.sim.put_door(up);
        self.sim.place(o.position[0], o.position[2], o.yaw());
        self.refresh();
        self.prev_pose = self.pose;
    }
}

/// The systems that read the inputs and step the simulation: what draws
/// it runs after them.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Stepped;

pub fn plugin(app: &mut App) {
    app.add_systems(PreStartup, setup)
        .add_systems(Update, (keys_and_buttons, step).chain().in_set(Stepped));
}

fn setup(mut commands: Commands, launch: Res<Launch>) {
    let cfg = launch.config.clone().unwrap_or_default();
    let mode = launch.mode.unwrap_or(cfg.steering.mode);
    let mut d = Driver::new(cfg, mode);
    if let Some(name) = &launch.spawn {
        match spot_named(name) {
            Some(i) => d.go_to(i),
            None => warn!("no spawn called {name}"),
        }
    }
    if let Some(up) = launch.door {
        d.sim.put_door(up);
    }
    d.notice = None;
    commands.insert_resource(d);
}

/// The one-shot keys and buttons: mode, reset, spots, pause, reload.
fn keys_and_buttons(
    keys: Res<ButtonInput<KeyCode>>,
    pad: Res<PadFrame>,
    launch: Res<Launch>,
    mut d: ResMut<Driver>,
) {
    if keys.just_pressed(KeyCode::KeyM) || pad.just_pressed(button::WEST) {
        let next = d.sim.mode().next();
        d.sim.set_mode(next);
        d.notify(format!("steering: {}", next.name()));
    }
    if keys.just_pressed(KeyCode::KeyR) || pad.just_pressed(button::SELECT) {
        let i = d.spawn;
        d.go_to(i);
    }
    let spots = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
    ];
    for (i, k) in spots.iter().enumerate() {
        if keys.just_pressed(*k) {
            d.go_to(i);
        }
    }
    if keys.just_pressed(KeyCode::KeyN) {
        let i = (d.spawn + 1) % SPOTS.len();
        d.go_to(i);
    }
    if (keys.just_pressed(KeyCode::KeyE) || pad.just_pressed(button::SOUTH))
        && d.sim.level() == Level::Workshop
    {
        let up = !d.sim.door_opening();
        d.sim.set_door(up);
        d.notify(if up { "door: up" } else { "door: down" });
    }
    if keys.just_pressed(KeyCode::KeyP) || pad.just_pressed(button::START) {
        d.paused = !d.paused;
    }
    if keys.just_pressed(KeyCode::F5) {
        reload(&launch, &mut d);
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn reload(launch: &Launch, d: &mut Driver) {
    let Some(path) = &launch.config_path else {
        d.notify("F5: no config file (run in games/rover/ or pass --config)");
        return;
    };
    match std::fs::read_to_string(path)
        .map_err(|e| e.to_string())
        .and_then(|t| Config::from_toml(&t).map_err(|e| e.to_string()))
    {
        Ok(cfg) => {
            d.swap_config(cfg);
            d.notify(format!("read {path}"));
        }
        Err(e) => d.notify(format!("{path}: {e}")),
    }
}

#[cfg(target_arch = "wasm32")]
fn reload(_: &Launch, d: &mut Driver) {
    d.notify("F5 reads the config natively only");
}

/// Moves `v` toward `target` by at most `rate * dt`.
fn approach(v: f32, target: f32, rate: f32, dt: f32) -> f32 {
    v + (target - v).clamp(-rate * dt, rate * dt)
}

/// The driver's inputs to an action, and the simulation stepped.
fn step(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    pad: Res<PadFrame>,
    launch: Res<Launch>,
    mut d: ResMut<Driver>,
) {
    let dt = time.delta_secs().min(0.1);
    if let Some((_, t)) = &mut d.notice {
        *t -= dt;
        if *t <= 0.0 {
            d.notice = None;
        }
    }

    let held = |a: KeyCode, b: KeyCode| keys.pressed(a) || keys.pressed(b);
    let key_throttle = held(KeyCode::KeyW, KeyCode::ArrowUp) as i8 as f32
        - held(KeyCode::KeyS, KeyCode::ArrowDown) as i8 as f32;
    let key_steer = held(KeyCode::KeyD, KeyCode::ArrowRight) as i8 as f32
        - held(KeyCode::KeyA, KeyCode::ArrowLeft) as i8 as f32;
    let crawl = held(KeyCode::ShiftLeft, KeyCode::ShiftRight) || pad.held(button::RB);

    // The pad: triggers, else the stick's up and down; the stick steers.
    let pad_throttle = if pad.throttle > 0.0 || pad.brake > 0.0 {
        pad.throttle - pad.brake
    } else {
        pad.left.y
    };
    let (mut throttle, mut steer);
    if key_throttle != 0.0 || key_steer != 0.0 {
        // Keys are all or nothing: the steer comes in over a quarter second.
        throttle = key_throttle;
        steer = approach(d.steer, key_steer, 4.0, dt);
    } else {
        throttle = pad_throttle;
        // A little expo, for fine steering near the middle.
        steer = pad.left.x * (0.4 + 0.6 * pad.left.x.abs());
    }
    if crawl {
        throttle /= 3.0;
    }
    if keys.pressed(KeyCode::Space) {
        throttle = 0.0;
    }
    if let Some((t, s)) = launch.autodrive {
        throttle = t;
        steer = s;
    }
    d.throttle = throttle;
    d.steer = steer;
    d.action = Action::drive(throttle, steer);

    if d.paused {
        d.alpha = 1.0;
        return;
    }
    let step = d.sim.config().dt();
    d.acc += dt;
    // At most a tenth of a second of catching up a frame.
    let mut budget = (0.1 / step) as usize;
    let mut stepped = false;
    while d.acc >= step && budget > 0 {
        if !stepped {
            d.prev_pose = d.pose;
            stepped = true;
        }
        let a = d.action;
        d.sim.step(a);
        d.acc -= step;
        budget -= 1;
    }
    if budget == 0 {
        d.acc = 0.0;
    }
    if stepped {
        d.pose = d.sim.pose();
        d.obs = d.sim.observe();
    }
    d.alpha = (d.acc / step).clamp(0.0, 1.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_spot_settles() {
        for (i, s) in SPOTS.iter().enumerate() {
            let name = s.name;
            let mut d = Driver::new(Config::default(), SteerMode::Skid);
            d.go_to(i);
            assert_eq!(d.sim.level(), s.level);
            let o = d.sim.step_n(Action::default(), 480);
            assert!(!o.rolled_over(), "{name}");
            assert!(o.wheel_contact.iter().all(|&c| c), "{name}: {o:?}");
        }
    }

    #[test]
    fn a_new_config_keeps_rover_where_it_was() {
        let mut d = Driver::new(Config::default(), SteerMode::Front);
        d.go_to(spot_named("start").unwrap());
        d.sim.step_n(Action::drive(1.0, 0.5), 480);
        d.refresh();
        let before = d.obs;
        let mut cfg = Config::default();
        cfg.drive.max_speed = 3.0;
        d.swap_config(cfg);
        assert_eq!(d.sim.mode(), SteerMode::Front);
        assert!((d.obs.position[0] - before.position[0]).abs() < 1e-3);
        assert!((d.obs.position[2] - before.position[2]).abs() < 1e-3);
        assert!((d.obs.yaw() - before.yaw()).abs() < 1e-3);
    }
}
