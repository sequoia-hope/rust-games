//! What floats near the player rather than in the world: the system menu
//! (the menu button), the subtitle for a speaker too far away to read, and
//! the wrist guide's dwell.
//!
//! No face button leaves a game or changes station: those are menu items,
//! picked by pointing a hand at them and pulling its trigger.

use glam::{Mat4, Quat, Vec2, Vec3};
use vp_sim::area::PORTAL_STATION;
use vp_sim::{Pose, Sim};

use crate::text::{self, PanelSpec};

/// The subtitle's panel and the menu's.
pub const SUBTITLE_PANEL: usize = 8;
pub const MENU_PANEL: usize = 9;

/// How far ahead of the eyes the menu opens and how far below them, m.
const MENU_AHEAD: f32 = 0.8;
const MENU_BELOW: f32 = 0.3;
/// The menu panel's size and its text's cap height, m.
pub const MENU_SIZE: (f32, f32) = (0.52, 0.44);
pub const MENU_CAP: f32 = 0.032;
/// How far the trigger goes to pick, and back to pick again.
const TRIGGER_ON: f32 = 0.75;
const TRIGGER_OFF: f32 = 0.4;
/// How long a pointing ray is drawn when it misses the menu, m.
pub const RAY_LENGTH: f32 = 1.2;

/// A speaker farther than this from the head is subtitled near the player,
/// m: their own panel reads well from the start spot (3.2 m from Maren),
/// not from 5 m.
pub const SUBTITLE_FAR: f32 = 4.2;
/// The subtitle sits this far ahead, this far below the eye line.
const SUBTITLE_AHEAD: f32 = 1.2;
const SUBTITLE_DOWN: f32 = 20.0;
/// It follows the gaze only once the gaze is this far off it, until it is
/// this near again; how fast it eases, 1/s.
const SUBTITLE_DRIFT: f32 = 25.0;
const SUBTITLE_SETTLED: f32 = 4.0;
const SUBTITLE_EASE: f32 = 4.0;
/// The subtitle's size and cap height, m: 2.5 cm per metre at 1.28 m, room
/// for six lines (the longest spoken line is five).
pub const SUBTITLE_SIZE: (f32, f32) = (1.10, 0.42);
pub const SUBTITLE_CAP: f32 = 0.032;

/// How long the wrist must be held in view before the guide shows, s.
pub const WRIST_DWELL: f32 = 0.4;

/// One thing the menu can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuItem {
    /// The game's guide says its next step again.
    Repeat,
    /// The game starts over (its props, state and score).
    Restart,
    /// This station's props go back where they were.
    PutBack,
    Hub,
    Next,
    Previous,
    Close,
}

impl MenuItem {
    pub const fn label(self) -> &'static str {
        match self {
            MenuItem::Repeat => "Repeat instructions",
            MenuItem::Restart => "Restart this game",
            MenuItem::PutBack => "Put the props back",
            MenuItem::Hub => "Back to the hub",
            MenuItem::Next => "Next station",
            MenuItem::Previous => "Previous station",
            MenuItem::Close => "Close",
        }
    }
}

/// The items of the menu, in a game or out of one.
pub fn menu_items(in_game: bool) -> Vec<MenuItem> {
    let mut v = if in_game {
        vec![MenuItem::Repeat, MenuItem::Restart]
    } else {
        vec![MenuItem::PutBack]
    };
    v.extend([
        MenuItem::Hub,
        MenuItem::Next,
        MenuItem::Previous,
        MenuItem::Close,
    ]);
    v
}

/// The menu panel's text: the title and one item per body line.
pub fn menu_spec(body: &str) -> PanelSpec<'_> {
    PanelSpec {
        title: "MENU",
        body,
        footer: "",
        width: MENU_SIZE.0,
        height: MENU_SIZE.1,
        cap_height: MENU_CAP,
        accent: [140, 205, 255],
        bg: [22, 26, 34],
    }
}

