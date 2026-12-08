//! Phase 3 Task M2: Relay Depot pistol & unmanned-drone story minigame tests,
//! R1 non-violence verification for Tinker-7, and F3 floor/distance checks.

use std::f32::consts::{FRAC_PI_2, TAU};

use vp_sim::area::{AreaId, BOW_ORIGIN, GUN_ORIGIN, GUN_START_SPOT, GUN_STATION, TINKER7_POS};
use vp_sim::gun_area::{
    COOLANT_VALVE_AT, COVER_PAD_CENTER, DISTANT_SHELF_TOP, LEVER_ON_THRESHOLD, POWER_LEVER_AT,
    RESET_BUTTON_AT, START_BUTTON_AT, VALVE_OPEN_THRESHOLD, WORKBENCH_CENTER,
};
use vp_sim::minigame::{CharacterId, MinigameId, MinigameState};
use vp_sim::model::{self, Model};
use vp_sim::room::{
    self, BUTTON_BASE, GUN_BUTTON_RESET, GUN_BUTTON_START, PropKind, PropSpawn, STATIONS,
};
use vp_sim::script::{FRAME, hand, input};
use vp_sim::teleport::Refusal;
use vp_sim::{Event, LEFT, MAX_DEBRIS, Pose, Quat, RIGHT, Sim, Tuning, Vec3, facing};

/// Scripted VR player with movable standing spot so we can test teleporting
/// across the workshop, courtyard, and raised cover pad.
struct Player {
    spot: Vec3,
    yaw: f32,
    pose: [Pose; 2],
    grip: [f32; 2],
    trigger: [f32; 2],
    button: [bool; 2],
    events: Vec<Event>,
}

impl Player {
    fn at(spot: Vec3, yaw: f32) -> Self {
        let r = facing(yaw);
        let lp = spot + r * Vec3::new(-0.25, 1.0, -0.15);
        let rp = spot + r * Vec3::new(0.25, 1.0, -0.15);
        Self {
            spot,
            yaw,
            pose: [Pose::new(lp, r), Pose::new(rp, r)],
            grip: [0.0; 2],
            trigger: [0.0; 2],
            button: [false; 2],
            events: Vec::new(),
        }
    }

    fn head(&self) -> Pose {
        Pose::new(self.spot + Vec3::Y * 1.6, facing(self.yaw))
    }

    fn hand_rot(&self) -> Quat {
        facing(self.yaw)
    }

    fn over_shoulder(&self, h: usize, r: Quat) -> Pose {
        let side = if h == RIGHT { 0.15 } else { -0.15 };
        let p = self.head().apply(Vec3::new(side, -0.1, 0.15));
        Pose::new(p - r * vp_sim::GRAB_POINT, r)
    }

    fn run(&mut self, s: &mut Sim, secs: f32) {
        let frames = (secs / FRAME).round().max(1.0) as usize;
        for _ in 0..frames {
            let mut i = input(
                self.head(),
                Some((self.pose[LEFT], self.grip[LEFT])),
                Some((self.pose[RIGHT], self.grip[RIGHT])),
            );
            for h in [LEFT, RIGHT] {
                i.hands[h].trigger = self.trigger[h];
                i.hands[h].button = self.button[h];
            }
            s.advance(FRAME, &i);
            self.events.extend(s.events.iter().copied());
        }
    }

    fn glide(&mut self, s: &mut Sim, h: usize, to: Pose, secs: f32) {
        let from = self.pose[h];
        let frames = (secs / FRAME).round().max(1.0) as usize;
        for k in 1..=frames {
            self.pose[h] = from.lerp(to, k as f32 / frames as f32);
            self.run(s, FRAME);
        }
    }

    fn shift_to(&mut self, s: &mut Sim, new_spot: Vec3) {
        let delta = new_spot - self.spot;
        s.shift(Pose::at(delta));
        self.spot = new_spot;
        for h in [LEFT, RIGHT] {
            self.pose[h].position += delta;
        }
        self.run(s, 0.05);
    }

    fn take(&mut self, s: &mut Sim, h: usize, p: usize) {
        let c = s.prop_pose(p).position;
        let r = self.hand_rot();
        let over = |up: f32| Pose::new(c + Vec3::Y * up - r * vp_sim::GRAB_POINT, r);
        self.glide(s, h, over(0.14), 0.3);
        self.glide(s, h, over(0.03), 0.25);
        self.grip[h] = 1.0;
        self.run(s, 0.15);
        assert_eq!(s.holding(h), Some(p), "took the {}", s.prop_kind(p).name());
        self.glide(s, h, over(0.24), 0.25);
    }

    fn drop_sticky(&mut self, s: &mut Sim, h: usize) {
        if s.holding(h).is_none() {
            return;
        }
        self.grip[h] = 0.0;
        self.run(s, 0.06);
        self.grip[h] = 1.0;
        self.run(s, 0.06);
        self.grip[h] = 0.0;
        self.run(s, 0.12);
        assert_eq!(s.holding(h), None, "dropped sticky prop");
    }

    fn pull_trigger(&mut self, s: &mut Sim, h: usize) {
        self.trigger[h] = 1.0;
        self.run(s, 0.05);
        self.trigger[h] = 0.0;
        self.run(s, 0.08);
    }

    fn press_face_button(&mut self, s: &mut Sim, h: usize) {
        self.button[h] = true;
        self.run(s, 0.05);
        self.button[h] = false;
        self.run(s, 0.05);
    }

    fn push_world_button(&mut self, s: &mut Sim, h: usize, at: Vec3) {
        let r = self.hand_rot();
        let palm_at = |p: Vec3| Pose::new(p - r * vp_sim::GRAB_POINT, r);
        self.grip[h] = 0.0;
        self.glide(s, h, palm_at(at + Vec3::Y * 0.14), 0.25);
        self.glide(s, h, palm_at(at + Vec3::Y * 0.0), 0.35);
        self.run(s, 0.06);
        self.glide(s, h, palm_at(at + Vec3::Y * 0.14), 0.25);
    }

    fn count(&self, f: impl Fn(&Event) -> bool) -> usize {
        self.events.iter().filter(|e| f(e)).count()
    }
}

