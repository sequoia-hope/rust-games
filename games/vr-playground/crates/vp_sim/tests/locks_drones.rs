//! Phase 2 Tasks G1 & G2: padlocks, breakable destruction with capped debris
//! pool, unmanned patrol/carrier drones, slow shootable stun orbs, and
//! non-lethal wrist shield with 3 s stun recovery.

mod common;

use common::*;
use vp_sim::minigame::MinigameId;
use vp_sim::model::{self, Model};
use vp_sim::room::{DOORS, LANE, PropKind, PropSpawn, STATIONS};
use vp_sim::script::{FRAME, hand, head_at};
use vp_sim::{Event, LEFT, MAX_DEBRIS, Pose, Quat, RIGHT, Sim, Tuning, Vec3, facing};

/// Right-hand pose that places the held pistol's muzzle at `muzzle_at`,
/// pointing directly at `target`, upright (palm in).
fn aim_muzzle_at(muzzle_at: Vec3, target: Vec3) -> Pose {
    let d = (target - muzzle_at).normalize();
    let r = facing(d.x.atan2(-d.z))
        * Quat::from_rotation_x(d.y.asin())
        * Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2);
    let grip = Model::Pistol.grip(RIGHT).unwrap();
    let muzzle_in_hand = grip.apply(model::MUZZLE);
    Pose::new(muzzle_at - r * muzzle_in_hand, r)
}

/// Teleports the scripted hands and any held props cleanly from `hands.station`
/// to `target_station` using `Sim::shift` so intermediate walls cannot knock a
/// held pistol out of the hand.
fn teleport_hands(hands: &mut Hands, s: &mut Sim, target_station: usize) {
    let delta_pos = STATIONS[target_station].spot - STATIONS[hands.station].spot;
    s.shift(Pose::at(delta_pos));
    for h in [LEFT, RIGHT] {
        hands.pose[h].position += delta_pos;
    }
    hands.station = target_station;
    hands.run(s, 0.05);
}

/// Smoothly tracks a live (possibly moving) target with the pistol for `secs`
/// and pulls the trigger on target.
fn track_and_shoot(
    hands: &mut Hands,
    s: &mut Sim,
    muzzle_at: Vec3,
    target_fn: impl Fn(&Sim) -> Vec3,
    track_secs: f32,
) {
    let frames = (track_secs / FRAME).round().max(1.0) as usize;
    let start = hands.pose[RIGHT];
    for k in 1..=frames {
        let goal = aim_muzzle_at(muzzle_at, target_fn(s));
        let t = (k as f32 / frames as f32).min(1.0);
        hands.pose[RIGHT] = start.lerp(goal, t);
        hands.run(s, FRAME);
    }
    for _ in 0..8 {
        hands.pose[RIGHT] = aim_muzzle_at(muzzle_at, target_fn(s));
        hands.run(s, FRAME);
    }
    hands.trigger[RIGHT] = 1.0;
    for _ in 0..3 {
        hands.pose[RIGHT] = aim_muzzle_at(muzzle_at, target_fn(s));
        hands.run(s, FRAME);
    }
    hands.trigger[RIGHT] = 0.0;
    hands.run(s, 0.08);
}

/// Ejects an empty magazine and loads a fresh one from the backpack.
fn reload_from_backpack(hands: &mut Hands, s: &mut Sim, gun: usize) {
    if s.chambered(gun) {
        return;
    }
    hands.press(s, RIGHT);
    let r = hand(hands.station, Vec3::ZERO, 0.0, 0.0).rotation;
    hands.glide(s, LEFT, over_shoulder_at(hands.station, LEFT, r), 0.25);
    hands.grip[LEFT] = 1.0;
    hands.run(s, 0.08);
    assert!(s.holding(LEFT).is_some(), "drew fresh mag from backpack");
    insert(hands, s, gun);
    hands.grip[LEFT] = 0.0;
    hands.run(s, 0.08);
    assert!(s.chambered(gun), "reloaded pistol must be chambered");
}

