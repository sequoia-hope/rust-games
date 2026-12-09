//! Phase 2 Tasks B1 (flaming arrows & fire spread) and B2 (rope arrows,
//! drawbridge pull, loose-prop RopeJoint pull, and ziplines).

mod common;

use common::*;
use vp_sim::model::{self, Model};
use vp_sim::room::{ARCHERY, ARCHERY_SPOT, PropKind, PropSpawn};
use vp_sim::script::{hand, head_at};
use vp_sim::{Event, LEFT, Pose, Quat, RIGHT, Sim, Tuning, Vec3, facing};

/// A rotation that points -Z along `d`, its Y as near up as it goes.
fn toward(d: Vec3) -> Quat {
    let d = d.normalize();
    facing(d.x.atan2(-d.z)) * Quat::from_rotation_x(d.y.asin())
}

/// The controller pose that holds model `m` (held in hand `h`) at `pose`.
fn holding(m: Model, h: usize, pose: Pose) -> Pose {
    pose.then(m.grip(h).unwrap().inverse())
}

/// The bow's pose, held out ahead of the eyes, aimed along `d`.
fn bow_aimed(d: Vec3) -> Pose {
    let eye = head_at(ARCHERY).position;
    let r = toward(d);
    Pose::new(eye - Vec3::Y * 0.1 + r * Vec3::new(0.0, 0.0, -0.55), r)
}

/// Gravity-compensated aim direction from the bow stand toward `target`.
fn aim_at(target: Vec3, draw: f32) -> Vec3 {
    let eye = head_at(ARCHERY).position;
    let rough_dir = (target - (eye - Vec3::Y * 0.1)).normalize();
    let launch = bow_aimed(rough_dir).position;
    let dist = (target - launch).length();
    let speed = model::ARROW_SPEED * (draw.min(model::DRAW_MAX) / model::DRAW_MAX);
    let flight = dist / speed.max(1.0);
    let mut goal = target;
    goal.y += 0.5 * 9.81 * flight * flight;
    (goal - launch).normalize()
}

/// Helper to spawn a prop at the archery station.
fn spawn_archery(s: &mut Sim, kind: PropKind, at: Vec3, stashed: bool) -> usize {
    s.spawn_bow_prop(PropSpawn {
        kind,
        at,
        yaw: 0.0,
        turn: Quat::IDENTITY,
        stashed,
        station: ARCHERY,
        color: [180, 120, 70],
    })
}

/// Draws an arrow (or rope arrow if `want_rope`) from the quiver, nocks it on
/// `bow` (already held in LEFT), and draws to `draw`.
fn draw_and_nock(
    hands: &mut Hands,
    s: &mut Sim,
    bow: usize,
    d: Vec3,
    draw: f32,
    want_rope: bool,
) -> usize {
    hands.glide(s, LEFT, holding(Model::Bow, LEFT, bow_aimed(d)), 0.4);
    hands.run(s, 0.15);
    let r = hand(ARCHERY, Vec3::ZERO, 0.0, 0.0).rotation;
    hands.glide(s, RIGHT, over_shoulder_at(ARCHERY, RIGHT, r), 0.35);
    hands.button[LEFT] = want_rope;
    hands.grip[RIGHT] = 1.0;
    hands.run(s, 0.1);
    hands.button[LEFT] = false;
    let arrow = s.holding(RIGHT).expect("an arrow from the quiver");
    let expected = if want_rope {
        PropKind::Model(Model::RopeArrow)
    } else {
        PropKind::Model(Model::Arrow)
    };
    assert_eq!(s.prop_kind(arrow), expected, "unexpected arrow model drawn");

    let bp = s.prop_pose(bow);
    let arrow_model = if want_rope {
        Model::RopeArrow
    } else {
        Model::Arrow
    };
    let at = |back: f32| holding(arrow_model, RIGHT, bp.then(model::nocked(back)));
    hands.glide(s, RIGHT, at(0.15), 0.3);
    hands.glide(s, RIGHT, at(0.0), 0.25);
    assert!(
        s.nocked_on(bow)
            .is_some_and(|(a, h, _)| a == arrow && h == RIGHT),
        "arrow should be nocked on bow"
    );
    hands.glide(s, RIGHT, at(draw), 0.4);
    hands.run(s, 0.15);
    arrow
}