/// Right-hand pose that places a held pistol's muzzle at `muzzle_at`, pointing
/// directly at `target`, held upright (palm facing in).
fn aim_muzzle_at(muzzle_at: Vec3, target: Vec3) -> Pose {
    let d = (target - muzzle_at).normalize();
    let r = facing(d.x.atan2(-d.z))
        * Quat::from_rotation_x(d.y.asin())
        * Quat::from_rotation_z(-FRAC_PI_2);
    let grip = Model::Pistol.grip(RIGHT).unwrap();
    let muzzle_in_hand = grip.apply(model::MUZZLE);
    Pose::new(muzzle_at - r * muzzle_in_hand, r)
}

/// Holds pistol out level in front of the player at `spot`.
fn aim_pistol_level(player: &mut Player, s: &mut Sim) {
    let r = player.hand_rot() * Quat::from_rotation_z(-FRAC_PI_2);
    let to = Pose::new(player.spot + Vec3::new(0.15, 1.30, -0.45), r);
    player.glide(s, RIGHT, to, 0.35);
}

/// Left hand seats the magazine it holds into the pistol's well.
fn insert_mag(player: &mut Player, s: &mut Sim, gun: usize) {
    let mag = s.holding(LEFT).expect("magazine in left hand");
    let rel = s.hand_pose(LEFT).inverse().then(s.prop_pose(mag));
    let (_, way) = model::magazine_well();
    let gp = s.prop_pose(gun);
    let seat = gp.then(model::magazine_seat());
    let below = |d: f32| {
        let m = Pose::new(seat.position - gp.rotation * way * d, seat.rotation);
        m.then(rel.inverse())
    };
    player.glide(s, LEFT, below(0.20), 0.3);
    player.glide(s, LEFT, below(0.105), 0.25);
}

/// Left hand grabs the slide's rear and pulls it back to chamber a round.
fn rack_slide(player: &mut Player, s: &mut Sim, gun: usize) {
    let r = player.hand_rot();
    // Move clear to the left and above the pistol first so the left hand
    // never bumps the pistol grip on the way up from seating a magazine.
    let gp0 = s.prop_pose(gun);
    let clear = gp0.apply(model::SLIDE_REAR) + Vec3::new(-0.14, 0.12, 0.04);
    player.glide(s, LEFT, Pose::new(clear - r * vp_sim::GRAB_POINT, r), 0.2);
    player.run(s, 0.08);
    let gp = s.prop_pose(gun);
    let rear = gp.apply(model::SLIDE_REAR) + Vec3::Y * 0.045;
    let at = |back: f32| {
        let p = rear + gp.rotation * Vec3::Z * back;
        Pose::new(p - r * vp_sim::GRAB_POINT, r)
    };
    player.glide(s, LEFT, at(0.0), 0.2);
    player.grip[LEFT] = 1.0;
    player.run(s, 0.05);
    player.glide(s, LEFT, at(0.09), 0.2);
    player.grip[LEFT] = 0.0;
    player.run(s, 0.08);
    player.glide(s, LEFT, at(0.18), 0.15);
}

/// Ensures pistol `gun` has a round chambered, reloading from the backpack if needed.
fn ensure_loaded(player: &mut Player, s: &mut Sim, gun: usize) {
    if s.chambered(gun) {
        return;
    }
    if s.magazine_in(gun).is_some() {
        player.press_face_button(s, RIGHT);
    }
    aim_pistol_level(player, s);
    let r = player.hand_rot();
    player.glide(s, LEFT, player.over_shoulder(LEFT, r), 0.25);
    player.grip[LEFT] = 1.0;
    player.run(s, 0.08);
    assert!(
        s.holding(LEFT).is_some(),
        "expected fresh magazine from backpack (backpack={})",
        s.backpack()
    );
    insert_mag(player, s, gun);
    player.grip[LEFT] = 0.0;
    player.run(s, 0.08);
    if !s.chambered(gun) {
        rack_slide(player, s, gun);
    }
    assert!(s.chambered(gun), "reloaded pistol must be chambered");
}

/// Smoothly aims and shoots at a live target position (moving or stationary).
fn track_and_shoot(
    player: &mut Player,
    s: &mut Sim,
    gun: usize,
    target_fn: impl Fn(&Sim) -> Vec3,
    track_secs: f32,
) {
    ensure_loaded(player, s, gun);
    let muzzle_at = player.spot + Vec3::new(0.12, 1.38, -0.45);
    let frames = (track_secs / FRAME).round().max(1.0) as usize;
    let start = player.pose[RIGHT];
    for k in 1..=frames {
        let goal = aim_muzzle_at(muzzle_at, target_fn(s));
        let t = (k as f32 / frames as f32).min(1.0);
        player.pose[RIGHT] = start.lerp(goal, t);
        player.run(s, FRAME);
    }
    for _ in 0..8 {
        player.pose[RIGHT] = aim_muzzle_at(muzzle_at, target_fn(s));
        player.run(s, FRAME);
    }
    player.trigger[RIGHT] = 1.0;
    for _ in 0..3 {
        player.pose[RIGHT] = aim_muzzle_at(muzzle_at, target_fn(s));
        player.run(s, FRAME);
    }
    player.trigger[RIGHT] = 0.0;
    player.run(s, 0.08);
}

/// Measures angular wander of the pistol barrel while shaking the right hand.
fn measure_wander(player: &mut Player, s: &mut Sim, gun: usize, at: Pose) -> f32 {
    let mut seed = 12345u32;
    let mut noise = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5
    };
    let mut dirs = Vec::new();
    for _ in 0..90 {
        let shake = Quat::from_rotation_y(0.05 * noise()) * Quat::from_rotation_x(0.05 * noise());
        player.pose[RIGHT] = Pose::new(at.position, shake * at.rotation);
        player.run(s, FRAME);
        dirs.push(s.prop_pose(gun).rotation * Vec3::NEG_Z);
    }
    let mean = dirs.iter().copied().sum::<Vec3>().normalize();
    (dirs
        .iter()
        .map(|d| d.angle_between(mean).powi(2))
        .sum::<f32>()
        / dirs.len() as f32)
        .sqrt()
}

/// Turns `pose` by `turn` about `anchor`.
fn rotate_about(pose: Pose, anchor: Vec3, turn: Quat) -> Pose {
    Pose::new(
        anchor + turn * (pose.position - anchor),
        turn * pose.rotation,
    )
}