#[test]
fn g1_padlock_blocks_door_until_shot_then_door_opens_by_hand() {
    let mut s = Sim::new(Tuning::default());
    let door = s
        .props_of(DOORS)
        .into_iter()
        .find(|&i| s.prop_kind(i) == PropKind::Model(Model::Door))
        .expect("Station 7 door");

    let door_pose = s.prop_pose(door);
    let padlock_pos = door_pose.apply(Vec3::new(0.30, -0.14, 0.06));
    let padlock = s.add_destruct_prop(PropSpawn {
        kind: PropKind::Model(Model::Padlock),
        at: padlock_pos,
        yaw: 0.0,
        turn: Quat::IDENTITY,
        stashed: false,
        station: DOORS,
        color: [210, 175, 65],
    });
    s.register_padlock(padlock, door);
    assert!(
        s.prop_views()[door].padlocked,
        "door must report padlocked while lock is intact"
    );

    // 1. Try grabbing the locked door handle with the right hand: must refuse and stay shut.
    let mut hands = Hands::at(DOORS);
    let handle_local = Vec3::new(0.3, -0.03, 0.06);
    let over_handle = |point: Vec3| {
        let h = hand(DOORS, Vec3::ZERO, -std::f32::consts::FRAC_PI_2, 0.0);
        let p = point + Vec3::Y * 0.035;
        Pose::new(p - h.rotation * vp_sim::GRAB_POINT, h.rotation)
    };
    let handle_pose = over_handle(door_pose.apply(handle_local + Vec3::Z * 0.035));
    hands.glide(&mut s, RIGHT, handle_pose, 0.3);
    hands.grip[RIGHT] = 1.0;
    hands.run(&mut s, 0.15);
    assert_eq!(
        s.holding(RIGHT),
        None,
        "locked door must not be grabbable by hand"
    );
    let anchor = door_pose.apply(Vec3::new(-model::DOOR_HALF.x, 0.0, model::DOOR_HALF.z));
    let open_angle = 55f32.to_radians();
    let pulled = Pose::new(
        anchor + Quat::from_rotation_y(-open_angle) * (handle_pose.position - anchor),
        Quat::from_rotation_y(-open_angle) * handle_pose.rotation,
    );
    hands.glide(&mut s, RIGHT, pulled, 0.5);
    assert!(
        s.prop_views()[door].x.unwrap().abs() < 1e-3,
        "locked door must stay shut"
    );

    // 2. Arm pistol at Armory, teleport to Doors, and shoot the padlock off the hasp.
    let (mut gun_hands, _gun) = armed(&mut s);
    teleport_hands(&mut gun_hands, &mut s, DOORS);
    let muzzle_at = padlock_pos + Vec3::new(0.0, 0.0, 0.75);
    track_and_shoot(
        &mut gun_hands,
        &mut s,
        muzzle_at,
        |sim| sim.prop_pose(padlock).position,
        0.35,
    );
    assert!(
        gun_hands
            .events
            .contains(&Event::PadlockBreak { padlock, door }),
        "expected PadlockBreak event, got {:?}",
        gun_hands.events
    );
    assert!(
        !s.prop_views()[door].padlocked,
        "door should unlock after padlock breaks"
    );
    gun_hands.run(&mut s, 0.35);
    assert!(
        s.prop_pose(padlock).position.y < padlock_pos.y - 0.15,
        "broken padlock should become dynamic and fall: start {} now {}",
        padlock_pos.y,
        s.prop_pose(padlock).position.y
    );

    // Drop the pistol (sticky prop: squeeze the grip again and hold it).
    gun_hands.grip[RIGHT] = 0.0;
    gun_hands.run(&mut s, 0.08);
    gun_hands.grip[RIGHT] = 1.0;
    gun_hands.run(&mut s, 0.5);
    gun_hands.grip[RIGHT] = 0.0;
    gun_hands.run(&mut s, 0.15);
    assert_eq!(s.holding(RIGHT), None, "dropped pistol");

    // 3. Now grab the unlocked door handle and swing it open by hand.
    gun_hands.glide(&mut s, RIGHT, handle_pose, 0.35);
    gun_hands.grip[RIGHT] = 1.0;
    gun_hands.run(&mut s, 0.15);
    assert_eq!(
        s.holding(RIGHT),
        Some(door),
        "unlocked door should now be grabbable"
    );
    let frames = (1.0 / FRAME).round() as usize;
    for k in 1..=frames {
        let a = open_angle * (k as f32 / frames as f32);
        let turn = Quat::from_rotation_y(-a);
        gun_hands.pose[RIGHT] = Pose::new(
            anchor + turn * (handle_pose.position - anchor),
            turn * handle_pose.rotation,
        );
        gun_hands.run(&mut s, FRAME);
    }
    let opened = s.prop_views()[door].x.unwrap();
    assert!(
        opened > 0.5,
        "unlocked door should swing open by hand, got x={opened}"
    );
}

