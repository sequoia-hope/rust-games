//! What floats near the player rather than in the world: the system menu
//! (the menu button), the subtitle for a speaker too far away to read, and
//! the wrist guide's dwell.
//!
//! No face button leaves a game or changes station: those are menu items,
//! picked by pointing a hand at them and pulling its trigger. The upper
//! face buttons (B, Y) hide whichever of these panels is up
//! ([`HIDE_HINT`]); each says so in its footer.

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
/// The subtitle sits this far from the player, level, m: beyond anything
/// the hands hold or reach for (`panels::HANDS_FAR`), and farther than the
/// 1.2 m it began at (the owner, 2026-12-08: "a little bit farther away").
pub const SUBTITLE_AHEAD: f32 = 1.8;
/// It sits this far to one side of the way the player faced when it was
/// placed, degrees (the right, unless what the step is about is there):
/// beside the gaze, never under it. Its near edge is then 17° of turn or
/// more from the middle of the view.
pub const SUBTITLE_SIDE: f32 = 38.0;
/// Its middle is this far below the eye line, degrees. With its height
/// that puts its top edge 12° under the eye line, so nothing at eye
/// level or above it (a beacon, a drone, the far end of a bridge) is ever
/// behind it, whichever way the player turns; what a step has the player
/// look down at, it moves clear of ([`SUBTITLE_CLEAR`]).
pub const SUBTITLE_DOWN: f32 = 24.0;
/// It follows the gaze only once the gaze has turned this far away from it
/// (or this far past it), until it is this near again; how fast it eases,
/// 1/s. Turning to read it does not move it.
const SUBTITLE_DRIFT: f32 = 25.0;
const SUBTITLE_SETTLED: f32 = 4.0;
const SUBTITLE_EASE: f32 = 4.0;
/// How far its nearest edge keeps from the line of sight to anything the
/// step is about ([`task_points`]), degrees: a degree more than the 12 the
/// play-test asks (`tests/sightlines.rs`), so a panel that has just moved
/// clear is not on the limit.
pub const SUBTITLE_CLEAR: f32 = 13.0;
/// Where neither side of the gaze is that clear, it moves only to a place
/// this much clearer than where it is, degrees: it does not hop from side
/// to side, or ride the head, over a degree.
const SUBTITLE_BETTER: f32 = 3.0;
/// The subtitle's size at its tallest and its cap height, m: 2.5 cm of
/// cap height per metre at the 1.97 m it is read from, room for seven
/// lines of 31 letters (the longest spoken line takes seven) over the
/// footer that says how to hide it. A shorter line has a shorter panel
/// ([`subtitle_height`]), no less than [`SUBTITLE_MIN_HEIGHT`] (two
/// lines).
pub const SUBTITLE_SIZE: (f32, f32) = (1.20, 0.80);
pub const SUBTITLE_CAP: f32 = 0.05;
pub const SUBTITLE_MIN_HEIGHT: f32 = 0.40;
/// What the panels near the player say in their footers: the upper face
/// button of either hand hides the subtitle and the wrist guide, and
/// closes the menu. Those two buttons do nothing else in any station (X
/// and A are the game's: a rope arrow, a magazine out).
pub const HIDE_HINT: &str = "B or Y: hide";
pub const CLOSE_HINT: &str = "B or Y: close";
/// Fires within this of the head are something an arrow is being lit at,
/// m ([`task_points`]).
const TASK_REACH: f32 = 3.0;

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
        footer: CLOSE_HINT,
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

/// The subtitle: a distant speaker's line, near the player, down beside
/// the gaze, lazily following it and keeping clear of what the step is
/// about.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Subtitle {
    /// The panel's place, while there is a line for it (shown or hidden).
    pub pose: Option<Pose>,
    /// The way the player faced when it was placed (yaw), whether it is
    /// easing toward the gaze, and whether it sits to the left of that way
    /// rather than the right.
    yaw: Option<f32>,
    moving: bool,
    left: bool,
    /// The line being said, as the voice keys it (the address of its
    /// text), and the line the player has hidden
    /// ([`Subtitle::toggle_hidden`]): hidden while they are the same.
    line: Option<usize>,
    hidden: Option<usize>,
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

