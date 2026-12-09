//! Scripted hands for the game's tests: where the head stands, both
//! controllers, their grips and buttons, at the headset's 72 frames a
//! second.
#![allow(dead_code)]

use hd_sim::vp_sim::{self, Event, HandInput, Input, LEFT, Pose, Quat, RIGHT, Vec3, facing};
use hd_sim::{Game, GameEvent};

pub const FRAME: f32 = 1.0 / 72.0;

pub struct Hands {
    /// Where the player stands (on the floor) and faces.
    pub feet: Vec3,
    pub yaw: f32,
    /// The hands, in their own frame (palm down, fingers ahead).
    pub pose: [Pose; 2],
    pub grip: [f32; 2],
    pub button: [bool; 2],
    pub events: Vec<Event>,
    pub game_events: Vec<GameEvent>,
}

impl Hands {
    /// Standing at `feet` facing `yaw` (positive right from -Z), the hands
    /// low ahead.
    pub fn at(feet: Vec3, yaw: f32) -> Self {
        let mut h = Hands {
            feet,
            yaw,
            pose: [Pose::IDENTITY; 2],
            grip: [0.0; 2],
            button: [false; 2],
            events: Vec::new(),
            game_events: Vec::new(),
        };
        h.pose = [h.hand(-0.25, 1.0, 0.2), h.hand(0.25, 1.0, 0.2)];
        h
    }

    pub fn head(&self) -> Pose {
        Pose::new(self.feet + Vec3::Y * 1.6, facing(self.yaw))
    }

    /// A point `right`, `up` and `ahead` of the feet.
    pub fn point(&self, right: f32, up: f32, ahead: f32) -> Vec3 {
        self.feet + facing(self.yaw) * Vec3::new(right, up, -ahead)
    }

    /// A hand at that point, palm down, fingers ahead.
    pub fn hand(&self, right: f32, up: f32, ahead: f32) -> Pose {
        Pose::new(self.point(right, up, ahead), facing(self.yaw))
    }

    /// The hand whose grab point is at `at`, palm down, fingers ahead.
    pub fn grabbing(&self, at: Vec3) -> Pose {
        let r = facing(self.yaw);
        Pose::new(at - r * vp_sim::GRAB_POINT, r)
    }

    /// Moves the player (as a teleport does: the hands come along).
    pub fn stand(&mut self, g: &mut Game, feet: Vec3, yaw: f32) {
        let from = Pose::new(self.feet, facing(self.yaw));
        let to = Pose::new(feet, facing(yaw));
        let delta = to.then(from.inverse());
        g.sim.shift(delta);
        for p in &mut self.pose {
            *p = delta.then(*p);
        }
        self.feet = feet;
        self.yaw = yaw;
    }

    pub fn input(&self) -> Input {
        let mut i = Input {
            head: self.head(),
            ..Input::default()
        };
        for h in [LEFT, RIGHT] {
            i.hands[h] = HandInput::from_hand(h, self.pose[h], self.grip[h]);
            i.hands[h].button = self.button[h];
        }
        i
    }

    pub fn run(&mut self, g: &mut Game, secs: f32) {
        let frames = (secs / FRAME).round().max(1.0) as usize;
        for _ in 0..frames {
            g.advance(FRAME, &self.input());
            self.events.extend(g.sim.events.iter().copied());
            self.game_events.extend(g.events.iter().copied());
        }
    }

    /// Moves hand `h` to `to` over `secs`.
    pub fn glide(&mut self, g: &mut Game, h: usize, to: Pose, secs: f32) {
        let from = self.pose[h];
        let frames = (secs / FRAME).round().max(1.0) as usize;
        for k in 1..=frames {
            self.pose[h] = from.lerp(to, k as f32 / frames as f32);
            self.run(g, FRAME);
        }
    }