/// Opens a hinged `Model::LockerDoor` by grabbing its handle with hand `h`.
fn open_locker_door_by_hand(player: &mut Player, s: &mut Sim, h: usize, door: usize) {
    let door_pose = s.prop_pose(door);
    let handle_local = Vec3::new(0.20, 0.0, 0.05);
    let r = hand(GUN_STATION, Vec3::ZERO, -FRAC_PI_2, 0.0).rotation;
    let point = door_pose.apply(handle_local + Vec3::Z * 0.035) + Vec3::Y * 0.035;
    let grab_pose = Pose::new(point - r * vp_sim::GRAB_POINT, r);
    player.grip[h] = 0.0;
    player.glide(s, h, grab_pose, 0.3);
    player.grip[h] = 1.0;
    player.run(s, 0.15);
    assert_eq!(
        s.holding(h),
        Some(door),
        "unlocked locker door should be grabbable by hand"
    );
    let anchor = door_pose.apply(Vec3::new(
        -model::LOCKER_DOOR_HALF.x,
        0.0,
        model::LOCKER_DOOR_HALF.z,
    ));
    let open_angle = 70f32.to_radians();
    let frames = (0.9 / FRAME).round() as usize;
    for k in 1..=frames {
        let a = open_angle * (k as f32 / frames as f32);
        player.pose[h] = rotate_about(grab_pose, anchor, Quat::from_rotation_y(-a));
        player.run(s, FRAME);
    }
    player.grip[h] = 0.0;
    player.run(s, 0.1);
}

/// Drops a teleport arc straight down onto `(x, z)` from 1 m above `y`.
fn drop_teleport(s: &Sim, x: f32, y: f32, z: f32) -> vp_sim::teleport::Landing {
    s.teleport_arc(Vec3::new(x, y + 1.0, z), Vec3::NEG_Y)
        .landing
        .expect("teleport arc should hit surface")
}

/// Clears all currently active drones belonging to `expected_wave` (stops as
/// soon as `step_gun_area` advances to the next wave or wins).
fn clear_wave(player: &mut Player, s: &mut Sim, gun: usize, expected_wave: u32) {
    let mut safety = 0usize;
    while safety < 40 {
        let view = s.minigame_view(MinigameId::Gun);
        if view.state != MinigameState::Playing
            || view.wave != expected_wave
            || s.active_drone_count() == 0
        {
            break;
        }
        safety += 1;
        while s.is_player_stunned() {
            player.run(s, 0.2);
        }
        // If a carrier is present, prioritize its glowing weak points; otherwise target patrol drones.
        let target_is_carrier = s.drone_views().iter().any(|d| d.is_carrier);
        track_and_shoot(
            player,
            s,
            gun,
            |sim| {
                let views = sim.drone_views();
                if target_is_carrier
                    && let Some(wp) = views
                        .iter()
                        .find(|d| d.is_carrier)
                        .and_then(|d| d.weak_points.first().copied())
                {
                    return wp;
                }
                views
                    .first()
                    .map_or(Vec3::new(GUN_ORIGIN.x, 2.5, GUN_ORIGIN.z - 12.0), |d| {
                        d.pose.position
                    })
            },
            0.14,
        );
    }
}

