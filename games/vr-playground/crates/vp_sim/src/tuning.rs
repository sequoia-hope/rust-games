//! Every feel number in one place, settable by name: the headset reads
//! overrides from `dev.txt` (`catch_radius=0.2`), so a session of tuning
//! needs no rebuild. These are the doc's "live sliders", as a file for now.

/// [`Tuning::hand_pitch_deg`]'s default, and the pitch
/// [`crate::HandInput::from_hand`] assumes.
pub const HAND_PITCH_DEG: f32 = 60.0;

/// The numbers that decide how the interactions feel.
#[derive(Clone, Debug, PartialEq)]
pub struct Tuning {
    /// Physics steps a second.
    pub physics_hz: f32,
    /// How far from the palm a prop can be and still be grabbed, m.
    pub grab_radius: f32,
    /// The palm's catch volume for props in flight (pulled or thrown), m.
    pub catch_radius: f32,
    /// The grip's pull past which a hand closes, and below which it opens
    /// again (hysteresis), 0..1.
    pub grip_close: f32,
    pub grip_open: f32,
    /// The fastest a hand body chases its controller, m/s and rad/s.
    pub hand_max_speed: f32,
    pub hand_max_spin: f32,
    /// How far a hand body may lag its controller (stopped by a wall) before
    /// it gives up and jumps to it, letting go of what it held, m.
    pub hand_snap: f32,
    /// How far the hand points below the controller's grip axis, degrees.
    /// A Touch controller's grip pose runs along its handle, which leans
    /// up and forward from where the fist points.
    pub hand_pitch_deg: f32,
    /// The time a throw's speed is averaged over, s, and a gain on it.
    pub throw_window: f32,
    pub throw_scale: f32,
    /// The gravity gloves: the pointing cone's half angle, degrees; how far
    /// they reach, m.
    pub pull_cone_deg: f32,
    pub pull_range: f32,
    /// A flick: the wrist pitching back faster than `flick_rate` rad/s, or
    /// the hand pulled back faster than `flick_speed` m/s.
    pub flick_rate: f32,
    pub flick_speed: f32,
    /// A pulled prop's flight time: `pull_time` plus `pull_time_per_m` a
    /// metre of distance, s.
    pub pull_time: f32,
    pub pull_time_per_m: f32,
    /// Steer a pulled prop to where the hand is now, all the way in.
    pub pull_homing: bool,
    /// How hard the grip must be squeezed to crush a can, and for how long.
    pub crush_grip: f32,
    pub crush_time: f32,
    /// The pistol. How near the slide (its rear two thirds, above the
    /// grip) a closing hand takes it to rack, m; how far back it must be
    /// pulled to chamber a round, m.
    pub rack_reach: f32,
    pub rack_pull: f32,
    /// How near a held magazine's top comes to the well's mouth to seat,
    /// m, and how well it must line up with the grip (the cosine).
    pub seat_reach: f32,
    pub seat_align: f32,
    /// An ejected magazine: how fast it is pushed down out of the grip,
    /// m/s, and how long hands pass through it, s.
    pub eject_push: f32,
    pub eject_hands_off: f32,
    /// How long the grip must be held squeezed to let go of a sticky thing
    /// (pistol, bow, harpoon), s: a brief squeeze keeps it.
    pub release_hold: f32,
    /// A rope arrow loosed within this many degrees of a thing marked for
    /// a rope (`Sim::set_rope_target`) flies to it: the rope is a tool, not
    /// a test of aim. 0, the playground's: none.
    pub rope_assist: f32,
    /// Beacon Ridge: how long the storm takes to close the pass once a run
    /// starts, s.
    pub storm_secs: f32,
    /// How near a hip a pistol is let go of to holster it, m.
    pub holster_reach: f32,
}