    /// Hand `h` from above onto prop `p`, closing on it and lifting it.
    pub fn take(&mut self, g: &mut Game, h: usize, p: usize) {
        let c = g.sim.prop_pose(p).position;
        let over = |up: f32| self.grabbing(c + Vec3::Y * up);
        let (a, b, lift) = (over(0.12), over(0.03), over(0.25));
        self.glide(g, h, a, 0.4);
        self.glide(g, h, b, 0.3);
        self.grip[h] = 1.0;
        self.run(g, 0.15);
        assert_eq!(
            g.sim.holding(h),
            Some(p),
            "took the {}",
            g.sim.prop_kind(p).name()
        );
        self.glide(g, h, lift, 0.3);
    }

    /// One haul on the tail of the rope with hand `h`: take it, pull it
    /// `back` (a vector in the world), let go.
    pub fn haul(&mut self, g: &mut Game, h: usize, back: Vec3) -> bool {
        let Some(tail) = g.sim.rope_views().into_iter().find_map(|r| r.tail) else {
            return false;
        };
        self.grip[h] = 0.0;
        let (on, pulled) = (self.grabbing(tail), self.grabbing(tail + back));
        self.glide(g, h, on, 0.2);
        self.grip[h] = 1.0;
        self.run(g, 0.05);
        self.glide(g, h, pulled, 0.3);
        self.grip[h] = 0.0;
        self.run(g, 0.05);
        true
    }

    /// The right hand over its shoulder to the quiver, closing on an arrow
    /// (a rope arrow with the bow hand's button held).
    pub fn quiver(&mut self, g: &mut Game, rope: bool) -> usize {
        let over = self.grabbing(self.head().apply(Vec3::new(0.15, -0.1, 0.15)));
        self.grip[RIGHT] = 0.0;
        self.glide(g, RIGHT, over, 0.3);
        self.button[LEFT] = rope;
        self.grip[RIGHT] = 1.0;
        self.run(g, 0.1);
        self.button[LEFT] = false;
        g.sim.holding(RIGHT).expect("an arrow from the quiver")
    }

    /// Nocks the arrow in the right hand on the bow in the left, draws it
    /// full and looses it at `target`.
    pub fn loose_at(&mut self, g: &mut Game, bow: usize, arrow: usize, target: Vec3) {
        use vp_sim::model::{self, Model};
        let eye = self.head().position - Vec3::Y * 0.1;
        let aimed = |d: Vec3| {
            let r = toward(d);
            Pose::new(eye + r * Vec3::new(0.0, 0.0, -0.55), r)
        };
        let launch = aimed((target - eye).normalize()).position;
        let dir = aim(launch, target);
        let holding = |m: Model, h: usize, pose: Pose| pose.then(m.grip(h).unwrap().inverse());
        self.glide(g, LEFT, holding(Model::Bow, LEFT, aimed(dir)), 0.35);
        self.run(g, 0.1);
        let bp = g.sim.prop_pose(bow);
        let vp_sim::room::PropKind::Model(m) = g.sim.prop_kind(arrow) else {
            panic!("not an arrow");
        };
        let at = |back: f32| holding(m, RIGHT, bp.then(model::nocked(back)));
        self.glide(g, RIGHT, at(0.15), 0.25);
        self.glide(g, RIGHT, at(0.0), 0.2);
        assert!(
            g.sim.nocked_on(bow).is_some_and(|(a, _, _)| a == arrow),
            "the arrow nocks"
        );
        self.glide(g, RIGHT, at(model::DRAW_MAX), 0.3);
        self.run(g, 0.1);
        self.grip[RIGHT] = 0.0;
        self.run(g, 0.05);
    }