/// The menu's body text.
pub fn menu_body(items: &[MenuItem]) -> String {
    items
        .iter()
        .map(|i| i.label())
        .collect::<Vec<_>>()
        .join("\n")
}

/// A panel's turn to face `eye` from `at` (panels face their +Z).
pub fn facing_eye(at: Vec3, eye: Vec3) -> Quat {
    let look = eye - at;
    let yaw = look.x.atan2(look.z);
    let pitch = -(look.y).atan2(Vec2::new(look.x, look.z).length());
    Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch)
}

/// Where a hand points from, and which way: its controller's front.
fn hand_ray(sim: &Sim, h: usize) -> Option<(Vec3, Vec3)> {
    let p = sim.hand_views()[h].target?;
    let dir = p.rotation * Vec3::NEG_Z;
    Some((p.apply(Vec3::new(0.0, 0.0, -0.06)), dir))
}

/// A hand's pointing ray this frame: from, to, and the item it is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    pub from: Vec3,
    pub to: Vec3,
    pub item: Option<usize>,
}

/// The open menu.
#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
    /// The panel's middle and turn (it faces the player), in the world.
    pub pose: Pose,
    pub items: Vec<MenuItem>,
    pub rays: [Option<Ray>; 2],
    /// The item a ray is on, for the highlight (the latest hand's).
    pub hover: Option<usize>,
    /// Whether each trigger was down, so a pull picks once.
    down: [bool; 2],
}

impl Menu {
    /// Opens the menu in front of the head `head` (in the world).
    pub fn open(head: Pose, in_game: bool) -> Menu {
        let f = head.rotation * Vec3::NEG_Z;
        let flat = Vec3::new(f.x, 0.0, f.z).normalize_or(Vec3::NEG_Z);
        let at = head.position + flat * MENU_AHEAD - Vec3::Y * MENU_BELOW;
        Menu {
            pose: Pose::new(at, facing_eye(at, head.position)),
            items: menu_items(in_game),
            rays: [None; 2],
            hover: None,
            // A trigger already held when the menu opens picks nothing
            // until it is let go.
            down: [true; 2],
        }
    }

    /// Where on the menu's face a ray from `from` along `dir` lands, in
    /// the panel's frame, if it does.
    fn hit(&self, from: Vec3, dir: Vec3) -> Option<(Vec3, Vec2)> {
        let n = self.pose.rotation * Vec3::Z;
        let denom = dir.dot(n);
        if denom > -1e-4 {
            return None;
        }
        let t = (self.pose.position - from).dot(n) / denom;
        if t <= 0.0 {
            return None;
        }
        let at = from + dir * t;
        let local = self.pose.inverse().apply(at);
        let inside = local.x.abs() <= 0.5 * MENU_SIZE.0 && local.y.abs() <= 0.5 * MENU_SIZE.1;
        inside.then_some((at, Vec2::new(local.x, local.y)))
    }

    /// The item at height `y` on the panel's face, if any.
    pub fn item_at(&self, y: f32) -> Option<usize> {
        let body = menu_body(&self.items);
        let spec = menu_spec(&body);
        let half = 0.5 * text::body_line_step(&spec);
        (0..self.items.len()).find(|&k| (text::body_line_center_y(&spec, k) - y).abs() <= half)
    }

    /// Where item `k`'s row is, in the world: its middle, for a test or
    /// a picture to point at.
    pub fn item_point(&self, k: usize) -> Vec3 {
        let body = menu_body(&self.items);
        let spec = menu_spec(&body);
        self.pose
            .apply(Vec3::new(0.0, text::body_line_center_y(&spec, k), 0.0))
    }

