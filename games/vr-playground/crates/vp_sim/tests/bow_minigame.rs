//! Phase 3 Task M1: Beacon Ridge bow story minigame integration tests
//! (`m1_beacon_ridge_full_playthrough`, `r1_maren_nonviolence`,
//! `f3_beacon_ridge_floors_and_distance`).

mod common;

use common::armed;
use vp_sim::area::{
    AreaId, BOW_ORIGIN, BOW_START_SPOT, BOW_STATION, FIELD_EXIT, FIELD_LOCAL, FIELD_Y, MAREN_POS,
    MID_RIDGE_LOCAL,
};
use vp_sim::bow_area::{
    BEACON_POSITIONS, BRAZIER_FIRE_POS, FIELD_FIRE_POS, FIELD_ROPE_POST_POS, LEDGE_SHELF_POS,
    LEDGE_TORCH_POS, RESET_BUTTON_AT, START_BUTTON_AT, WATCHTOWER_DRAWER_AT, WATCHTOWER_LEVER_AT,
    ZIPLINE_END_POST, ZIPLINE_START_POST,
};
use vp_sim::minigame::{CharacterId, MinigameId, MinigameState};
use vp_sim::model::{self, Model};
use vp_sim::room::{BOW_BUTTON_RESET, BOW_BUTTON_START, PropKind};
use vp_sim::script::{FRAME, hand, input};
use vp_sim::teleport::Refusal;
use vp_sim::{Event, LEFT, Pose, Quat, RIGHT, Sim, Tuning, Vec3, facing};

/// A rotation that points -Z along `d`, keeping +Y as close to world up as possible.
fn toward(d: Vec3) -> Quat {
    let d = d.normalize();
    facing(d.x.atan2(-d.z)) * Quat::from_rotation_x(d.y.asin())
}

/// Controller hand pose that holds model `m` (in hand `h`) at world `pose`.
fn holding(m: Model, h: usize, pose: Pose) -> Pose {
    pose.then(m.grip(h).unwrap().inverse())
}

/// Hand pose that puts the hand's `GRAB_POINT` at world `palm` with rotation `rot`.
fn palm_pose(palm: Vec3, rot: Quat) -> Pose {
    Pose::new(palm - rot * vp_sim::GRAB_POINT, rot)
}

/// Scripted VR player whose standing position (`feet`) can teleport around Beacon Ridge.
struct Rig {
    feet: Vec3,
    yaw: f32,
    pose: [Pose; 2],
    grip: [f32; 2],
    trigger: [f32; 2],
    button: [bool; 2],
    events: Vec<Event>,
}

impl Rig {
    fn at(feet: Vec3, yaw: f32) -> Self {
        let r = facing(yaw);
        let head = Pose::new(feet + Vec3::Y * 1.6, r);
        Self {
            feet,
            yaw,
            pose: [
                Pose::new(head.apply(Vec3::new(-0.25, -0.55, -0.20)), r),
                Pose::new(head.apply(Vec3::new(0.25, -0.55, -0.20)), r),
            ],
            grip: [0.0; 2],
            trigger: [0.0; 2],
            button: [false; 2],
            events: Vec::new(),
        }
    }

    fn head(&self) -> Pose {
        Pose::new(self.feet + Vec3::Y * 1.6, facing(self.yaw))
    }

    fn hand_rot(&self) -> Quat {
        facing(self.yaw)
    }