    /// A teleport toward `to` (a point on the floor): an arc from the
    /// chest, thrown the way a player would aim it, lower or higher until
    /// it comes down as near `to` as it can; then standing where it
    /// landed, facing the way it went. `None` if the level or the game
    /// would not have any of them.
    pub fn teleport(&mut self, g: &mut Game, to: Vec3) -> Option<Vec3> {
        if !g.may_teleport() {
            return None;
        }
        let flat = Vec3::new(to.x - self.feet.x, 0.0, to.z - self.feet.z);
        let ahead = flat.normalize_or(Vec3::NEG_Z);
        let eye = self.head().position;
        let hand = self.feet + Vec3::Y * 1.2 + ahead * 0.3;
        let at = [
            -1.2, -0.8, -0.5, -0.3, -0.15, 0.0, 0.15, 0.3, 0.45, 0.6, 0.8,
        ]
        .into_iter()
        .filter_map(|up| {
            g.sim
                .teleport_arc_seen(eye, hand, ahead + Vec3::Y * up)
                .landing
                .filter(|l| l.ok() && g.may_land(l.at))
                .map(|l| l.at)
        })
        .min_by(|a, b| (*a - to).length().total_cmp(&(*b - to).length()))?;
        self.stand(g, at, ahead.x.atan2(-ahead.z));
        Some(at)
    }

    /// Teleports toward `to` until within `near` of it (flat), a moment
    /// between each. Panics if it cannot get there in a dozen.
    pub fn go(&mut self, g: &mut Game, to: Vec3, near: f32) {
        for _ in 0..12 {
            let left = Vec3::new(to.x - self.feet.x, 0.0, to.z - self.feet.z).length();
            if left < near {
                return;
            }
            self.teleport(g, to)
                .unwrap_or_else(|| panic!("no landing toward {to} from {}", self.feet));
            self.run(g, 0.2);
        }
        panic!("never got to {to}: at {}", self.feet);
    }

    /// The right hand that puts the tip of a pen it holds at `tip`, the
    /// fingers tipped down by `pitch` (radians).
    pub fn writing(&self, tip: Vec3, pitch: f32) -> Pose {
        let r = facing(self.yaw) * Quat::from_rotation_x(-pitch);
        let grip = vp_sim::room::PropKind::Marker
            .grip()
            .expect("a marker has a grip");
        Pose::new(tip - r * grip.apply(vp_sim::room::MARKER_TIP), r)
    }

    /// One line on the sheet with the pen in the right hand, from `a` to
    /// `b` (right and up from the sheet's middle, m): down onto it, along,
    /// and off.
    pub fn stroke(&mut self, g: &mut Game, a: vp_sim::Vec2, b: vp_sim::Vec2, secs: f32) {
        let sheet = hd_sim::level::SHEET;
        let pitch = 0.3;
        let (off, on) = (0.05, -0.004);
        let from = self.writing(sheet.at(a, off), pitch);
        self.glide(g, RIGHT, from, 0.35);
        let down = self.writing(sheet.at(a, on), pitch);
        self.glide(g, RIGHT, down, 0.15);
        let along = self.writing(sheet.at(b, on), pitch);
        self.glide(g, RIGHT, along, secs);
        let up = self.writing(sheet.at(b, off), pitch);
        self.glide(g, RIGHT, up, 0.15);
    }

    pub fn said(&self, id: &str) -> bool {
        self.game_events
            .iter()
            .any(|e| matches!(e, GameEvent::Said(l) if l.id == id))
    }

    pub fn saw(&self, f: impl Fn(&GameEvent) -> bool) -> bool {
        self.game_events.iter().any(f)
    }
}

/// A rotation that points -Z along `d`.
pub fn toward(d: Vec3) -> Quat {
    let d = d.normalize();
    facing(d.x.atan2(-d.z)) * Quat::from_rotation_x(d.y.asin())
}

/// The way to loose a full-draw arrow from `from` to hit `target`: aimed
/// above it by its fall on the way.
pub fn aim(from: Vec3, target: Vec3) -> Vec3 {
    let flight = (target - from).length() / vp_sim::model::ARROW_SPEED;
    (target + Vec3::Y * 0.5 * 9.81 * flight * flight - from).normalize()
}
