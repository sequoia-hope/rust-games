//! The game in the headset, without the headset: the controllers to an
//! action, the simulation stepped at its fixed rate, and where the player
//! is in the world (the "rig": the tracking space's pose in the world).
//!
//! Two ways to be there (A switches):
//!
//! - **Stand**: on the pad beside Rover, at its own scale, as you would
//!   stand by the real robot with its remote. Walk round it in the room;
//!   the right stick flicks a turn, its click brings you back beside Rover.
//! - **Ride**: on Rover's mast, where its sensor head looks from. The way
//!   you face when the ride starts is Rover's forward; the horizon stays
//!   level unless tilt is on (left stick click), since a rocking horizon is
//!   what makes people sick.

use glam::{Quat, Vec3};
use pk_lockstep::pacing::{Pacing, Tween};
use pk_xr::touch::{LEFT, RIGHT, Touch, button};
use pk_xr::view::Pose;
use rv_sim::{Action, Config, Observation, RoverPose, SPOTS, Sim};

use crate::mesh::sensor_head;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stance {
    Stand,
    Ride,
}

impl Stance {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "stand" => Some(Self::Stand),
            "ride" => Some(Self::Ride),
            _ => None,
        }
    }
}

/// What the player asked for this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Controls {
    /// -1..1: forward and back, left and right.
    pub throttle: f32,
    pub steer: f32,
    /// One-shot presses.
    pub switch_stance: bool,
    pub next_mode: bool,
    pub restart: bool,
    pub next_spot: bool,
    pub pause: bool,
    pub come: bool,
    pub tilt: bool,
    /// The workshop's door, up or down.
    pub door: bool,
    /// A snap turn: -1 left, 1 right.
    pub turn: i32,
}

/// The stick's dead middle, then gentle near the centre.
fn curve(x: f32) -> f32 {
    let a = ((x.abs() - 0.08) / 0.92).clamp(0.0, 1.0);
    (0.4 * a + 0.6 * a * a).copysign(x)
}

/// The Touch controllers to [`Controls`].
///
/// Right trigger forward, left trigger back (or the left stick up and
/// down); the left stick steers; the right grip crawls at a third. A stands
/// or rides, B changes the steering mode, X the spot, Y starts it again,
/// the menu button pauses, the left grip works the workshop's door. The
/// right stick flicks a turn, its click brings
/// you to Rover; the left stick's click tilts the ride with Rover.
pub fn controls(now: &Touch, before: &Touch) -> Controls {
    let (l, r) = (&now.hands[LEFT], &now.hands[RIGHT]);
    let triggers = r.trigger - l.trigger;
    let mut throttle = if r.trigger > 0.05 || l.trigger > 0.05 {
        triggers
    } else {
        curve(l.stick.y)
    };
    if r.squeeze > 0.6 {
        throttle /= 3.0;
    }
    Controls {
        throttle: throttle.clamp(-1.0, 1.0),
        steer: curve(l.stick.x),
        switch_stance: now.pressed(before, button::A),
        next_mode: now.pressed(before, button::B),
        next_spot: now.pressed(before, button::X),
        restart: now.pressed(before, button::Y),
        pause: now.pressed(before, button::MENU),
        come: now.pressed(before, button::RIGHT_STICK),
        tilt: now.pressed(before, button::LEFT_STICK),
        door: now.hands[LEFT].squeeze > 0.6 && before.hands[LEFT].squeeze <= 0.6,
        turn: now.flick(before, RIGHT, 0, 0.6),
    }
}

/// Where the rider's eyes are, from the centre of Rover's sensor head: above
/// it and a little behind, so it and the deck are below the view.
pub const SEAT: Vec3 = Vec3::new(0.0, 0.14, 0.06);

/// The turn about Y that faces `yaw` (positive right from -Z).
fn facing(yaw: f32) -> Quat {
    Quat::from_rotation_y(-yaw)
}

/// Which way a rotation faces, flat: its yaw (positive right from -Z).
pub fn yaw_of(q: Quat) -> f32 {
    let f = q * Vec3::NEG_Z;
    f.x.atan2(-f.z)
}

/// The rig that puts a head now at `head` (in the tracking space) at
/// `at` in the world, facing `yaw`, the floor level kept.
fn rig_putting(head: Pose, at: Vec3, yaw: f32, floor: f32) -> Pose {
    let turn = facing(yaw - yaw_of(head.orientation));
    let flat = Vec3::new(head.position.x, 0.0, head.position.z);
    let p = Vec3::new(at.x, floor, at.z) - turn * flat;
    Pose::new(p, turn)
}