    /// Follows the hands' rays and triggers (`trigger` per hand, 0..1);
    /// returns the item picked this frame, if any.
    pub fn step(&mut self, sim: &Sim, trigger: [f32; 2]) -> Option<MenuItem> {
        let mut picked = None;
        for h in [vp_sim::LEFT, vp_sim::RIGHT] {
            let ray = hand_ray(sim, h).map(|(from, dir)| match self.hit(from, dir) {
                Some((at, local)) => Ray {
                    from,
                    to: at,
                    item: self.item_at(local.y),
                },
                None => Ray {
                    from,
                    to: from + dir * RAY_LENGTH,
                    item: None,
                },
            });
            self.rays[h] = ray;
            let t = trigger[h];
            let was = self.down[h];
            let now = if was { t > TRIGGER_OFF } else { t > TRIGGER_ON };
            self.down[h] = now;
            if let Some(k) = ray.and_then(|r| r.item) {
                self.hover = Some(k);
                if now && !was {
                    picked = Some(self.items[k]);
                }
            }
        }
        if self.rays.iter().all(|r| r.is_none_or(|r| r.item.is_none())) {
            self.hover = None;
        }
        picked
    }
}

/// Where a menu item sends the player, if anywhere: the station.
pub fn item_station(item: MenuItem, station: usize, n: usize) -> Option<usize> {
    match item {
        MenuItem::Hub => Some(PORTAL_STATION),
        MenuItem::Next => Some((station + 1) % n),
        MenuItem::Previous => Some((station + n - 1) % n),
        _ => None,
    }
}

/// The subtitle: a distant speaker's line, near the player, lazily
/// following the gaze.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Subtitle {
    /// The panel's place, while shown.
    pub pose: Option<Pose>,
    /// The way it sits from the head (yaw), and whether it is easing
    /// toward the gaze.
    yaw: Option<f32>,
    moving: bool,
}

/// The angle between two yaws, in degrees, -180..180.
fn yaw_gap(a: f32, b: f32) -> f32 {
    let d = (a - b).rem_euclid(std::f32::consts::TAU);
    let d = if d > std::f32::consts::PI {
        d - std::f32::consts::TAU
    } else {
        d
    };
    d.to_degrees()
}

/// The speaker of the current line and their distance from `head`, if
/// they are speaking a line.
pub fn speaker_distance(sim: &Sim, head: Vec3) -> Option<(vp_sim::minigame::CharacterId, f32)> {
    let line = sim.dialogue_line()?;
    let c = sim
        .character_views()
        .into_iter()
        .find(|c| c.id == line.speaker)?;
    let at = c.pose.position;
    Some((
        line.speaker,
        Vec2::new(at.x - head.x, at.z - head.z).length(),
    ))
}

impl Subtitle {
    /// Follows the head `head` (in the world) for `dt` s: shown while the
    /// line's speaker is more than [`SUBTITLE_FAR`] away.
    pub fn step(&mut self, sim: &Sim, head: Pose, dt: f32) {
        let far = speaker_distance(sim, head.position).is_some_and(|(_, d)| d > SUBTITLE_FAR);
        if !far {
            *self = Subtitle::default();
            return;
        }
        let gaze = head.yaw();
        let yaw = match self.yaw {
            None => gaze,
            Some(y) => {
                let gap = yaw_gap(gaze, y);
                if gap.abs() > SUBTITLE_DRIFT {
                    self.moving = true;
                }
                if self.moving {
                    let k = 1.0 - (-SUBTITLE_EASE * dt).exp();
                    let y = y + (gap * k).to_radians();
                    if yaw_gap(gaze, y).abs() < SUBTITLE_SETTLED {
                        self.moving = false;
                    }
                    y
                } else {
                    y
                }
            }
        };
        self.yaw = Some(yaw);
        let ahead = Vec3::new(yaw.sin(), 0.0, -yaw.cos());
        let at = head.position + ahead * SUBTITLE_AHEAD
            - Vec3::Y * SUBTITLE_AHEAD * SUBTITLE_DOWN.to_radians().tan();
        self.pose = Some(Pose::new(at, facing_eye(at, head.position)));
    }

    /// The panel's model matrix, while shown.
    pub fn model(&self) -> Option<Mat4> {
        self.pose
            .map(|p| Mat4::from_rotation_translation(p.rotation, p.position))
    }
}