#[test]
fn m2_relay_depot_full_playthrough() {
    let mut s = Sim::new(Tuning::default());
    let mut player = Player::at(GUN_START_SPOT, 0.0);

    // Verify Relay Depot button indices match GUN_BUTTON_START/RESET when bow_area has 2 buttons.
    if vp_sim::bow_area::buttons().len() == 2 {
        let start_base = START_BUTTON_AT - Vec3::Y * BUTTON_BASE.y;
        let reset_base = RESET_BUTTON_AT - Vec3::Y * BUTTON_BASE.y;
        let bvs = s.button_views();
        assert!((bvs[GUN_BUTTON_START].base - start_base).length() < 0.05);
        assert!((bvs[GUN_BUTTON_RESET].base - reset_base).length() < 0.05);
    }

    // Locate Relay Depot props.
    let depot_props = s.props_of(GUN_STATION);
    let gun = depot_props
        .iter()
        .copied()
        .find(|&i| s.prop_kind(i) == PropKind::Model(Model::Pistol))
        .expect("pistol on workbench");
    let bench_mag = depot_props
        .iter()
        .copied()
        .find(|&i| {
            s.prop_kind(i) == PropKind::Model(Model::Magazine)
                && !s.is_stashed(i)
                && (s.prop_pose(i).position - WORKBENCH_CENTER).length() < 1.0
        })
        .expect("magazine on workbench");
    let bench_ammo = depot_props
        .iter()
        .copied()
        .find(|&i| {
            s.prop_kind(i) == PropKind::Model(Model::AmmoBox)
                && (s.prop_pose(i).position - WORKBENCH_CENTER).length() < 1.0
        })
        .expect("ammo box on workbench");
    let distant_ammo = depot_props
        .iter()
        .copied()
        .find(|&i| {
            s.prop_kind(i) == PropKind::Model(Model::AmmoBox)
                && (s.prop_pose(i).position - DISTANT_SHELF_TOP).length() < 0.6
        })
        .expect("ammo box on distant shelf");
    let doors: Vec<usize> = depot_props
        .iter()
        .copied()
        .filter(|&i| s.prop_kind(i) == PropKind::Model(Model::LockerDoor))
        .collect();
    let padlocks: Vec<usize> = depot_props
        .iter()
        .copied()
        .filter(|&i| s.prop_kind(i) == PropKind::Model(Model::Padlock))
        .collect();
    let lever = depot_props
        .iter()
        .copied()
        .find(|&i| s.prop_kind(i) == PropKind::Model(Model::Lever))
        .expect("power lever in breaker cabinet");
    let valve = depot_props
        .iter()
        .copied()
        .find(|&i| s.prop_kind(i) == PropKind::Model(Model::Valve))
        .expect("coolant valve");
    let crate_prop = depot_props
        .iter()
        .copied()
        .find(|&i| s.prop_kind(i) == PropKind::Model(Model::Crate))
        .expect("crate");
    let barricade_prop = depot_props
        .iter()
        .copied()
        .find(|&i| s.prop_kind(i) == PropKind::Model(Model::Barricade))
        .expect("barricade");
    let glass_prop = depot_props
        .iter()
        .copied()
        .find(|&i| s.prop_kind(i) == PropKind::Model(Model::GlassPane))
        .expect("glass pane");
    let bottle_prop = depot_props
        .iter()
        .copied()
        .find(|&i| s.prop_kind(i) == PropKind::Bottle)
        .expect("bottle");
    let can_prop = depot_props
        .iter()
        .copied()
        .find(|&i| s.prop_kind(i) == PropKind::Can)
        .expect("can");
    assert_eq!(doors.len(), 2);
    assert_eq!(padlocks.len(), 2);

    // 1. Arrive in Relay Depot -> Intro + Tinker-7 greeting.
    player.run(&mut s, 0.1);
    assert_eq!(s.area_of_head(), AreaId::RelayDepot);
    assert_eq!(s.minigame_view(MinigameId::Gun).state, MinigameState::Intro);
    assert_eq!(
        s.dialogue_line().map(|l| l.speaker),
        Some(CharacterId::Tinker7),
        "Tinker-7 should greet the player upon entering Relay Depot"
    );

    // 2. Physically press Start button -> Playing + Wave 1 (2 patrol drones).
    player.push_world_button(&mut s, RIGHT, START_BUTTON_AT);
    assert!(
        player.events.contains(&Event::MinigameStart {
            id: MinigameId::Gun
        }),
        "pressing Start button must emit MinigameStart"
    );
    let view = s.minigame_view(MinigameId::Gun);
    assert_eq!(view.state, MinigameState::Playing);
    assert_eq!(view.wave, 1);
    assert_eq!(s.active_drone_count(), 2, "Wave 1 spawns 2 patrol drones");

    // Stash workbench AmmoBox into backpack so we have ample ammo for the whole depot.
    player.take(&mut s, LEFT, bench_ammo);
    let r = player.hand_rot();
    player.glide(&mut s, LEFT, player.over_shoulder(LEFT, r), 0.35);
    player.grip[LEFT] = 0.0;
    player.run(&mut s, 0.08);
    assert!(s.is_stashed(bench_ammo));
    assert_eq!(
        s.backpack(),
        vp_sim::BACKPACK_START + model::AMMO_BOX_ROUNDS
    );

    // 3. Grab empty pistol (P14) -> dry fire!
    player.take(&mut s, RIGHT, gun);
    aim_pistol_level(&mut player, &mut s);
    assert!(!s.chambered(gun), "pistol must start empty (P14)");
    assert_eq!(s.magazine_in(gun), None);
    player.pull_trigger(&mut s, RIGHT);
    assert_eq!(
        player.count(|e| matches!(e, Event::DryFire { gun: g } if *g == gun)),
        1,
        "empty pistol must dry-fire"
    );

    // 4. Full reload loop: backpack unstash -> seat -> rack -> fire -> eject -> wrist pocket stash & retrieve.
    player.glide(&mut s, LEFT, player.over_shoulder(LEFT, r), 0.3);
    player.grip[LEFT] = 1.0;
    player.run(&mut s, 0.08);
    let first_mag = s.holding(LEFT).expect("unstashed magazine from backpack");
    assert!(
        player
            .events
            .iter()
            .any(|e| matches!(e, Event::Unstash { prop, .. } if *prop == first_mag)),
        "expected Event::Unstash"
    );
    insert_mag(&mut player, &mut s, gun);
    assert_eq!(s.magazine_in(gun), Some(first_mag));
    assert!(
        player.events.contains(&Event::Seat {
            gun,
            mag: first_mag
        }),
        "expected Event::Seat"
    );
    player.grip[LEFT] = 0.0;
    player.run(&mut s, 0.08);
    rack_slide(&mut player, &mut s, gun);
    assert!(s.chambered(gun), "racking slide must chamber a round");
    assert!(
        player.events.contains(&Event::Chamber {
            gun,
            chambered: true
        }),
        "expected Event::Chamber"
    );

    // Fire one shot, then eject the magazine.
    player.pull_trigger(&mut s, RIGHT);
    assert!(
        player
            .events
            .iter()
            .any(|e| matches!(e, Event::Shot { gun: g, .. } if *g == gun)),
        "expected Event::Shot"
    );
    player.press_face_button(&mut s, RIGHT);
    assert_eq!(s.magazine_in(gun), None);
    assert!(
        player.events.contains(&Event::Eject {
            gun,
            mag: first_mag
        }),
        "expected Event::Eject"
    );

    // Wrist pocket stash & retrieve using the workbench magazine on the RIGHT wrist.
    player.take(&mut s, LEFT, bench_mag);
    let right_hand = s.hand_pose(RIGHT);
    let wrist_spot = right_hand.apply(Vec3::new(0.0, 0.08, 0.12));
    let held_rel = s.hand_pose(LEFT).inverse().then(s.prop_pose(bench_mag));
    let to_wrist = Pose::new(wrist_spot, s.prop_pose(bench_mag).rotation).then(held_rel.inverse());
    player.glide(&mut s, LEFT, to_wrist, 0.35);
    player.grip[LEFT] = 0.0;
    player.run(&mut s, 0.08);
    assert_eq!(
        s.pocket_of(RIGHT),
        Some(bench_mag),
        "magazine should ride in right wrist pocket"
    );
    assert!(
        player.events.contains(&Event::Pocket {
            prop: bench_mag,
            hand: RIGHT
        }),
        "expected Event::Pocket"
    );
    // Retrieve magazine from wrist pocket and seat it into the pistol.
    player.take(&mut s, LEFT, bench_mag);
    assert_eq!(s.pocket_of(RIGHT), None);
    insert_mag(&mut player, &mut s, gun);
    assert_eq!(s.magazine_in(gun), Some(bench_mag));
    player.grip[LEFT] = 0.0;
    player.run(&mut s, 0.08);

    // 5. Two-hand steadying check.
    aim_pistol_level(&mut player, &mut s);
    let steady_at = player.pose[RIGHT];
    player.run(&mut s, 0.15);
    let alone = measure_wander(&mut player, &mut s, gun, steady_at);
    // Resettle pistol at `steady_at`, then bring left hand underneath the
    // forward frame/trigger guard (clear of the barrel and SLIDE_REAR).
    player.pose[RIGHT] = steady_at;
    player.run(&mut s, 0.15);
    let on_frame = s.prop_pose(gun).apply(Vec3::new(0.0, -0.025, -0.06));
    player.glide(
        &mut s,
        LEFT,
        Pose::new(on_frame - r * vp_sim::GRAB_POINT, r),
        0.3,
    );
    player.grip[LEFT] = 1.0;
    player.run(&mut s, 0.15);
    let steadied = measure_wander(&mut player, &mut s, gun, steady_at);
    assert!(
        steadied < 0.6 * alone,
        "two-hand steadying should cut wander: steadied={steadied:.4} vs alone={alone:.4}"
    );
    player.grip[LEFT] = 0.0;
    player.run(&mut s, 0.08);

    // 6. Shoot both padlocks & open both locker doors by hand -> "lockers" objective done.
    assert!(s.prop_views()[doors[0]].padlocked);
    assert!(s.prop_views()[doors[1]].padlocked);
    for k in 0..2 {
        track_and_shoot(
            &mut player,
            &mut s,
            gun,
            |sim| sim.prop_pose(padlocks[k]).position,
            0.25,
        );
        assert!(
            player.events.contains(&Event::PadlockBreak {
                padlock: padlocks[k],
                door: doors[k],
            }),
            "expected PadlockBreak for locker {k}"
        );
        assert!(!s.prop_views()[doors[k]].padlocked);
    }
    assert!(
        s.minigame_view(MinigameId::Gun)
            .objectives
            .iter()
            .any(|o| o.id == "lockers" && o.done),
        "lockers objective should complete after shooting both padlocks"
    );

    // Shift to Supply Locker A and open Door #0 by hand with LEFT hand.
    player.shift_to(&mut s, Vec3::new(GUN_ORIGIN.x + 2.8, 0.0, -1.55));
    open_locker_door_by_hand(&mut player, &mut s, LEFT, doors[0]);
    assert!(
        s.prop_views()[doors[0]].x.unwrap() > 0.5,
        "Supply Locker A door must open by hand"
    );

    // Shift to Breaker Cabinet and open Door #1 by hand with LEFT hand.
    player.shift_to(&mut s, Vec3::new(GUN_ORIGIN.x - 2.8, 0.0, -1.55));
    open_locker_door_by_hand(&mut player, &mut s, LEFT, doors[1]);
    assert!(
        s.prop_views()[doors[1]].x.unwrap() > 0.5,
        "Breaker Cabinet door must open by hand"
    );

    // 7. Throw Power Lever ON (x > 0.2) and turn Coolant Valve (x > 1.5) -> "power" objective done.
    let lever_knob = s.prop_pose(lever).apply(Vec3::Y * model::LEVER_LENGTH);
    let side_r = hand(GUN_STATION, Vec3::ZERO, -FRAC_PI_2, 0.0).rotation;
    let lever_grab = Pose::new(
        lever_knob + Vec3::Y * 0.035 - side_r * vp_sim::GRAB_POINT,
        side_r,
    );
    player.glide(&mut s, LEFT, lever_grab, 0.3);
    player.grip[LEFT] = 1.0;
    player.run(&mut s, 0.12);
    assert_eq!(s.holding(LEFT), Some(lever), "grabbed power lever");
    let swing = model::LEVER_THROW + 0.3;
    let lever_frames = (0.7 / FRAME).round() as usize;
    for k in 1..=lever_frames {
        let a = -swing * (k as f32 / lever_frames as f32);
        player.pose[LEFT] = rotate_about(lever_grab, POWER_LEVER_AT, Quat::from_rotation_x(a));
        player.run(&mut s, FRAME);
    }
    player.grip[LEFT] = 0.0;
    player.run(&mut s, 0.45);
    let lever_x = s.prop_views()[lever].x.unwrap();
    assert!(
        lever_x > LEVER_ON_THRESHOLD,
        "power lever must be ON (> {LEVER_ON_THRESHOLD}), got {lever_x}"
    );

    // Pull left hand clear of the Breaker Cabinet before shifting to the Coolant Valve.
    let clear_back = Pose::new(
        player.spot + Vec3::new(-0.25, 1.15, -0.35),
        player.hand_rot(),
    );
    player.glide(&mut s, LEFT, clear_back, 0.2);

    // Shift slightly left to Coolant Valve and turn it past VALVE_OPEN_THRESHOLD (1.5 rad).
    player.shift_to(&mut s, Vec3::new(GUN_ORIGIN.x - 3.75, 0.0, -1.85));
    let valve_top = s.prop_pose(valve).apply(Vec3::Y * model::VALVE_RADIUS);
    let valve_grab = Pose::new(
        valve_top + Vec3::new(0.0, 0.035, 0.03) - side_r * vp_sim::GRAB_POINT,
        side_r,
    );
    player.glide(&mut s, LEFT, valve_grab, 0.3);
    player.grip[LEFT] = 1.0;
    player.run(&mut s, 0.15);
    assert_eq!(s.holding(LEFT), Some(valve), "grabbed coolant valve");
    let valve_turn = 0.6 * TAU; // ~3.77 rad > 1.5
    let valve_frames = (1.6 / FRAME).round() as usize;
    for k in 1..=valve_frames {
        let a = valve_turn * (k as f32 / valve_frames as f32);
        player.pose[LEFT] = rotate_about(valve_grab, COOLANT_VALVE_AT, Quat::from_rotation_z(a));
        player.run(&mut s, FRAME);
    }
    player.grip[LEFT] = 0.0;
    player.run(&mut s, 0.2);
    let valve_x = s.prop_views()[valve].x.unwrap();
    assert!(
        valve_x > VALVE_OPEN_THRESHOLD,
        "coolant valve must be turned (> {VALVE_OPEN_THRESHOLD}), got {valve_x}"
    );
    assert!(
        player
            .events
            .iter()
            .any(|e| matches!(e, Event::Click { prop, .. } if *prop == valve)),
        "turning coolant valve must emit ratchet Click events"
    );
    assert!(
        s.minigame_view(MinigameId::Gun)
            .objectives
            .iter()
            .any(|o| o.id == "power" && o.done),
        "power objective should complete after lever ON and valve turned"
    );

    // 8. Teleport onto the courtyard & raised tactical cover pad.
    let courtyard_landing = drop_teleport(&s, GUN_ORIGIN.x + 1.0, 0.0, -5.5);
    assert!(courtyard_landing.ok(), "{courtyard_landing:?}");
    let cover_pad_landing = drop_teleport(&s, COVER_PAD_CENTER.x, 0.4, COVER_PAD_CENTER.z);
    assert!(cover_pad_landing.ok(), "{cover_pad_landing:?}");
    assert!((cover_pad_landing.at.y - 0.4).abs() < 1e-2);

    // Move onto courtyard and pull + catch the distant AmmoBox with gravity gloves!
    player.shift_to(&mut s, courtyard_landing.at);
    let chest = player.spot + Vec3::new(-0.2, 1.25, -0.35);
    let to_ammo = s.prop_pose(distant_ammo).position;
    let aim_q = Quat::from_rotation_arc(Vec3::NEG_Z, (to_ammo - chest).normalize());
    let pointing = Pose::new(chest, aim_q);
    player.grip[LEFT] = 0.0;
    player.glide(&mut s, LEFT, pointing, 0.25);
    player.run(&mut s, 0.15);
    assert_eq!(
        s.aim(LEFT),
        Some(distant_ammo),
        "gravity glove should aim at distant AmmoBox"
    );
    player.grip[LEFT] = 1.0;
    player.run(&mut s, 0.08);
    assert_eq!(s.lock(LEFT), Some(distant_ammo), "locked distant AmmoBox");
    let flicked = Pose::new(chest, aim_q * Quat::from_rotation_x(45f32.to_radians()));
    player.glide(&mut s, LEFT, flicked, 4.0 * FRAME);
    player.run(&mut s, 1.8);
    assert!(
        player
            .events
            .iter()
            .any(|e| matches!(e, Event::Pull { prop, .. } if *prop == distant_ammo)),
        "expected gravity-glove Pull on distant AmmoBox"
    );
    assert!(
        player
            .events
            .iter()
            .any(|e| matches!(e, Event::Catch { prop, .. } if *prop == distant_ammo)),
        "expected gravity-glove Catch on distant AmmoBox"
    );
    assert_eq!(s.holding(LEFT), Some(distant_ammo));
    // Stash the caught AmmoBox into the backpack!
    player.glide(&mut s, LEFT, player.over_shoulder(LEFT, r), 0.35);
    player.grip[LEFT] = 0.0;
    player.run(&mut s, 0.08);
    assert!(s.is_stashed(distant_ammo));

    // 9. Shatter crate (2 hp), barricade (3 hp), glass pane (1 hp), bottle (1 hp), and can (1 hp).
    for (prop, hp, label) in [
        (crate_prop, 2u32, "crate"),
        (barricade_prop, 3, "barricade"),
        (glass_prop, 1, "glass pane"),
        (bottle_prop, 1, "bottle"),
        (can_prop, 1, "can"),
    ] {
        for _ in 0..hp {
            track_and_shoot(
                &mut player,
                &mut s,
                gun,
                |sim| sim.prop_pose(prop).position,
                0.15,
            );
            assert!(s.live_debris_count() <= MAX_DEBRIS);
        }
        assert!(
            player.events.contains(&Event::Shatter { prop }),
            "expected Event::Shatter for {label}"
        );
        assert!(s.is_stashed(prop), "{label} should be hidden after shatter");
    }

    // Teleport up onto the raised tactical cover pad to clear the drone waves!
    player.shift_to(&mut s, cover_pad_landing.at);

    // 10. Clear Wave 1 (2 patrol drones) -> Wave 2 (3 patrol drones) spawns.
    assert_eq!(s.minigame_view(MinigameId::Gun).wave, 1);
    clear_wave(&mut player, &mut s, gun, 1);
    player.run(&mut s, 0.05);
    assert_eq!(s.minigame_view(MinigameId::Gun).wave, 2);
    assert_eq!(s.active_drone_count(), 3, "Wave 2 spawns 3 patrol drones");

    // 11. Clear Wave 2 -> "waves" objective done, Wave 3 (Carrier + 2 escorts) spawns.
    clear_wave(&mut player, &mut s, gun, 2);
    player.run(&mut s, 0.05);
    let wave3_view = s.minigame_view(MinigameId::Gun);
    assert_eq!(wave3_view.wave, 3);
    assert!(
        wave3_view
            .objectives
            .iter()
            .any(|o| o.id == "waves" && o.done),
        "waves objective should complete after Wave 2"
    );
    assert_eq!(
        s.active_drone_count(),
        3,
        "Wave 3 spawns 1 Carrier Drone + 2 escort patrol drones"
    );
    let carrier = s
        .drone_views()
        .into_iter()
        .find(|d| d.is_carrier)
        .expect("Carrier Drone present in Wave 3");
    assert_eq!(carrier.weak_points.len(), 3);

    // 12. Clear Wave 3 + Carrier Drone's 3 weak points -> Won!
    clear_wave(&mut player, &mut s, gun, 3);
    player.run(&mut s, 0.05);
    assert_eq!(
        s.active_drone_count(),
        0,
        "Wave 3 must be completely cleared"
    );

    for rem in [2u32, 1, 0] {
        assert!(
            player.events.iter().any(
                |e| matches!(*e, Event::CarrierWeakPoint { remaining, .. } if remaining == rem)
            ),
            "expected CarrierWeakPoint remaining={rem}"
        );
    }
    assert!(
        player
            .events
            .iter()
            .any(|e| matches!(e, Event::CarrierDestroyed { .. })),
        "expected CarrierDestroyed"
    );

    let won_view = s.minigame_view(MinigameId::Gun);
    assert_eq!(won_view.state, MinigameState::Won);
    assert!(
        won_view.objectives.iter().all(|o| o.done),
        "all 4 objectives must be complete on Win: {:?}",
        won_view.objectives
    );
    assert!(won_view.score > 0);
    assert_eq!(won_view.best_score, won_view.score);
    assert!(
        player
            .events
            .iter()
            .any(|e| matches!(*e, Event::MinigameWin { id: MinigameId::Gun, score } if score == won_view.score)),
        "expected Event::MinigameWin"
    );
    assert_eq!(
        s.dialogue_line().map(|l| l.speaker),
        Some(CharacterId::Tinker7),
        "Tinker-7 should play victory dialogue"
    );

    // 13. Shift back to workbench and physically press GUN_BUTTON_RESET -> verify full reset.
    let winning_best = won_view.best_score;
    player.drop_sticky(&mut s, RIGHT);
    player.shift_to(&mut s, GUN_START_SPOT);
    player.push_world_button(&mut s, RIGHT, RESET_BUTTON_AT);
    let after_reset = s.minigame_view(MinigameId::Gun);
    assert!(
        matches!(
            after_reset.state,
            MinigameState::Idle | MinigameState::Intro
        ),
        "reset must leave Won/Playing state, got {:?}",
        after_reset.state
    );
    assert_eq!(after_reset.score, 0, "score must reset to 0");
    assert_eq!(
        after_reset.best_score, winning_best,
        "best_score must persist across reset"
    );
    assert_eq!(after_reset.wave, 0, "wave must reset to 0");
    assert_eq!(s.active_drone_count(), 0, "drones must clear on reset");
    assert!(
        after_reset.objectives.iter().all(|o| !o.done),
        "all objectives must reset to incomplete"
    );
    assert!(
        s.prop_views()[doors[0]].padlocked && s.prop_views()[doors[1]].padlocked,
        "both locker doors must re-lock on reset"
    );
    assert!(
        s.prop_views()[lever].x.unwrap() < -0.5,
        "power lever must reset to OFF"
    );
    assert!(
        s.prop_views()[valve].x.unwrap().abs() < 0.05,
        "coolant valve must reset to 0"
    );
    assert!(
        !s.is_stashed(crate_prop)
            && !s.is_stashed(barricade_prop)
            && !s.is_stashed(glass_prop)
            && !s.is_stashed(bottle_prop)
            && !s.is_stashed(can_prop),
        "shattered breakables must restore on reset"
    );
}

