//! The headset's frames on a Linux desktop, headless: pictures to look at
//! without a headset.
//!
//! `holodeck-quest-shot <out.png>
//! [beat=descent|disembark|signin|watch|finddeck|arrive|balloons|drift|ledge|birds|bell|reveal|lunch|serve|eat|daydone|tentacles|climb]
//! [scene=rest|bow|wrist|menu|aim|rope] [stand=<x>,<z>] [face=<deg>] [look=<yaw>,<pitch>]
//! [secs=…] [t=…] [do="verb; verb; …"] [skill=1] [w=1280] [h=960] [fov=90]`
//!
//! The head stands 1.6 m up where the beat happens (or at `stand=`, facing
//! `face=` degrees right of -Z), looking `look=` degrees right and up from
//! there; the game runs `secs=` (or `t=`: `beat=descent t=8` is eight
//! seconds down) at 72 frames a second with the scene's scripted
//! controllers: `bow` takes the bow from the bench, `wrist` reads the
//! wrist, `menu` opens the menu and points at it, `aim` throws a teleport
//! arc, `rope` puts a rope arrow in the case on the ledge.
//!
//! With `do=`, the scripted body (`hd_quest::body`, the play tool's)
//! does those verbs from there instead, and the picture is what its eye
//! sees after the last (turned by `look=`, if given): `beat=signin
//! do="grab right pen; stroke 23,23 77,77; look sheet"` is the desk with
//! half an X drawn.

#[cfg(target_os = "linux")]
mod shot {
    use std::collections::HashMap;

    use glam::{Quat, Vec3};
    use hd_quest::play::Play;
    use hd_quest::stage::{self, Stage};
    use hd_sim::Beat;
    use pk_xr::headless::{Headless, Picture, save_png};
    use pk_xr::touch::{RIGHT, Touch};

    use pk_xr::view::{Eye, Fov};
    use vp_quest::play::{Controls, to_xr};
    use vp_quest::render::{Frame, Renderer};
    use vp_sim::{GRAB_POINT, HandInput, HitKind, LEFT, Pose, Tuning, facing};

    const FRAME: f32 = 1.0 / 72.0;

    fn pair(s: Option<&String>) -> Option<[f32; 2]> {
        let (a, b) = s?.split_once(',')?;
        Some([a.trim().parse().ok()?, b.trim().parse().ok()?])
    }

    /// The controllers in the tracking space for hand poses (hand frame)
    /// in the world.
    fn touch(play: &Play, hands: [Option<(Pose, f32)>; 2]) -> Touch {
        let mut t = Touch::default();
        for (h, x) in hands.into_iter().enumerate() {
            if let Some((p, grip)) = x {
                let world = HandInput::from_hand(h, p, grip).pose.expect("posed");
                t.hands[h].pose = Some(to_xr(play.rig.inverse().then(world)));
                t.hands[h].squeeze = grip;
            }
        }
        t
    }

