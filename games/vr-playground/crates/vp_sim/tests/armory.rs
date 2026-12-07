//! Station 8: the pistol's reload loop, the backpack, the wrist pockets.

use vp_sim::model::{self, Model};
use vp_sim::room::{ARMORY, PropKind};
use vp_sim::script::{FRAME, at, hand, head_at, input};
use vp_sim::{Event, LEFT, Pose, RIGHT, Sim, Tuning, Vec3};

/// Two scripted hands: their controllers, grips, triggers and buttons.
struct Hands {
    pose: [Pose; 2],
    grip: [f32; 2],
    trigger: [f32; 2],
    button: [bool; 2],
    events: Vec<Event>,
}

impl Hands {
    fn new() -> Self {
        Hands {
            pose: [
                hand(ARMORY, at(ARMORY, -0.25, 1.0, 0.15), 0.0, 0.0),
                hand(ARMORY, at(ARMORY, 0.25, 1.0, 0.15), 0.0, 0.0),
            ],
            grip: [0.0; 2],
            trigger: [0.0; 2],
            button: [false; 2],
            events: Vec::new(),
        }
    }

    fn run(&mut self, s: &mut Sim, secs: f32) {
        let frames = (secs / FRAME).round().max(1.0) as usize;
        for _ in 0..frames {
            let mut i = input(
                head_at(ARMORY),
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

    /// Moves hand `h` to `to` over `secs`.
    fn glide(&mut self, s: &mut Sim, h: usize, to: Pose, secs: f32) {
        let from = self.pose[h];
        let frames = (secs / FRAME).round().max(1.0) as usize;
        for k in 1..=frames {
            self.pose[h] = from.lerp(to, k as f32 / frames as f32);
            self.run(s, FRAME);
        }
    }

    /// Hand `h` from above onto prop `p`, closing on it.
    fn take(&mut self, s: &mut Sim, h: usize, p: usize) {
        let c = s.prop_pose(p).position;
        let r = hand(ARMORY, Vec3::ZERO, 0.0, 0.0).rotation;
        let over = |up: f32| Pose::new(c + Vec3::Y * up - r * vp_sim::GRAB_POINT, r);
        self.glide(s, h, over(0.12), 0.4);
        self.glide(s, h, over(0.03), 0.3);
        self.grip[h] = 1.0;
        self.run(s, 0.15);
        assert_eq!(s.holding(h), Some(p), "took the {}", s.prop_kind(p).name());
        self.glide(s, h, over(0.25), 0.3);
    }

    fn pull_trigger(&mut self, s: &mut Sim, h: usize) {
        self.trigger[h] = 1.0;
        self.run(s, 0.05);
        self.trigger[h] = 0.0;
        self.run(s, 0.1);
    }

    fn press(&mut self, s: &mut Sim, h: usize) {
        self.button[h] = true;
        self.run(s, 0.05);
        self.button[h] = false;
        self.run(s, 0.05);
    }

    fn count(&self, f: impl Fn(&Event) -> bool) -> usize {
        self.events.iter().filter(|e| f(e)).count()
    }
}

fn find(s: &Sim, m: Model) -> usize {
    s.props_of(ARMORY)
        .into_iter()
        .find(|&i| s.prop_kind(i) == PropKind::Model(m) && !s.is_stashed(i))
        .expect("on the bench")
}

/// The right hand holding the pistol out, level and ahead.
fn aim(hands: &mut Hands, s: &mut Sim) {
    let to = hand(ARMORY, at(ARMORY, 0.15, 1.25, 0.45), 0.0, 0.0);
    hands.glide(s, RIGHT, to, 0.4);
}

/// The left hand brings the magazine it holds up into the pistol's well.
fn insert(hands: &mut Hands, s: &mut Sim, gun: usize) {
    let mag = s.holding(LEFT).expect("a magazine in the left hand");
    let rel = s.hand_pose(LEFT).inverse().then(s.prop_pose(mag));
    let (mouth, way) = model::magazine_well();
    let gp = s.prop_pose(gun);
    let seat = gp.then(model::magazine_seat());
    let below = |d: f32| {
        let m = Pose::new(seat.position - gp.rotation * way * d, seat.rotation);
        m.then(rel.inverse())
    };
    let _ = mouth;
    hands.glide(s, LEFT, below(0.2), 0.4);
    hands.glide(s, LEFT, below(0.105), 0.3);
}

/// The left hand takes the slide's rear and pulls it back.
fn rack(hands: &mut Hands, s: &mut Sim, gun: usize) {
    let gp = s.prop_pose(gun);
    let r = hand(ARMORY, Vec3::ZERO, 0.0, 0.0).rotation;
    let rear = gp.apply(model::SLIDE_REAR) + Vec3::Y * 0.035;
    let at = |back: f32| {
        let p = rear + gp.rotation * Vec3::Z * back;
        Pose::new(p - r * vp_sim::GRAB_POINT, r)
    };
    hands.glide(s, LEFT, at(0.0), 0.3);
    hands.grip[LEFT] = 1.0;
    hands.run(s, 0.05);
    hands.glide(s, LEFT, at(0.05), 0.15);
    hands.grip[LEFT] = 0.0;
    hands.run(s, 0.1);
    hands.glide(s, LEFT, at(0.15), 0.2);
}

/// Behind the head, over the shoulder on hand `h`'s side.
fn over_shoulder(h: usize, r: vp_sim::Quat) -> Pose {
    let side = if h == RIGHT { 0.15 } else { -0.15 };
    let p = head_at(ARMORY).apply(Vec3::new(side, -0.1, 0.15));
    Pose::new(p - r * vp_sim::GRAB_POINT, r)
}

#[test]
fn the_pistol_snaps_into_the_hand_pointing_where_it_points() {
    let mut s = Sim::new(Tuning::default());
    let mut hands = Hands::new();
    let gun = find(&s, Model::Pistol);
    hands.take(&mut s, RIGHT, gun);
    aim(&mut hands, &mut s);
    let barrel = s.prop_pose(gun).rotation * Vec3::NEG_Z;
    let pointing = s.hand_pose(RIGHT).rotation * Vec3::NEG_Z;
    assert!(barrel.dot(pointing) > 0.99, "{barrel} vs {pointing}");
    // Empty: the trigger only clicks.
    hands.pull_trigger(&mut s, RIGHT);
    assert_eq!(hands.count(|e| matches!(e, Event::DryFire { .. })), 1);
    assert_eq!(hands.count(|e| matches!(e, Event::Shot { .. })), 0);
}

#[test]
fn the_whole_reload_loop() {
    let mut s = Sim::new(Tuning::default());
    let mut hands = Hands::new();
    let gun = find(&s, Model::Pistol);
    let mag = find(&s, Model::Magazine);
    hands.take(&mut s, RIGHT, gun);
    aim(&mut hands, &mut s);
    hands.take(&mut s, LEFT, mag);
    // In with the magazine; rack a round in.
    insert(&mut hands, &mut s, gun);
    assert_eq!(s.magazine_in(gun), Some(mag), "{:?}", hands.events);
    assert!(!s.chambered(gun));
    hands.grip[LEFT] = 0.0;
    hands.run(&mut s, 0.1);
    rack(&mut hands, &mut s, gun);
    assert!(s.chambered(gun), "racked: {:?}", hands.events);
    // Ten rounds, then the slide locks back.
    for _ in 0..10 {
        hands.pull_trigger(&mut s, RIGHT);
    }
    assert_eq!(hands.count(|e| matches!(e, Event::Shot { .. })), 10);
    assert_eq!(hands.count(|e| matches!(e, Event::Empty { .. })), 1);
    assert!(s.prop_views()[gun].x.unwrap() > 0.03, "slide back");
    // Drop the empty magazine.
    hands.press(&mut s, RIGHT);
    assert_eq!(s.magazine_in(gun), None);
    // A fresh one from over the shoulder: 10 of the backpack's 20.
    let r = hand(ARMORY, Vec3::ZERO, 0.0, 0.0).rotation;
    hands.glide(&mut s, LEFT, over_shoulder(LEFT, r), 0.5);
    hands.grip[LEFT] = 1.0;
    hands.run(&mut s, 0.1);
    let fresh = s.holding(LEFT).expect("a magazine from the backpack");
    assert_eq!(s.prop_views()[fresh].rounds, 10);
    assert_eq!(s.backpack(), 10);
    // In it goes, and the slide runs home on a round.
    insert(&mut hands, &mut s, gun);
    assert_eq!(s.magazine_in(gun), Some(fresh));
    assert!(s.chambered(gun));
    hands.pull_trigger(&mut s, RIGHT);
    assert_eq!(hands.count(|e| matches!(e, Event::Shot { .. })), 11);
    assert_eq!(
        s.prop_views()[gun].rounds,
        9,
        "8 in the magazine, 1 chambered"
    );
}

#[test]
fn a_box_of_rounds_goes_into_the_backpack() {
    let mut s = Sim::new(Tuning::default());
    let mut hands = Hands::new();
    let ammo = find(&s, Model::AmmoBox);
    hands.take(&mut s, LEFT, ammo);
    let r = s.hand_pose(LEFT).rotation;
    hands.glide(&mut s, LEFT, over_shoulder(LEFT, r), 0.6);
    hands.grip[LEFT] = 0.0;
    hands.run(&mut s, 0.1);
    assert!(s.is_stashed(ammo));
    assert!(s.prop_views()[ammo].hidden);
    assert_eq!(
        s.backpack(),
        vp_sim::BACKPACK_START + model::AMMO_BOX_ROUNDS
    );
    s.reset_station(ARMORY);
    assert!(!s.is_stashed(ammo));
    assert_eq!(s.backpack(), vp_sim::BACKPACK_START);
}

#[test]
fn a_magazine_rides_in_a_wrist_pocket() {
    let mut s = Sim::new(Tuning::default());
    let mut hands = Hands::new();
    let mag = find(&s, Model::Magazine);
    hands.take(&mut s, RIGHT, mag);
    // To the back of the left wrist, and let go.
    let left = s.hand_pose(LEFT);
    let wrist = left.apply(Vec3::new(0.0, 0.08, 0.12));
    let held = s.hand_pose(RIGHT).inverse().then(s.prop_pose(mag));
    let to = Pose::new(wrist, s.prop_pose(mag).rotation).then(held.inverse());
    hands.glide(&mut s, RIGHT, to, 0.5);
    hands.grip[RIGHT] = 0.0;
    hands.run(&mut s, 0.1);
    assert_eq!(s.pocket_of(LEFT), Some(mag), "{:?}", hands.events);
    // It goes where the left hand goes.
    hands.glide(
        &mut s,
        RIGHT,
        hand(ARMORY, at(ARMORY, 0.4, 1.0, 0.0), 0.0, 0.0),
        0.3,
    );
    let moved = Pose::new(
        hands.pose[LEFT].position + Vec3::new(0.0, 0.2, -0.2),
        hands.pose[LEFT].rotation,
    );
    hands.glide(&mut s, LEFT, moved, 0.4);
    hands.run(&mut s, 0.1);
    let off = s.hand_pose(LEFT).inverse().apply(s.prop_pose(mag).position);
    assert!((off - Vec3::new(0.0, 0.05, 0.12)).length() < 0.02, "{off}");
    // The right hand takes it back.
    hands.take(&mut s, RIGHT, mag);
    assert_eq!(s.pocket_of(LEFT), None);
}
