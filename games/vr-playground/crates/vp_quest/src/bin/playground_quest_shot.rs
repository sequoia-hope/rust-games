//! The headset's frames on a Linux desktop, headless: pictures to look at
//! without a headset.
//!
//! `playground-quest-shot <out.png> [station=1..6] [scene=hands|aim|pull|lens|write|teleport|pistol|wrist|menu|subtitle|depot-gun]
//! [aim=<yaw>,<pitch>]
//! [secs=…] [look=<yaw>,<pitch>] [grip=0..1] [passthrough=1] [w=1280]
//! [stand=<x>,<z> face=<deg>] [bowstep=<objectives done>] [storm=0..1] [lit=<beacons>]
//! [gunstep=<objectives done>] [wave=1..3] [eye=<m>] [target=marker|<x>,<y>,<z>]
//! [gaze=1] [say=1] [hide=1] [rope=1] [h=960] [fov=90]`
//!
//! The head stands 1.6 m up (`eye=`) at the station's spot, looking `look=`
//! degrees right and up from the way it faces, or at `target=` (a point of
//! the world, or the game's objective marker); the game runs at 72 frames a
//! second with the scene's scripted controllers. With `gaze=1` the game's
//! head looks where the picture does, so the panels that follow the gaze
//! are where a player looking there has them; `say=1` has the area's
//! character say the next step as the frames begin, and `hide=1` presses
//! the button that hides the panel near the player. `gunstep=` and `wave=`
//! stage Relay Depot as `bowstep=` does Beacon Ridge. Where the picture is clear (a
//! hole onto the real room, or the room faded away round the orb) a grey
//! stand-in for the headset's cameras is painted, with `passthrough=1`; a
//! headset without passthrough is drawn otherwise.

#[cfg(target_os = "linux")]
mod shot {
    use std::collections::HashMap;

    use std::time::Instant;

    use glam::{Quat, Vec3};
    use glow::HasContext as _;
    use pk_xr::headless::{Headless, Picture, save_png};
    use pk_xr::touch::{RIGHT, Touch};
    use pk_xr::view::{Eye, Fov};
    use vp_quest::draw::Scene;
    use vp_quest::env_mesh;
    use vp_quest::play::{Controls, Play, head_pose, to_xr};
    use vp_quest::render::{Frame, Renderer};
    use vp_quest::scene;
    use vp_sim::area::{BOW_ORIGIN, BOW_STATION, GUN_STATION, PORTAL_STATION};
    use vp_sim::bow_area::{
        BEACON_POSITIONS, BRAZIER_FIRE_POS, START_BUTTON_AT as BOW_START_BTN, ZIPLINE_END_POST,
    };
    use vp_sim::gun_area::START_BUTTON_AT as GUN_START_BTN;
    use vp_sim::model::{self, Model};
    use vp_sim::room::{PropKind, STATIONS};
    use vp_sim::script::{FRAME, at, hand};
    use vp_sim::{HandInput, LEFT, Pose, Tuning, facing};

    /// Where `scene=ridge-zipline` shoots the line from: the cliff's edge,
    /// beside the line's post (from the watchtower's spot).
    const RIDGE_ZIP_STAND: Vec3 = Vec3::new(1.0, 0.0, -19.6);

    fn pair(s: Option<&String>, d: [f32; 2]) -> [f32; 2] {
        s.and_then(|s| {
            let (a, b) = s.split_once(',')?;
            Some([a.trim().parse().ok()?, b.trim().parse().ok()?])
        })
        .unwrap_or(d)
    }

    /// The controllers in the tracking space for hand poses (hand frame) in
    /// the world.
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
            .ok_or("usage: playground-quest-shot <out.png> [k=v…]")?;
        let o: HashMap<String, String> = args
            .filter_map(|a| a.split_once('=').map(|(k, v)| (k.into(), v.into())))
            .collect();
        let num = |k: &str, d: f32| o.get(k).and_then(|v| v.parse().ok()).unwrap_or(d);
        let (w, h) = (num("w", 1280.0) as i32, num("h", 960.0) as i32);
        let scene_name = o.get("scene").map_or("hands", |s| s.as_str());
        let default_station = match scene_name {
            "aim" | "pull" => 3,
            "lens" => 4,
            "write" => 6,
            "teleport" => 3,
            "pistol" => 8,
            "bow" => 10,
            "harpoon" => 11,
            "portals" => PORTAL_STATION + 1,
            "ridge-overview" | "ridge-panel" | "ridge-fire" | "ridge-smoke" | "ridge-zipline" => {
                BOW_STATION + 1
            }
            "depot-overview" | "depot-panel" | "depot-drones" | "depot-gun" => GUN_STATION + 1,
            "wrist" | "menu" | "subtitle" => BOW_STATION + 1,
            _ => 1,
        };
        let s = (num("station", default_station as f32) as usize).clamp(1, STATIONS.len()) - 1;
        let measure = num("measure", 0.0) != 0.0;