#[test]
fn g1_breakables_shatter_5s_fade_and_40_debris_cap() {
    let mut s = Sim::new(Tuning::default());
    let (mut hands, gun) = armed(&mut s);
    hands.station = LANE;

    // Spawn 10 breakables of mixed types (crates, bottles, cans, glass panes,
    // barricades) in open view down +X from Station 9 (LANE).
    // 4 small (4 chunks each) + 6 large (5 chunks each) = 46 chunks > MAX_DEBRIS (40).
    let specs: [(PropKind, u32, [u8; 3]); 10] = [
        (PropKind::Bottle, 1, [60, 140, 80]),
        (PropKind::Can, 1, [200, 50, 50]),
        (PropKind::Model(Model::GlassPane), 1, [160, 215, 240]),
        (PropKind::Model(Model::Crate), 2, [165, 118, 70]),
        (PropKind::Model(Model::Barricade), 2, [140, 96, 58]),
        (PropKind::Bottle, 1, [80, 150, 90]),
        (PropKind::Can, 1, [50, 120, 210]),
        (PropKind::Model(Model::GlassPane), 1, [170, 220, 245]),
        (PropKind::Model(Model::Crate), 1, [160, 115, 68]),
        (PropKind::Model(Model::Barricade), 1, [135, 92, 54]),
    ];

    let mut targets = Vec::new();
    for (idx, (kind, hp, color)) in specs.into_iter().enumerate() {
        let row = (idx / 5) as f32;
        let col = (idx % 5) as f32 - 2.0;
        let x = 7.4 + row * 1.4;
        let z = 3.0 + col * 1.25;
        let y = kind.rest_height() + 0.02 + row * 0.65;
        let prop = s.add_destruct_prop(PropSpawn {
            kind,
            at: Vec3::new(x, y, z),
            yaw: std::f32::consts::FRAC_PI_2,
            turn: Quat::IDENTITY,
            stashed: false,
            station: LANE,
            color,
        });
        s.register_breakable(prop, hp);
        targets.push((prop, hp));
    }

    let base_prop_count = s.prop_count();
    let muzzle_at = Vec3::new(5.6, 1.35, 3.0);
    let mut peak_live_debris = 0usize;

    for &(prop, hp) in &targets {
        for hit_num in 1..=hp {
            reload_from_backpack(&mut hands, &mut s, gun);
            track_and_shoot(
                &mut hands,
                &mut s,
                muzzle_at,
                |sim| sim.prop_pose(prop).position,
                0.10,
            );
            let live = s.live_debris_count();
            assert!(
                live <= MAX_DEBRIS,
                "live debris {live} must never exceed MAX_DEBRIS ({MAX_DEBRIS})"
            );
            peak_live_debris = peak_live_debris.max(live);
            if hit_num < hp {
                assert!(
                    !s.is_stashed(prop),
                    "multi-hp breakable {prop} should survive hit {hit_num}/{hp}"
                );
            }
        }
        assert!(
            s.is_stashed(prop),
            "breakable {prop} should be hidden after {hp} hits"
        );
        assert!(
            hands.events.contains(&Event::Shatter { prop }),
            "expected Event::Shatter for prop {prop}"
        );
    }

    assert_eq!(
        peak_live_debris, MAX_DEBRIS,
        "shattering 10 breakables (>40 chunks) should hit the {MAX_DEBRIS} cap without exceeding it"
    );
    assert!(
        s.prop_count() <= base_prop_count + MAX_DEBRIS,
        "prop pool must stay capped at base ({base_prop_count}) + {MAX_DEBRIS}, got {}",
        s.prop_count()
    );
    let visible_debris = s
        .prop_views()
        .iter()
        .filter(|v| v.is_debris && !v.hidden)
        .count();
    assert_eq!(visible_debris, s.live_debris_count());

    // Step 5.1 s: every debris fragment must fade out and hide cleanly.
    hands.run(&mut s, 5.1);
    assert_eq!(
        s.live_debris_count(),
        0,
        "all debris must expire after 5.1 s"
    );
    assert!(
        s.prop_views()
            .iter()
            .filter(|v| v.is_debris)
            .all(|v| v.hidden),
        "expired debris props must be hidden"
    );

    // Spawning another burst reuses pooled slots without growing `self.props`.
    let count_after_pool = s.prop_count();
    s.spawn_debris_burst(Vec3::new(8.0, 1.5, 3.0), [200, 180, 120], 5, LANE);
    assert_eq!(s.live_debris_count(), 5);
    assert_eq!(
        s.prop_count(),
        count_after_pool,
        "pooled debris slots must be reused in place"
    );
}