/// The bow hand comes down to the line where it leaves the belt's reel
/// (its grip mark) and closes: the bow goes onto the back for as long as
/// that hand is on the line (P29), so both hands can haul without the bow
/// being put down.
fn drop_bow(hands: &mut Hands, s: &mut Sim) {
    let bow = s.holding(LEFT).expect("the bow is in the left hand");
    hands.grip[LEFT] = 0.0;
    let mark = s
        .rope_views()
        .into_iter()
        .find_map(|rv| rv.tail)
        .expect("a line to haul");
    let r = hand(ARCHERY, Vec3::ZERO, 0.0, 0.0).rotation;
    hands.glide(s, LEFT, Pose::new(mark - r * vp_sim::GRAB_POINT, r), 0.3);
    hands.run(s, 0.05);
    hands.grip[LEFT] = 1.0;
    hands.run(s, 0.5);
    assert_eq!(s.slung_bow(), Some(bow), "the bow is slung while it hauls");
    assert!(
        s.holding(LEFT).is_none(),
        "the bow hand is free for the line"
    );
    hands.grip[LEFT] = 0.0;
    hands.run(s, 0.1);
}

/// Performs one pull stroke with hand `h` on the first rope tail found in
/// `rope_views()`. A line whose work is done has come off (the bridge is
/// down): then there is nothing to pull.
fn pull_rope_stroke(hands: &mut Hands, s: &mut Sim, h: usize, pull_back: Vec3) {
    let Some(tail) = s.rope_views().into_iter().find_map(|rv| rv.tail) else {
        return;
    };
    let r = hand(ARCHERY, Vec3::ZERO, 0.0, 0.0).rotation;
    let pose_at = |palm: Vec3| Pose::new(palm - r * vp_sim::GRAB_POINT, r);
    hands.grip[h] = 0.0;
    hands.glide(s, h, pose_at(tail), 0.25);
    hands.grip[h] = 1.0;
    hands.run(s, 0.05);
    hands.glide(s, h, pose_at(tail + pull_back), 0.35);
    hands.grip[h] = 0.0;
    hands.run(s, 0.05);
}

#[test]
fn b1_held_and_nocked_arrow_ignites_in_fire_and_lasts_20s() {
    let mut s = Sim::new(Tuning::default());
    let mut hands = Hands::at(ARCHERY);
    let bow = find_at(&s, ARCHERY, Model::Bow);
    hands.take(&mut s, LEFT, bow);
    hands.grip[LEFT] = 0.0;
    hands.glide(
        &mut s,
        LEFT,
        holding(Model::Bow, LEFT, bow_aimed(Vec3::Z)),
        0.4,
    );
    hands.run(&mut s, 0.15);

    // Draw a standard arrow into the right hand (held, NOT yet nocked).
    let r = hand(ARCHERY, Vec3::ZERO, 0.0, 0.0).rotation;
    hands.glide(&mut s, RIGHT, over_shoulder_at(ARCHERY, RIGHT, r), 0.35);
    hands.grip[RIGHT] = 1.0;
    hands.run(&mut s, 0.1);
    let held_arrow = s.holding(RIGHT).expect("arrow in right hand");

    // Hold the arrow out in front and place an INACTIVE fire source at its tip first.
    let hold_pose = Pose::new(ARCHERY_SPOT + Vec3::new(0.25, 1.35, 0.55), r);
    hands.glide(&mut s, RIGHT, hold_pose, 0.3);
    hands.run(&mut s, 0.1);
    let tip = s
        .prop_pose(held_arrow)
        .apply(Vec3::NEG_Z * model::ARROW_HALF);
    let fire_idx = s.add_fire_source(tip, 0.20, false);

    // Inactive fire source must not ignite the arrow.
    hands.run(&mut s, 0.7);
    assert!(
        !s.is_arrow_burning(held_arrow),
        "inactive fire source must not ignite arrow"
    );

    // Activate fire source: after 0.3 s still not ignited, after 0.6 s total it ignites!
    s.set_fire_source_active(fire_idx, true);
    hands.run(&mut s, 0.3);
    assert!(
        !s.is_arrow_burning(held_arrow),
        "arrow must require 0.5 s in heat before igniting"
    );
    hands.run(&mut s, 0.35);
    assert!(
        s.is_arrow_burning(held_arrow),
        "held arrow should ignite after 0.5 s in active fire"
    );
    assert!(
        hands
            .events
            .iter()
            .any(|e| matches!(*e, Event::ArrowIgnite { arrow } if arrow == held_arrow)),
        "expected Event::ArrowIgnite for held arrow"
    );
    assert!(
        s.flame_views().len() >= 2,
        "expected both fire source and burning arrow in flame_views()"
    );

    // Move the arrow out of the fire source and verify it stays lit ~20 s then extinguishes.
    let away_pose = Pose::new(ARCHERY_SPOT + Vec3::new(-0.35, 1.35, 0.35), r);
    hands.glide(&mut s, RIGHT, away_pose, 0.2);
    hands.run(&mut s, 18.0);
    assert!(
        s.is_arrow_burning(held_arrow),
        "burning arrow should still be lit at ~18.5 s"
    );
    hands.run(&mut s, 2.5);
    assert!(
        !s.is_arrow_burning(held_arrow),
        "burning arrow should extinguish after 20 s"
    );
    assert!(
        hands
            .events
            .iter()
            .any(|e| matches!(*e, Event::ArrowExtinguish { arrow } if arrow == held_arrow)),
        "expected Event::ArrowExtinguish after 20 s"
    );

    // Release the first arrow and test igniting a NOCKED arrow on the bow.
    hands.grip[RIGHT] = 0.0;
    hands.run(&mut s, 0.1);
    s.set_fire_source_active(fire_idx, false);
    let nocked_arrow = draw_and_nock(&mut hands, &mut s, bow, Vec3::Z, 0.25, false);
    let nocked_tip = s
        .prop_pose(nocked_arrow)
        .apply(Vec3::NEG_Z * model::ARROW_HALF);
    s.add_fire_source(nocked_tip, 0.22, true);
    hands.run(&mut s, 0.65);
    assert!(
        s.is_arrow_burning(nocked_arrow),
        "nocked arrow should ignite after 0.5 s in active fire"
    );
    assert!(
        hands
            .events
            .iter()
            .any(|e| matches!(*e, Event::ArrowIgnite { arrow } if arrow == nocked_arrow)),
        "expected Event::ArrowIgnite for nocked arrow"
    );
}