#[test]
fn m2_stun_triggers_tinker7_encouragement() {
    let mut s = Sim::new(Tuning::default());
    let mut player = Player::at(GUN_START_SPOT, 0.0);
    player.run(&mut s, 0.05);
    player.push_world_button(&mut s, RIGHT, START_BUTTON_AT);
    assert_eq!(
        s.minigame_view(MinigameId::Gun).state,
        MinigameState::Playing
    );

    // Spawn one close drone with fast cadence to trigger PlayerStunned cleanly.
    s.clear_drones();
    s.spawn_patrol_drone(&[GUN_START_SPOT + Vec3::new(0.0, 1.6, -2.5)], 0.2);

    let mut elapsed = 0.0;
    while !s.is_player_stunned() && elapsed < 10.0 {
        player.run(&mut s, 0.1);
        elapsed += 0.1;
    }
    assert!(s.is_player_stunned(), "player should enter stun recovery");
    let line = s.dialogue_line().expect("Tinker-7 encouragement active");
    assert_eq!(line.speaker, CharacterId::Tinker7);
    assert!(
        line.text.contains("Shield overloaded"),
        "unexpected encouragement line: {}",
        line.text
    );
}

/// Rotation pointing -Z along `d`, +Y as near world up as possible.
fn toward(d: Vec3) -> Quat {
    let d = d.normalize();
    facing(d.x.atan2(-d.z)) * Quat::from_rotation_x(d.y.asin())
}