    fn over_shoulder(&self, h: usize) -> Pose {
        let side = if h == RIGHT { 0.15 } else { -0.15 };
        let p = self.head().apply(Vec3::new(side, -0.1, 0.15));
        palm_pose(p, self.hand_rot())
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

    /// Teleports the player (and any held props) to `new_feet` via `Sim::shift`.
    fn teleport(&mut self, s: &mut Sim, new_feet: Vec3) {
        let delta = Pose::at(new_feet - self.feet);
        self.feet = new_feet;
        for h in 0..2 {
            self.pose[h] = delta.then(self.pose[h]);
        }
        s.shift(delta);
        self.run(s, 0.05);
    }

    /// Reaches down from above and grabs prop `p` with hand `h`.
    fn take(&mut self, s: &mut Sim, h: usize, p: usize) {
        let c = s.prop_pose(p).position;
        let r = self.hand_rot();
        let over = |up: f32| palm_pose(c + Vec3::Y * up, r);
        self.glide(s, h, over(0.14), 0.3);
        self.glide(s, h, over(0.03), 0.25);
        self.grip[h] = 1.0;
        self.run(s, 0.12);
        assert_eq!(
            s.holding(h),
            Some(p),
            "hand {h} failed to grab {}",
            s.prop_kind(p).name()
        );
        self.glide(s, h, over(0.24), 0.25);
    }

    /// Hand `h` lets go of the bow with a squeeze held a moment. Away
    /// from a rope that drops it; brought down to a line where it leaves
    /// the belt's reel, the bow goes onto the back while that hand is on
    /// the line (P29).
    fn drop_sticky(&mut self, s: &mut Sim, h: usize) {
        self.grip[h] = 0.0;
        if let Some(mark) = s.rope_views().into_iter().find_map(|rv| rv.tail) {
            let r = self.hand_rot();
            self.glide(s, h, palm_pose(mark, r), 0.3);
        }
        self.run(s, 0.05);
        self.grip[h] = 1.0;
        self.run(s, 0.5);
        assert!(s.holding(h).is_none(), "hand {h} should be empty");
        self.grip[h] = 0.0;
        self.run(s, 0.1);
    }

    /// Presses a push button whose base top is at `button_at` with hand `h`.
    fn push_button(&mut self, s: &mut Sim, h: usize, button_at: Vec3) {
        let r = self.hand_rot();
        let up = palm_pose(button_at + Vec3::Y * 0.12, r);
        let down = palm_pose(button_at, r);
        self.grip[h] = 0.0;
        self.glide(s, h, up, 0.2);
        self.glide(s, h, down, 0.3);
        self.run(s, 0.08);
        self.glide(s, h, up, 0.25);
    }

    /// Pose for the bow held out in front of the player's eyes aimed along `d`.
    fn bow_aimed(&self, d: Vec3) -> Pose {
        let eye = self.head().position;
        let r = toward(d);
        Pose::new(eye - Vec3::Y * 0.1 + r * Vec3::new(0.0, 0.0, -0.55), r)
    }

    /// Gravity-compensated aim vector from current stand toward `target`.
    fn aim_at(&self, target: Vec3, draw: f32) -> Vec3 {
        let eye = self.head().position;
        let rough = (target - (eye - Vec3::Y * 0.1)).normalize();
        let launch = self.bow_aimed(rough).position;
        let dist = (target - launch).length();
        let speed = model::ARROW_SPEED * (draw.min(model::DRAW_MAX) / model::DRAW_MAX);
        let flight = dist / speed.max(1.0);
        let mut goal = target;
        goal.y += 0.5 * 9.81 * flight * flight;
        (goal - launch).normalize()
    }

    /// Draws an arrow (or rope arrow when `want_rope`) from the quiver into `RIGHT`.
    fn draw_from_quiver(&mut self, s: &mut Sim, want_rope: bool) -> usize {
        self.glide(s, RIGHT, self.over_shoulder(RIGHT), 0.3);
        self.button[LEFT] = want_rope;
        self.grip[RIGHT] = 1.0;
        self.run(s, 0.1);
        self.button[LEFT] = false;
        let arrow = s.holding(RIGHT).expect("arrow drawn from quiver");
        let expected = if want_rope {
            PropKind::Model(Model::RopeArrow)
        } else {
            PropKind::Model(Model::Arrow)
        };
        assert_eq!(s.prop_kind(arrow), expected, "unexpected arrow kind");
        arrow
    }

    /// Holds a currently gripped arrow's tip inside `fire_pos` until it catches fire.
    fn ignite_held_arrow(&mut self, s: &mut Sim, arrow: usize, fire_pos: Vec3) {
        let r = self.hand_rot();
        // Arrow grip puts tip at `GRAB_POINT + Z * (0.02 - 2 * ARROW_HALF)`.
        let tip_in_hand = Model::Arrow
            .grip(RIGHT)
            .unwrap()
            .apply(Vec3::NEG_Z * model::ARROW_HALF);
        let pose = Pose::new(fire_pos - r * tip_in_hand, r);
        self.glide(s, RIGHT, pose, 0.3);
        self.run(s, 0.7);
        assert!(
            s.is_arrow_burning(arrow),
            "arrow should ignite in fire at {fire_pos:?}; tip was {:?}",
            s.prop_pose(arrow).apply(Vec3::NEG_Z * model::ARROW_HALF)
        );
    }

    /// Nocks a held arrow onto `bow` (held in `LEFT`), draws to `draw`, and looses it.
    fn nock_draw_and_loose(
        &mut self,
        s: &mut Sim,
        bow: usize,
        arrow: usize,
        target: Vec3,
        draw: f32,
    ) {
        let dir = self.aim_at(target, draw);
        self.glide(
            s,
            LEFT,
            holding(Model::Bow, LEFT, self.bow_aimed(dir)),
            0.35,
        );
        self.run(s, 0.1);
        let bp = s.prop_pose(bow);
        let arrow_model = match s.prop_kind(arrow) {
            PropKind::Model(m) => m,
            other => panic!("expected arrow model, got {other:?}"),
        };
        let at = |back: f32| holding(arrow_model, RIGHT, bp.then(model::nocked(back)));
        self.glide(s, RIGHT, at(0.15), 0.25);
        self.glide(s, RIGHT, at(0.0), 0.2);
        assert!(
            s.nocked_on(bow)
                .is_some_and(|(a, h, _)| a == arrow && h == RIGHT),
            "arrow should nock onto bow"
        );
        self.glide(s, RIGHT, at(draw), 0.3);
        self.run(s, 0.1);
        self.grip[RIGHT] = 0.0;
        self.run(s, 0.05);
    }

    /// Pulls the active pull-rope tail with hand `h` along `pull_vec`. A
    /// line whose work is done has come off (the bridge is down): then
    /// there is nothing to pull.
    fn pull_rope_stroke(&mut self, s: &mut Sim, h: usize, pull_vec: Vec3) {
        let Some(tail) = s.rope_views().into_iter().find_map(|rv| rv.tail) else {
            return;
        };
        let r = self.hand_rot();
        self.grip[h] = 0.0;
        self.glide(s, h, palm_pose(tail, r), 0.2);
        self.grip[h] = 1.0;
        self.run(s, 0.05);
        self.glide(s, h, palm_pose(tail + pull_vec, r), 0.3);
        self.grip[h] = 0.0;
        self.run(s, 0.05);
    }
}

fn drop_on_from(s: &Sim, x: f32, y: f32, z: f32) -> vp_sim::teleport::Landing {
    s.teleport_arc(Vec3::new(x, y + 1.0, z), Vec3::NEG_Y)
        .landing
        .expect("arc should hit surface")
}

fn find_bow_prop(s: &Sim, kind: PropKind, near: Option<Vec3>) -> usize {
    let candidates: Vec<usize> = s
        .props_of(BOW_STATION)
        .into_iter()
        .filter(|&i| s.prop_kind(i) == kind && !s.is_stashed(i))
        .collect();
    if let Some(pos) = near {
        candidates
            .into_iter()
            .min_by(|&a, &b| {
                s.prop_pose(a)
                    .position
                    .distance_squared(pos)
                    .total_cmp(&s.prop_pose(b).position.distance_squared(pos))
            })
            .expect("matching bow prop near target")
    } else {
        candidates.into_iter().next().expect("matching bow prop")
    }
}

#[test]
fn m1_beacon_ridge_full_playthrough() {
    let mut s = Sim::new(Tuning::default());
    let mut rig = Rig::at(BOW_START_SPOT, 0.0);

    // 1. Entering Beacon Ridge triggers Intro and Maren's welcome dialogue.
    rig.run(&mut s, 0.1);
    let intro_view = s.minigame_view(MinigameId::Bow);
    assert_eq!(intro_view.state, MinigameState::Intro);
    let line = s.dialogue_line().expect("Maren welcome line");
    assert_eq!(line.speaker, CharacterId::Maren);

    // Confirm 2 unstashed rope arrows sit on the watchtower bench rack.
    let rack_ropes = s
        .props_of(BOW_STATION)
        .into_iter()
        .filter(|&i| s.prop_kind(i) == PropKind::Model(Model::RopeArrow) && !s.is_stashed(i))
        .count();
    assert_eq!(rack_ropes, 2, "expected 2 rope arrows on watchtower rack");

    // 2. Press BOW_BUTTON_START -> Playing + MinigameStart event.
    rig.push_button(&mut s, RIGHT, START_BUTTON_AT);
    assert!(
        rig.events
            .iter()
            .any(|e| matches!(*e, Event::Button { button, .. } if button == BOW_BUTTON_START)),
        "expected BOW_BUTTON_START press event"
    );
    assert!(
        rig.events.iter().any(|e| matches!(
            *e,
            Event::MinigameStart {
                id: MinigameId::Bow
            }
        )),
        "expected MinigameStart for Bow"
    );
    assert_eq!(
        s.minigame_view(MinigameId::Bow).state,
        MinigameState::Playing
    );

    // 3. Throw watchtower damper lever ON (+100 bonus) and pull cabinet drawer open.
    let lever = find_bow_prop(&s, PropKind::Model(Model::Lever), Some(WATCHTOWER_LEVER_AT));
    let knob = s.prop_pose(lever).apply(Vec3::Y * model::LEVER_LENGTH);
    let side_rot = facing(-std::f32::consts::FRAC_PI_2);
    let lever_grab = palm_pose(knob + Vec3::Y * 0.035, side_rot);
    rig.glide(&mut s, RIGHT, lever_grab, 0.25);
    rig.grip[RIGHT] = 1.0;
    rig.run(&mut s, 0.1);
    assert_eq!(s.holding(RIGHT), Some(lever), "grabbed watchtower lever");
    let swing = model::LEVER_THROW + 0.25;
    let lever_end = Pose::new(
        WATCHTOWER_LEVER_AT
            + Quat::from_rotation_x(-swing) * (lever_grab.position - WATCHTOWER_LEVER_AT),
        Quat::from_rotation_x(-swing) * lever_grab.rotation,
    );
    rig.glide(&mut s, RIGHT, lever_end, 0.45);
    rig.grip[RIGHT] = 0.0;
    rig.run(&mut s, 0.4);
    assert!(
        s.prop_views()[lever].x.expect("lever x") > 0.4,
        "watchtower lever should settle ON"
    );

    let drawer = find_bow_prop(
        &s,
        PropKind::Model(Model::Drawer),
        Some(WATCHTOWER_DRAWER_AT),
    );
    let handle_local = Vec3::new(0.0, 0.03, model::DRAWER_HALF.z + 0.05);
    let handle_world = s.prop_pose(drawer).apply(handle_local + Vec3::Z * 0.035);
    let drawer_grab = palm_pose(handle_world + Vec3::Y * 0.03, side_rot);
    rig.glide(&mut s, RIGHT, drawer_grab, 0.25);
    rig.grip[RIGHT] = 1.0;
    rig.run(&mut s, 0.1);
    assert_eq!(s.holding(RIGHT), Some(drawer), "grabbed watchtower drawer");
    let drawer_pulled = Pose::new(drawer_grab.position + Vec3::Z * 0.28, drawer_grab.rotation);
    rig.glide(&mut s, RIGHT, drawer_pulled, 0.45);
    rig.grip[RIGHT] = 0.0;
    rig.run(&mut s, 0.15);
    assert!(
        s.prop_views()[drawer].x.expect("drawer x") > 0.18,
        "watchtower drawer should stay pulled open"
    );

    // 4. Take bow from watchtower bench, draw arrow from quiver, light in brazier, light Beacon 0.
    let bow = find_bow_prop(&s, PropKind::Model(Model::Bow), None);
    rig.take(&mut s, LEFT, bow);
    rig.grip[LEFT] = 0.0; // sticky hold

    let arrow1 = rig.draw_from_quiver(&mut s, false);
    rig.ignite_held_arrow(&mut s, arrow1, BRAZIER_FIRE_POS);
    assert!(
        rig.events
            .iter()
            .any(|e| matches!(*e, Event::ArrowIgnite { arrow } if arrow == arrow1))
    );
    let beacon0 = find_bow_prop(
        &s,
        PropKind::Model(Model::Beacon),
        Some(BEACON_POSITIONS[0]),
    );
    rig.nock_draw_and_loose(
        &mut s,
        bow,
        arrow1,
        BEACON_POSITIONS[0] + Vec3::Y * 0.35,
        0.45,
    );
    rig.run(&mut s, 0.4);
    assert!(
        s.is_prop_burning(beacon0),
        "Beacon 0 should be lit; events={:?}",
        rig.events
    );
    assert!(
        rig.events
            .iter()
            .any(|e| matches!(*e, Event::BeaconLit { beacon: 0 }))
    );

    // Before the bridge is down, the mid-ridge can't be teleported to.
    let mid_spot = Vec3::new(
        BOW_ORIGIN.x + MID_RIDGE_LOCAL.x,
        0.0,
        BOW_ORIGIN.z + MID_RIDGE_LOCAL.y,
    );
    let shut = s
        .teleport_arc(mid_spot + Vec3::Y * 1.0, Vec3::NEG_Y)
        .landing
        .expect("mid-ridge floor");
    assert_eq!(shut.refusal, Some(Refusal::NotYet), "{shut:?}");

    // 5. Draw RopeArrow (bow-hand face button), shoot raised Drawbridge, pull hand-over-hand.
    let drawbridge = find_bow_prop(&s, PropKind::Model(Model::Drawbridge), None);
    assert!(
        s.prop_views()[drawbridge].x.expect("drawbridge x") > 1.2,
        "drawbridge should start raised"
    );
    let rope1 = rig.draw_from_quiver(&mut s, true);
    let bridge_target = s.prop_pose(drawbridge).position;
    rig.nock_draw_and_loose(&mut s, bow, rope1, bridge_target, 0.45);
    rig.run(&mut s, 0.35);
    assert!(
        rig.events.iter().any(|e| matches!(
            *e,
            Event::RopeAttach { arrow, target: Some(t) } if arrow == rope1 && t == drawbridge
        )),
        "expected RopeAttach on drawbridge"
    );

    // The raised bridge stands on the far (mid-ridge) side, leaning toward
    // the player: pulling the rope toward you brings it down toward you.
    let raised = s.prop_pose(drawbridge).position;
    let hinge_z = BOW_ORIGIN.z - 5.5 - 2.0 * model::DRAWBRIDGE_HALF.z;
    assert!(
        raised.z < BOW_ORIGIN.z - 7.5 && raised.y > 1.2,
        "raised bridge should stand up over the far edge: {raised:?}"
    );
    rig.drop_sticky(&mut s, LEFT);
    let pull_back = Vec3::new(0.0, 0.0, 0.35);
    rig.pull_rope_stroke(&mut s, RIGHT, pull_back);
    let after_one = s.prop_pose(drawbridge).position;
    assert!(
        after_one.z > raised.z + 0.01 && after_one.y < raised.y - 0.01,
        "pulling toward you must bring the bridge toward you and down: {raised:?} -> {after_one:?}"
    );
    assert!(
        after_one.z > hinge_z,
        "the bridge stays on the near side of its hinge"
    );
    for h in [LEFT, RIGHT, LEFT] {
        rig.pull_rope_stroke(&mut s, h, pull_back);
    }
    assert!(
        rig.events
            .iter()
            .any(|e| matches!(*e, Event::DrawbridgeDown { prop } if prop == drawbridge)),
        "expected DrawbridgeDown after hand-over-hand pulling; x={:?}",
        s.prop_views()[drawbridge].x
    );
    assert!(s.prop_views()[drawbridge].x.unwrap().abs() < 1e-3);

    // 6. Pick up bow, ignite a fresh arrow in watchtower brazier, and teleport onto mid-ridge.
    rig.take(&mut s, LEFT, bow);
    rig.grip[LEFT] = 0.0;
    let arrow2 = rig.draw_from_quiver(&mut s, false);
    rig.ignite_held_arrow(&mut s, arrow2, BRAZIER_FIRE_POS);

    let mid_landing = s
        .teleport_arc(mid_spot + Vec3::Y * 1.0, Vec3::NEG_Y)
        .landing
        .expect("mid-ridge teleport landing");
    assert!(mid_landing.ok(), "mid-ridge floor must be walkable");
    rig.teleport(&mut s, mid_spot);

    // Beacon 1 stands on its rock pillar, out of reach: it has to be shot.
    let beacon1 = find_bow_prop(
        &s,
        PropKind::Model(Model::Beacon),
        Some(BEACON_POSITIONS[1]),
    );
    let bowl = s.prop_pose(beacon1).position + Vec3::Y * 0.45;
    assert!(
        bowl.y - rig.feet.y > 2.5,
        "the mid-ridge beacon must be out of reach: bowl {bowl:?}"
    );
    rig.nock_draw_and_loose(
        &mut s,
        bow,
        arrow2,
        BEACON_POSITIONS[1] + Vec3::Y * 0.35,
        0.45,
    );
    rig.run(&mut s, 0.4);
    assert!(
        s.is_prop_burning(beacon1),
        "a flaming arrow should light the pillar beacon; events={:?}",
        rig.events
    );
    assert!(
        rig.events
            .iter()
            .any(|e| matches!(*e, Event::BeaconLit { beacon: 1 }))
    );

    // 7. Gravity-glove pull & catch the distant unreachable ledge PitchTorch (+100 bonus).
    let ledge_torch = find_bow_prop(
        &s,
        PropKind::Model(Model::PitchTorch),
        Some(LEDGE_TORCH_POS),
    );
    let chest = rig.feet + Vec3::new(0.2, 1.25, -0.35);
    let to_torch = s.prop_pose(ledge_torch).position;
    let aim_rot = Quat::from_rotation_arc(Vec3::NEG_Z, (to_torch - chest).normalize());
    let pointing = Pose::new(chest, aim_rot);
    rig.grip[RIGHT] = 0.0;
    rig.glide(&mut s, RIGHT, pointing, 0.25);
    rig.run(&mut s, 0.15);
    assert_eq!(
        s.aim(RIGHT),
        Some(ledge_torch),
        "gravity glove should aim at distant ledge torch"
    );
    rig.grip[RIGHT] = 1.0;
    rig.run(&mut s, 0.08);
    assert_eq!(s.lock(RIGHT), Some(ledge_torch), "ledge torch locked");
    let flicked = Pose::new(chest, aim_rot * Quat::from_rotation_x(45f32.to_radians()));
    for k in 1..=4 {
        rig.pose[RIGHT] = pointing.lerp(flicked, k as f32 / 4.0);
        rig.run(&mut s, FRAME);
    }
    rig.run(&mut s, 1.5);
    assert_eq!(
        s.holding(RIGHT),
        Some(ledge_torch),
        "should catch pulled ledge torch"
    );
    assert!(
        rig.events
            .iter()
            .any(|e| matches!(*e, Event::Catch { prop, .. } if prop == ledge_torch)),
        "expected Event::Catch for ledge torch"
    );
    // Drop the torch so RIGHT hand is free to shoot the zipline arrow.
    rig.grip[RIGHT] = 0.0;
    rig.run(&mut s, 0.15);

    // 8. From the cliff, shoot a rope arrow down at the post on the landing
    // field below; then grab the line with both hands and ride it down.
    let field_spot = Vec3::new(
        BOW_ORIGIN.x + FIELD_LOCAL.x,
        FIELD_Y,
        BOW_ORIGIN.z + FIELD_LOCAL.y,
    );
    let gorge = s
        .teleport_arc(field_spot + Vec3::Y * 1.0, Vec3::NEG_Y)
        .landing
        .expect("field floor");
    assert_eq!(
        gorge.refusal,
        Some(Refusal::NotYet),
        "the field is not a teleport away before the ride: {gorge:?}"
    );
    // At the cliff's edge, beside the line's post (not shooting through it).
    rig.teleport(
        &mut s,
        Vec3::new(BOW_ORIGIN.x + 1.0, 0.0, BOW_ORIGIN.z - 19.6),
    );
    let rope2 = rig.draw_from_quiver(&mut s, true);
    rig.nock_draw_and_loose(
        &mut s,
        bow,
        rope2,
        FIELD_ROPE_POST_POS + Vec3::Y * 0.35,
        0.5,
    );
    rig.run(&mut s, 0.8);
    assert!(
        rig.events
            .iter()
            .any(|e| matches!(*e, Event::ZiplineRigged { .. })),
        "expected Event::ZiplineRigged; events={:?}",
        rig.events
    );

    rig.teleport(&mut s, Vec3::new(BOW_ORIGIN.x, 0.0, BOW_ORIGIN.z - 19.5));
    // Grab the line with both hands, the bow hand first, still holding the
    // bow: the bow goes on the back instead of falling.
    let r = rig.hand_rot();
    let grab_l = ZIPLINE_START_POST.lerp(ZIPLINE_END_POST, 0.02) + Vec3::new(-0.08, 0.0, 0.0);
    let grab_r = ZIPLINE_START_POST.lerp(ZIPLINE_END_POST, 0.02) + Vec3::new(0.08, 0.0, 0.0);
    rig.grip[LEFT] = 0.0; // the bow stays (sticky)
    // Round the post (the bow would knock on it), then onto the line.
    rig.glide(
        &mut s,
        LEFT,
        palm_pose(Vec3::new(grab_l.x - 0.5, grab_l.y + 0.25, grab_l.z), r),
        0.35,
    );
    rig.glide(&mut s, LEFT, palm_pose(grab_l, r), 0.25);
    rig.grip[LEFT] = 1.0;
    rig.run(&mut s, 0.1);
    assert_eq!(s.slung_bow(), Some(bow), "the bow goes on the back");
    assert!(s.holding(LEFT).is_none());
    rig.glide(
        &mut s,
        RIGHT,
        palm_pose(Vec3::new(grab_r.x + 0.5, grab_r.y + 0.25, grab_r.z), r),
        0.35,
    );
    rig.glide(&mut s, RIGHT, palm_pose(grab_r, r), 0.25);
    rig.grip[RIGHT] = 1.0;
    rig.run(&mut s, 0.25);
    assert!(
        rig.events
            .iter()
            .any(|e| matches!(*e, Event::ZiplineStart { from, to } if from == ZIPLINE_START_POST && to == ZIPLINE_END_POST)),
        "expected Event::ZiplineStart down the line"
    );
    let (from, to) = rig
        .events
        .iter()
        .find_map(|e| match *e {
            Event::ZiplineStart { from, to } => Some((from, to)),
            _ => None,
        })
        .expect("a ride");
    assert!(to.y < from.y - 5.0, "the line runs down: {from} -> {to}");
    assert_eq!(
        s.dialogue_line().expect("Maren's ride line").id,
        vp_sim::lines::MAREN_RIDE.id
    );

    // The ride (the client moves the rig): arriving on the field, the bow
    // comes back to the hand it was in, and Maren is there with the next step.
    let landed = Vec3::new(BOW_ORIGIN.x, FIELD_Y, BOW_ORIGIN.z - 35.4);
    assert!(landed.y < ZIPLINE_START_POST.y - 5.0, "the ride went down");
    rig.teleport(&mut s, landed);
    rig.run(&mut s, 0.6);
    assert_eq!(
        s.holding(LEFT),
        Some(bow),
        "the bow comes back after the ride"
    );
    assert_eq!(s.slung_bow(), None);
    // The line rides one way: a grip at the bottom does not ride it back up.
    rig.grip[LEFT] = 0.0;
    rig.grip[RIGHT] = 0.0;
    rig.run(&mut s, 0.2);
    let low = ZIPLINE_END_POST.lerp(ZIPLINE_START_POST, 0.05);
    for (h, side) in [(LEFT, -0.08f32), (RIGHT, 0.08)] {
        rig.glide(
            &mut s,
            h,
            palm_pose(low + Vec3::new(side, 0.0, 0.0), r),
            0.3,
        );
    }
    rig.grip[LEFT] = 1.0;
    rig.grip[RIGHT] = 1.0;
    rig.run(&mut s, 0.3);
    assert!(
        !rig.events
            .iter()
            .any(|e| matches!(*e, Event::ZiplineStart { to, .. } if to == ZIPLINE_START_POST)),
        "the line does not ride back up"
    );
    rig.grip[LEFT] = 0.0;
    rig.grip[RIGHT] = 0.0;
    rig.run(&mut s, 0.1);
    if s.holding(LEFT) != Some(bow) {
        let b = s.prop_pose(bow).position;
        panic!("the bow should still be in hand: at {b:?}");
    }
    let maren = s.character_views()[0];
    assert!(
        (maren.pose.position.y - FIELD_Y).abs() < 0.2
            && (maren.pose.position - landed).length() < 6.0,
        "Maren waits on the field: {:?}",
        maren.pose.position
    );
    // After the ride's line, she says she's arrived, then the next step.
    let mut heard = false;
    for _ in 0..100 {
        if s.dialogue_line().map(|l| l.id) == Some(vp_sim::lines::MAREN_ARRIVE_FIELD.id) {
            heard = true;
            break;
        }
        rig.run(&mut s, 0.1);
    }
    assert!(heard, "Maren says she has come down to the field");
    let step = s.guide(vp_sim::minigame::MinigameId::Bow).how;
    assert!(step.contains("landing beacons"), "{step}");
    // Now the field takes a teleport (the line has been ridden).
    let open = s
        .teleport_arc(field_spot + Vec3::Y * 1.0, Vec3::NEG_Y)
        .landing
        .expect("field floor");
    assert!(open.ok(), "{open:?}");

    // 9. Light an arrow in the field's fire pit and light both landing
    // beacons -> the glider comes in: Won!
    let score_before_landing = s.minigame_view(MinigameId::Bow).score;
    for (k, beacon_at) in [BEACON_POSITIONS[2], BEACON_POSITIONS[3]]
        .into_iter()
        .enumerate()
    {
        let arrow = rig.draw_from_quiver(&mut s, false);
        rig.ignite_held_arrow(&mut s, arrow, FIELD_FIRE_POS);
        let beacon = find_bow_prop(&s, PropKind::Model(Model::Beacon), Some(beacon_at));
        rig.nock_draw_and_loose(&mut s, bow, arrow, beacon_at + Vec3::Y * 0.35, 0.4);
        rig.run(&mut s, 0.4);
        assert!(
            s.is_prop_burning(beacon),
            "landing beacon {k} should be lit; events={:?}",
            rig.events
        );
        if k == 0 {
            assert_eq!(
                s.minigame_view(MinigameId::Bow).state,
                MinigameState::Playing,
                "one landing beacon is not enough"
            );
            assert_eq!(
                s.dialogue_line().map(|l| l.id),
                Some(vp_sim::lines::MAREN_LANDING_ONE.id)
            );
        }
    }
    let beacon2 = find_bow_prop(
        &s,
        PropKind::Model(Model::Beacon),
        Some(BEACON_POSITIONS[2]),
    );

    let won_view = s.minigame_view(MinigameId::Bow);
    assert_eq!(won_view.state, MinigameState::Won);
    assert!(
        won_view.objectives.iter().all(|o| o.done),
        "all 5 objectives should be complete: {:?}",
        won_view.objectives
    );
    // 4 * 200 (beacons) + 150 (drawbridge) + 150 (line) + 100 (lever) + 100
    // (glove catch) = 1300, and a point for each second of storm left.
    assert!(score_before_landing < 1300);
    assert!(
        won_view.score > 1300 && won_view.score <= 1300 + 360,
        "score {}",
        won_view.score
    );
    let won_score = won_view.score;
    assert_eq!(won_view.best_score, won_score);
    assert!(
        rig.events.iter().any(|e| matches!(
            *e,
            Event::MinigameWin {
                id: MinigameId::Bow,
                score
            } if score == won_score
        )),
        "expected Event::MinigameWin"
    );
    let win_line = s.dialogue_line().expect("Maren victory dialogue");
    assert_eq!(win_line.id, vp_sim::lines::MAREN_WIN_1.id);

    // The glider comes down onto the strip, and then the village lights up.
    let high = s.glider_pose().expect("glider").position;
    assert!(high.y > FIELD_Y + 10.0, "it starts high: {high:?}");
    rig.run(&mut s, 14.0);
    let down = s.glider_pose().expect("glider").position;
    assert!(
        (down.y - FIELD_Y).abs() < 1.0 && (down.x - BOW_ORIGIN.x).abs() < 0.5,
        "the glider is down on the strip: {down:?}"
    );
    assert!(s.village_lights() > 0.99);
    assert!(
        rig.events
            .iter()
            .any(|e| matches!(*e, Event::DialogueNext { .. })),
        "Maren speaks"
    );
    let mut said_landed = false;
    for _ in 0..200 {
        if s.dialogue_line().map(|l| l.id) == Some(vp_sim::lines::MAREN_WIN_2.id) {
            said_landed = true;
            break;
        }
        rig.run(&mut s, 0.1);
    }
    assert!(said_landed, "Maren says the glider is down safe");

    // 9b. The field has its own door back to the hub.
    assert_eq!(
        vp_sim::area::portal_at(FIELD_EXIT.arch + Vec3::Y * 1.6).map(|p| p.target_station),
        Some(vp_sim::area::PORTAL_STATION)
    );
    rig.run(&mut s, 0.1);

    // 10. Verify BOW_BUTTON_RESET clears run progress while preserving best_score.
    rig.drop_sticky(&mut s, LEFT);
    rig.teleport(&mut s, BOW_START_SPOT);
    rig.push_button(&mut s, RIGHT, RESET_BUTTON_AT);
    rig.run(&mut s, 0.15);
    assert!(
        rig.events
            .iter()
            .any(|e| matches!(*e, Event::Button { button, .. } if button == BOW_BUTTON_RESET)),
        "expected BOW_BUTTON_RESET press event"
    );

    let reset_view = s.minigame_view(MinigameId::Bow);
    assert_eq!(reset_view.state, MinigameState::Idle);
    assert_eq!(reset_view.score, 0, "score must reset to 0");
    assert_eq!(
        reset_view.best_score, won_score,
        "best_score must be preserved across reset"
    );
    assert!(
        reset_view.objectives.iter().all(|o| !o.done),
        "objectives should reset"
    );
    assert!(!s.is_prop_burning(beacon0));
    assert!(!s.is_prop_burning(beacon1));
    assert!(!s.is_prop_burning(beacon2));
    assert_eq!(s.storm_left(), None);
    assert!(
        s.prop_views()[drawbridge].x.expect("drawbridge x") > 1.2,
        "drawbridge should be raised again after reset"
    );
}

#[test]
fn r1_maren_nonviolence() {
    let mut s = Sim::new(Tuning::default());
    let maren_target = MAREN_POS + Vec3::Y * 1.1;
    // Stand to the east of Maren and aim straight west (-X) through Maren out over open air.
    let shoot_spot = Vec3::new(MAREN_POS.x + 1.8, 0.0, MAREN_POS.z);

    // 1. Pistol shot aimed directly through Maren.
    let (mut armory_hands, gun) = armed(&mut s);
    let armory_feet = vp_sim::room::STATIONS[vp_sim::room::ARMORY].spot;
    let delta = Pose::at(shoot_spot - armory_feet);
    s.shift(delta);
    armory_hands.pose[LEFT] = delta.then(armory_hands.pose[LEFT]);
    armory_hands.pose[RIGHT] = delta.then(armory_hands.pose[RIGHT]);

    let gun_pos = shoot_spot + Vec3::new(-0.35, 1.1, 0.0);
    let gun_rot = toward(maren_target - gun_pos);
    let gun_hand = holding(Model::Pistol, RIGHT, Pose::new(gun_pos, gun_rot));
    let head = Pose::new(
        shoot_spot + Vec3::Y * 1.6,
        facing(-std::f32::consts::FRAC_PI_2),
    );
    let rest_l = hand(
        BOW_STATION,
        shoot_spot + Vec3::new(0.0, 1.0, 0.25),
        0.0,
        0.0,
    );

    let mut shot_events = Vec::new();
    for k in 0..36 {
        let t = (k + 1) as f32 / 36.0;
        let p = armory_hands.pose[RIGHT].lerp(gun_hand, t);
        let mut inp = input(head, Some((rest_l, 0.0)), Some((p, 1.0)));
        inp.hands[RIGHT].trigger = 0.0;
        s.advance(FRAME, &inp);
        shot_events.extend(s.events.iter().copied());
    }
    // Pull trigger aimed straight through Maren.
    for k in 0..12 {
        let mut inp = input(head, Some((rest_l, 0.0)), Some((gun_hand, 1.0)));
        inp.hands[RIGHT].trigger = if k < 4 { 1.0 } else { 0.0 };
        s.advance(FRAME, &inp);
        shot_events.extend(s.events.iter().copied());
    }
    let pistol_shot = shot_events
        .iter()
        .find_map(|e| match *e {
            Event::Shot { gun: g, hit, .. } if g == gun => Some(hit),
            _ => None,
        })
        .expect("pistol fired");
    assert_eq!(
        pistol_shot, None,
        "pistol shot through Maren must not hit Maren"
    );

    // 2. Plain arrow, flaming arrow, and rope arrow all aimed straight through Maren.
    let mut s = Sim::new(Tuning::default());
    let mut rig = Rig::at(BOW_START_SPOT, 0.0);
    rig.run(&mut s, 0.1);
    let bow = find_bow_prop(&s, PropKind::Model(Model::Bow), None);
    rig.take(&mut s, LEFT, bow);
    rig.grip[LEFT] = 0.0;

    // Plain arrow through Maren.
    rig.teleport(&mut s, shoot_spot);
    rig.events.clear();
    let plain_arrow = rig.draw_from_quiver(&mut s, false);
    rig.nock_draw_and_loose(&mut s, bow, plain_arrow, maren_target, 0.45);
    rig.run(&mut s, 0.5);

    // Flaming arrow through Maren (lit at brazier first, then teleported to shoot_spot).
    rig.teleport(&mut s, BOW_START_SPOT);
    let fire_arrow = rig.draw_from_quiver(&mut s, false);
    rig.ignite_held_arrow(&mut s, fire_arrow, BRAZIER_FIRE_POS);
    rig.teleport(&mut s, shoot_spot);
    rig.events.clear();
    rig.nock_draw_and_loose(&mut s, bow, fire_arrow, maren_target, 0.45);
    rig.run(&mut s, 0.5);
    assert!(
        !rig.events
            .iter()
            .any(|e| matches!(e, Event::Ignite { .. } | Event::BeaconLit { .. })),
        "flaming arrow through Maren must cause zero ignition: {:?}",
        rig.events
    );

    // Rope arrow through Maren.
    rig.events.clear();
    let rope_arrow = rig.draw_from_quiver(&mut s, true);
    rig.nock_draw_and_loose(&mut s, bow, rope_arrow, maren_target, 0.45);
    rig.run(&mut s, 0.5);
    assert!(
        !rig.events
            .iter()
            .any(|e| matches!(e, Event::RopeAttach { .. } | Event::ZiplineRigged { .. })),
        "rope arrow through Maren must not attach: {:?}",
        rig.events
    );

    // Verify Maren's character view is completely unaffected and no damage/violence events exist.
    let maren = s
        .character_views()
        .into_iter()
        .find(|c| c.id == CharacterId::Maren)
        .expect("Maren view");
    let horiz_drift = Vec3::new(
        maren.pose.position.x - MAREN_POS.x,
        0.0,
        maren.pose.position.z - MAREN_POS.z,
    )
    .length();
    assert!(
        horiz_drift < 1e-4,
        "Maren must stay undisturbed at MAREN_POS, drift={horiz_drift}"
    );
    assert!(
        (maren.pose.position.y - MAREN_POS.y).abs() < 0.05,
        "Maren vertical position should only reflect gentle breathing"
    );
}

#[test]
fn f3_beacon_ridge_floors_and_distance() {
    assert!(
        BOW_ORIGIN.distance(Vec3::ZERO) >= 60.0,
        "BOW_ORIGIN must be >= 60 m from hub"
    );
    assert_eq!(vp_sim::area::area_of(BOW_ORIGIN), AreaId::BeaconRidge);

    let mut s = Sim::new(Tuning::default());
    // Standing at the watchtower (the ridge's crossings are judged from
    // where the player is).
    Rig::at(BOW_START_SPOT, 0.0).run(&mut s, 0.1);
    let s = s;

    let drop_on = |x: f32, y: f32, z: f32| {
        s.teleport_arc(Vec3::new(x, y + 1.0, z), Vec3::NEG_Y)
            .landing
            .expect("arc should hit surface")
    };

    // Watchtower floor (y = 0.0).
    let wt = drop_on(BOW_START_SPOT.x, 0.0, BOW_START_SPOT.z);
    assert!(wt.ok(), "watchtower start floor should be walkable: {wt:?}");
    assert!(wt.at.y.abs() < 1e-3);

    // Mid-ridge floor (y = 0.0), both direct drop and angled arc across the
    // chasm: a floor, but not to be teleported onto from the watchtower
    // before the drawbridge is down (the bridge is the way across).
    let mid_x = BOW_ORIGIN.x + MID_RIDGE_LOCAL.x;
    let mid_z = BOW_ORIGIN.z + MID_RIDGE_LOCAL.y;
    let mid = drop_on_from(&s, mid_x, 0.0, mid_z);
    assert_eq!(mid.refusal, Some(Refusal::NotYet), "{mid:?}");
    assert!(mid.at.y.abs() < 1e-3);

    let cross_arc = s.teleport_arc(
        Vec3::new(BOW_ORIGIN.x, 1.15, BOW_ORIGIN.z - 5.0),
        Vec3::new(0.0, 0.45, -1.0).normalize(),
    );
    let cross_landing = cross_arc.landing.expect("angled arc across chasm lands");
    assert!(
        !cross_landing.ok(),
        "an arc across the chasm is refused before the bridge is down: {cross_landing:?}"
    );

    // The landing field (y = FIELD_Y): a floor, far below the cliff.
    let field = drop_on_from(&s, BOW_ORIGIN.x, FIELD_Y, BOW_ORIGIN.z + FIELD_LOCAL.y);
    assert_eq!(field.refusal, Some(Refusal::NotYet), "{field:?}");
    assert!((field.at.y - FIELD_Y).abs() < 0.02, "{field:?}");

    // From the cliff's edge, no arc reaches the field across the gorge.
    for pitch in [-0.6f32, -0.3, 0.0, 0.3, 0.6, 0.9] {
        let arc = s.teleport_arc(
            Vec3::new(BOW_ORIGIN.x, 1.2, BOW_ORIGIN.z - 20.5),
            Vec3::new(0.0, pitch, -1.0).normalize(),
        );
        if let Some(l) = arc.landing {
            assert!(
                l.at.y > FIELD_Y + 1.0 || !l.ok(),
                "pitch {pitch}: an arc from the cliff lands on the field: {l:?}"
            );
            assert!(
                l.at.z > BOW_ORIGIN.z + FIELD_LOCAL.y + 7.0 || l.at.y > FIELD_Y + 1.0,
                "pitch {pitch}: the gorge is wider than any arc: {l:?}"
            );
        }
    }

    // Gorge floor, chasm floor and distant supply shelf must NOT be walkable.
    let gorge = drop_on(BOW_ORIGIN.x, FIELD_Y - 4.0, BOW_ORIGIN.z - 27.0);
    assert_eq!(gorge.refusal, Some(Refusal::NotFloor));
    let chasm = drop_on(BOW_ORIGIN.x, -2.0, BOW_ORIGIN.z - 7.15);
    assert_eq!(chasm.refusal, Some(Refusal::NotFloor));

    let shelf = drop_on(LEDGE_SHELF_POS.x, LEDGE_SHELF_POS.y, LEDGE_SHELF_POS.z);
    assert_eq!(shelf.refusal, Some(Refusal::NotFloor));
}

/// Runs `rig` for `secs`, collecting the id of every line Maren is saying.
fn heard(rig: &mut Rig, s: &mut Sim, secs: f32, ids: &mut Vec<&'static str>) {
    let frames = (secs / FRAME).round() as usize;
    for _ in 0..frames {
        rig.run(s, FRAME);
        if let Some(l) = s.dialogue_line()
            && ids.last() != Some(&l.id)
        {
            ids.push(l.id);
        }
    }
}

#[test]
fn the_storm_closes_the_pass_if_the_beacons_are_late() {
    use vp_sim::lines;
    let mut s = Sim::new(Tuning {
        storm_secs: 80.0,
        ..Tuning::default()
    });
    let mut rig = Rig::at(BOW_START_SPOT, 0.0);
    rig.run(&mut s, 0.1);
    assert_eq!(s.storm_left(), None, "no clock before the run starts");
    let calm = s.storm();
    rig.push_button(&mut s, RIGHT, START_BUTTON_AT);
    assert_eq!(
        s.minigame_view(MinigameId::Bow).state,
        MinigameState::Playing
    );
    let left = s.storm_left().expect("the storm's clock runs");
    assert!(left > 79.0 && left <= 80.0, "{left}");

    // The storm comes on: Maren hears the glider, then warns three times.
    let mut ids = Vec::new();
    heard(&mut rig, &mut s, 60.0, &mut ids);
    assert!(s.storm() > calm + 0.5, "the storm thickens: {}", s.storm());
    for want in [
        lines::MAREN_GLIDER_HEARD.id,
        lines::MAREN_STORM_1.id,
        lines::MAREN_STORM_2.id,
    ] {
        assert!(ids.contains(&want), "{want} in {ids:?}");
    }
    assert!(s.glider_pose().is_some(), "the glider circles");

    // Out of time: the glider turns back and the run is lost.
    heard(&mut rig, &mut s, 32.0, &mut ids);
    for want in [
        lines::MAREN_STORM_3.id,
        lines::MAREN_TURNED_BACK_1.id,
        lines::MAREN_TURNED_BACK_2.id,
    ] {
        assert!(ids.contains(&want), "{want} in {ids:?}");
    }
    let lost = s.minigame_view(MinigameId::Bow);
    assert_eq!(lost.state, MinigameState::Lost);
    assert!(
        rig.events.iter().any(|e| matches!(
            *e,
            Event::MinigameLost {
                id: MinigameId::Bow
            }
        )),
        "expected MinigameLost"
    );
    assert!(
        !rig.events
            .iter()
            .any(|e| matches!(*e, Event::MinigameWin { .. }))
    );
    assert_eq!(s.storm_left(), None);
    assert!((s.storm() - 1.0).abs() < 1e-3);
    assert!(!s.strip_lit());
    assert_eq!(
        s.guide(MinigameId::Bow).how,
        lines::MAREN_TURNED_BACK_2.text
    );

    // The menu's Restart puts the ridge back as it was.
    s.reset_station(BOW_STATION);
    rig.run(&mut s, 0.1);
    let fresh = s.minigame_view(MinigameId::Bow);
    assert_eq!(fresh.state, MinigameState::Idle);
    assert!(fresh.objectives.iter().all(|o| !o.done));
    assert!(s.storm() < 0.2);
}
