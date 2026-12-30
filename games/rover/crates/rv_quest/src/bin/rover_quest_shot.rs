//! The headset's frames on a Linux desktop, headless: pictures to look at
//! without a headset.
//!
//! `rover-quest-shot <out.png> [spawn=workshop] [stance=stand|ride] [secs=2]
//! [drive=<throttle>,<steer>] [mode=skid|front|four_wheel] [tilt=1]
//! [door=0|1] [eye=<x>,<y>,<z>]
//! [look=<yaw>,<pitch>] [head=<x>,<y>,<z>] [w=1280] [h=960] [fov=90]`
//!
//! The head stands 1.6 m up in the room (`head=` moves it) and looks
//! `look=` degrees right and up from the way the stance faces; the game runs
//! `secs` seconds at 72 frames a second with the controls held.

#[cfg(target_os = "linux")]
mod shot {
    use std::collections::HashMap;

    use glam::{Quat, Vec3};
    use glow::HasContext as _;
    use pk_xr::headless::{Headless, Picture, save_png};
    use pk_xr::view::{Eye, Fov, Pose};
    use rv_quest::draw::Scene;
    use rv_quest::play::{Controls, Play, Stance};
    use rv_quest::render::{Frame, Light, Renderer};
    use rv_sim::{Config, SteerMode, spot_named};

    fn pair(s: Option<&String>, d: [f32; 2]) -> [f32; 2] {
        s.and_then(|s| {
            let (a, b) = s.split_once(',')?;
            Some([a.trim().parse().ok()?, b.trim().parse().ok()?])
        })
        .unwrap_or(d)
    }

    pub fn main() -> Result<(), String> {
        let mut args = std::env::args().skip(1);
        let out = args
            .next()
            .ok_or("usage: rover-quest-shot <out.png> [k=v…]")?;
        let o: HashMap<String, String> = args
            .filter_map(|a| a.split_once('=').map(|(k, v)| (k.into(), v.into())))
            .collect();
        let num = |k: &str, d: f32| o.get(k).and_then(|v| v.parse().ok()).unwrap_or(d);
        let (w, h) = (num("w", 1280.0) as i32, num("h", 960.0) as i32);

        let mut play = Play::new(Config::default());
        if let Some(m) = o.get("mode") {
            play.sim
                .set_mode(SteerMode::parse(m).ok_or(format!("no steering mode {m}"))?);
        }
        if let Some(s) = o.get("spawn") {
            let i = spot_named(s).ok_or(format!("no spawn {s}"))?;
            play.go_to(i);
        }
        let head_at = o.get("head").map_or(Ok(Vec3::new(0.0, 1.6, 0.0)), |s| {
            let v: Vec<f32> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            (v.len() == 3)
                .then(|| Vec3::new(v[0], v[1], v[2]))
                .ok_or(format!("head={s}: three numbers"))
        })?;
        let head = Pose::new(head_at, Quat::IDENTITY);
        play.come(head);
        if let Some(d) = o.get("door") {
            play.sim.put_door(d != "0");
        }
        let stance = o
            .get("stance")
            .map_or(Some(Stance::Stand), |s| Stance::parse(s))
            .ok_or("stance is stand or ride")?;
        let dt = 1.0 / 72.0;
        let [throttle, steer] = pair(o.get("drive"), [0.0, 0.0]);
        let mut first = Controls {
            switch_stance: stance == Stance::Ride,
            tilt: num("tilt", 0.0) != 0.0,
            ..Controls::default()
        };
        let frames = (num("secs", 2.0) / dt).round().max(1.0) as usize;
        let mut rig = Pose::IDENTITY;
        for _ in 0..frames {
            let c = Controls {
                throttle,
                steer,
                ..first
            };
            play.update(dt, &c, head);
            rig = play.rig(dt);
            first = Controls::default();
        }
        let [yaw, pitch] = pair(o.get("look"), [0.0, 0.0]);
        let look =
            Quat::from_rotation_y(-yaw.to_radians()) * Quat::from_rotation_x(pitch.to_radians());
        // `eye=x,y,z`: from there in the world instead.
        let from: Vec<f32> = o.get("eye").map_or(Vec::new(), |s| {
            s.split(',').filter_map(|x| x.trim().parse().ok()).collect()
        });
        let pose = match from[..] {
            [x, y, z] => Pose::new(Vec3::new(x, y, z), look),
            _ => rig.then(Pose::new(head_at, look)),
        };
        play.eye = pose.position;
        let eye = Eye {
            pose,
            fov: Fov::symmetric(num("fov", 90.0).to_radians(), w as f32 / h as f32),
        };

        let ctx = Headless::new()?;
        // SAFETY: the context is current on this thread for the rest of it.
        let mut r = unsafe { Renderer::new(ctx.gl, 1)? };
        let scene = Scene::new(&mut r, &play)?;
        let (items, shadow) = scene.frame(&play);
        let light = Light::of(play.sim.level());
        let mut triangles = 0;
        // SAFETY: plain GL on the current context.
        let px = unsafe {
            let pic = Picture::new(&r.gl, w, h)?;
            pic.bind(&r.gl);
            triangles += r.draw(&Frame {
                eyes: &[eye],
                items: &items,
                door: play.sim.door(),
                shadow: Some(shadow),
                light: &light,
            });
            pic.read(&r.gl)?
        };
        save_png(std::path::Path::new(&out), w as u32, h as u32, &px)?;
        // The headset's program, both eyes at once, where the desktop's GLES
        // has multiview: its GLSL is checked here before it meets a headset.
        let two = if r.gl.supported_extensions().contains("GL_OVR_multiview2") {
            // SAFETY: as above.
            match unsafe { Renderer::new(r.gl, 2) } {
                Ok(_) => "the two-eye programs compile",
                Err(e) => return Err(format!("the two-eye programs: {e}")),
            }
        } else {
            "no GL_OVR_multiview2 here to check the two-eye programs"
        };
        let o = play.obs;
        println!(
            "{out}: Rover at ({:.2}, {:.2}, {:.2}) {:.2} m/s, {} steps; {triangles} triangles in {} meshes; {two}",
            o.position[0],
            o.position[1],
            o.position[2],
            o.forward_speed(),
            play.sim.steps(),
            r.drawn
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