fn holding_model(m: Model, h: usize, pose: Pose) -> Pose {
    pose.then(m.grip(h).unwrap().inverse())
}

#[test]
fn r1_tinker7_nonviolence() {
    let mut s = Sim::new(Tuning::default());
    let mut player = Player::at(GUN_START_SPOT, 0.0);
    player.run(&mut s, 0.1); // let Intro settle first

    let target = TINKER7_POS + Vec3::Y * 1.0;

    // 1. Pistol shot aimed directly through Tinker-7.
    let gun = s
        .props_of(GUN_STATION)
        .into_iter()
        .find(|&i| s.prop_kind(i) == PropKind::Model(Model::Pistol))
        .expect("pistol");
    player.take(&mut s, RIGHT, gun);
    ensure_loaded(&mut player, &mut s, gun);
    // Dismiss Tinker-7's intro greeting so no unrelated dialogue ticks fire during projectile checks.
    while s.advance_dialogue() {}
    player.events.clear();

    track_and_shoot(&mut player, &mut s, gun, |_| target, 0.25);
    assert_eq!(
        player.count(|e| matches!(e, Event::Shot { .. })),
        1,
        "pistol shot should fire through Tinker-7's space"
    );
    player.drop_sticky(&mut s, RIGHT);

    // 2. Spawn a bow and a stashed RopeArrow at Relay Depot so we can shoot
    // plain, flaming, and rope arrows directly through Tinker-7.
    let bow = s.spawn_bow_prop(PropSpawn {
        kind: PropKind::Model(Model::Bow),
        at: Vec3::new(GUN_ORIGIN.x - 1.1, Model::Bow.rest_height() + 0.002, -0.6),
        yaw: 0.0,
        turn: Quat::from_rotation_y(FRAC_PI_2) * Quat::from_rotation_z(FRAC_PI_2),
        stashed: false,
        station: GUN_STATION,
        color: [150, 96, 52],
    });
    let _rope_arrow_prop = s.spawn_bow_prop(PropSpawn {
        kind: PropKind::Model(Model::RopeArrow),
        at: Vec3::new(GUN_ORIGIN.x - 0.8, 0.92, -0.8),
        yaw: 0.0,
        turn: Quat::IDENTITY,
        stashed: true,
        station: GUN_STATION,
        color: [220, 180, 70],
    });

    player.take(&mut s, LEFT, bow);
    player.grip[LEFT] = 0.0;

    let shoot_arrow = |player: &mut Player, s: &mut Sim, ignite: bool, rope: bool| {
        let eye = player.head().position;
        let rough = (target - (eye - Vec3::Y * 0.1)).normalize();
        let bow_pose = Pose::new(
            eye - Vec3::Y * 0.1 + toward(rough) * Vec3::new(0.0, 0.0, -0.55),
            toward(rough),
        );
        player.glide(s, LEFT, holding_model(Model::Bow, LEFT, bow_pose), 0.35);
        player.run(s, 0.1);

        let r = player.hand_rot();
        player.glide(s, RIGHT, player.over_shoulder(RIGHT, r), 0.3);
        player.button[LEFT] = rope;
        player.grip[RIGHT] = 1.0;
        player.run(s, 0.1);
        player.button[LEFT] = false;
        let arrow = s.holding(RIGHT).expect("arrow from quiver");
        let arrow_model = if rope { Model::RopeArrow } else { Model::Arrow };
        assert_eq!(s.prop_kind(arrow), PropKind::Model(arrow_model));

        let bp = s.prop_pose(bow);
        let at_draw = |d: f32| holding_model(arrow_model, RIGHT, bp.then(model::nocked(d)));
        player.glide(s, RIGHT, at_draw(0.15), 0.25);
        player.glide(s, RIGHT, at_draw(0.0), 0.2);
        assert!(s.nocked_on(bow).is_some(), "arrow nocked on bow");

        let draw = 0.45;
        player.glide(s, RIGHT, at_draw(draw), 0.3);

        if ignite {
            let tip = s.prop_pose(arrow).apply(Vec3::NEG_Z * model::ARROW_HALF);
            let src = s.add_fire_source(tip, 0.22, true);
            player.run(s, 0.65);
            assert!(
                s.is_arrow_burning(arrow),
                "arrow must be burning before release"
            );
            s.set_fire_source_active(src, false);
        }

        // Loose arrow straight through Tinker-7.
        player.grip[RIGHT] = 0.0;
        player.run(s, 0.55);
    };

    // Plain arrow, flaming arrow, and rope arrow all aimed directly through Tinker-7.
    shoot_arrow(&mut player, &mut s, false, false);
    shoot_arrow(&mut player, &mut s, true, false);
    shoot_arrow(&mut player, &mut s, false, true);

    assert_eq!(
        player.count(|e| matches!(e, Event::Loose { .. })),
        3,
        "all 3 arrows (plain, flaming, rope) must have been loosed"
    );
    assert_eq!(
        player.count(|e| matches!(
            e,
            Event::Ignite { .. } | Event::BurnCollapse { .. } | Event::BeaconLit { .. }
        )),
        0,
        "flaming arrow through Tinker-7 must cause zero ignition"
    );
    assert_eq!(
        player.count(|e| matches!(e, Event::RopeAttach { .. })),
        0,
        "rope arrow through Tinker-7 must not attach to Tinker-7"
    );
    // Tinker-7 talking (picking up the pistol starts the game) is not a hit.
    for e in &player.events {
        if matches!(e, Event::DialogueNext { .. }) {
            continue;
        }
        assert!(
            !format!("{e:?}").contains("Tinker7"),
            "zero events may target or name Tinker-7 during projectile tests, got {e:?}"
        );
    }

    // Tinker-7 remains intact at TINKER7_POS.
    let tinker_view = s.character_views()[1];
    assert_eq!(tinker_view.id, CharacterId::Tinker7);
    let flat_err = Vec3::new(
        tinker_view.pose.position.x - TINKER7_POS.x,
        0.0,
        tinker_view.pose.position.z - TINKER7_POS.z,
    )
    .length();
    assert!(flat_err < 1e-3, "Tinker-7 stayed peacefully in place");
}