impl Default for Tuning {
    fn default() -> Self {
        Self {
            physics_hz: 120.0,
            grab_radius: 0.07,
            catch_radius: 0.16,
            grip_close: 0.6,
            grip_open: 0.35,
            hand_max_speed: 20.0,
            hand_max_spin: 40.0,
            hand_snap: 0.4,
            hand_pitch_deg: HAND_PITCH_DEG,
            throw_window: 0.05,
            throw_scale: 1.0,
            pull_cone_deg: 12.0,
            pull_range: 9.0,
            flick_rate: 6.0,
            flick_speed: 1.4,
            pull_time: 0.45,
            pull_time_per_m: 0.06,
            pull_homing: true,
            crush_grip: 0.97,
            crush_time: 0.25,
            rack_reach: 0.16,
            rack_pull: 0.022,
            seat_reach: 0.09,
            seat_align: 0.3,
            eject_push: 1.6,
            eject_hands_off: 0.6,
            release_hold: 0.4,
            rope_assist: 0.0,
            storm_secs: 360.0,
            holster_reach: 0.2,
        }
    }
}

impl Tuning {
    pub fn dt(&self) -> f32 {
        1.0 / self.physics_hz
    }

    /// Sets the number named `key` from `value`; false if there is no such
    /// number or the value doesn't parse.
    pub fn set(&mut self, key: &str, value: &str) -> bool {
        let f = |v: &str| v.trim().parse::<f32>().ok();
        let slot: &mut f32 = match key {
            "physics_hz" => &mut self.physics_hz,
            "grab_radius" => &mut self.grab_radius,
            "catch_radius" => &mut self.catch_radius,
            "grip_close" => &mut self.grip_close,
            "grip_open" => &mut self.grip_open,
            "hand_max_speed" => &mut self.hand_max_speed,
            "hand_max_spin" => &mut self.hand_max_spin,
            "hand_snap" => &mut self.hand_snap,
            "hand_pitch_deg" => &mut self.hand_pitch_deg,
            "throw_window" => &mut self.throw_window,
            "throw_scale" => &mut self.throw_scale,
            "pull_cone_deg" => &mut self.pull_cone_deg,
            "pull_range" => &mut self.pull_range,
            "flick_rate" => &mut self.flick_rate,
            "flick_speed" => &mut self.flick_speed,
            "pull_time" => &mut self.pull_time,
            "pull_time_per_m" => &mut self.pull_time_per_m,
            "crush_grip" => &mut self.crush_grip,
            "crush_time" => &mut self.crush_time,
            "rack_reach" => &mut self.rack_reach,
            "rack_pull" => &mut self.rack_pull,
            "seat_reach" => &mut self.seat_reach,
            "seat_align" => &mut self.seat_align,
            "eject_push" => &mut self.eject_push,
            "eject_hands_off" => &mut self.eject_hands_off,
            "release_hold" => &mut self.release_hold,
            "rope_assist" => &mut self.rope_assist,
            "storm_secs" => &mut self.storm_secs,
            "holster_reach" => &mut self.holster_reach,
            "pull_homing" => {
                return match value.trim() {
                    "1" | "true" | "on" => {
                        self.pull_homing = true;
                        true
                    }
                    "0" | "false" | "off" => {
                        self.pull_homing = false;
                        true
                    }
                    _ => false,
                };
            }
            _ => return false,
        };
        match f(value) {
            Some(x) if x.is_finite() => {
                *slot = x;
                true
            }
            _ => false,
        }
    }

    /// Every `key=value` pair that names a number here; the keys it didn't
    /// know, for a warning.
    pub fn apply<'a>(
        &mut self,
        pairs: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Vec<String> {
        let mut unknown = Vec::new();
        for (k, v) in pairs {
            if !self.set(k, v) {
                unknown.push(k.to_string());
            }
        }
        unknown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_set_by_name() {
        let mut t = Tuning::default();
        assert!(t.set("catch_radius", "0.25"));
        assert_eq!(t.catch_radius, 0.25);
        assert!(t.set("pull_homing", "off") && !t.pull_homing);
        assert!(!t.set("catch_radius", "wide"));
        assert!(!t.set("no_such", "1"));
        let bad = t.apply([("flick_rate", "8"), ("stats", "1")]);
        assert_eq!(t.flick_rate, 8.0);
        assert_eq!(bad, vec!["stats".to_string()]);
    }
}
