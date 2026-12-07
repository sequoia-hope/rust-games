//! The game in the headset, without the headset: the controllers to the
//! simulation's hands, where the player stands (the "rig": the tracking
//! space's pose in the world), the stations, and when the real room should
//! show (passthrough).
//!
//! Walk between the stations in the room, or jump: X to the next station
//! (B to the one before), the right stick flicks a 30° turn, its click
//! stands you at the station again, Y puts the station's props back. The
//! hands and what they hold come along on a jump or a turn.

use glam::Vec3;
use pk_xr::touch::{LEFT, RIGHT, Touch, button};
use pk_xr::view::Pose as XrPose;
use vp_sim::room::{self, PropKind, STATIONS};
use vp_sim::{Event, HandInput, Input, Pose, Sim, Tuning, facing};

/// What the player asked for this frame, besides the hands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Controls {
    pub next_station: bool,
    pub prev_station: bool,
    pub reset: bool,
    pub come: bool,
    pub stats: bool,
    /// A snap turn: -1 left, 1 right.
    pub turn: i32,
}

/// X and B step through the stations, Y resets the station's props, the
/// right stick flicks a turn and its click comes back to the station, the
/// menu button logs the gloves' catch rate.
pub fn controls(now: &Touch, before: &Touch) -> Controls {
    Controls {
        next_station: now.pressed(before, button::X),
        prev_station: now.pressed(before, button::B),
        reset: now.pressed(before, button::Y),
        come: now.pressed(before, button::RIGHT_STICK),
        stats: now.pressed(before, button::MENU),
        turn: now.flick(before, RIGHT, 0, 0.6),
    }
}

pub fn to_sim(p: XrPose) -> Pose {
    Pose::new(p.position, p.orientation)
}

pub fn to_xr(p: Pose) -> XrPose {
    XrPose::new(p.position, p.rotation)
}

/// The rig that puts a head now at `head` (in the tracking space) at
/// `at` on the floor, facing `yaw`.
fn rig_putting(head: Pose, at: Vec3, yaw: f32) -> Pose {
    let turn = facing(yaw - head.yaw());
    let flat = Vec3::new(head.position.x, 0.0, head.position.z);
    Pose::new(Vec3::new(at.x, 0.0, at.z) - turn * flat, turn)
}

/// The game.
pub struct Play {
    pub sim: Sim,
    pub station: usize,
    /// The tracking space in the world.
    pub rig: Pose,
    pub time: f32,
    /// The head in the world this frame.
    pub head: Pose,
    /// Lines for the log after something happened.
    pub notices: Vec<String>,
}

impl Play {
    pub fn new(tuning: Tuning) -> Self {
        Self {
            sim: Sim::new(tuning),
            station: 0,
            rig: Pose::IDENTITY,
            time: 0.0,
            head: Pose::at(Vec3::Y * 1.6),
            notices: Vec::new(),
        }
    }

    /// Moves the rig, the hands going with it.
    fn move_rig(&mut self, rig: Pose) {
        let delta = rig.then(self.rig.inverse());
        self.sim.shift(delta);
        self.rig = rig;
    }

    /// Stands the player at station `s`, with the head now at `head` in the
    /// tracking space.
    pub fn go_to(&mut self, s: usize, head: Pose) {
        self.station = s % STATIONS.len();
        let st = STATIONS[self.station];
        let rig = rig_putting(head, st.spot, st.yaw);
        self.move_rig(rig);
        self.notices
            .push(format!("station {}: {}", self.station + 1, st.name));
    }

    /// One frame: `dt` seconds with the controllers at `touch` and the head
    /// at `head`, both in the tracking space.
    pub fn update(&mut self, dt: f32, c: &Controls, touch: &Touch, head: Pose) {
        self.time += dt;
        let n = STATIONS.len();
        if c.next_station {
            self.go_to(self.station + 1, head);
        }
        if c.prev_station {
            self.go_to(self.station + n - 1, head);
        }
        if c.come {
            self.go_to(self.station, head);
        }
        if c.reset {
            self.sim.reset_station(self.station);
            self.notices
                .push(format!("station {}: props put back", self.station + 1));
        }
        if c.stats {
            self.notices.push(self.sim.stats.line());
        }
        if c.turn != 0 {
            // About the head, so it stays where it is.
            let pivot = self.rig.apply(head.position);
            let turn = facing(c.turn as f32 * 30f32.to_radians());
            let rig = Pose::new(
                pivot + turn * (self.rig.position - pivot),
                (turn * self.rig.rotation).normalize(),
            );
            self.move_rig(rig);
        }
        self.head = self.rig.then(head);
        let mut input = Input {
            head: self.head,
            ..Input::default()
        };
        for h in [LEFT, RIGHT] {
            let hand = &touch.hands[h];
            input.hands[h] = HandInput {
                pose: hand.pose.map(|p| self.rig.then(to_sim(p))),
                grip: hand.squeeze,
                trigger: hand.trigger,
            };
        }
        self.sim.advance(dt, &input);
        for e in self.sim.events.clone() {
            if let Some(line) = self.say(e) {
                self.notices.push(line);
            }
        }
    }