/// Whether the current line wants a subtitle near a head at `head`: its
/// speaker is in the same area, and more than [`SUBTITLE_FAR`] away. (A
/// line still being said in a game the player has just left is not
/// subtitled in the hub.)
pub fn wants_subtitle(sim: &Sim, head: Vec3) -> bool {
    let Some((who, d)) = speaker_distance(sim, head) else {
        return false;
    };
    let here = vp_sim::area::area_of(head);
    let theirs = sim
        .character_views()
        .into_iter()
        .find(|c| c.id == who)
        .map(|c| vp_sim::area::area_of(c.pose.position));
    d > SUBTITLE_FAR && theirs == Some(here)
}

/// What the step in hand has the player look at, aim at or reach for,
/// from a head at `head`: the game's objective marker; the fires within
/// reach that arrows are lit in; both landing beacons, when they are what
/// is left; in the depot, the pistol on its bench
/// before it is taken, the padlocks while they are to be shot, the breaker
/// lever and the coolant valve while the power is to be restored. The
/// subtitle keeps off the lines of sight to these.
///
/// The drones are not listed: they fly above the eye line, where the
/// subtitle never is ([`SUBTITLE_DOWN`]).
pub fn task_points(sim: &Sim, head: Vec3) -> Vec<Vec3> {
    use vp_sim::area::{AreaId, GUN_STATION};
    use vp_sim::bow_area::{
        BEACON_POSITIONS, BRAZIER_FIRE_POS, FIELD_FIRE_POS, LANDING_BEACONS, MID_FIRE_POS,
    };
    use vp_sim::gun_area::{COOLANT_VALVE_AT, POWER_LEVER_AT};
    use vp_sim::minigame::{MinigameId, MinigameState};
    use vp_sim::model::Model;
    use vp_sim::room::PropKind;
    let mut out: Vec<Vec3> = sim.objective_marker().into_iter().collect();
    match vp_sim::area::area_of(head) {
        AreaId::Hub => {}
        AreaId::BeaconRidge => {
            out.extend(
                [BRAZIER_FIRE_POS, MID_FIRE_POS, FIELD_FIRE_POS]
                    .into_iter()
                    .filter(|f| (*f - head).length() < TASK_REACH),
            );
            // The last step has two targets, and the marker is over one.
            let view = sim.minigame_view(MinigameId::Bow);
            let next = view.objectives.iter().find(|o| !o.done).map(|o| o.id);
            if view.state == MinigameState::Playing && next == Some("beacon3") {
                out.extend(LANDING_BEACONS.map(|k| BEACON_POSITIONS[k] + Vec3::Y * 0.6));
            }
        }
        AreaId::RelayDepot => {
            let view = sim.minigame_view(MinigameId::Gun);
            let next = view.objectives.iter().find(|o| !o.done).map(|o| o.id);
            // Those of the depot's props that are `m`, still to be seen and
            // in no hand.
            let lying = |m: Model| {
                let props = sim.prop_views();
                sim.props_of(GUN_STATION)
                    .into_iter()
                    .filter(|&i| {
                        let p = &props[i];
                        p.kind == PropKind::Model(m) && !p.hidden && p.held.is_none()
                    })
                    .map(|i| props[i].pose.position)
                    .collect::<Vec<_>>()
            };
            match (view.state, next) {
                (MinigameState::Idle | MinigameState::Intro, _) => {
                    out.extend(lying(Model::Pistol));
                }
                (MinigameState::Playing, Some("lockers")) => out.extend(lying(Model::Padlock)),
                (MinigameState::Playing, Some("power")) => {
                    out.extend([POWER_LEVER_AT, COOLANT_VALVE_AT]);
                }
                _ => {}
            }
        }
    }
    out
}

impl Subtitle {
    /// Where the panel goes for a head at `head`, placed when the player
    /// faced `yaw`, to the left of that way or the right.
    fn place(head: Vec3, yaw: f32, left: bool) -> Pose {
        let side = if left { -1.0 } else { 1.0 };
        let to = yaw + side * SUBTITLE_SIDE.to_radians();
        let ahead = Vec3::new(to.sin(), 0.0, -to.cos());
        let at = head + ahead * SUBTITLE_AHEAD
            - Vec3::Y * SUBTITLE_AHEAD * SUBTITLE_DOWN.to_radians().tan();
        Pose::new(at, facing_eye(at, head))
    }

