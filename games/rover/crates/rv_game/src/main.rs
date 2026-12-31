//! The native client: `cargo run --release -p rv_game -- [options]`.
//!
//! - `--config <rover.toml>`: the vehicle's numbers (F5 reads the file
//!   again, keeping Rover where it is). Without it, `assets/rover.toml` is
//!   read again on F5 when the client runs in `games/rover/`.
//! - `--mode skid|front|four_wheel`, `--spawn workshop|yard|lounge|start|ramp|...`,
//!   `--camera chase|orbit|ride`
//! - `--drive <throttle>,<steer>`: drive with fixed inputs (pictures, checks)
//! - `--door 0|1`, `--eye x,y,z,yaw,pitch` (the camera held still),
//!   `--pan <rad/s>` (the view turned steadily about Rover)
//! - `--shot <png> [--after <secs>]`: save a screenshot and exit
//!
//! (On the web the library is the entry point; this binary is native only.)

#[cfg(not(target_arch = "wasm32"))]
fn main() -> bevy::app::AppExit {
    let mut launch = rv_game::Launch::default();
    let mut shot: Option<(String, f32)> = None;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut it = args.iter();
    let fail = |msg: String| -> ! {
        eprintln!("rover: {msg}");
        std::process::exit(2);
    };
    while let Some(a) = it.next() {
        let mut value = || {
            it.next()
                .cloned()
                .unwrap_or_else(|| fail(format!("{a} needs a value")))
        };
        match a.as_str() {
            "--config" => {
                let path = value();
                let text =
                    std::fs::read_to_string(&path).unwrap_or_else(|e| fail(format!("{path}: {e}")));
                let cfg = rv_sim::Config::from_toml(&text)
                    .unwrap_or_else(|e| fail(format!("{path}: {e}")));
                launch.config = Some(cfg);
                launch.config_path = Some(path);
            }
            "--shot" => shot = Some((value(), shot.map_or(5.0, |s| s.1))),
            "--after" => {
                let secs = value()
                    .parse()
                    .unwrap_or_else(|_| fail("--after takes seconds".into()));
                shot = Some((shot.map_or("shot.png".into(), |s| s.0), secs));
            }
            flag if flag.starts_with("--") => {
                let v = value();
                launch.apply(&flag[2..], &v).unwrap_or_else(|e| fail(e));
            }
            other => fail(format!("unexpected argument {other}")),
        }
    }
    if launch.config_path.is_none() && std::path::Path::new("assets/rover.toml").exists() {
        launch.config_path = Some("assets/rover.toml".into());
    }
    let mut app = rv_game::app(launch);
    if let Some((path, secs)) = shot {
        rv_game::shot_after(&mut app, path, secs);
    }
    app.run()
}

#[cfg(target_arch = "wasm32")]
fn main() {}