#[test]
fn b1_flaming_arrow_ignites_03m_spreads_10m_15s_and_collapses() {
    let mut s = Sim::new(Tuning::default());
    let mut hands = Hands::at(ARCHERY);

    let y_k = Model::Kindling.rest_height() + 0.002;
    let pos_a = Vec3::new(ARCHERY_SPOT.x, y_k, ARCHERY_SPOT.z + 4.5);
    // 0.85 m away -> within 1.0 m spread radius.
    let pos_b = pos_a + Vec3::new(0.85, 0.0, 0.0);
    // Beacon 0.90 m from kindling B -> spreads to beacon after another 1.5 s.
    let pos_beacon = Vec3::new(pos_b.x + 0.90, Model::Beacon.rest_height() + 0.002, pos_b.z);
    // Far kindling 2.6 m away from A in -X -> outside 1.0 m spread radius.
    let pos_far = pos_a + Vec3::new(-2.6, 0.0, 0.0);

    let kindling_a = spawn_archery(&mut s, PropKind::Model(Model::Kindling), pos_a, false);
    let kindling_b = spawn_archery(&mut s, PropKind::Model(Model::Kindling), pos_b, false);
    let beacon = spawn_archery(&mut s, PropKind::Model(Model::Beacon), pos_beacon, false);
    let kindling_far = spawn_archery(&mut s, PropKind::Model(Model::Kindling), pos_far, false);

    s.register_flammable(kindling_a, 3.0, None);
    s.register_flammable(kindling_b, 3.5, None);
    s.register_flammable(beacon, 0.0, Some(0));
    s.register_flammable(kindling_far, 3.0, None);

    let bow = find_at(&s, ARCHERY, Model::Bow);
    hands.take(&mut s, LEFT, bow);
    hands.grip[LEFT] = 0.0;

    let draw = 0.45;
    let aim = aim_at(pos_a, draw);
    let arrow = draw_and_nock(&mut hands, &mut s, bow, aim, draw, false);

    // Ignite the nocked arrow using a fire source at its tip.
    let tip = s.prop_pose(arrow).apply(Vec3::NEG_Z * model::ARROW_HALF);
    let brazier = s.add_fire_source(tip, 0.25, true);
    hands.run(&mut s, 0.65);
    assert!(s.is_arrow_burning(arrow), "arrow lit before loosing");
    s.set_fire_source_active(brazier, false);

    // Loose the flaming arrow into kindling A.
    hands.grip[RIGHT] = 0.0;
    hands.run(&mut s, 0.45);
    assert!(
        s.is_prop_burning(kindling_a),
        "flaming arrow hit should ignite kindling A: events={:?}",
        hands.events
    );
    assert!(
        hands
            .events
            .iter()
            .any(|e| matches!(*e, Event::Ignite { prop } if prop == kindling_a))
    );
    assert!(
        !s.is_prop_burning(kindling_b),
        "kindling B should not ignite before 1.5 s spread delay"
    );

    // Wait 1.0 s: still before 1.5 s spread time.
    hands.run(&mut s, 0.8);
    assert!(
        !s.is_prop_burning(kindling_b),
        "kindling B should still be unlit before 1.5 s"
    );

    // Wait past 1.5 s total burn time on A -> fire spreads to B, and A is blackening.
    hands.run(&mut s, 0.9);
    assert!(
        s.is_prop_burning(kindling_b),
        "fire should spread 0.85 m to kindling B after 1.5 s"
    );
    let views = s.prop_views();
    assert!(views[kindling_a].burning);
    assert!(
        views[kindling_a].burn_progress > 0.3 && views[kindling_a].burn_progress < 1.0,
        "expected partial blackening progress, got {}",
        views[kindling_a].burn_progress
    );

    // Wait past 3.0 s total -> kindling A collapses and hides; B spreads to beacon.
    hands.run(&mut s, 2.0);
    assert!(
        s.is_prop_collapsed(kindling_a),
        "kindling A should collapse after 3.0 s"
    );
    assert!(!s.is_prop_burning(kindling_a));
    assert!(s.is_stashed(kindling_a), "collapsed prop should be hidden");
    assert!(
        hands
            .events
            .iter()
            .any(|e| matches!(*e, Event::BurnCollapse { prop } if prop == kindling_a))
    );
    assert!(
        s.is_prop_burning(beacon),
        "fire should spread from kindling B to nearby beacon"
    );
    assert!(!s.is_prop_collapsed(beacon), "beacon must never collapse");
    assert!(
        hands
            .events
            .iter()
            .any(|e| matches!(*e, Event::BeaconLit { beacon: 0 })),
        "expected Event::BeaconLit {{ beacon: 0 }}"
    );
    assert!(
        !s.flame_views().is_empty(),
        "lit beacon should produce a permanent flame view"
    );
    assert!(
        !s.is_prop_burning(kindling_far) && !s.is_prop_collapsed(kindling_far),
        "far kindling (> 1.0 m away) must remain unlit"
    );
}