    /// How far a panel at `pose` is off the nearest line of sight from
    /// `eye` to one of `points`, degrees.
    fn clearance(pose: Pose, eye: Vec3, points: &[Vec3]) -> f32 {
        let quad = crate::panels::Quad::of(
            Mat4::from_rotation_translation(pose.rotation, pose.position),
            SUBTITLE_SIZE,
        );
        points
            .iter()
            .filter_map(|&p| (p - eye).try_normalize())
            .map(|dir| quad.angle_off(eye, dir))
            .fold(f32::INFINITY, f32::min)
    }

    /// Follows the head `head` (in the world) for `dt` s: there while the
    /// line's speaker is in this area and more than [`SUBTITLE_FAR`] away.
    pub fn step(&mut self, sim: &Sim, head: Pose, dt: f32) {
        // A hidden line stays hidden while it is the line being said,
        // near its speaker or far; a new line (or the same one said again)
        // is shown.
        let line = sim.dialogue_line().map(|l| l.text.as_ptr() as usize);
        let again = sim
            .events
            .iter()
            .any(|e| matches!(e, vp_sim::Event::DialogueNext { .. }));
        if again || self.hidden != line {
            self.hidden = None;
        }
        if !wants_subtitle(sim, head.position) {
            *self = Subtitle {
                hidden: self.hidden,
                ..Subtitle::default()
            };
            return;
        }
        self.line = line;
        let gaze = head.yaw();
        let mut yaw = match self.yaw {
            None => gaze,
            Some(y) => {
                // How far the gaze has turned toward the panel's side.
                let gap = yaw_gap(gaze, y);
                let toward = if self.left { -gap } else { gap };
                if toward < -SUBTITLE_DRIFT || toward > SUBTITLE_SIDE + SUBTITLE_DRIFT {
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
        // Off the lines of sight to what the step is about: where it is
        // would be on one, so it goes beside where the player faces now,
        // to the right if that is clear, else the left, else a side that
        // is clearly clearer ([`SUBTITLE_BETTER`]). It jumps rather than
        // slides: a slide would cross the view.
        let eye = head.position;
        let points = task_points(sim, eye);
        let here = Self::clearance(Self::place(eye, yaw, self.left), eye, &points);
        if here < SUBTITLE_CLEAR {
            let mut best = (here, yaw, self.left);
            for left in [false, true] {
                let c = Self::clearance(Self::place(eye, gaze, left), eye, &points);
                if c >= SUBTITLE_CLEAR {
                    best = (c, gaze, left);
                    break;
                }
                if c > best.0 + SUBTITLE_BETTER {
                    best = (c, gaze, left);
                }
            }
            if best.0 > here {
                (yaw, self.left) = (best.1, best.2);
                self.moving = false;
            }
        }
        self.yaw = Some(yaw);
        self.pose = Some(Self::place(eye, yaw, self.left));
    }

    /// Hides the panel for the line being said, or shows it again: the
    /// line is still spoken, and the next one is shown.
    pub fn toggle_hidden(&mut self) {
        if self.pose.is_some() {
            self.hidden = match self.hidden {
                Some(_) => None,
                None => self.line,
            };
        }
    }

    /// Whether the panel is drawn: there is a line for it and the player
    /// has not hidden it.
    pub fn showing(&self) -> bool {
        self.pose.is_some() && self.hidden.is_none()
    }

    /// The panel's model matrix, while shown.
    pub fn model(&self) -> Option<Mat4> {
        self.pose
            .filter(|_| self.hidden.is_none())
            .map(|p| Mat4::from_rotation_translation(p.rotation, p.position))
    }
}

/// How tall the subtitle is for a line `body` said by `title`, m: as tall
/// as its lines need, in steps of a line, so a short line is a small
/// panel.
pub fn subtitle_height(title: &str, body: &str) -> f32 {
    let step = SUBTITLE_CAP * text::LINE_HEIGHT;
    let mut height = SUBTITLE_MIN_HEIGHT;
    while height < SUBTITLE_SIZE.1
        && !text::fits(&PanelSpec {
            title,
            body,
            footer: HIDE_HINT,
            width: SUBTITLE_SIZE.0,
            height,
            cap_height: SUBTITLE_CAP,
            accent: [255; 3],
            bg: [0; 3],
        })
    {
        height += step;
    }
    height.min(SUBTITLE_SIZE.1)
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
    /// Hidden by the player ([`WristDwell::dismiss`]) until this wrist is
    /// lowered.
    dismissed: bool,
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
                    self.dismissed = false;
                }
                self.shown = (self.held >= WRIST_DWELL && !self.dismissed).then_some(m);
            }
            None => *self = WristDwell::default(),
        }
    }

    /// Hides the guide while this wrist stays up: lowering it and raising
    /// it again asks for the guide again.
    pub fn dismiss(&mut self) {
        if self.shown.take().is_some() {
            self.dismissed = true;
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

    /// The yaw and the elevation of `p` from `eye`, degrees (right of -Z,
    /// up).
    fn bearing(eye: Vec3, p: Vec3) -> (f32, f32) {
        let d = p - eye;
        (
            d.x.atan2(-d.z).to_degrees(),
            d.y.atan2(Vec2::new(d.x, d.z).length()).to_degrees(),
        )
    }

    #[test]
    fn a_distant_speakers_line_is_subtitled_beside_the_gaze_and_below_it() {
        let eye = MAREN_POS + Vec3::new(4.0, 1.6, 2.0);
        let (sim, head) = speaking(eye, 0.0);
        let mut sub = Subtitle::default();
        sub.step(&sim, head, DT);
        let p = sub.pose.expect("shown: Maren is 4.5 m away");
        assert!(sub.showing());
        let d = p.position - eye;
        // Farther than the hands reach, and than the 1.2 m it was at (the
        // owner, 2026-12-08: "a little bit farther away").
        let flat = Vec2::new(d.x, d.z).length();
        assert!((flat - SUBTITLE_AHEAD).abs() < 1e-3 && flat > 1.5, "{d}");
        // Beside the gaze (to the right) and below the eye line, not under
        // the middle of the view.
        let (yaw, down) = bearing(eye, p.position);
        assert!((yaw - SUBTITLE_SIDE).abs() < 0.1, "{yaw}");
        assert!((down + SUBTITLE_DOWN).abs() < 0.1, "{down}");
        // All of it is off the middle of the view and under the eye line:
        // its near edge at least 17° of turn to the side, its top edge 12°
        // down, so nothing at eye level or above is behind it or near it.
        let quad = crate::panels::Quad::of(sub.model().unwrap(), SUBTITLE_SIZE);
        for (u, v) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
            let (yaw, up) = bearing(eye, quad.point(u, v));
            assert!(yaw > 17.0, "corner ({u}, {v}) is {yaw} deg to the side");
            assert!(up < -11.5, "corner ({u}, {v}) is {up} deg up");
        }
        assert!(
            quad.angle_off(eye, Vec3::NEG_Z) > 20.0,
            "off straight ahead"
        );
        // It still reads: 2.5 cm of cap height a metre.
        let far = (quad.point(0.0, -1.0) - eye).length().max(d.length());
        assert!(
            text::cap_height_per_meter(SUBTITLE_CAP, d.length()) >= 0.025,
            "{} m",
            d.length()
        );
        assert!(far < 2.2, "its far edge is {far} m away");
        let (title, text) = subtitle_text(&sim).unwrap();
        assert_eq!(title, "MAREN");
        assert_eq!(text, sim.guide(MinigameId::Bow).how);
    }

    #[test]
    fn every_line_of_the_script_fits_the_subtitle_over_its_hint() {
        let longest = "W".repeat(170);
        let all = vp_sim::lines::ALL.iter().map(|l| (l.who.name(), l.text));
        for (who, body) in all.chain([("Maren", longest.as_str())]) {
            let title = who.to_uppercase();
            let height = subtitle_height(&title, body);
            assert!((SUBTITLE_MIN_HEIGHT..=SUBTITLE_SIZE.1).contains(&height));
            let spec = PanelSpec {
                title: &title,
                body,
                footer: HIDE_HINT,
                width: SUBTITLE_SIZE.0,
                height,
                cap_height: SUBTITLE_CAP,
                accent: [255; 3],
                bg: [0; 3],
            };
            assert!(text::fits(&spec), "{body} fits the subtitle");
        }
    }

    #[test]
    fn the_subtitle_moves_off_the_line_of_sight_to_the_steps_target() {
        use vp_sim::bow_area::ZIPLINE_END_POST;
        // The step the owner hit: on the cliff's edge, the rope arrow's
        // target down on the landing field, Maren 6.8 m behind.
        let eye = BOW_START_SPOT + Vec3::new(1.0, 1.6, -19.6);
        let mut sim = Sim::new(Tuning::default());
        sim.advance(DT, &input(Pose::new(eye, facing(0.0)), None, None));
        sim.stage_bow_run(3);
        let target = sim.objective_marker().expect("the post is marked");
        assert!((target - ZIPLINE_END_POST).length() < 0.5);
        let (to_yaw, to_down) = bearing(eye, target);
        assert!(to_down < -20.0, "the post is well below the eye line");
        // The line began while the player faced where the panel would
        // cover the post from here: 38° to the left of it.
        let before = facing((to_yaw - SUBTITLE_SIDE).to_radians());
        sim.repeat_guide(MinigameId::Bow);
        let mut sub = Subtitle::default();
        sub.step(&sim, Pose::new(eye, before), DT);
        let quad = |s: &Subtitle| crate::panels::Quad::of(s.model().unwrap(), SUBTITLE_SIZE);
        let dir = (target - eye).normalize();
        assert!(
            quad(&sub).angle_off(eye, dir) >= SUBTITLE_CLEAR,
            "placed clear of it at once: {}",
            quad(&sub).angle_off(eye, dir)
        );
        // And it stays clear as the head turns onto the post.
        let onto = facing(to_yaw.to_radians()) * Quat::from_rotation_x(to_down.to_radians());
        for _ in 0..90 {
            sub.step(&sim, Pose::new(eye, onto), DT);
            let off = quad(&sub).angle_off(eye, dir);
            assert!(off >= SUBTITLE_CLEAR, "{off} deg off the post");
        }
        assert!(task_points(&sim, eye).contains(&target));
    }

    #[test]
    fn a_line_left_behind_in_a_game_is_not_subtitled_in_the_hub() {
        let eye = MAREN_POS + Vec3::new(4.0, 1.6, 2.0);
        let (mut sim, _) = speaking(eye, 0.0);
        // Back in the hub, the line still running.
        let hub = Pose::new(Vec3::new(0.0, 1.6, 0.0), facing(0.0));
        sim.advance(DT, &input(hub, None, None));
        assert!(sim.dialogue_line().is_some(), "Maren is still speaking");
        let mut sub = Subtitle::default();
        sub.step(&sim, hub, DT);
        assert!(sub.pose.is_none(), "not 120 m from her");
        assert!(!wants_subtitle(&sim, hub.position));
        assert!(wants_subtitle(&sim, eye));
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
    fn the_subtitle_stays_put_when_turned_to_and_follows_when_turned_from() {
        // Out on the mid-ridge, 7 m from Maren's perch there, nothing the
        // step is about anywhere near (the bow is back on its bench).
        let eye = BOW_START_SPOT + Vec3::new(-3.0, 1.6, -17.0);
        let (sim, head) = speaking(eye, 0.0);
        assert!(
            task_points(&sim, eye)
                .iter()
                .all(|p| (*p - eye).length() > 10.0)
        );
        let mut sub = Subtitle::default();
        sub.step(&sim, head, DT);
        let first = sub.pose.unwrap().position;
        // Turning to read it (it is 38° to the right), and a little past
        // it: it stays.
        for look in [15f32, 38.0, 55.0] {
            for _ in 0..72 {
                sub.step(&sim, Pose::new(eye, facing(look.to_radians())), DT);
            }
            assert!(
                (sub.pose.unwrap().position - first).length() < 1e-4,
                "looking {look} deg right"
            );
        }
        // Turning away from it: it comes round, to the right of the new
        // gaze.
        let turned = Pose::new(eye, facing((-60f32).to_radians()));
        for _ in 0..144 {
            sub.step(&sim, turned, DT);
        }
        let (yaw, _) = bearing(eye, sub.pose.unwrap().position);
        assert!(
            (yaw - (-60.0 + SUBTITLE_SIDE)).abs() < SUBTITLE_SETTLED + 1.0,
            "{yaw}"
        );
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