#[test]
fn f3_relay_depot_floors_and_distance() {
    let s = Sim::new(Tuning::default());

    // Distance separation >= 60 m from hub and from Beacon Ridge.
    assert!(
        GUN_ORIGIN.distance(Vec3::ZERO) >= 60.0,
        "GUN_ORIGIN must be >= 60 m from hub"
    );
    assert!(
        GUN_ORIGIN.distance(BOW_ORIGIN) >= 60.0,
        "GUN_ORIGIN must be >= 60 m from BOW_ORIGIN"
    );
    assert_eq!(vp_sim::area::area_of(GUN_START_SPOT), AreaId::RelayDepot);
    assert_eq!(STATIONS[GUN_STATION].spot, GUN_START_SPOT);

    // Valid teleport landings on workshop, courtyard, and raised tactical cover pad.
    let workshop = drop_teleport(&s, GUN_START_SPOT.x, 0.0, GUN_START_SPOT.z);
    assert!(workshop.ok(), "workshop floor landing: {workshop:?}");
    assert!(workshop.at.y.abs() < 1e-2);

    let courtyard = drop_teleport(&s, GUN_ORIGIN.x, 0.0, -8.5);
    assert!(courtyard.ok(), "courtyard floor landing: {courtyard:?}");
    assert!(courtyard.at.y.abs() < 1e-2);

    let deep_yard = drop_teleport(&s, GUN_ORIGIN.x + 3.0, 0.0, -15.0);
    assert!(deep_yard.ok(), "deep courtyard landing: {deep_yard:?}");
    assert!(deep_yard.at.y.abs() < 1e-2);

    let cover_pad = drop_teleport(&s, COVER_PAD_CENTER.x, 0.4, COVER_PAD_CENTER.z);
    assert!(cover_pad.ok(), "cover pad landing: {cover_pad:?}");
    assert!((cover_pad.at.y - 0.4).abs() < 1e-2);

    // Realistic forward ballistic teleport arc from workshop into courtyard.
    let arc = s.teleport_arc(
        GUN_START_SPOT + Vec3::new(-1.2, 1.15, -0.5),
        Vec3::new(0.0, 0.35, -1.0).normalize(),
    );
    let landed = arc.landing.expect("forward arc lands in courtyard");
    assert!(
        landed.ok(),
        "forward courtyard arc should be valid: {landed:?}"
    );
    assert!(landed.at.z < -3.0 && landed.at.y.abs() < 1e-2);

    // Non-floor furniture (workbench, distant ammo shelf) refuses teleport landings.
    let bench = drop_teleport(&s, WORKBENCH_CENTER.x, room::BENCH_TOP, WORKBENCH_CENTER.z);
    assert_eq!(bench.refusal, Some(Refusal::NotFloor));
    let shelf = drop_teleport(
        &s,
        DISTANT_SHELF_TOP.x,
        DISTANT_SHELF_TOP.y,
        DISTANT_SHELF_TOP.z,
    );
    assert_eq!(shelf.refusal, Some(Refusal::NotFloor));
}
