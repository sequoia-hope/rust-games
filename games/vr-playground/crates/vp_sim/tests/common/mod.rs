//! Scripted hands for the armory's, the lane's and archery's tests.
#![allow(dead_code)]

use vp_sim::model::{self, Model};
use vp_sim::room::{ARMORY, PropKind};
use vp_sim::script::{FRAME, at, hand, head_at, input};
use vp_sim::{Event, LEFT, Pose, RIGHT, Sim, Vec3};

/// Two scripted hands: their controllers, grips, triggers and buttons.
pub struct Hands {
    pub pose: [Pose; 2],
    pub grip: [f32; 2],
    pub trigger: [f32; 2],
    pub button: [bool; 2],
    pub events: Vec<Event>,
    /// Where the head is: a station's spot.
    pub station: usize,
}

impl Hands {
    pub fn new() -> Self {
        Self::at(ARMORY)
    }

    /// Standing at station `st`, the hands low ahead.
    pub fn at(st: usize) -> Self {
        Hands {
            pose: [
                hand(st, at(st, -0.25, 1.0, 0.15), 0.0, 0.0),
                hand(st, at(st, 0.25, 1.0, 0.15), 0.0, 0.0),
            ],
            grip: [0.0; 2],
            trigger: [0.0; 2],
            button: [false; 2],
            events: Vec::new(),
            station: st,
        }
    }

    pub fn run(&mut self, s: &mut Sim, secs: f32) {
        let frames = (secs / FRAME).round().max(1.0) as usize;
        for _ in 0..frames {
            let mut i = input(
                head_at(self.station),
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
    pub fn glide(&mut self, s: &mut Sim, h: usize, to: Pose, secs: f32) {
        let from = self.pose[h];
        let frames = (secs / FRAME).round().max(1.0) as usize;
        for k in 1..=frames {
            self.pose[h] = from.lerp(to, k as f32 / frames as f32);
            self.run(s, FRAME);
        }
    }

    /// Hand `h` from above onto prop `p`, closing on it.
    pub fn take(&mut self, s: &mut Sim, h: usize, p: usize) {
        let c = s.prop_pose(p).position;
        let r = hand(self.station, Vec3::ZERO, 0.0, 0.0).rotation;
        let over = |up: f32| Pose::new(c + Vec3::Y * up - r * vp_sim::GRAB_POINT, r);
        self.glide(s, h, over(0.12), 0.4);
        self.glide(s, h, over(0.03), 0.3);
        self.grip[h] = 1.0;
        self.run(s, 0.15);
        assert_eq!(s.holding(h), Some(p), "took the {}", s.prop_kind(p).name());
        self.glide(s, h, over(0.25), 0.3);
    }

    pub fn pull_trigger(&mut self, s: &mut Sim, h: usize) {
        self.trigger[h] = 1.0;
        self.run(s, 0.05);
        self.trigger[h] = 0.0;
        self.run(s, 0.1);
    }

    pub fn press(&mut self, s: &mut Sim, h: usize) {
        self.button[h] = true;
        self.run(s, 0.05);
        self.button[h] = false;
        self.run(s, 0.05);
    }

    pub fn count(&self, f: impl Fn(&Event) -> bool) -> usize {
        self.events.iter().filter(|e| f(e)).count()
    }
}

pub fn find(s: &Sim, m: Model) -> usize {
    find_at(s, ARMORY, m)
}

pub fn find_at(s: &Sim, st: usize, m: Model) -> usize {
    s.props_of(st)
        .into_iter()
        .find(|&i| s.prop_kind(i) == PropKind::Model(m) && !s.is_stashed(i))
        .expect("on the bench")
}

/// The right hand holding the pistol out, level and ahead.
pub fn aim(hands: &mut Hands, s: &mut Sim) {
    let to = hand(ARMORY, at(ARMORY, 0.15, 1.25, 0.45), 0.0, 0.0);
    hands.glide(s, RIGHT, to, 0.4);
}

/// The left hand brings the magazine it holds up into the pistol's well.
pub fn insert(hands: &mut Hands, s: &mut Sim, gun: usize) {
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
pub fn rack(hands: &mut Hands, s: &mut Sim, gun: usize) {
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
pub fn over_shoulder(h: usize, r: vp_sim::Quat) -> Pose {
    over_shoulder_at(ARMORY, h, r)
}

pub fn over_shoulder_at(st: usize, h: usize, r: vp_sim::Quat) -> Pose {
    let side = if h == RIGHT { 0.15 } else { -0.15 };
    let p = head_at(st).apply(Vec3::new(side, -0.1, 0.15));
    Pose::new(p - r * vp_sim::GRAB_POINT, r)
}

/// The right hand takes the pistol, holds it out, and the left loads it:
/// a magazine in, a round racked.
pub fn armed(s: &mut Sim) -> (Hands, usize) {
    let mut hands = Hands::new();
    let gun = find(s, Model::Pistol);
    let mag = find(s, Model::Magazine);
    hands.take(s, RIGHT, gun);
    aim(&mut hands, s);
    hands.take(s, LEFT, mag);
    insert(&mut hands, s, gun);
    hands.grip[LEFT] = 0.0;
    hands.run(s, 0.1);
    rack(&mut hands, s, gun);
    assert!(s.chambered(gun), "loaded");
    (hands, gun)
}