/// The game.
pub struct Play {
    pub sim: Sim,
    /// The frame loop: the unstepped time, and the two poses, one step
    /// apart, that a frame is drawn between ([`Play::between`]).
    tween: Tween<RoverPose>,
    pub paused: bool,
    pub stance: Stance,
    /// Ride with Rover's pitch and roll, not level.
    pub tilt: bool,
    pub spawn: usize,
    pub action: Action,
    pub obs: Observation,
    pub pose: RoverPose,
    /// Where the tracking space stands while standing.
    stand: Pose,
    /// The head's pose when the ride began, flattened to its yaw: it is put
    /// at Rover's seat.
    anchor: Option<Pose>,
    /// A turn of the ride's view from Rover's forward (snap turns).
    ride_turn: f32,
    /// The seat's smoothed height (the suspension's chatter taken out).
    seat_y: Option<f32>,
    /// Where the player's head was last, in the world.
    pub eye: Vec3,
    /// A note for the log after something changed.
    pub notice: Option<String>,
    /// The last frame's for the rumble: belly touching, vertical speed.
    was: (bool, f32),
    pub rumble: f32,
}

impl Play {
    /// The game at its first spot, the workshop, its door on the way up.
    pub fn new(cfg: Config) -> Self {
        let mut sim = Sim::in_level(cfg, SPOTS[0].level);
        sim.set_door(true);
        let obs = sim.observe();
        let pose = sim.pose();
        // At most a tenth of a second of catching up a frame.
        let step = f64::from(sim.config().dt());
        Self {
            tween: Tween::new(Pacing::new(step, (0.1 / step) as u32, 0.1), pose),
            sim,
            paused: false,
            stance: Stance::Stand,
            tilt: false,
            spawn: 0,
            action: Action::default(),
            obs,
            pose,
            stand: Pose::IDENTITY,
            anchor: None,
            ride_turn: 0.0,
            seat_y: None,
            eye: Vec3::ZERO,
            notice: None,
            was: (false, 0.0),
            rumble: 0.0,
        }
    }

    /// Rover to one of [`SPOTS`], in its level.
    pub fn go_to(&mut self, i: usize) {
        let i = i % SPOTS.len();
        let s = &SPOTS[i];
        if s.level != self.sim.level() {
            let mode = self.sim.mode();
            self.sim = Sim::in_level(self.sim.config().clone(), s.level);
            self.sim.set_mode(mode);
            self.sim.set_door(true);
        }
        self.sim.place(s.at[0], s.at[1], s.yaw);
        self.spawn = i;
        self.obs = self.sim.observe();
        self.pose = self.sim.pose();
        self.tween.cut(self.pose);
        self.seat_y = None;
        self.notice = Some(format!("spot: {}", s.name));
    }

    /// Rover's position and flat heading, as drawn this frame.
    fn rover_now(&self) -> (Vec3, Quat) {
        let (a, b, t) = self.between();
        let (a, b) = (&a.chassis, &b.chassis);
        let p = Vec3::from(a.position).lerp(Vec3::from(b.position), t);
        let q = Quat::from_array(a.rotation).slerp(Quat::from_array(b.rotation), t);
        (p, q)
    }

    /// What a frame draws Rover between: the pose one step before the
    /// latest, the latest, and how far from the one to the other. (While
    /// paused it stays where it was.)
    pub fn between(&self) -> (&RoverPose, &RoverPose, f32) {
        (
            self.tween.prev(),
            self.tween.curr(),
            self.tween.alpha() as f32,
        )
    }

    /// Stands the player beside Rover: a little behind it and to its right,
    /// facing the way it faces, so it is ahead and to the left.
    pub fn come(&mut self, head: Pose) {
        let (p, q) = self.rover_now();
        let yaw = yaw_of(q);
        let at = p + facing(yaw) * Vec3::new(1.0, 0.0, 1.8);
        let floor = self.sim.level().floor(at.x, at.z);
        self.stand = rig_putting(head, at, yaw, floor);
    }

