//! Rover, the client: drive the robot in the workshop's yard and
//! on the test pad. The simulation is
//! `rv_sim`, stepped at its fixed rate from the frame's time; everything
//! here only reads it (to draw) and hands it the driver's inputs.
//!
//! Desktop (native and the browser): a third-person camera, keyboard and
//! gamepad. The headset client comes later and shares only `rv_sim`.

pub mod camera;
pub mod drive;
pub mod hud;
pub mod scene;
pub mod workshop;

#[cfg(target_arch = "wasm32")]
pub mod web;

use bevy::prelude::*;
use pk_shell::gamepad::GamepadPlugin;
use pk_shell::plugins::ClientPlugins;
use rv_sim::{Config, SteerMode};

/// How the client starts: what the command line (native) or the query
/// string (web) asked for.
#[derive(Resource, Clone, Debug, Default)]
pub struct Launch {
    /// A config other than the built-in one (the file's text).
    pub config: Option<Config>,
    /// Where the config came from, to read again on F5 (native).
    pub config_path: Option<String>,
    pub mode: Option<SteerMode>,
    /// The spot to start at, by name (`rv_sim::SPOTS`).
    pub spawn: Option<String>,
    /// A fixed action instead of the driver's (for pictures and checks).
    pub autodrive: Option<(f32, f32)>,
    pub camera: Option<camera::CameraMode>,
    /// The camera held still: where it is (x, y, z), its yaw and pitch in
    /// degrees (pictures).
    pub eye: Option<[f32; 5]>,
    /// The workshop's door already up, or down.
    pub door: Option<bool>,
    /// The view turned about Rover at a steady rate, rad/s, as a drag
    /// would (checks of how evenly the camera moves: `tools/motion.mjs`).
    pub pan: Option<f32>,
}

impl Launch {
    /// Reads `key=value` pairs (the query string, or `--key value`).
    pub fn apply(&mut self, key: &str, value: &str) -> Result<(), String> {
        match key {
            "mode" => {
                self.mode = Some(
                    SteerMode::parse(value)
                        .ok_or(format!("mode is skid, front or four_wheel (not {value})"))?,
                )
            }
            "spawn" => self.spawn = Some(value.to_string()),
            "camera" => {
                self.camera = Some(
                    camera::CameraMode::parse(value)
                        .ok_or(format!("camera is chase, orbit or ride (not {value})"))?,
                )
            }
            "door" => self.door = Some(value != "0"),
            "pan" => {
                self.pan = Some(
                    value
                        .parse()
                        .map_err(|_| format!("pan is a rate, rad/s (not {value})"))?,
                )
            }
            "eye" => {
                let v: Vec<f32> = value
                    .split(',')
                    .filter_map(|v| v.trim().parse().ok())
                    .collect();
                self.eye = Some(
                    v.try_into()
                        .map_err(|_| format!("eye is x,y,z,yaw,pitch (not {value})"))?,
                );
            }
            "drive" => {
                let mut it = value.split(',').map(|v| v.trim().parse::<f32>());
                match (it.next(), it.next()) {
                    (Some(Ok(t)), Some(Ok(s))) => self.autodrive = Some((t, s)),
                    _ => return Err(format!("drive is throttle,steer (not {value})")),
                }
            }
            other => return Err(format!("unknown option {other}")),
        }
        Ok(())
    }
}

pub fn app(launch: Launch) -> App {
    let mut app = App::new();
    #[cfg(target_arch = "wasm32")]
    let window = Window {
        title: "Rover".into(),
        canvas: Some("#game".into()),
        fit_canvas_to_parent: true,
        prevent_default_event_handling: false,
        ..default()
    };
    #[cfg(not(target_arch = "wasm32"))]
    let window = Window {
        title: "Rover".into(),
        resolution: bevy::window::WindowResolution::new(1280, 800),
        ..default()
    };
    app.add_plugins(ClientPlugins.build().set(WindowPlugin {
        primary_window: Some(window),
        ..default()
    }));
    game(&mut app, launch);
    app
}

pub fn game(app: &mut App, launch: Launch) {
    app.add_plugins(GamepadPlugin)
        .insert_resource(ClearColor(scene::SKY))
        .insert_resource(launch);
    drive::plugin(app);
    scene::plugin(app);
    workshop::plugin(app);
    camera::plugin(app);
    hud::plugin(app);
}

/// Natively: saves a screenshot to `path` after `secs` of running, then
/// exits (`--shot`, for looking at a change without a window to watch).
#[cfg(not(target_arch = "wasm32"))]
pub fn shot_after(app: &mut App, path: String, secs: f32) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let mut state = 0u8;
    app.add_systems(
        Last,
        move |mut commands: Commands, time: Res<Time>, mut exit: MessageWriter<AppExit>| {
            let t = time.elapsed_secs();
            if state == 0 && t > secs {
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(path.clone()));
                state = 1;
            } else if state == 1 && t > secs + 1.0 {
                exit.write(AppExit::Success);
            }
        },
    );
}