        let mut play = Play::new(Tuning::default());
        let head = head_pose(Vec3::new(0.0, num("eye", 1.6), 0.0), 0.0);
        play.go_to(s, head);
        let grip = num("grip", 0.0);
        let rest_l = hand(s, at(s, -0.22, 1.05, 0.38), 0.15, -0.2);
        let rest_r = hand(s, at(s, 0.22, 1.05, 0.38), -0.15, -0.2);
        // The gloves' target: the can on the 4 m shelf.
        let can = play
            .sim
            .props_of(2)
            .into_iter()
            .find(|&i| {
                let x = play.sim.prop_pose(i).position.x;
                play.sim.prop_kind(i) == PropKind::Can && x < -4.0 && x > -5.0
            })
            .expect("the 4 m shelf's can");
        let chest = at(2, 0.2, 1.25, 0.35);
        let aim = Quat::from_rotation_arc(
            Vec3::NEG_Z,
            (play.sim.prop_pose(can).position - chest).normalize(),
        );
        let pointing = Pose::new(chest, aim);
        let flicked = Pose::new(chest, aim * Quat::from_rotation_x(45f32.to_radians()));
        let lens = play
            .sim
            .props_of(3)
            .into_iter()
            .find(|&i| play.sim.prop_kind(i) == PropKind::Lens);