    pub fn main() -> Result<(), String> {
        let mut args = std::env::args().skip(1);
        let out = args
            .next()
            .ok_or("usage: holodeck-quest-shot <out.png> [k=v…]")?;
        let o: HashMap<String, String> = args
            .filter_map(|a| a.split_once('=').map(|(k, v)| (k.into(), v.into())))
            .collect();
        let num = |k: &str, d: f32| o.get(k).and_then(|v| v.parse().ok()).unwrap_or(d);
        let (w, h) = (num("w", 1280.0) as i32, num("h", 960.0) as i32);
        let scene = o.get("scene").map_or("rest", |s| s.as_str());
        let beat = match o.get("beat") {
            Some(name) => Some(Beat::named(name).ok_or(format!("no beat \"{name}\""))?),
            None => None,
        };
        let beat = beat.unwrap_or(Beat::Descent);

        let mut play = Play::new(Tuning::default());
        let head = Pose::new(Vec3::Y * 1.6, facing(0.0));
        play.skip_to(beat, head);
        if let Some([x, z]) = pair(o.get("stand")) {
            let (_, yaw) = beat.spot();
            let yaw = o
                .get("face")
                .and_then(|v| v.parse::<f32>().ok())
                .map_or(yaw, f32::to_radians);
            play.stand(
                Vec3::new(x, hd_sim::level::floor_y(x, z).max(0.0), z),
                yaw,
                head,
            );
        }
        let [yaw, pitch] = pair(o.get("look")).unwrap_or(match scene {
            "wrist" => [0.0, -40.0],
            "menu" => [0.0, -16.0],
            _ => [0.0, -8.0],
        });
        let look =
            Quat::from_rotation_y(-yaw.to_radians()) * Quat::from_rotation_x(pitch.to_radians());
        // The wrist panel shows only where the head looks.
        let game_head = if scene == "wrist" {
            Pose::new(head.position, head.rotation * look)
        } else {
            head
        };

        let secs = num(
            "secs",
            num(
                "t",
                match scene {
                    "bow" | "rope" => 2.0,
                    _ => 0.6,
                },
            ),
        );
        let mut frames = (secs / FRAME).round().max(1.0) as usize;
        // The scripted body's verbs, and where its eye is after them.
        let mut eye_at = None;
        if let Some(verbs) = o.get("do") {
            let mut body = hd_quest::body::Body::new(play, num("skill", 1.0), 1);
            body.run(secs);
            for verb in verbs.split(';').map(str::trim).filter(|v| !v.is_empty()) {
                match body.act(verb) {
                    Ok(said) => eprintln!("{verb}: {}", said.lines().next().unwrap_or("")),
                    Err(why) => eprintln!("{verb}: REFUSED: {why}"),
                }
            }
            // `look=` after verbs: from the way the body faces.
            let eye = body.eye();
            eye_at = Some(match pair(o.get("look")) {
                Some([yaw, pitch]) => Pose::new(
                    eye.position,
                    facing(eye.yaw() + yaw.to_radians())
                        * Quat::from_rotation_x(pitch.to_radians()),
                ),
                None => eye,
            });
            play = body.play;
            frames = 0;
        }
        // A hand in the player's own frame: right, up, ahead of the feet.
        let feet = |play: &Play| {
            let p = play.rig.then(head);
            Pose::new(Vec3::new(p.position.x, 0.0, p.position.z), facing(p.yaw()))
        };
        let hand = |play: &Play, right: f32, up: f32, ahead: f32| {
            let f = feet(play);
            Pose::new(f.apply(Vec3::new(right, up, -ahead)), f.rotation)
        };
        if scene == "rope" {
            let log = play.game.sim.prop_pose(play.game.props.case).position;
            let from = play.rig.then(head).position + Vec3::new(0.4, -0.2, 0.0);
            let flight = (log - from).length() / vp_sim::model::ARROW_SPEED;
            let aim = (log + Vec3::Y * (0.1 + 4.9 * flight * flight) - from).normalize();
            play.game.sim.shoot(HitKind::RopeArrow, from, aim);
        }
        let mut bow_hand: Option<Pose> = None;
        for k in 0..frames {
            let t = k as f32 * FRAME;
            let rest = [
                Some((hand(&play, -0.22, 1.05, 0.38), 0.0)),
                Some((hand(&play, 0.22, 1.05, 0.38), 0.0)),
            ];
            let mut c = Controls::default();
            let mut touched = match scene {
                // The left hand down onto the bow on the bench, closing on
                // it, lifting it to the side.
                "bow" => {
                    let bow = play.game.props.bow;
                    let f = feet(&play);
                    let over = |up: f32| {
                        let c = play.game.sim.prop_pose(bow).position + Vec3::Y * up;
                        Pose::new(c - f.rotation * GRAB_POINT, f.rotation)
                    };
                    let held = play.game.sim.holding(LEFT) == Some(bow);
                    let l = if held {
                        (hand(&play, -0.3, 1.25, 0.45), 0.0)
                    } else if t < 0.6 {
                        (over(0.12), 0.0)
                    } else if t < 1.1 {
                        (over(0.03), 0.0)
                    } else {
                        (over(0.03), 1.0)
                    };
                    // Eased: a hand does not jump.
                    let pose = bow_hand.map_or(l.0, |p: Pose| p.lerp(l.0, 0.12));
                    bow_hand = Some(pose);
                    touch(&play, [Some((pose, l.1)), rest[1]])
                }
                // The back of the left wrist turned up to the eyes.
                "wrist" => {
                    let f = feet(&play);
                    let p = Pose::new(
                        f.apply(Vec3::new(-0.05, 1.25, -0.32)),
                        f.rotation * Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2),
                    );
                    touch(&play, [Some((p, 0.0)), None])
                }
                // The menu open, the right hand pointing at its second row.
                "menu" => {
                    c.menu = k == 2;
                    let from =
                        play.head.position + play.head.rotation * Vec3::new(0.22, -0.42, -0.2);
                    let to = play
                        .menu
                        .as_ref()
                        .map_or(from + play.head.rotation * Vec3::NEG_Z, |m| m.row_point(1));
                    let p = Pose::new(
                        from,
                        Quat::from_rotation_arc(Vec3::NEG_Z, (to - from).normalize()),
                    );
                    touch(&play, [rest[0], Some((p, 0.0))])
                }
                // A teleport arc from the right hand, thrown ahead.
                "aim" => {
                    let f = feet(&play);
                    let p = Pose::new(
                        f.apply(Vec3::new(0.25, 1.2, -0.35)),
                        f.rotation * Quat::from_rotation_x(12f32.to_radians()),
                    );
                    c.sticks[RIGHT] = glam::Vec2::new(0.0, 1.0);
                    touch(&play, [rest[0], Some((p, 0.0))])
                }
                // A panel up, the right hand on its last line.
                _ if play.menu.is_some() => {
                    let form = play.menu.as_ref().expect("the panel");
                    let from =
                        play.head.position + play.head.rotation * Vec3::new(0.22, -0.42, -0.2);
                    let to = form.row_point(form.rows.len() - 1);
                    let p = Pose::new(
                        from,
                        Quat::from_rotation_arc(Vec3::NEG_Z, (to - from).normalize()),
                    );
                    touch(&play, [rest[0], Some((p, 0.0))])
                }
                _ => touch(&play, rest),
            };
            touched.buttons = 0;
            play.update(FRAME, &c, &touched, game_head);
            if std::env::var_os("SHOT_LOG").is_some() {
                for n in play.notices.drain(..) {
                    eprintln!("{t:.2}: {n}");
                }
                for e in &play.game.sim.events {
                    eprintln!("{t:.2}: {e:?}");
                }
            }
        }

