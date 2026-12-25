//! The headset's frames on a Linux desktop, headless: pictures to look at
//! without a headset.
//!
//! `snowboarding-quest-shot <out.png> [course=crystal] [mode=time|race|trick]
//! [rider=0] [view=ride|chase] [screen=ride|menu|results] [secs=8]
//! [style=body|sticks|idle] [look=<yaw>,<pitch>] [w=1280] [h=960] [fov=95]
//! [<tuning name>=<number> …]`
//!
//! A scripted player (`pilot`) rides `secs` seconds of the run at 72 frames
//! a second, and the last frame is drawn as their head sees it, turned
//! `look=` degrees right and up. `screen=menu` is the gate before a run,
//! `screen=results` the end of one.

#[cfg(target_os = "linux")]
mod shot {
    use std::collections::BTreeMap;

    use glam::Quat;
    use glow::HasContext as _;
    use pk_xr::headless::{Headless, Picture, save_png};
    use pk_xr::view::{Eye, Fov, Pose};
    use sb_quest::draw::Scene;
    use sb_quest::pilot::{Pilot, Style};
    use sb_quest::play::{Body, Play, Screen, Setup, View};
    use sb_quest::render::Renderer;
    use sb_quest::tuning::Tuning;
    use sb_sim::course::CourseId;
    use sb_sim::race::Mode;

    pub fn main() -> Result<(), String> {
        let mut args = std::env::args().skip(1);
        let out = args
            .next()
            .ok_or("usage: snowboarding-quest-shot <out.png> [k=v…]")?;
        let o: BTreeMap<String, String> = args
            .filter_map(|a| a.split_once('=').map(|(k, v)| (k.into(), v.into())))
            .collect();
        let known = [
            "course", "mode", "rider", "view", "screen", "secs", "style", "look", "w", "h", "fov",
        ];
        let (tuning, unknown) = Tuning::with(
            o.iter()
                .filter(|(k, _)| !known.contains(&k.as_str()))
                .map(|(k, v)| (k.as_str(), v.as_str())),
        );
        if !unknown.is_empty() {
            return Err(format!("not an option: {}", unknown.join(", ")));
        }
        let get = |k: &str, d: &str| o.get(k).cloned().unwrap_or_else(|| d.to_string());
        let num = |k: &str, d: f32| o.get(k).and_then(|v| v.parse().ok()).unwrap_or(d);
        let (w, h) = (num("w", 1280.0) as i32, num("h", 960.0) as i32);
        let setup = Setup {
            course: CourseId::from_key(&get("course", "crystal")).ok_or("no such course")?,
            mode: Mode::from_key(&get("mode", "time")).ok_or("mode is time, race or trick")?,
            character: num("rider", 0.0) as usize,
            view: View::parse(&get("view", "ride")).ok_or("view is ride or chase")?,
        };
        let style = Style::parse(&get("style", "body")).ok_or("style is body, sticks or idle")?;
        let screen = get("screen", "ride");

        let mut play = Play::new(tuning, setup);
        let mut pilot = Pilot::new(style, 0.85, play.session.course.seed ^ 0x51);
        let dt = 1.0 / 72.0;
        let still = Body {
            head: pilot.home,
            ..Body::default()
        };
        let mut body = still;
        match screen.as_str() {
            "menu" => {
                for _ in 0..3 {
                    play.update(dt, &still);
                }
            }
            "ride" | "results" => {
                let frames = if screen == "ride" {
                    (num("secs", 8.0) / dt) as usize
                } else {
                    72 * 600
                };
                for _ in 0..frames {
                    body = pilot.body(&play, dt);
                    play.update(dt, &body);
                    if play.screen == Screen::Results && screen == "results" {
                        break;
                    }
                }
                if screen == "results" {
                    // A moment for the riders to coast in.
                    for _ in 0..72 {
                        play.update(dt, &body);
                    }
                }
            }
            s => return Err(format!("screen={s}: menu, ride or results")),
        }

        let look = o.get("look").map_or(Ok([0.0, 0.0]), |s| {
            s.split_once(',')
                .and_then(|(a, b)| Some([a.trim().parse::<f32>().ok()?, b.trim().parse().ok()?]))
                .ok_or(format!("look={s}: two numbers"))
        })?;
        let turned = Quat::from_rotation_y(-look[0].to_radians())
            * Quat::from_rotation_x(look[1].to_radians());
        let eye = Eye {
            pose: play.rig().then(Pose::new(
                body.head.position,
                body.head.orientation * turned,
            )),
            fov: Fov::symmetric(num("fov", 95.0).to_radians(), w as f32 / h as f32),
        };

        let ctx = Headless::new()?;
        let atlas = Scene::atlas();
        // SAFETY: the context is current on this thread for the rest of it.
        let mut r = unsafe { Renderer::new(ctx.gl, 1, &atlas)? };
        let scene = Scene::new(&mut r, &play, atlas)?;
        let drawn = scene.frame(&play, &body, &[eye]);
        // SAFETY: plain GL on the current context.
        let px = unsafe {
            let pic = Picture::new(&r.gl, w, h)?;
            pic.bind(&r.gl);
            scene.draw(&mut r, &play, &drawn, &[eye], h);
            pic.read(&r.gl)?
        };
        save_png(std::path::Path::new(&out), w as u32, h as u32, &px)?;
        let (calls, triangles) = r.drawn;
        // The headset's programs, both eyes at once, where the desktop's
        // GLES has multiview: their GLSL is checked here before it meets a
        // headset.
        let two = if r.gl.supported_extensions().contains("GL_OVR_multiview2") {
            let atlas = Scene::atlas();
            // SAFETY: as above.
            match unsafe { Renderer::new(r.gl, 2, &atlas) } {
                Ok(_) => "the two-eye programs compile",
                Err(e) => return Err(format!("the two-eye programs: {e}")),
            }
        } else {
            "no GL_OVR_multiview2 here to check the two-eye programs"
        };
        let me = &play.session.player().rider;
        println!(
            "{out}: {:?} on {}, {:.1} s in at {:.0} km/h; {calls} draw calls, {triangles} triangles; {two}",
            play.screen,
            play.session.course.id.name(),
            play.session.time,
            me.speed() * 3.6,
        );
        Ok(())
    }
}

#[cfg(target_os = "linux")]
fn main() -> Result<(), String> {
    shot::main()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