#[test]
fn b2_rope_arrow_quiver_button_and_drawbridge_pull() {
    let mut s = Sim::new(Tuning::default());
    let mut hands = Hands::at(ARCHERY);

    // Spawn two stashed rope arrows in the archery quiver.
    spawn_archery(
        &mut s,
        PropKind::Model(Model::RopeArrow),
        ARCHERY_SPOT + Vec3::Y,
        true,
    );
    spawn_archery(
        &mut s,
        PropKind::Model(Model::RopeArrow),
        ARCHERY_SPOT + Vec3::Y,
        true,
    );

    // Spawn a raised drawbridge ahead of the archery stand (zero is flat along -Z,
    // hinge at +Z, so when raised at start=1.32 it stands upright facing the player).
    let bridge_zero = Vec3::new(ARCHERY_SPOT.x, 0.25, ARCHERY_SPOT.z + 5.0);
    let drawbridge = spawn_archery(
        &mut s,
        PropKind::Model(Model::Drawbridge),
        bridge_zero,
        false,
    );

    // Spawn a loose dynamic wooden crate to test Rapier RopeJoint pulling.
    let crate_pos = Vec3::new(
        ARCHERY_SPOT.x - 1.8,
        Model::Crate.rest_height() + 0.002,
        ARCHERY_SPOT.z + 4.5,
    );
    let crate_prop = spawn_archery(&mut s, PropKind::Model(Model::Crate), crate_pos, false);

    // Step briefly and confirm the drawbridge stays raised upright before pulling.
    hands.run(&mut s, 0.15);
    let initial_x = s.prop_views()[drawbridge].x.expect("fixture x");
    assert!(
        initial_x > 1.2,
        "drawbridge should remain raised before pulling, got x={initial_x}"
    );

    // Take bow in LEFT hand, hold bow-hand face button, draw Model::RopeArrow from quiver.
    let bow = find_at(&s, ARCHERY, Model::Bow);
    hands.take(&mut s, LEFT, bow);
    hands.grip[LEFT] = 0.0;

    let bridge_target = s.prop_pose(drawbridge).position;
    let draw = 0.45;
    let rope_arrow = draw_and_nock(
        &mut hands,
        &mut s,
        bow,
        aim_at(bridge_target, draw),
        draw,
        true,
    );
    assert_eq!(s.prop_kind(rope_arrow), PropKind::Model(Model::RopeArrow));

    // Loose rope arrow at the drawbridge.
    hands.grip[RIGHT] = 0.0;
    hands.run(&mut s, 0.03);
    assert!(
        s.rope_views().iter().any(|rv| rv.points.len() == 12),
        "in-flight rope arrow should produce a 12-point trailing rope view"
    );
    hands.run(&mut s, 0.4);
    assert!(
        hands
            .events
            .iter()
            .any(|e| matches!(*e, Event::RopeAttach { arrow, target: Some(t) } if arrow == rope_arrow && t == drawbridge)),
        "expected RopeAttach on drawbridge: {:?}",
        hands.events
    );
    assert!(s.rope_count() >= 1);

    let rope_view = s
        .rope_views()
        .into_iter()
        .find(|rv| rv.tail.is_some())
        .expect("attached pull rope view");
    assert_eq!(rope_view.points.len(), 12);
    let chord_mid_y = 0.5 * (rope_view.points[0].y + rope_view.points[11].y);
    assert!(
        rope_view.points[6].y < chord_mid_y,
        "rope midpoint should sag downward (-Y)"
    );

    // Drop bow and pull hand-over-hand (alternating RIGHT, LEFT, RIGHT, LEFT) to lower drawbridge.
    drop_bow(&mut hands, &mut s);
    let pull_dir = Vec3::new(0.0, 0.0, -0.35);
    pull_rope_stroke(&mut hands, &mut s, RIGHT, pull_dir);
    pull_rope_stroke(&mut hands, &mut s, LEFT, pull_dir);
    pull_rope_stroke(&mut hands, &mut s, RIGHT, pull_dir);
    pull_rope_stroke(&mut hands, &mut s, LEFT, pull_dir);

    assert!(
        hands
            .events
            .iter()
            .any(|e| matches!(*e, Event::RopePull { .. })),
        "expected Event::RopePull during hand-over-hand pulling"
    );
    assert!(
        hands
            .events
            .iter()
            .any(|e| matches!(*e, Event::DrawbridgeDown { prop } if prop == drawbridge)),
        "expected Event::DrawbridgeDown after hand-over-hand pulls; x={:?}",
        s.prop_views()[drawbridge].x
    );
    let final_x = s.prop_views()[drawbridge].x.expect("fixture x");
    assert!(
        final_x.abs() < 1e-3,
        "drawbridge should latch flat at x=0.0, got {final_x}"
    );

    // Now shoot a second rope arrow at the loose dynamic crate and pull it closer via RopeJoint.
    // The bow came back off the back to the hand that slung it.
    hands.run(&mut s, 0.5);
    assert_eq!(s.holding(LEFT), Some(bow), "the slung bow is back in hand");
    let crate_before = s.prop_pose(crate_prop).position;
    let dist_before = (crate_before - head_at(ARCHERY).position).length();
    let rope_arrow2 = draw_and_nock(
        &mut hands,
        &mut s,
        bow,
        aim_at(crate_before, draw),
        draw,
        true,
    );
    hands.grip[RIGHT] = 0.0;
    hands.run(&mut s, 0.4);
    assert!(
        hands
            .events
            .iter()
            .any(|e| matches!(*e, Event::RopeAttach { arrow, target: Some(t) } if arrow == rope_arrow2 && t == crate_prop)),
        "expected RopeAttach on loose crate: {:?}",
        hands.events
    );

    drop_bow(&mut hands, &mut s);
    // Pull the crate's rope (the newest rope tail in rope_views()).
    for &h in &[RIGHT, LEFT, RIGHT] {
        let tail = s
            .rope_views()
            .into_iter()
            .filter_map(|rv| rv.tail)
            .next_back()
            .expect("crate rope tail");
        let away = head_at(ARCHERY).position - s.prop_pose(crate_prop).position;
        let pull_vec = Vec3::new(away.x, 0.0, away.z).normalize() * 0.35;
        let r = hand(ARCHERY, Vec3::ZERO, 0.0, 0.0).rotation;
        let pose_at = |palm: Vec3| Pose::new(palm - r * vp_sim::GRAB_POINT, r);
        hands.grip[h] = 0.0;
        hands.glide(&mut s, h, pose_at(tail), 0.25);
        hands.grip[h] = 1.0;
        hands.run(&mut s, 0.05);
        hands.glide(&mut s, h, pose_at(tail + pull_vec), 0.35);
        hands.grip[h] = 0.0;
        hands.run(&mut s, 0.1);
    }
    hands.run(&mut s, 0.3);
    let crate_after = s.prop_pose(crate_prop).position;
    let dist_after = (crate_after - head_at(ARCHERY).position).length();
    assert!(
        dist_after < dist_before - 0.3,
        "loose crate should be pulled closer by RopeJoint (before={dist_before:.2}, after={dist_after:.2})"
    );
}