#[test]
fn g2_drone_telegraph_slow_orb_shootable_and_3_hit_kill() {
    let mut s = Sim::new(Tuning::default());
    let (mut hands, _gun) = armed(&mut s);
    hands.station = LANE;

    let wp0 = Vec3::new(9.5, 2.0, 2.4);
    let wp1 = Vec3::new(9.5, 2.0, 3.6);
    let drone_id = s.spawn_patrol_drone(&[wp0, wp1], 4.0);
    assert_eq!(s.active_drone_count(), 1);
    assert_eq!(s.drone_views().len(), 1);
    assert_eq!(s.drone_views()[0].hp, 3);
    assert!(!s.drone_views()[0].is_carrier);

    // 1. Step 0.5 s: telegraph must have started and be ramping, no shot yet.
    hands.run(&mut s, 0.5);
    assert!(
        hands
            .events
            .iter()
            .any(|e| matches!(e, Event::DroneTelegraph { drone, .. } if *drone == drone_id)),
        "expected DroneTelegraph event during first 0.5 s"
    );
    assert_eq!(
        hands.count(|e| matches!(e, Event::DroneShot { .. })),
        0,
        "drone must not fire before 1.0 s telegraph completes"
    );
    let mid_view = &s.drone_views()[0];
    assert!(
        mid_view.telegraph > 0.35 && mid_view.telegraph < 0.75,
        "telegraph should be ramping midway through 1.0 s, got {}",
        mid_view.telegraph
    );

    // 2. Step another 0.6 s (1.1 s total): drone fires a slow stun orb.
    hands.run(&mut s, 0.6);
    assert_eq!(
        hands.count(|e| matches!(e, Event::DroneShot { drone, .. } if *drone == drone_id)),
        1,
        "expected DroneShot after 1.0 s telegraph"
    );
    assert_eq!(s.stun_orb_views().len(), 1, "one live stun orb expected");

    // Verify stun orb speed is <= 4.0 m/s and moving toward the player's head.
    let head_pos = head_at(LANE).position;
    let p0 = s.stun_orb_views()[0].pos;
    let t0 = s.time();
    hands.run(&mut s, 0.2);
    let p1 = s.stun_orb_views()[0].pos;
    let t1 = s.time();
    let orb_speed = (p1 - p0).length() / (t1 - t0);
    assert!(
        orb_speed > 2.5 && orb_speed <= 4.0,
        "stun orb speed must be slow and <= 4.0 m/s, got {orb_speed:.2}"
    );
    assert!(
        (p1 - head_pos).length() < (p0 - head_pos).length(),
        "stun orb must travel toward player head"
    );

    // 3. Shoot the incoming stun orb out of the air.
    let muzzle_at = Vec3::new(5.6, 1.45, 3.0);
    track_and_shoot(
        &mut hands,
        &mut s,
        muzzle_at,
        |sim| {
            sim.stun_orb_views()
                .first()
                .map_or(Vec3::new(8.0, 1.8, 3.0), |o| o.pos)
        },
        0.15,
    );
    assert_eq!(
        hands.count(|e| matches!(e, Event::OrbShot { .. })),
        1,
        "shooting the stun orb must emit Event::OrbShot"
    );
    assert!(
        s.stun_orb_views().is_empty(),
        "shot stun orb must be despawned"
    );

    // 4. Three pistol hits destroy the patrol drone into debris.
    for expected_hp in [2u32, 1, 0] {
        track_and_shoot(
            &mut hands,
            &mut s,
            muzzle_at,
            |sim| sim.drone_views().first().map_or(wp0, |d| d.pose.position),
            0.15,
        );
        if expected_hp > 0 {
            assert!(
                hands.events.contains(&Event::DroneHit {
                    drone: drone_id,
                    hp: expected_hp
                }),
                "expected DroneHit hp={expected_hp}, events={:?}",
                hands.events
            );
            assert_eq!(s.drone_views()[0].hp, expected_hp);
        } else {
            assert!(
                hands.events.iter().any(
                    |e| matches!(e, Event::DroneDestroyed { drone, .. } if *drone == drone_id)
                ),
                "expected DroneDestroyed on 3rd hit"
            );
        }
    }
    assert_eq!(s.active_drone_count(), 0);
    assert!(s.drone_views().is_empty());
    assert!(
        s.live_debris_count() > 0,
        "destroyed patrol drone must burst into debris"
    );
}

