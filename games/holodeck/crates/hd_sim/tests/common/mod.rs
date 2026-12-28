//! Scripted hands for the game's tests: where the head stands, both
//! controllers, their grips and buttons, at the headset's 72 frames a
//! second.
#![allow(dead_code)]

use hd_sim::level;
use hd_sim::vp_sim::{
    self, Event, HandInput, Input, LEFT, Pose, Quat, RIGHT, Tuning, Vec2, Vec3, facing,
};
use hd_sim::{Beat, Game, GameEvent};

pub const FRAME: f32 = 1.0 / 72.0;

pub struct Hands {
    /// Where the player stands (on the floor) and faces.
    pub feet: Vec3,
    pub yaw: f32,
    /// The hands, in their own frame (palm down, fingers ahead).
    pub pose: [Pose; 2],
    pub grip: [f32; 2],
    pub trigger: [f32; 2],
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
            trigger: [0.0; 2],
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
        g.shift(delta);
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
            i.hands[h].trigger = self.trigger[h];
        }
        i
    }

    pub fn run(&mut self, g: &mut Game, secs: f32) {
        let frames = (secs / FRAME).round().max(1.0) as usize;
        for _ in 0..frames {
            self.frame(g);
        }
    }

    /// One frame; if the game moved the player, the rig goes with them.
    pub fn frame(&mut self, g: &mut Game) {
        g.advance(FRAME, &self.input());
        self.events.extend(g.sim.events.iter().copied());
        self.game_events.extend(g.events.iter().copied());
        for e in &g.events {
            if let GameEvent::Moved { by } = *e {
                self.feet += by;
                for p in &mut self.pose {
                    p.position += by;
                }
            }
        }
    }

    /// Walks to `to` (on the floor) over `secs`, the hands coming along:
    /// steps, not a teleport. Stops at once if the game moves the player.
    pub fn walk(&mut self, g: &mut Game, to: Vec3, secs: f32) {
        let from = self.feet;
        let frames = (secs / FRAME).round().max(1.0) as usize;
        let mut last = from;
        for k in 1..=frames {
            let want = from.lerp(to, k as f32 / frames as f32);
            let step = want - last;
            last = want;
            self.feet += step;
            for p in &mut self.pose {
                p.position += step;
            }
            let moved = self.game_events.len();
            self.frame(g);
            if self.game_events[moved..]
                .iter()
                .any(|e| matches!(e, GameEvent::Moved { .. }))
            {
                return;
            }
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
        self.loose_drawn(g, bow, arrow, target, vp_sim::model::DRAW_MAX);
    }

    /// As [`Hands::loose_at`], drawn back `draw` m.
    pub fn loose_drawn(&mut self, g: &mut Game, bow: usize, arrow: usize, target: Vec3, draw: f32) {
        use vp_sim::model::{self, Model};
        let eye = self.head().position - Vec3::Y * 0.1;
        let aimed = |d: Vec3| {
            let r = toward(d);
            Pose::new(eye + r * Vec3::new(0.0, 0.0, -0.55), r)
        };
        // The arrow flies along the line it lies on, nocked: off to the
        // bow's side of where the bow is held, so aimed from there.
        let mut dir = (target - eye).normalize();
        for _ in 0..4 {
            dir = aim(aimed(dir).then(model::nocked(0.0)).position, target);
        }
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
        self.glide(g, RIGHT, at(draw), 0.3);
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

/// The ids of the lines said, in order.
pub fn lines_said(h: &Hands) -> Vec<&'static str> {
    h.game_events
        .iter()
        .filter_map(|e| match e {
            GameEvent::Said(l) => Some(l.id),
            _ => None,
        })
        .collect()
}

/// Waits until nobody is speaking and nothing is waiting to be said.
pub fn hear_out(h: &mut Hands, g: &mut Game) {
    let from = g.time();
    h.run(g, 0.1);
    while g.saying().is_some() {
        h.run(g, 0.25);
        assert!(
            g.time() - from < 60.0,
            "somebody never stopped talking: {:?}",
            lines_said(h).iter().rev().take(8).collect::<Vec<_>>()
        );
    }
}

/// Down in the shuttle to the open hatch, and the pilot's last word.
pub fn land(h: &mut Hands, g: &mut Game) {
    while g.beat() == Beat::Descent {
        h.run(g, 0.5);
        assert!(g.time() < 40.0, "the shuttle never landed");
    }
    hear_out(h, g);
}

/// From the cabin to the desk, and what the clerk has to say.
pub fn to_the_desk(h: &mut Hands, g: &mut Game) {
    h.go(g, level::SIGN_SPOT, 0.6);
    // The last step is the player's own, in their room.
    h.stand(g, level::SIGN_SPOT, level::SIGN_YAW);
    hear_out(h, g);
}

/// An X on the sheet with the pen in the right hand.
pub fn draw_x(h: &mut Hands, g: &mut Game) {
    h.stroke(g, Vec2::new(-0.08, -0.06), Vec2::new(0.08, 0.06), 0.5);
    h.stroke(g, Vec2::new(-0.08, 0.06), Vec2::new(0.08, -0.06), 0.5);
    h.run(g, 0.2);
}

/// Takes the watch off the desk with hand `with` and presses it to the
/// other hand's wrist.
pub fn put_on_watch(h: &mut Hands, g: &mut Game, with: usize) {
    let watch = g.props.watch;
    let other = 1 - with;
    h.grip[with] = 0.0;
    h.run(g, 0.2);
    h.take(g, with, watch);
    let side = if other == LEFT { -0.2 } else { 0.2 };
    let arm = h.hand(side, 1.15, 0.3);
    h.glide(g, other, arm, 0.3);
    h.run(g, 0.3);
    assert_eq!(g.watch(), None, "held, it is not yet worn");
    let wrist = arm.apply(level::WRIST);
    let onto = h.grabbing(wrist + Vec3::Y * 0.03);
    h.glide(g, with, onto, 0.5);
    h.run(g, 0.2);
}

/// A game skipped to `beat`, and hands standing where it happens.
pub fn at(beat: Beat) -> (Game, Hands) {
    let mut g = Game::new(Tuning::default());
    g.skip_to(beat);
    let (feet, yaw) = beat.spot();
    // Past the bench, in the program, the bow is in hand.
    if beat.in_program() && beat > Beat::Balloons {
        let mut h = Hands::at(level::START, 0.0);
        h.run(&mut g, 0.3);
        let bow = g.props.bow;
        h.take(&mut g, LEFT, bow);
        h.stand(&mut g, feet, yaw);
        h.run(&mut g, 0.3);
        assert_eq!(g.sim.holding(LEFT), Some(bow));
        return (g, h);
    }
    let mut h = Hands::at(feet, yaw);
    h.run(&mut g, 0.3);
    (g, h)
}

/// How many times line `id` was said.
pub fn times(h: &Hands, id: &str) -> usize {
    lines_said(h).into_iter().filter(|said| *said == id).count()
}

/// From wherever the watch is on, its arrow followed to Deck 7's arch,
/// and through it on foot: into the program.
pub fn enter_deck(h: &mut Hands, g: &mut Game) {
    let outside = Vec3::new(hd_sim::level::THRESHOLD_X + 1.0, 0.0, 1.0);
    for _ in 0..20 {
        let left = Vec3::new(outside.x - h.feet.x, 0.0, outside.z - h.feet.z).length();
        if left < 1.6 {
            break;
        }
        let way = g.waypoint().expect("the watch points somewhere");
        assert_eq!(way.name, "DECK 7");
        let to = if way.last { outside } else { way.at };
        h.teleport(g, to)
            .unwrap_or_else(|| panic!("no landing toward {to} from {}", h.feet));
        h.run(g, 1.2);
    }
    h.stand(g, outside, -std::f32::consts::FRAC_PI_2);
    while g.door() < 1.0 {
        h.run(g, 0.25);
        assert!(g.beat_time() < 60.0, "the door never opened");
    }
    let inside = Vec3::new(hd_sim::level::THRESHOLD_X - 1.0, 0.0, 1.0);
    h.walk(g, inside, 1.2);
    h.run(g, 0.2);
}

/// Looses arrows from the bow in the left hand at prop `mark` (a thing
/// that may be moving: aimed where it will be when the arrow gets
/// there) until `hit` says so or `tries` are spent. The arrows it took.
pub fn shoot(
    h: &mut Hands,
    g: &mut Game,
    rope: bool,
    mark: usize,
    tries: usize,
    hit: impl Fn(&Game) -> bool,
) -> usize {
    let bow = g.props.bow;
    for k in 1..=tries {
        let arrow = h.quiver(g, rope);
        // Watched a moment: how it goes, and how that is changing (a bird
        // on its circle).
        let v0 = g.sim.prop_velocity(mark);
        h.run(g, 0.2);
        let c = g.sim.prop_pose(mark).position;
        let v = g.sim.prop_velocity(mark);
        let acc = (v - v0) / 0.2;
        let ahead = |t: f32| c + v * t + 0.5 * acc * t * t;
        let eye = h.head().position;
        // The draw takes about 1.3 s from here; then the flight.
        let mut at = ahead(1.3);
        for _ in 0..3 {
            let flight = (at - eye).length() / hd_sim::vp_sim::model::ARROW_SPEED;
            at = ahead(1.3 + flight);
        }
        h.loose_at(g, bow, arrow, at);
        h.run(g, 1.2);
        if hit(g) {
            return k;
        }
    }
    panic!("missed {mark} {tries} times");
}