    /// One frame: `dt` seconds of the controls `c`, with the head at `head`
    /// in the tracking space.
    pub fn update(&mut self, dt: f32, c: &Controls, head: Pose) {
        let dt = dt.clamp(0.0, 0.1);
        if c.switch_stance {
            self.stance = match self.stance {
                Stance::Stand => Stance::Ride,
                Stance::Ride => Stance::Stand,
            };
            self.anchor = None;
            if self.stance == Stance::Stand {
                self.come(head);
            }
        }
        if c.next_mode {
            let m = self.sim.mode().next();
            self.sim.set_mode(m);
            self.notice = Some(format!("steering: {}", m.name()));
        }
        if c.restart {
            self.go_to(self.spawn);
        }
        if c.next_spot {
            self.go_to(self.spawn + 1);
            if self.stance == Stance::Stand {
                self.come(head);
            }
        }
        if c.pause {
            self.paused = !self.paused;
        }
        if c.tilt {
            self.tilt = !self.tilt;
            self.notice = Some(format!(
                "ride: {}",
                if self.tilt { "tilt" } else { "level" }
            ));
        }
        if c.door && self.sim.level() == rv_sim::Level::Workshop {
            let up = !self.sim.door_opening();
            self.sim.set_door(up);
            self.notice = Some(format!("door: {}", if up { "up" } else { "down" }));
        }
        if c.come && self.stance == Stance::Stand {
            self.come(head);
        }
        if c.turn != 0 {
            let step = c.turn as f32 * 30f32.to_radians();
            match self.stance {
                // About the head, so it stays where it is.
                Stance::Stand => {
                    let pivot = self.stand.apply(head.position);
                    let turn = facing(step);
                    self.stand = Pose::new(
                        pivot + turn * (self.stand.position - pivot),
                        (turn * self.stand.orientation).normalize(),
                    );
                }
                Stance::Ride => self.ride_turn += step,
            }
        }
        if self.stance == Stance::Ride && self.anchor.is_none() {
            let flat = Vec3::new(head.position.x, head.position.y, head.position.z);
            self.anchor = Some(Pose::new(flat, facing(yaw_of(head.orientation))));
            self.ride_turn = 0.0;
        }

        self.action = Action::drive(c.throttle, c.steer);
        self.step(dt);
        self.eye = self.rig(0.0).then(head).position;
    }

    /// The simulation stepped through `dt` at its own rate.
    pub fn step(&mut self, dt: f32) {
        if self.paused {
            return;
        }
        let action = self.action;
        let stepped = self.tween.frame(
            f64::from(dt),
            &mut self.sim,
            |sim| {
                sim.step(action);
            },
            Sim::pose,
        );
        if stepped > 0 {
            self.pose = *self.tween.curr();
            self.obs = self.sim.observe();
            let vy = self.obs.linear_velocity[1];
            let thump = (self.was.1 - vy).max(0.0);
            let belly = self.obs.belly_contact && !self.was.0;
            self.rumble = if belly {
                0.7
            } else {
                ((thump - 0.25) * 0.8).clamp(0.0, 0.6)
            };
            self.was = (self.obs.belly_contact, vy);
        } else {
            self.rumble = 0.0;
        }
    }