#[test]
fn g2_carrier_weak_points_and_shield_stun_wave_restart() {
    let mut s = Sim::new(Tuning::default());
    let (mut hands, _gun) = armed(&mut s);
    hands.station = LANE;

    // Part A: Carrier drone with 3 shootable weak points.
    let carrier_wp = Vec3::new(9.2, 2.1, 3.0);
    s.spawn_carrier_drone(&[carrier_wp], 15.0);
    assert_eq!(s.active_drone_count(), 1);
    {
        let views = s.drone_views();
        assert_eq!(views.len(), 1);
        assert!(views[0].is_carrier);
        assert_eq!(views[0].weak_points.len(), 3);
        assert_eq!(views[0].hp, 3);
    }

    let muzzle_at = Vec3::new(5.6, 1.45, 3.0);
    for expected_remaining in [2u32, 1, 0] {
        track_and_shoot(
            &mut hands,
            &mut s,
            muzzle_at,
            |sim| {
                sim.drone_views()
                    .first()
                    .and_then(|d| d.weak_points.first().copied())
                    .unwrap_or(carrier_wp)
            },
            0.18,
        );
        assert!(
            hands.events.iter().any(|e| matches!(
                e,
                Event::CarrierWeakPoint { remaining, .. } if *remaining == expected_remaining
            )),
            "expected CarrierWeakPoint remaining={expected_remaining}, events={:?}",
            hands.events
        );
    }
    assert!(
        hands
            .events
            .iter()
            .any(|e| matches!(e, Event::CarrierDestroyed { .. })),
        "destroying all 3 weak points must emit CarrierDestroyed"
    );
    assert_eq!(s.active_drone_count(), 0);
    assert!(s.drone_views().is_empty());
    assert!(s.live_debris_count() > 0);

    // Part B: Stun orbs drain wrist shield 3 -> 2 -> 1 -> 0 -> PlayerStunned ->
    // 3 s recovery restores shield and restarts surviving wave drones.
    s.clear_drones();
    hands.events.clear();
    assert_eq!(s.shield(), 3);
    assert!(!s.is_player_stunned());

    let start_wp = Vec3::new(7.4, 1.6, 3.0);
    let end_wp = Vec3::new(7.4, 1.6, 4.6);
    let patrol = s.spawn_patrol_drone(&[start_wp, end_wp], 0.2);

    // Damage the patrol drone once (hp 3 -> 2) so we can verify wave restart restores full HP.
    track_and_shoot(
        &mut hands,
        &mut s,
        muzzle_at,
        |sim| sim.drone_views()[0].pose.position,
        0.12,
    );
    assert_eq!(s.drone_views()[0].hp, 2);

    // Stand still and let 3 stun orbs drain shield 3 -> 2 -> 1 -> 0.
    let mut elapsed = 0.0;
    while !s.is_player_stunned() && elapsed < 10.0 {
        hands.run(&mut s, 0.1);
        elapsed += 0.1;
    }
    assert!(
        s.is_player_stunned(),
        "3 orb hits should stun player within 10 s; shield={}, events={:?}",
        s.shield(),
        hands.events
    );
    assert_eq!(s.shield(), 0);
    assert!(s.minigame_view(MinigameId::Gun).stunned);

    let shield_hits: Vec<u32> = hands
        .events
        .iter()
        .filter_map(|e| match *e {
            Event::ShieldHit { remaining } => Some(remaining),
            _ => None,
        })
        .collect();
    assert_eq!(
        shield_hits,
        vec![2, 1, 0],
        "shield must drain cleanly 3->2->1->0"
    );
    assert_eq!(
        hands.count(|e| matches!(e, Event::PlayerStunned)),
        1,
        "PlayerStunned must emit once on shield reaching 0"
    );

    // Halfway through the 3 s stun: still stunned and shield still 0.
    hands.run(&mut s, 2.0);
    assert!(s.is_player_stunned(), "must still be stunned at 2.0 s");
    assert_eq!(s.shield(), 0);

    // Past 3.0 s total: stun clears, shield restored to 3, orbs cleared, drone reset.
    hands.run(&mut s, 1.2);
    assert!(!s.is_player_stunned(), "stun must clear after 3.0 s");
    assert!(!s.minigame_view(MinigameId::Gun).stunned);
    assert_eq!(s.shield(), 3, "shield must restore to max_shield (3)");
    assert!(
        s.stun_orb_views().is_empty(),
        "active orbs must clear on stun recovery"
    );
    assert_eq!(s.active_drone_count(), 1);
    let restarted = &s.drone_views()[0];
    assert_eq!(
        restarted.hp, 3,
        "surviving wave drone {patrol} must reset to full HP on wave restart"
    );
    let horiz_dist = Vec3::new(
        restarted.pose.position.x - start_wp.x,
        0.0,
        restarted.pose.position.z - start_wp.z,
    )
    .length();
    assert!(
        horiz_dist < 0.6,
        "restarted drone should be back near start waypoint {start_wp}, got {}",
        restarted.pose.position
    );
}