        let eye_at = eye_at.unwrap_or_else(|| {
            play.rig
                .then(Pose::new(head.position, head.rotation * look))
        });
        let eye = Eye {
            pose: to_xr(eye_at),
            fov: Fov::symmetric(num("fov", 90.0).to_radians(), w as f32 / h as f32),
        };
        let ctx = Headless::new()?;
        // SAFETY: the context is current on this thread for the rest of it.
        let mut r = unsafe { Renderer::new(ctx.gl, 1)? };
        if o.contains_key("gl") {
            use glow::HasContext;
            // SAFETY: plain GL on the current context.
            let (driver, version) = unsafe {
                (
                    r.gl.get_parameter_string(glow::RENDERER),
                    r.gl.get_parameter_string(glow::VERSION),
                )
            };
            eprintln!("GL: {driver}; {version}");
            let mut multiview: Vec<&str> =
                r.gl.supported_extensions()
                    .iter()
                    .filter(|e| e.contains("multiview"))
                    .map(String::as_str)
                    .collect();
            multiview.sort_unstable();
            eprintln!("multiview: {}", multiview.join(" "));
        }
        let mut st = Stage::new(&mut r)?;
        let (items, blobs) = st.frame(&mut r, &play)?;
        let light = stage::light(&play);
        // SAFETY: plain GL on the current context.
        let (stats, mut px) = unsafe {
            let pic = Picture::new(&r.gl, w, h)?;
            pic.bind(&r.gl);
            let portal = st.portal(&[eye], w, h);
            let stats = r.draw_portal(
                &Frame {
                    eyes: &[eye],
                    items: &items,
                    light: &light,
                    fade: 0.0,
                    blink: play.blink(),
                    passthrough: false,
                    time: play.time,
                    blobs: &blobs,
                },
                portal.as_ref(),
            );
            (stats, pic.read(&r.gl)?)
        };
        for p in px.chunks_mut(4) {
            p[3] = 255;
        }
        save_png(std::path::Path::new(&out), w as u32, h as u32, &px)?;
        let g = &play.game;
        let at = play.head.position;
        println!(
            "{out}: {:?}, {scene}; head ({:.1}, {:.1}, {:.1}); in the program {}; \
             {} draw calls, {} triangles; holding ({:?}, {:?}); saying {:?}",
            g.beat(),
            at.x,
            at.y,
            at.z,
            play.in_program(),
            stats.draw_calls,
            stats.triangles,
            g.sim.holding(LEFT).map(|p| g.sim.prop_kind(p).name()),
            g.sim.holding(RIGHT).map(|p| g.sim.prop_kind(p).name()),
            g.saying().map(|s| s.line.id),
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