        let secs = num(
            "secs",
            match scene_name {
                "pull" => 0.85,
                "lens" => 2.5,
                "write" => 30.0,
                "pistol" => 30.0,
                "bow" => 30.0,
                "harpoon" => 30.0,
                "portals" => 0.4,
                "ridge-overview" | "ridge-panel" => 0.5,
                "ridge-fire" => 3.2,
                "ridge-smoke" => 4.4,
                "ridge-zipline" => 3.6,
                "depot-overview" | "depot-panel" => 0.5,
                "depot-drones" => 3.5,
                "depot-gun" => 3.62,
                _ => 0.5,
            },
        );
        // Teleport: stand facing the course, the right hand pointing `aim=`
        // (degrees right and up of ahead), its stick pushed forward.
        if scene_name == "teleport" {
            play.stand(
                vp_sim::room::COURSE - Vec3::Z * 1.9,
                std::f32::consts::PI,
                head,
            );
        }
        // Subtitle: Maren speaks while the player stands well away from her.
        if scene_name == "subtitle" {
            play.stand(
                vp_sim::area::MAREN_POS + Vec3::new(3.5, 0.0, 3.0),
                0.0,
                head,
            );
            play.sim.repeat_guide(vp_sim::minigame::MinigameId::Bow);
        }
        // `stand=x,z` (world, on the floor there) facing `face=` degrees,
        // and `bowstep=N` starts Beacon Ridge with N objectives done.
        if let Some([x, z]) = o.get("stand").map(|v| pair(Some(v), [0.0, 0.0])) {
            let face = num("face", 0.0).to_radians();
            let feet = play
                .sim
                .teleport_arc(Vec3::new(x, 8.0, z), Vec3::NEG_Y)
                .landing
                .map_or(Vec3::new(x, 0.0, z), |l| l.at);
            play.stand(feet, face, head);
        }
        if let Some(n) = o.get("bowstep") {
            play.sim.stage_bow_run(n.parse().unwrap_or(0));
        }
        // `storm=0..1` stages Beacon Ridge's storm that far in; `lit=N`
        // sets its first N beacons alight.
        if let Some(f) = o.get("storm") {
            play.sim.stage_bow_storm(f.parse().unwrap_or(0.0));
        }
        if let Some(n) = o.get("lit") {
            play.sim.stage_bow_lit(n.parse().unwrap_or(0));
        }
        // `gunstep=N` starts Relay Depot with N objectives done, `wave=N`
        // puts that wave of drones in the air.
        if let Some(n) = o.get("gunstep") {
            play.sim.stage_gun_run(n.parse().unwrap_or(0));
        }
        if let Some(n) = o.get("wave") {
            play.sim.stage_gun_wave(n.parse().unwrap_or(1));
        }
        // `rope=1`: a rope arrow from the head into Beacon Ridge's raised
        // drawbridge, so that the line and the belt's reel it runs to can
        // be looked at.
        if num("rope", 0.0) != 0.0 {
            let bridge = play
                .sim
                .props_of(BOW_STATION)
                .into_iter()
                .find(|&i| play.sim.prop_kind(i) == PropKind::Model(Model::Drawbridge))
                .expect("the ridge's drawbridge");
            let from = play.rig.then(head).apply(Vec3::new(0.0, -0.1, -0.5));
            let to = play.sim.prop_pose(bridge).position;
            assert!(
                play.sim.shoot(vp_sim::HitKind::RopeArrow, from, to - from),
                "a rope arrow to shoot"
            );
        }
        // `say=1`: the area's character says the next step now.
        if num("say", 0.0) != 0.0 {
            use vp_sim::area::{AreaId, area_of};
            use vp_sim::minigame::MinigameId;
            match area_of(play.rig.then(head).position) {
                AreaId::BeaconRidge => play.sim.repeat_guide(MinigameId::Bow),
                AreaId::RelayDepot => play.sim.repeat_guide(MinigameId::Gun),
                AreaId::Hub => {}
            }
        }
        let [aim_yaw, aim_pitch] = pair(o.get("aim"), [0.0, 15.0]);
        let teleport_hand = play.rig.then(Pose::new(
            Vec3::new(0.2, 1.2, -0.3),
            Quat::from_rotation_y(-aim_yaw.to_radians())
                * Quat::from_rotation_x(aim_pitch.to_radians()),
        ));
        let writing = match scene_name {
            "write" => Some(vp_sim::script::writing(&play.sim, rest_r)),
            "pistol" => Some(vp_sim::script::pistol(&play.sim, rest_r)),
            "harpoon" => Some(vp_sim::script::harpoon(&play.sim, rest_r)),
            _ => None,
        };
        let archery =
            (scene_name == "bow").then(|| vp_sim::script::bow(&play.sim, [rest_l, rest_r]));
        let scripted_both: Option<Vec<[(Pose, f32); 2]>> = match scene_name {
            "ridge-fire" | "ridge-smoke" | "ridge-zipline" => {
                use vp_sim::script::{hand as h_pose, keyframes};
                let b = play
                    .sim
                    .props_of(BOW_STATION)
                    .into_iter()
                    .find(|&i| play.sim.prop_kind(i) == PropKind::Model(Model::Bow))
                    .expect("ridge bow");
                let c = play.sim.prop_pose(b).position;
                let r = h_pose(BOW_STATION, Vec3::ZERO, 0.0, 0.0).rotation;
                let over = |up: f32| Pose::new(c + Vec3::Y * up - r * vp_sim::GRAB_POINT, r);
                let world_head = if scene_name == "ridge-zipline" {
                    Pose::new(BOW_ORIGIN + RIDGE_ZIP_STAND + Vec3::Y * 1.6, facing(0.0))
                } else {
                    play.rig.then(head)
                };
                let arrow_grip = Model::Arrow.grip(RIGHT).unwrap().inverse();
                let shoulder = Pose::new(
                    world_head.apply(Vec3::new(0.15, -0.1, 0.15)) - r * vp_sim::GRAB_POINT,
                    r,
                );
                let (held, right_post) = if matches!(scene_name, "ridge-fire" | "ridge-smoke") {
                    let aim_from = world_head.apply(Vec3::new(0.14, -0.18, -0.58));
                    let aim_dir = (BEACON_POSITIONS[0] - aim_from).normalize();
                    let held = Pose::new(
                        aim_from,
                        facing(aim_dir.x.atan2(-aim_dir.z))
                            * Quat::from_rotation_x(aim_dir.y.asin() + 0.08),
                    );
                    let tip_dir = r * Quat::from_rotation_x(-0.15);
                    let brazier_hold = Pose::new(
                        BRAZIER_FIRE_POS - tip_dir * Vec3::NEG_Z * (model::ARROW_HALF - 0.02),
                        tip_dir,
                    )
                    .then(arrow_grip);
                    let nock = |d: f32| held.then(model::nocked(d)).then(arrow_grip);
                    let mut rp = vec![
                        (shoulder, 0.0, 20),
                        (shoulder, 1.0, 10),
                        (brazier_hold, 1.0, 18),
                        (brazier_hold, 1.0, 48),
                        (nock(0.10), 1.0, 16),
                        (nock(0.32), 1.0, 28),
                    ];
                    if scene_name == "ridge-smoke" {
                        rp.push((nock(0.42), 1.0, 12));
                        rp.push((nock(0.42), 0.0, 4));
                        rp.push((nock(0.42), 0.0, 84));
                    }
                    (held, rp)
                } else {
                    let target = ZIPLINE_END_POST + Vec3::Y * 0.15;
                    let from = world_head.apply(Vec3::new(-0.15, -0.12, -0.55));
                    let d = (target - from).normalize();
                    let held = Pose::new(
                        from,
                        facing(d.x.atan2(-d.z)) * Quat::from_rotation_x(d.y.asin() + 0.03),
                    );
                    let nock = |dist: f32| held.then(model::nocked(dist)).then(arrow_grip);
                    let rp = vec![
                        (shoulder, 0.0, 18),
                        (shoulder, 1.0, 10),
                        (nock(0.15), 1.0, 20),
                        (nock(0.0), 1.0, 15),
                        (nock(0.55), 1.0, 25),
                        (nock(0.55), 0.0, 2),
                        (nock(0.55), 0.0, 78),
                    ];
                    (held, rp)
                };
                let bow_hand = held.then(Model::Bow.grip(LEFT).unwrap().inverse());
                if scene_name == "ridge-zipline" {
                    let delta = RIDGE_ZIP_STAND;
                    let mut left_kf = keyframes(
                        (rest_l, 0.0),
                        &[
                            (rest_l, 0.0, 32),
                            (over(0.14), 0.0, 20),
                            (over(0.03), 0.0, 15),
                            (over(0.03), 1.0, 10),
                            (over(0.25), 1.0, 15),
                        ],
                    );
                    let shifted_l = Pose::new(over(0.25).position + delta, over(0.25).rotation);
                    left_kf.extend(keyframes(
                        (shifted_l, 1.0),
                        &[(bow_hand, 1.0, 25), (bow_hand, 1.0, 145)],
                    ));
                    let mut right_kf = keyframes(
                        (rest_r, 0.0),
                        &[
                            (
                                Pose::new(
                                    BOW_START_BTN + Vec3::Y * 0.12 - r * vp_sim::GRAB_POINT,
                                    r,
                                ),
                                0.0,
                                15,
                            ),
                            (
                                Pose::new(BOW_START_BTN - r * vp_sim::GRAB_POINT, r),
                                0.0,
                                15,
                            ),
                            (rest_r, 0.0, 62),
                        ],
                    );
                    let shifted_r = Pose::new(rest_r.position + delta, rest_r.rotation);
                    right_kf.extend(keyframes((shifted_r, 0.0), &right_post));
                    Some(
                        left_kf
                            .into_iter()
                            .zip(right_kf)
                            .map(|(l, r)| [l, r])
                            .collect(),
                    )
                } else {
                    let hold_tail = if scene_name == "ridge-smoke" {
                        220
                    } else {
                        115
                    };
                    let left_kf = keyframes(
                        (rest_l, 0.0),
                        &[
                            (rest_l, 0.0, 32),
                            (over(0.14), 0.0, 20),
                            (over(0.03), 0.0, 15),
                            (over(0.03), 1.0, 10),
                            (over(0.25), 1.0, 15),
                            (bow_hand, 1.0, 25),
                            (bow_hand, 1.0, hold_tail),
                        ],
                    );
                    let mut r_keys = vec![
                        (
                            Pose::new(BOW_START_BTN + Vec3::Y * 0.12 - r * vp_sim::GRAB_POINT, r),
                            0.0,
                            15,
                        ),
                        (
                            Pose::new(BOW_START_BTN - r * vp_sim::GRAB_POINT, r),
                            0.0,
                            15,
                        ),
                        (rest_r, 0.0, 62),
                    ];
                    r_keys.extend(right_post);
                    let right_kf = keyframes((rest_r, 0.0), &r_keys);
                    Some(
                        left_kf
                            .into_iter()
                            .zip(right_kf)
                            .map(|(l, r)| [l, r])
                            .collect(),
                    )
                }
            }
            "depot-drones" => {
                use vp_sim::script::{hand as h_pose, keyframes};
                let g_prop = play
                    .sim
                    .props_of(GUN_STATION)
                    .into_iter()
                    .find(|&i| play.sim.prop_kind(i) == PropKind::Model(Model::Pistol))
                    .expect("depot pistol");
                let c = play.sim.prop_pose(g_prop).position;
                let r = h_pose(GUN_STATION, Vec3::ZERO, 0.0, 0.0).rotation;
                let over = |up: f32| Pose::new(c + Vec3::Y * up - r * vp_sim::GRAB_POINT, r);
                let world_head = play.rig.then(head);
                let aim_gun =
                    Pose::new(world_head.apply(Vec3::new(0.22, -0.18, -0.45)), facing(0.1))
                        .then(Model::Pistol.grip(RIGHT).unwrap().inverse());
                let shield_pose = Pose::new(
                    world_head.apply(Vec3::new(-0.22, -0.18, -0.40)),
                    facing(0.0) * Quat::from_rotation_x(0.4),
                );
                let left_kf = keyframes(
                    (rest_l, 0.0),
                    &[
                        (rest_l, 0.0, 100),
                        (shield_pose, 0.0, 30),
                        (shield_pose, 0.0, 122),
                    ],
                );
                let right_kf = keyframes(
                    (rest_r, 0.0),
                    &[
                        (
                            Pose::new(GUN_START_BTN + Vec3::Y * 0.12 - r * vp_sim::GRAB_POINT, r),
                            0.0,
                            15,
                        ),
                        (
                            Pose::new(GUN_START_BTN - r * vp_sim::GRAB_POINT, r),
                            0.0,
                            15,
                        ),
                        (over(0.14), 0.0, 25),
                        (over(0.03), 0.0, 15),
                        (over(0.03), 1.0, 10),
                        (over(0.25), 1.0, 20),
                        (aim_gun, 1.0, 25),
                        (aim_gun, 1.0, 127),
                    ],
                );
                Some(
                    left_kf
                        .into_iter()
                        .zip(right_kf)
                        .map(|(l, r)| [l, r])
                        .collect(),
                )
            }
            // The pistol taken, a magazine from over the shoulder pushed up
            // into its grip, the slide racked, held up to the eyes turned to
            // show its rounds bar, and one shot fired at the depot.
            "depot-gun" => {
                use vp_sim::script::{hand as h_pose, keyframes};
                let g_prop = play
                    .sim
                    .props_of(GUN_STATION)
                    .into_iter()
                    .find(|&i| play.sim.prop_kind(i) == PropKind::Model(Model::Pistol))
                    .expect("depot pistol");
                let c = play.sim.prop_pose(g_prop).position;
                let r = h_pose(GUN_STATION, Vec3::ZERO, 0.0, 0.0).rotation;
                let over = |up: f32| Pose::new(c + Vec3::Y * up - r * vp_sim::GRAB_POINT, r);
                let world_head = play.rig.then(head);
                let gun = Pose::new(
                    world_head.apply(Vec3::new(0.06, -0.16, -0.36)),
                    facing(0.35) * Quat::from_rotation_z(-0.5),
                );
                let right_at = gun.then(Model::Pistol.grip(RIGHT).unwrap().inverse());
                let mag_grip = Model::Magazine.grip(LEFT).unwrap().inverse();
                let (_, way) = model::magazine_well();
                let seat = gun.then(model::magazine_seat());
                let below = |d: f32| {
                    Pose::new(seat.position - gun.rotation * way * d, seat.rotation).then(mag_grip)
                };
                let shoulder = Pose::new(
                    world_head.apply(Vec3::new(-0.15, -0.1, 0.15)) - r * vp_sim::GRAB_POINT,
                    r,
                );
                let rack = |back: f32| {
                    Pose::new(
                        gun.apply(model::SLIDE_REAR + Vec3::new(0.0, 0.05, 0.0))
                            + gun.rotation * Vec3::Z * back
                            - r * vp_sim::GRAB_POINT,
                        r,
                    )
                };
                let left_kf = keyframes(
                    (rest_l, 0.0),
                    &[
                        (rest_l, 0.0, 60),
                        (shoulder, 0.0, 30),
                        (shoulder, 1.0, 10),
                        (below(0.14), 1.0, 30),
                        (below(0.02), 1.0, 20),
                        (below(0.02), 0.0, 10),
                        (rack(0.0), 0.0, 25),
                        (rack(0.0), 1.0, 8),
                        (rack(0.035), 1.0, 12),
                        (rack(0.035), 0.0, 6),
                        (rest_l, 0.0, 25),
                        (rest_l, 0.0, 60),
                    ],
                );
                let right_kf = keyframes(
                    (rest_r, 0.0),
                    &[
                        (over(0.14), 0.0, 25),
                        (over(0.03), 0.0, 15),
                        (over(0.03), 1.0, 10),
                        (over(0.25), 1.0, 20),
                        (right_at, 1.0, 25),
                        (right_at, 1.0, 201),
                    ],
                );
                Some(
                    left_kf
                        .into_iter()
                        .zip(right_kf)
                        .map(|(l, r)| [l, r])
                        .collect(),
                )
            }
            _ => None,
        };
        let frames = match (&writing, &archery, &scripted_both) {
            (Some(w), _, _) => w.len().min((secs / FRAME).round() as usize),
            (_, Some(b), _) => b.len().min((secs / FRAME).round() as usize),
            (_, _, Some(sb)) => sb.len().min((secs / FRAME).round() as usize),
            _ => (secs / FRAME).round().max(1.0) as usize,
        };
        let [yaw, pitch] = pair(
            o.get("look"),
            match scene_name {
                "lens" => [0.0, 0.0],
                "write" => [0.0, -10.0],
                "portals" => [0.0, 4.0],
                "ridge-overview" => [-4.0, -6.0],
                "ridge-panel" => [-24.0, 4.0],
                "ridge-fire" => [-14.0, -8.0],
                "ridge-smoke" => [-32.0, 8.0],
                "ridge-zipline" => [0.0, 2.0],
                "depot-overview" => [4.0, -6.0],
                "depot-panel" => [24.0, 4.0],
                "depot-drones" => [0.0, -3.0],
                "depot-gun" => [6.0, -14.0],
                "wrist" => [0.0, -40.0],
                "menu" => [0.0, -18.0],
                "subtitle" => [0.0, -8.0],
                _ => [0.0, -20.0],
            },
        );
        let mut look =
            Quat::from_rotation_y(-yaw.to_radians()) * Quat::from_rotation_x(pitch.to_radians());
        // `target=`: the picture looks at a point of the world, or at the
        // game's objective marker, from wherever the frames have put the
        // head.
        let target = o.get("target").cloned();
        let look_at = |play: &Play| -> Option<Quat> {
            let at = match target.as_deref()? {
                "marker" => play.sim.objective_marker()?,
                v => {
                    let mut p = v.split(',').filter_map(|x| x.trim().parse::<f32>().ok());
                    Vec3::new(p.next()?, p.next()?, p.next()?)
                }
            };
            let eye = play.rig.then(head);
            let d = eye.rotation.inverse() * (at - eye.position).normalize_or(Vec3::NEG_Z);
            Some(
                Quat::from_rotation_y(-d.x.atan2(-d.z))
                    * Quat::from_rotation_x(d.y.clamp(-1.0, 1.0).asin()),
            )
        };
        // The wrist guide shows only where the head looks, so that scene's
        // head looks where the camera does; `gaze=1` does it for any scene.
        let gaze = scene_name == "wrist" || num("gaze", 0.0) != 0.0;
        let hide = num("hide", 0.0) != 0.0;
        for k in 0..frames {
            if let Some(q) = look_at(&play) {
                look = q;
            }
            let sim_head = if gaze {
                Pose::new(head.position, head.rotation * look)
            } else {
                head
            };
            if scene_name == "ridge-zipline" && k == 92 {
                play.stand(BOW_ORIGIN + RIDGE_ZIP_STAND, 0.0, head);
            }
            let mut trig = [0.0f32; 2];
            let mut btn_face = [false; 2];
            let hands = match scene_name {
                "aim" => [Some((rest_l, 0.0)), Some((pointing, 0.0))],
                "pull" => {
                    let p = match k {
                        0..26 => pointing,
                        26..30 => pointing.lerp(flicked, (k - 25) as f32 / 4.0),
                        _ => flicked,
                    };
                    [
                        Some((rest_l, 0.0)),
                        Some((p, if k < 20 { 0.0 } else { 1.0 })),
                    ]
                }
                "lens" => {
                    let l = lens.ok_or("no lens")?;
                    let lp = play.sim.prop_pose(l);
                    let grab_at = lp.apply(Vec3::new(0.0, 0.04, -0.15));
                    let reach = Pose::new(grab_at - lp.rotation * vp_sim::GRAB_POINT, lp.rotation);
                    let up = hand(s, at(s, 0.36, 1.45, 0.4), 0.3, 75f32.to_radians());
                    let held = 72.min(frames / 2);
                    let (p, g) = match k {
                        k if k < 30 => (reach, 0.0),
                        k if k < 40 => (reach, 1.0),
                        k if k < 40 + held => (reach.lerp(up, (k - 40) as f32 / held as f32), 1.0),
                        _ => (up, 1.0),
                    };
                    [Some((rest_l, 0.0)), Some((p, g))]
                }
                "write" | "pistol" | "harpoon" => {
                    [Some((rest_l, 0.0)), writing.as_ref().map(|w| w[k])]
                }
                "teleport" => [None, Some((teleport_hand, 0.0))],
                // The back of the left wrist turned up toward the eyes, as
                // when looking at a watch (the head looks down, as `look=` says).
                "wrist" => [
                    Some((
                        Pose::new(
                            at(s, -0.05, 1.25, 0.32),
                            vp_sim::facing(STATIONS[s].yaw)
                                * Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2),
                        ),
                        0.0,
                    )),
                    None,
                ],
                // The menu open, the right hand pointing at its third item.
                "menu" => {
                    let from =
                        play.head.position + play.head.rotation * Vec3::new(0.22, -0.42, -0.2);
                    let to = play
                        .menu
                        .as_ref()
                        .map_or(from + Vec3::NEG_Z, |m| m.item_point(2));
                    let p = Pose::new(
                        from,
                        Quat::from_rotation_arc(Vec3::NEG_Z, (to - from).normalize()),
                    );
                    [Some((rest_l, 0.0)), Some((p, 0.0))]
                }
                "bow" => archery.as_ref().map_or([None, None], |b| b[k].map(Some)),
                "ridge-fire" | "ridge-smoke" => scripted_both
                    .as_ref()
                    .map_or([None, None], |sb| sb[k].map(Some)),
                "ridge-zipline" => {
                    btn_face[LEFT] = (105..130).contains(&k);
                    scripted_both
                        .as_ref()
                        .map_or([None, None], |sb| sb[k].map(Some))
                }
                "depot-gun" => {
                    trig[RIGHT] = if (245..250).contains(&k) { 1.0 } else { 0.0 };
                    scripted_both
                        .as_ref()
                        .map_or([None, None], |sb| sb[k].map(Some))
                }
                "depot-drones" => {
                    if k > 130 {
                        trig[RIGHT] = if k % 30 < 10 { 1.0 } else { 0.0 };
                    }
                    scripted_both
                        .as_ref()
                        .map_or([None, None], |sb| sb[k].map(Some))
                }
                _ => [Some((rest_l, grip)), Some((rest_r, grip))],
            };
            let mut t = touch(&play, hands);
            for h in [LEFT, RIGHT] {
                t.hands[h].trigger = trig[h];
                if btn_face[h] {
                    t.buttons |= if h == LEFT {
                        pk_xr::touch::button::X
                    } else {
                        pk_xr::touch::button::A
                    };
                }
            }
            // `hide=1`: B is pressed once, two frames from the end.
            if hide && k + 2 == frames.max(2) {
                t.buttons |= pk_xr::touch::button::B;
            }
            let mut c = Controls {
                menu: scene_name == "menu" && k == 0,
                ..Controls::default()
            };
            if scene_name == "teleport" {
                c.sticks[RIGHT] = glam::Vec2::new(0.0, 1.0);
            }
            play.update(FRAME, &c, &t, sim_head);
            if std::env::var_os("SHOT_LOG").is_some() {
                for n in play.notices.drain(..) {
                    eprintln!("{k}: {n}");
                }
            }
        }
        let _ = (LEFT, RIGHT);

        let eye = Eye {
            pose: to_xr(play.rig).then(pk_xr::view::Pose::new(head.position, head.rotation * look)),
            fov: Fov::symmetric(num("fov", 90.0).to_radians(), w as f32 / h as f32),
        };
        let passthrough = num("passthrough", 1.0) != 0.0;

        let ctx = Headless::new()?;
        // SAFETY: the context is current on this thread for the rest of it.
        let mut r = unsafe { Renderer::new(ctx.gl, 1)? };
        let mut sc = Scene::new(&mut r)?;
        sc.ink(&mut r, play.sim.strokes(), play.sim.ink_rev())?;
        sc.panels(&mut r, &play)?;
        let (parts, blobs) = scene::parts(
            &play.sim.prop_views(),
            &play.sim.hand_views(),
            &play.sim.button_views(),
            play.head.position,
            play.time,
        );
        let mut parts = parts;
        if let Some(aim) = &play.aim {
            match aim.arc.landing {
                Some(l) => println!("teleport: lands at {:.2?}, {:?}", l.at, l.refusal),
                None => println!("teleport: the arc comes down nowhere"),
            }
            parts.extend(scene::teleport_parts(aim));
        }
        parts.extend(scene::harpoon_parts(&play.sim));
        parts.extend(scene::minigame_parts(&play.sim, play.time));
        parts.extend(scene::hud_parts(&play));
        if let Some(smoke) = sc.smoke(&mut r, &play.sim, eye.pose.position, play.time)? {
            parts.push(smoke);
        }
        let items = sc.items(&parts);
        let light = env_mesh::light_for_sim(&play.sim);
        // SAFETY: plain GL on the current context.
        let (render_stats, mut px) = unsafe {
            let pic = Picture::new(&r.gl, w, h)?;
            pic.bind(&r.gl);
            let stats = r.draw(&Frame {
                eyes: &[eye],
                items: &items,
                light: &light,
                fade: play.fade(),
                blink: play.blink(),
                passthrough,
                time: play.time,
                blobs: &blobs,
            });
            (stats, pic.read(&r.gl)?)
        };
        let held_summary = (
            play.sim.holding(LEFT).map(|p| play.sim.prop_kind(p).name()),
            play.sim
                .holding(RIGHT)
                .map(|p| play.sim.prop_kind(p).name()),
        );
        let stats_line = play.sim.stats.line();
        if measure {
            let bench_t = touch(&play, [Some((rest_l, 0.0)), Some((rest_r, 0.0))]);
            let t_start = Instant::now();
            for _ in 0..600 {
                play.update(FRAME, &Controls::default(), &bench_t, head);
            }
            let step_ms = t_start.elapsed().as_secs_f64() * 1000.0 / 600.0;
            println!(
                "measure: scene={scene_name} draw_calls={} triangles={} sim_step_ms={step_ms:.4}",
                render_stats.draw_calls, render_stats.triangles
            );
        }
        // The real room's stand-in under the clear parts (premultiplied
        // over): grey, with a diagonal weave so it reads as "the cameras".
        let mut clear = 0usize;
        for (i, p) in px.chunks_mut(4).enumerate() {
            let a = p[3] as f32 / 255.0;
            if a < 0.999 {
                clear += 1;
                let (x, y) = ((i as i32 % w) as f32, (i as i32 / w) as f32);
                let stripe = if ((x + y) / 24.0).floor() as i32 % 2 == 0 {
                    120.0
                } else {
                    104.0
                };
                for (c, cam) in p[..3].iter_mut().zip([stripe, stripe + 4.0, stripe + 10.0]) {
                    *c = (*c as f32 + cam * (1.0 - a)).min(255.0) as u8;
                }
                p[3] = 255;
            }
        }
        save_png(std::path::Path::new(&out), w as u32, h as u32, &px)?;
        let two = if r.gl.supported_extensions().contains("GL_OVR_multiview2") {
            // SAFETY: as above.
            match unsafe { Renderer::new(r.gl, 2) } {
                Ok(_) => "the two-eye programs compile",
                Err(e) => return Err(format!("the two-eye programs: {e}")),
            }
        } else {
            "no GL_OVR_multiview2 here to check the two-eye programs"
        };
        println!(
            "{out}: station {} ({}), {scene_name}, {:.0}% clear (passthrough), fade {:.2}; holding {held_summary:?}; {stats_line}; {two}",
            s + 1,
            STATIONS[s].name,
            100.0 * clear as f32 / (w * h) as f32,
            play.fade(),
        );
        for n in &play.notices {
            if n.starts_with("stroke") {
                println!("  {n}");
            }
        }
        Ok(())
    }
}

#[cfg(target_os = "linux")]
fn main() -> Result<(), String> {
    shot::main()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