    fn say(&self, e: Event) -> Option<String> {
        let name = |p: usize| self.sim.prop_kind(p).name();
        Some(match e {
            Event::Pull { prop, distance, .. } => {
                format!("pulled the {} from {distance:.1} m", name(prop))
            }
            Event::Catch { prop, .. } => {
                format!("caught the {}; {}", name(prop), self.sim.stats.line())
            }
            Event::Miss { prop, .. } => {
                format!("missed the {}; {}", name(prop), self.sim.stats.line())
            }
            Event::Button { button, on } => {
                format!("button {}: {}", button + 1, if on { "on" } else { "off" })
            }
            Event::Crush { .. } => "crushed the can".into(),
            Event::Wear { .. } => "wearing the bucket".into(),
            Event::Stroke {
                points,
                length,
                top_speed,
                ..
            } => format!(
                "stroke: {:.0} cm, {points} points, top speed {top_speed:.1} m/s, {:.1} mm between points",
                100.0 * length,
                1000.0 * length / points.max(1) as f32,
            ),
            Event::Erase { .. } => "erasing".into(),
            Event::Release { prop, speed, .. } if speed > 2.0 => {
                format!("threw the {} at {speed:.1} m/s", name(prop))
            }
            _ => return None,
        })
    }

    /// How far the room has faded away (the orb's circle), 0..1.
    pub fn fade(&self) -> f32 {
        room::void_fade(self.head.position)
    }

    /// Whether the real room is wanted under the picture: a hole in sight
    /// (the window near and ahead, or the lens in a hand) or the room
    /// fading. The
    /// cameras cost power, so they rest otherwise.
    pub fn wants_passthrough(&self) -> bool {
        let lens_held = self
            .sim
            .prop_views()
            .iter()
            .any(|p| p.kind == PropKind::Lens && p.held.is_some());
        // The window within 4 m and in the front half of the view.
        let to = room::WINDOW_CENTER - self.head.position;
        let ahead = self.head.rotation * Vec3::NEG_Z;
        let near_window = to.length() < 4.0 && ahead.dot(to) > 0.0;
        lens_held || near_window || self.fade() > 0.0
    }

    /// The haptics this frame: amplitude per hand.
    pub fn rumble(&self) -> [f32; 2] {
        [self.sim.buzz(LEFT), self.sim.buzz(RIGHT)]
    }
}

/// A head in the tracking space, standing at `at` and facing `yaw`.
pub fn head_pose(at: Vec3, yaw: f32) -> Pose {
    Pose::new(at, facing(yaw))
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Quat;

    #[test]
    fn stations_put_the_head_at_their_spot_facing_them() {
        let mut p = Play::new(Tuning::default());
        let head = head_pose(Vec3::new(0.7, 1.6, -0.4), 1.1);
        for (s, st) in STATIONS.iter().enumerate() {
            p.go_to(s, head);
            let eye = p.rig.then(head);
            assert!((eye.position.x - st.spot.x).abs() < 1e-4);
            assert!((eye.position.z - st.spot.z).abs() < 1e-4);
            assert!(
                (eye.position.y - 1.6).abs() < 1e-4,
                "the floor is the room's"
            );
            let d = (eye.yaw() - st.yaw).rem_euclid(std::f32::consts::TAU);
            assert!(d < 1e-3 || d > std::f32::consts::TAU - 1e-3, "station {s}");
        }
    }

    #[test]
    fn the_controllers_drive_the_hands_where_the_rig_puts_them() {
        let mut p = Play::new(Tuning::default());
        let head = head_pose(Vec3::new(0.0, 1.6, 0.0), 0.0);
        p.go_to(1, head);
        let mut t = Touch::default();
        let held = XrPose::new(Vec3::new(0.2, 1.1, -0.3), Quat::IDENTITY);
        t.hands[RIGHT].pose = Some(held);
        for _ in 0..30 {
            p.update(1.0 / 72.0, &Controls::default(), &t, head);
        }
        let want = p.rig.then(to_sim(held)).position;
        let got = p.sim.hand_views()[RIGHT].target.expect("tracked").position;
        assert!((want - got).length() < 1e-4);
    }

    #[test]
    fn passthrough_is_wanted_near_the_window_and_in_the_circle() {
        let mut p = Play::new(Tuning::default());
        let head = head_pose(Vec3::new(0.0, 1.6, 0.0), 0.0);
        let t = Touch::default();
        p.go_to(0, head);
        p.update(1.0 / 72.0, &Controls::default(), &t, head);
        assert!(!p.wants_passthrough(), "at the hand bench");
        p.go_to(3, head);
        p.update(1.0 / 72.0, &Controls::default(), &t, head);
        assert!(p.wants_passthrough(), "at the window");
        p.go_to(4, head);
        p.update(1.0 / 72.0, &Controls::default(), &t, head);
        assert!(p.fade() > 0.99 && p.wants_passthrough(), "in the circle");
    }

    #[test]
    fn x_and_b_step_through_the_stations() {
        let mut p = Play::new(Tuning::default());
        let head = head_pose(Vec3::new(0.0, 1.6, 0.0), 0.0);
        let t = Touch::default();
        let x = Controls {
            next_station: true,
            ..Controls::default()
        };
        let b = Controls {
            prev_station: true,
            ..Controls::default()
        };
        p.update(0.0, &x, &t, head);
        assert_eq!(p.station, 1);
        p.update(0.0, &b, &t, head);
        p.update(0.0, &b, &t, head);
        assert_eq!(p.station, STATIONS.len() - 1);
    }
}