    /// The tracking space's pose in the world, for a frame lasting `dt`.
    pub fn rig(&mut self, dt: f32) -> Pose {
        match (self.stance, self.anchor) {
            (Stance::Ride, Some(anchor)) => {
                let (p, q) = self.rover_now();
                let seat = p + q * (sensor_head(self.sim.config()) + SEAT);
                // The suspension's chatter out of the seat's height.
                let k = 1.0 - (-dt.max(0.0) / 0.06).exp();
                let y = match self.seat_y {
                    Some(y) if (y - seat.y).abs() < 0.5 => y + (seat.y - y) * k,
                    _ => seat.y,
                };
                self.seat_y = Some(y);
                let turn = if self.tilt { q } else { facing(yaw_of(q)) };
                let seat = Pose::new(
                    Vec3::new(seat.x, y, seat.z),
                    (turn * facing(self.ride_turn)).normalize(),
                );
                // world ← seat ← (anchor ← tracking): the anchor is the seat.
                let inv = Pose::new(
                    -(anchor.orientation.inverse() * anchor.position),
                    anchor.orientation.inverse(),
                );
                seat.then(inv)
            }
            _ => {
                self.seat_y = None;
                self.stand
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec2;

    /// On the test pad, where there is room.
    fn on_the_pad() -> Play {
        let mut p = Play::new(Config::default());
        p.go_to(rv_sim::spot_named("start").unwrap());
        p
    }

    fn near(a: Vec3, b: Vec3, tol: f32) -> bool {
        (a - b).length() < tol
    }

    fn head_at(x: f32, z: f32, yaw: f32) -> Pose {
        Pose::new(Vec3::new(x, 1.6, z), facing(yaw))
    }

    /// What is in the eyes moves as evenly as Rover does, at a headset's
    /// rates and with ragged frames (R8). The ride's seat is on this pose:
    /// when it was drawn unevenly, so was the whole world.
    #[test]
    fn rover_is_drawn_moving_evenly_whatever_the_frame_times() {
        use pk_lockstep::pacing::{Evenness, frames};
        for hz in [72.0, 90.0, 120.0] {
            let mut p = on_the_pad();
            p.action = Action::drive(0.6, 0.0);
            for _ in 0..120 {
                p.step(1.0 / 60.0);
            }
            let mut last = p.rover_now().0;
            let mut moves = Vec::new();
            for dt in frames(hz, 0.002, 11).take(160) {
                p.step(dt as f32);
                let at = p.rover_now().0;
                moves.push((dt, f64::from(at.distance(last))));
                last = at;
            }
            let (time, way) = moves
                .iter()
                .fold((0.0, 0.0), |(t, w), (dt, m)| (t + dt, w + m));
            let speed = way / time;
            assert!(speed > 1.0, "{hz} Hz: {speed} m/s");
            let mut even = Evenness::default();
            for (dt, moved) in moves {
                even.frame(dt, moved, speed);
            }
            assert!(even.worst() < 0.05, "{hz} Hz: {even:?}");
        }
    }

    #[test]
    fn triggers_drive_and_the_stick_steers() {
        let mut t = Touch::default();
        let none = Touch::default();
        t.hands[RIGHT].trigger = 1.0;
        t.hands[LEFT].stick = Vec2::new(0.5, 0.0);
        let c = controls(&t, &none);
        assert_eq!(c.throttle, 1.0);
        assert!(c.steer > 0.0 && c.steer < 0.5, "gentle near the middle");
        t.hands[RIGHT].squeeze = 1.0;
        assert!(
            (controls(&t, &none).throttle - 1.0 / 3.0).abs() < 1e-6,
            "the grip crawls"
        );
        let mut back = Touch::default();
        back.hands[LEFT].trigger = 1.0;
        assert_eq!(controls(&back, &none).throttle, -1.0);
        let mut stick = Touch::default();
        stick.hands[LEFT].stick = Vec2::new(0.0, 1.0);
        assert_eq!(
            controls(&stick, &none).throttle,
            1.0,
            "the stick drives without triggers"
        );
        stick.hands[LEFT].stick = Vec2::new(0.05, 0.05);
        let c = controls(&stick, &none);
        assert_eq!((c.throttle, c.steer), (0.0, 0.0), "a dead middle");
        let a = Touch {
            buttons: button::A,
            ..Touch::default()
        };
        assert!(controls(&a, &none).switch_stance && !controls(&a, &a).switch_stance);
    }

    #[test]
    fn standing_puts_the_player_beside_rover_facing_its_way() {
        let mut p = Play::new(Config::default());
        p.go_to(rv_sim::spot_named("rocks").unwrap()); // the rocks: facing +X
        // Wherever the head happens to be in the room, and however it faces.
        let head = head_at(1.3, -0.7, 2.0);
        p.come(head);
        let rig = p.rig(0.0);
        let eye = rig.then(head);
        let (rover, q) = p.rover_now();
        let yaw = yaw_of(q);
        assert!((yaw - std::f32::consts::FRAC_PI_2).abs() < 0.05);
        assert!(
            (yaw_of(eye.orientation) - yaw).abs() < 1e-4,
            "facing Rover's way"
        );
        assert!(
            (eye.position.y - 1.6).abs() < 1e-5,
            "the floor is the pad's"
        );
        let off = eye.position - rover;
        let d = Vec2::new(off.x, off.z).length();
        assert!(d > 1.5 && d < 2.5, "beside it: {d} m");
        // Rover is ahead of the eye.
        let ahead = eye.orientation * Vec3::NEG_Z;
        assert!(ahead.dot(rover - eye.position) > 0.5);
    }

    #[test]
    fn a_snap_turn_keeps_the_head_where_it_is() {
        let mut p = Play::new(Config::default());
        let head = head_at(0.4, 0.3, 0.0);
        p.come(head);
        let before = p.rig(0.0).then(head);
        let c = Controls {
            turn: 1,
            ..Controls::default()
        };
        p.update(0.0, &c, head);
        let after = p.rig(0.0).then(head);
        assert!(near(before.position, after.position, 1e-4));
        let turned = yaw_of(after.orientation) - yaw_of(before.orientation);
        assert!((turned - 30f32.to_radians()).abs() < 1e-4, "{turned}");
    }

    #[test]
    fn riding_puts_the_head_on_the_mast_facing_ahead() {
        let mut p = Play::new(Config::default());
        p.go_to(rv_sim::spot_named("rocks").unwrap());
        // The head's pose in the room when A is pressed: that becomes the seat.
        let head = head_at(-0.5, 0.8, -1.0);
        let c = Controls {
            switch_stance: true,
            ..Controls::default()
        };
        p.update(1.0 / 72.0, &c, head);
        assert_eq!(p.stance, Stance::Ride);
        let rig = p.rig(1.0 / 72.0);
        let eye = rig.then(head);
        let (rover, q) = p.rover_now();
        let mast = rover + q * sensor_head(p.sim.config());
        assert!(near(eye.position, mast + q * SEAT, 0.05), "{eye:?}");
        assert!((yaw_of(eye.orientation) - yaw_of(q)).abs() < 1e-3);
        // Leaning 20 cm to the right in the room moves the eye 20 cm to
        // Rover's right.
        let lean = Pose::new(
            head.position + head.orientation * Vec3::new(0.2, 0.0, 0.0),
            head.orientation,
        );
        let moved = rig.then(lean).position - eye.position;
        assert!(near(moved, q * Vec3::new(0.2, 0.0, 0.0), 1e-3), "{moved:?}");
    }

    #[test]
    fn the_ride_keeps_up_as_rover_drives() {
        let mut p = on_the_pad();
        let head = head_at(0.0, 0.0, 0.0);
        let mut c = Controls {
            switch_stance: true,
            ..Controls::default()
        };
        p.update(1.0 / 72.0, &c, head);
        c.switch_stance = false;
        c.throttle = 1.0;
        let start = p.rig(1.0 / 72.0).then(head).position;
        for _ in 0..144 {
            p.update(1.0 / 72.0, &c, head);
        }
        let eye = p.rig(1.0 / 72.0).then(head);
        let (rover, _) = p.rover_now();
        let gone = start - eye.position;
        assert!(
            gone.z > 2.0,
            "two seconds ahead the eye has gone with it: {gone:?}"
        );
        let off = eye.position - rover;
        assert!(Vec2::new(off.x, off.z).length() < 0.4, "still on the mast");
    }

    #[test]
    fn frames_step_the_simulation_at_its_own_rate() {
        // 72 frames of 1/72 s are 240 steps, as the simulation alone does it.
        let mut p = on_the_pad();
        let c = Controls {
            throttle: 0.6,
            steer: 0.3,
            ..Controls::default()
        };
        for _ in 0..72 {
            p.update(1.0 / 72.0, &c, Pose::IDENTITY);
        }
        let mut alone = Sim::new(Config::default());
        for _ in 0..p.sim.steps() {
            alone.step(Action::drive(0.6, 0.3));
        }
        assert!((239..=240).contains(&p.sim.steps()));
        assert_eq!(p.sim.state_hash(), alone.state_hash());
    }

    #[test]
    fn spots_cycle_and_restart() {
        let mut p = Play::new(Config::default());
        let head = Pose::IDENTITY;
        let next = Controls {
            next_spot: true,
            ..Controls::default()
        };
        for k in 1..=SPOTS.len() {
            p.update(0.0, &next, head);
            assert_eq!(p.spawn, k % SPOTS.len());
        }
        let [x, z] = SPOTS[0].at;
        assert!(near(
            Vec3::from(p.obs.position) * Vec3::new(1.0, 0.0, 1.0),
            Vec3::new(x, 0.0, z),
            1e-3
        ));
    }

    #[test]
    fn it_starts_in_the_workshop_and_the_left_grip_works_the_door() {
        let mut p = Play::new(Config::default());
        assert_eq!(p.sim.level(), rv_sim::Level::Workshop);
        let none = Controls::default();
        for _ in 0..72 * 6 {
            p.update(1.0 / 72.0, &none, Pose::IDENTITY);
        }
        assert_eq!(p.sim.door(), 1.0, "it rolls up by itself at the start");
        let mut t = Touch::default();
        t.hands[LEFT].squeeze = 1.0;
        let c = controls(&t, &Touch::default());
        assert!(c.door && !controls(&t, &t).door);
        p.update(1.0 / 72.0, &c, Pose::IDENTITY);
        assert!(!p.sim.door_opening());
    }

    #[test]
    fn the_player_stands_on_the_yards_ground() {
        let mut p = Play::new(Config::default());
        p.go_to(rv_sim::spot_named("yard").unwrap());
        let head = head_at(0.2, 0.1, 0.4);
        p.come(head);
        let eye = p.rig(0.0).then(head).position;
        let ground = p.sim.level().floor(eye.x, eye.z);
        assert!(ground < -0.01 && (eye.y - ground - 1.6).abs() < 1e-4);
    }
}