#[test]
fn b2_rope_arrow_zipline_rig_and_two_hand_start() {
    let mut s = Sim::new(Tuning::default());
    let mut hands = Hands::at(ARCHERY);

    spawn_archery(
        &mut s,
        PropKind::Model(Model::RopeArrow),
        ARCHERY_SPOT + Vec3::Y,
        true,
    );

    // Start post right in front of the player at chest/head reach; end post 7.5 m ahead.
    let start_post = ARCHERY_SPOT + Vec3::new(0.0, 1.45, 0.55);
    let end_post = ARCHERY_SPOT + Vec3::new(0.0, 1.05, 7.5);
    let post_prop = spawn_archery(
        &mut s,
        PropKind::Model(Model::RopePost),
        Vec3::new(
            end_post.x,
            Model::RopePost.rest_height() + 0.002,
            end_post.z,
        ),
        false,
    );
    let zip = s.register_zipline_posts(start_post, end_post);
    assert!(!s.is_zipline_rigged(zip));

    let bow = find_at(&s, ARCHERY, Model::Bow);
    hands.take(&mut s, LEFT, bow);
    hands.grip[LEFT] = 0.0;

    let draw = 0.5;
    let target = s.prop_pose(post_prop).position + Vec3::Y * 0.25;
    let rope_arrow = draw_and_nock(&mut hands, &mut s, bow, aim_at(target, draw), draw, true);
    hands.grip[RIGHT] = 0.0;
    hands.run(&mut s, 0.5);

    assert!(
        s.is_zipline_rigged(zip),
        "zipline should be rigged after rope arrow hits end post; events={:?}",
        hands.events
    );
    assert!(
        hands
            .events
            .iter()
            .any(|e| matches!(*e, Event::ZiplineRigged { zipline } if zipline == zip)),
        "expected Event::ZiplineRigged"
    );
    assert!(
        hands
            .events
            .iter()
            .any(|e| matches!(*e, Event::RopeAttach { arrow, .. } if arrow == rope_arrow)),
        "expected Event::RopeAttach on zipline rig"
    );

    let zip_view = s
        .rope_views()
        .into_iter()
        .find(|rv| rv.is_zipline)
        .expect("rigged zipline view");
    assert_eq!(zip_view.points.len(), 12);
    assert!(zip_view.taut);
    let mid_chord_y = 0.5 * (start_post.y + end_post.y);
    assert!(
        zip_view.points[6].y < mid_chord_y,
        "zipline curve should sag slightly below chord"
    );

    // Reach up with BOTH hands to grab the rigged zipline segment and trigger
    // ZiplineStart; the bow hand's bow goes on the back for the ride.
    let bow = s.holding(LEFT).expect("bow in the left hand");
    let r = hand(ARCHERY, Vec3::ZERO, 0.0, 0.0).rotation;
    let grab_l = start_post.lerp(end_post, 0.02) + Vec3::new(-0.08, 0.0, 0.0);
    let grab_r = start_post.lerp(end_post, 0.02) + Vec3::new(0.08, 0.0, 0.0);
    hands.glide(
        &mut s,
        LEFT,
        Pose::new(grab_l - r * vp_sim::GRAB_POINT, r),
        0.3,
    );
    hands.glide(
        &mut s,
        RIGHT,
        Pose::new(grab_r - r * vp_sim::GRAB_POINT, r),
        0.3,
    );
    hands.grip[LEFT] = 1.0;
    hands.grip[RIGHT] = 1.0;
    hands.run(&mut s, 0.4);

    let starts: Vec<(Vec3, Vec3)> = hands
        .events
        .iter()
        .filter_map(|e| match *e {
            Event::ZiplineStart { from, to } => Some((from, to)),
            _ => None,
        })
        .collect();
    assert_eq!(
        starts.len(),
        1,
        "two-hand grab should emit ZiplineStart exactly once within cooldown: {starts:?}"
    );
    assert_eq!(starts[0], (start_post, end_post));
    assert_eq!(s.slung_bow(), Some(bow), "the bow rides on the back");
}