/// The subtitle's title and text, while a line is spoken.
pub fn subtitle_text(sim: &Sim) -> Option<(String, &'static str)> {
    let line = sim.dialogue_line()?;
    Some((line.speaker.name().to_uppercase(), line.text))
}

/// The wrist guide's dwell: it shows once the same wrist has been held in
/// view for [`WRIST_DWELL`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WristDwell {
    hand: Option<usize>,
    held: f32,
    /// The guide's place, once shown.
    pub shown: Option<Mat4>,
}

impl WristDwell {
    pub fn step(&mut self, sim: &Sim, dt: f32) {
        match crate::scene::wrist_guide_candidate(sim) {
            Some((h, m)) => {
                if self.hand == Some(h) {
                    self.held += dt;
                } else {
                    self.hand = Some(h);
                    self.held = 0.0;
                }
                self.shown = (self.held >= WRIST_DWELL).then_some(m);
            }
            None => *self = WristDwell::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vp_sim::area::{BOW_START_SPOT, MAREN_POS};
    use vp_sim::minigame::MinigameId;
    use vp_sim::script::input;
    use vp_sim::{LEFT, Tuning, facing};

    const DT: f32 = 1.0 / 72.0;

    /// The sim with Maren speaking a line, the head at `eye` facing `yaw`.
    fn speaking(eye: Vec3, yaw: f32) -> (Sim, Pose) {
        let mut sim = Sim::new(Tuning::default());
        let head = Pose::new(eye, facing(yaw));
        sim.advance(DT, &input(head, None, None));
        sim.repeat_guide(MinigameId::Bow);
        (sim, head)
    }

    #[test]
    fn a_distant_speakers_line_is_subtitled_near_the_player() {
        let eye = MAREN_POS + Vec3::new(4.0, 1.6, 2.0);
        let (sim, head) = speaking(eye, 0.0);
        let mut sub = Subtitle::default();
        sub.step(&sim, head, DT);
        let p = sub.pose.expect("shown: Maren is 4.5 m away");
        let d = p.position - eye;
        assert!((1.2..1.4).contains(&d.length()), "{d}");
        assert!(d.y < -0.3, "below the eye line: {d}");
        assert!(d.z < -1.0, "ahead: {d}");
        let (title, text) = subtitle_text(&sim).unwrap();
        assert_eq!(title, "MAREN");
        assert_eq!(text, sim.guide(MinigameId::Bow).how);
        // Fits its panel.
        let spec = PanelSpec {
            title: &title,
            body: text,
            footer: "",
            width: SUBTITLE_SIZE.0,
            height: SUBTITLE_SIZE.1,
            cap_height: SUBTITLE_CAP,
            accent: [255; 3],
            bg: [0; 3],
        };
        assert!(text::fits(&spec), "the line fits the subtitle");
        for g in vp_sim::guide::all_guides(&sim) {
            let longest = "W".repeat(170);
            for body in [g.how, longest.as_str()] {
                let spec = PanelSpec { body, ..spec };
                assert!(text::fits(&spec), "{body} fits the subtitle");
            }
        }
    }

    #[test]
    fn every_menu_fits_and_its_rows_are_where_the_text_is() {
        for in_game in [false, true] {
            let items = menu_items(in_game);
            let body = menu_body(&items);
            let spec = menu_spec(&body);
            assert!(text::fits(&spec), "the menu fits ({in_game})");
            let menu = Menu {
                pose: Pose::IDENTITY,
                items: items.clone(),
                rays: [None; 2],
                hover: None,
                down: [false; 2],
            };
            for k in 0..items.len() {
                let y = text::body_line_center_y(&spec, k);
                assert_eq!(menu.item_at(y), Some(k));
                assert!(y > -0.5 * MENU_SIZE.1, "row {k} on the panel");
            }
        }
    }

    #[test]
    fn a_near_speaker_is_not_subtitled() {
        let eye = MAREN_POS + Vec3::new(1.0, 1.6, 1.0);
        let (sim, head) = speaking(eye, 0.0);
        let mut sub = Subtitle::default();
        sub.step(&sim, head, DT);
        assert!(sub.pose.is_none());
        // Nor when no one speaks.
        let quiet = Sim::new(Tuning::default());
        sub.step(
            &quiet,
            Pose::new(MAREN_POS + Vec3::new(6.0, 1.6, 0.0), facing(0.0)),
            DT,
        );
        assert!(sub.pose.is_none());
    }

    #[test]
    fn the_subtitle_follows_the_gaze_only_once_it_drifts_far() {
        let eye = MAREN_POS + Vec3::new(4.0, 1.6, 2.0);
        let (sim, head) = speaking(eye, 0.0);
        let mut sub = Subtitle::default();
        sub.step(&sim, head, DT);
        let first = sub.pose.unwrap().position;
        // A small look aside: it stays.
        for _ in 0..72 {
            sub.step(&sim, Pose::new(eye, facing(15f32.to_radians())), DT);
        }
        assert!((sub.pose.unwrap().position - first).length() < 1e-4);
        // A big one: it comes round to the new gaze.
        let turned = Pose::new(eye, facing(60f32.to_radians()));
        for _ in 0..144 {
            sub.step(&sim, turned, DT);
        }
        let to = sub.pose.unwrap().position - eye;
        let yaw = to.x.atan2(-to.z).to_degrees();
        assert!((yaw - 60.0).abs() < SUBTITLE_SETTLED + 1.0, "{yaw}");
    }

    /// A left hand with the back of its wrist turned up toward the eyes,
    /// `below` m under them and `ahead` m in front, the head looking down
    /// at it from the Beacon Ridge start.
    fn wrist_frames(sim: &mut Sim, dwell: &mut WristDwell, below: f32, ahead: f32, n: usize) {
        let eye = BOW_START_SPOT + Vec3::Y * 1.6;
        let wrist_at = eye + Vec3::new(-0.05, -below, -ahead);
        let look = Quat::from_rotation_x(-(below / ahead).atan());
        let head = Pose::new(eye, look);
        let up = Pose::new(
            wrist_at,
            Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2),
        );
        for _ in 0..n {
            sim.advance(DT, &input(head, Some((up, 0.0)), None));
            dwell.step(sim, DT);
        }
    }

    #[test]
    fn the_wrist_guide_waits_for_a_held_look() {
        let mut sim = Sim::new(Tuning::default());
        let mut dwell = WristDwell::default();
        wrist_frames(&mut sim, &mut dwell, 0.35, 0.3, 14);
        assert!(dwell.shown.is_none(), "not at a glance (0.2 s)");
        wrist_frames(&mut sim, &mut dwell, 0.35, 0.3, 30);
        assert!(dwell.shown.is_some(), "shown after a held look");
        let at = dwell.shown.unwrap().transform_point3(Vec3::ZERO);
        let wrist = sim.hand_views()[LEFT].pose.unwrap().position;
        assert!(
            at.x < wrist.x - 0.1,
            "beside the left wrist, out to the left: {at} vs {wrist}"
        );
    }

    #[test]
    fn a_hand_reaching_low_or_far_shows_no_guide() {
        // Low, as when reaching for a prop on the bench.
        let mut sim = Sim::new(Tuning::default());
        let mut dwell = WristDwell::default();
        wrist_frames(&mut sim, &mut dwell, 0.75, 0.35, 72);
        assert!(dwell.shown.is_none(), "a wrist low at the bench");
        // Held out at arm's length.
        let mut sim = Sim::new(Tuning::default());
        let mut dwell = WristDwell::default();
        wrist_frames(&mut sim, &mut dwell, 0.35, 0.6, 72);
        assert!(dwell.shown.is_none(), "a wrist at arm's length");
    }
}
