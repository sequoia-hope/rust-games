//! Every number of how the ride feels in a headset, in one place. Each can
//! be overridden without a rebuild by a `name=value` line in the headset's
//! `dev.txt` (README), or on the command line of the desktop tools.

/// The feel of the headset ride. Metres, seconds, radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    /// How far the head leans sideways from where it stood for a full
    /// carve.
    pub lean_full: f32,
    /// A lean smaller than this steers nothing.
    pub lean_dead: f32,
    /// How much a tilt of the head (ear to shoulder) adds to the lean: the
    /// steer it gives per radian.
    pub roll_gain: f32,
    /// How far the head leans forward for a full tuck, or back for a full
    /// brake.
    pub pitch_full: f32,
    pub pitch_dead: f32,
    /// The head this far below where it stood is a crouch: the jump is
    /// charging.
    pub crouch_down: f32,
    /// And risen back to within this of standing, the jump goes.
    pub crouch_up: f32,
    /// A stick pushed less than this is at rest.
    pub stick_dead: f32,
    /// A grip squeezed past this grabs the board; a trigger past
    /// `trigger_dead` brakes.
    pub grab_squeeze: f32,
    pub trigger_dead: f32,
    /// How far the view turns from the course's direction toward the way
    /// the rider is travelling: 0 looks down the course whatever the board
    /// does (the calmest), 1 follows every carve.
    pub follow: f32,
    /// The most the view turns off the course's direction, and how fast it
    /// may turn at all.
    pub follow_max: f32,
    pub turn_rate: f32,
    /// How quickly the view's heading settles (1/s).
    pub turn_ease: f32,
    /// How stiffly the floor follows the board over bumps (rad/s): lower
    /// rides smoother, higher shows every mogul.
    pub ride_stiffness: f32,
    /// How long the board's fall is averaged over for the floor to follow
    /// (s): longer smooths bigger bumps and takes a landing more softly.
    pub ride_ease: f32,
    /// The hardest the floor is ever pushed up or down (m/s²).
    pub ride_heave: f32,
    /// How far the floor may be from the board: under it as the legs bend
    /// for a landing, over it when the snow drops away.
    pub ride_slack: f32,
    /// How dark the edge of the view goes when it turns or falls fast,
    /// 0 (never) .. 1.
    pub comfort: f32,
    /// The landing assist (`sb_sim::rider::Rider::assist`), 0 .. 1.
    pub assist: f32,
    /// The chase view: how far behind the rider the player floats, and how
    /// high.
    pub chase_back: f32,
    pub chase_up: f32,
    /// The sound: the radio's and the ride's levels, 0 .. 1.
    pub music: f32,
    pub sound: f32,
}

impl Default for Tuning {
    fn default() -> Self {
        Self {
            lean_full: 0.16,
            lean_dead: 0.02,
            roll_gain: 1.2,
            pitch_full: 0.16,
            pitch_dead: 0.04,
            crouch_down: 0.20,
            crouch_up: 0.10,
            stick_dead: 0.15,
            grab_squeeze: 0.6,
            trigger_dead: 0.1,
            follow: 0.35,
            follow_max: 0.5,
            turn_rate: 1.2,
            turn_ease: 3.0,
            ride_stiffness: 12.0,
            ride_ease: 0.2,
            ride_heave: 45.0,
            ride_slack: 0.45,
            comfort: 0.6,
            assist: 0.6,
            chase_back: 6.5,
            chase_up: 1.4,
            music: 0.6,
            sound: 0.8,
        }
    }
}

macro_rules! fields {
    ($($name:ident),* $(,)?) => {
        impl Tuning {
            /// Every name `set` takes.
            pub const NAMES: &'static [&'static str] = &[$(stringify!($name)),*];

            /// Sets the number called `name`; false if there is none.
            pub fn set(&mut self, name: &str, value: f32) -> bool {
                match name {
                    $(stringify!($name) => self.$name = value,)*
                    _ => return false,
                }
                true
            }

            pub fn get(&self, name: &str) -> Option<f32> {
                match name {
                    $(stringify!($name) => Some(self.$name),)*
                    _ => None,
                }
            }
        }
    };
}

fields!(
    lean_full,
    lean_dead,
    roll_gain,
    pitch_full,
    pitch_dead,
    crouch_down,
    crouch_up,
    stick_dead,
    grab_squeeze,
    trigger_dead,
    follow,
    follow_max,
    turn_rate,
    turn_ease,
    ride_stiffness,
    ride_ease,
    ride_heave,
    ride_slack,
    comfort,
    assist,
    chase_back,
    chase_up,
    music,
    sound,
);

impl Tuning {
    /// The defaults with every `name=value` of `pairs` that names a number
    /// here applied; the names it did not know are returned.
    pub fn with<'a>(pairs: impl IntoIterator<Item = (&'a str, &'a str)>) -> (Tuning, Vec<String>) {
        let mut t = Tuning::default();
        let mut unknown = Vec::new();
        for (k, v) in pairs {
            match v.trim().parse::<f32>() {
                Ok(x) if t.set(k, x) => {}
                _ => unknown.push(k.to_string()),
            }
        }
        (t, unknown)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_sets_its_own_number() {
        for (i, name) in Tuning::NAMES.iter().enumerate() {
            let mut t = Tuning::default();
            let v = 100.0 + i as f32;
            assert!(t.set(name, v));
            assert_eq!(t.get(name), Some(v));
            let changed = Tuning::NAMES
                .iter()
                .filter(|n| t.get(n) != Tuning::default().get(n))
                .count();
            assert_eq!(changed, 1, "{name} sets one number");
        }
        assert!(!Tuning::default().set("no_such", 1.0));
    }

    #[test]
    fn overrides_report_what_they_do_not_know() {
        let (t, unknown) = Tuning::with([("follow", "0.9"), ("course", "pipe"), ("comfort", "x")]);
        assert_eq!(t.follow, 0.9);
        assert_eq!(unknown, ["course", "comfort"]);
    }
}
