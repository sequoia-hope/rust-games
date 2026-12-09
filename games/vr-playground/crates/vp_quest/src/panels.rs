//! Every text panel the playground can show: what each one reads, how big
//! it is, where it is this frame, and whether it is in the way of what the
//! player is looking at or reaching for. No GPU: `draw` builds the meshes
//! from [`panel_texts`], and `tests/sightlines.rs` plays every step of both
//! games against [`shown`].
//!
//! | panel | what | where |
//! |---|---|---|
//! | 0 | Maren's line, or the next step | over her head, on the ridge |
//! | 1 | Beacon Ridge's objectives, storm and score | by the watchtower start |
//! | 2 | Tinker-7's line, or the next step | by Tinker-7, in the depot |
//! | 3 | Relay Depot's objectives, wave and score | by the depot's start |
//! | 4 | the hub's portal sign | over the portal alcove |
//! | 5, 6 | "back to the hub" | over each game's exit door |
//! | 7 | the wrist guide (the next step) | beside a wrist held up and read |
//! | 8 | the subtitle (a distant speaker's line) | near the player (`hud`) |
//! | 9 | the menu | where the menu button opened it |

use glam::{Mat4, Vec2, Vec3};
use vp_sim::Pose;
use vp_sim::minigame::{CharacterId, MinigameId, MinigameState};

use crate::play::Play;
use crate::scene::{self, Shape};
use crate::text::{DEFAULT_CAP_HEIGHT, PanelSpec};

/// How many panels there are (`Shape::Panel(0..PANELS)`).
pub const PANELS: usize = 10;

/// Each panel's name, for a test's report.
pub const NAMES: [&str; PANELS] = [
    "Maren's panel",
    "Beacon Ridge objectives",
    "Tinker-7's panel",
    "Relay Depot objectives",
    "hub portal sign",
    "Beacon Ridge exit sign",
    "Relay Depot exit sign",
    "wrist guide",
    "subtitle",
    "menu",
];

/// Cap height of the wrist guide's text, m: about 3 cm per metre at 0.4 m.
pub const WRIST_CAP_HEIGHT: f32 = 0.012;
/// The wrist guide's width and height, m: room for the longest guide and,
/// under it, the line that says how to hide it ([`wrist_body`]).
pub const WRIST_GUIDE_SIZE: (f32, f32) = (0.34, 0.24);

/// The wrist guide's text for a step told as `how`: the step, and under it
/// how to hide the guide. (Not a panel footer: a footer's letters are
/// never under 2 cm, bigger than the wrist's own, and this is the small
/// print.)
pub fn wrist_body(how: &str) -> String {
    format!("{how}\n\n{}", crate::hud::HIDE_HINT)
}

/// The dialogue panels' size (Maren's, Tinker-7's), m.
pub const DIALOGUE_SIZE: (f32, f32) = (1.95, 0.92);
/// The objectives panels' sizes (Beacon Ridge's, Relay Depot's), m: as
/// tall as their lists (five lines, four), no taller.
pub const BOW_OBJECTIVES_SIZE: (f32, f32) = (2.05, 0.94);
pub const GUN_OBJECTIVES_SIZE: (f32, f32) = (2.25, 0.84);
/// The hub's portal sign and the exit signs, m.
pub const HUB_SIGN_SIZE: (f32, f32) = (2.40, 0.96);
pub const EXIT_SIGN_SIZE: (f32, f32) = (1.30, 0.62);

/// What one panel reads, and its size.
#[derive(Clone, Debug, PartialEq)]
pub struct PanelText {
    pub title: String,
    pub body: String,
    pub footer: String,
    pub width: f32,
    pub height: f32,
    pub cap_height: f32,
    pub accent: [u8; 3],
}

impl PanelText {
    /// The panel to build (`text::build_panel_mesh`).
    pub fn spec(&self) -> PanelSpec<'_> {
        PanelSpec {
            title: &self.title,
            body: &self.body,
            footer: &self.footer,
            width: self.width,
            height: self.height,
            cap_height: self.cap_height,
            accent: self.accent,
            bg: [22, 26, 34],
        }
    }
}

const BOW_ACCENT: [u8; 3] = [245, 165, 62];
const GUN_ACCENT: [u8; 3] = [72, 200, 235];

/// What every panel reads this frame, by its index.
pub fn panel_texts(play: &Play) -> Vec<PanelText> {
    use crate::hud::{
        HIDE_HINT, SUBTITLE_CAP, SUBTITLE_SIZE, menu_body, menu_spec, subtitle_height,
        subtitle_text,
    };
    let sim = &play.sim;
    let chars = sim.character_views();
    let bow = sim.minigame_view(MinigameId::Bow);
    let gun = sim.minigame_view(MinigameId::Gun);

    let format_objectives = |objs: &[vp_sim::minigame::Objective]| -> String {
        objs.iter()
            .map(|o| format!("[{}] {}", if o.done { "X" } else { " " }, o.label))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let line_of = |id: CharacterId, game: MinigameId| {
        chars
            .iter()
            .find(|c| c.id == id)
            .and_then(|c| c.line)
            .unwrap_or(sim.guide(game).how)
            .to_string()
    };

    let bow_status = match bow.state {
        MinigameState::Idle => "READY",
        MinigameState::Intro => "BRIEFING",
        MinigameState::Playing => "ACTIVE",
        MinigameState::Won => "GLIDER DOWN!",
        MinigameState::Lost => "PASS CLOSED",
    };
    // The storm's bar while a run is played: what is left of it. It
    // stands in place of the word for the state (a running clock says the
    // run is on), or the footer's line would not hold the best score.
    let storm = sim.storm_left().map_or(format!("{bow_status} | "), |left| {
        let total = sim.tuning.storm_secs.max(1.0);
        let bars = ((left / total) * 10.0).ceil().clamp(0.0, 10.0) as usize;
        let secs = left.ceil() as u32;
        format!(
            "STORM {}{} {}:{:02} | ",
            "|".repeat(bars),
            ".".repeat(10 - bars),
            secs / 60,
            secs % 60
        )
    });
    let gun_status = if gun.stunned {
        "SHIELD REBOOTING"
    } else {
        match gun.state {
            MinigameState::Idle => "READY",
            MinigameState::Intro => "BRIEFING",
            MinigameState::Playing => "ACTIVE",
            MinigameState::Won => "DEPOT CLEAR!",
            MinigameState::Lost => "OFFLINE",
        }
    };
    let world = |title: &str, body: String, footer: String, size: (f32, f32), accent| PanelText {
        title: title.to_string(),
        body,
        footer,
        width: size.0,
        height: size.1,
        cap_height: DEFAULT_CAP_HEIGHT,
        accent,
    };
    let exit_sign = world(
        "BACK TO HUB",
        "Walk through this door to leave the game.".to_string(),
        String::new(),
        EXIT_SIGN_SIZE,
        [150, 235, 170],
    );

    let here = sim.minigame_here();
    let guide = here.map(|id| sim.guide(id));
    let here_accent = match here {
        Some(MinigameId::Gun) => GUN_ACCENT,
        _ => BOW_ACCENT,
    };
    let wrist = PanelText {
        title: guide.map_or(String::new(), |g| g.step.to_uppercase()),
        body: guide.map_or(String::new(), |g| wrist_body(g.how)),
        footer: String::new(),
        width: WRIST_GUIDE_SIZE.0,
        height: WRIST_GUIDE_SIZE.1,
        cap_height: WRIST_CAP_HEIGHT,
        accent: here_accent,
    };
    let (sub_title, sub_body) = subtitle_text(sim).unwrap_or_default();
    let subtitle = PanelText {
        height: subtitle_height(&sub_title, sub_body),
        title: sub_title,
        body: sub_body.to_string(),
        footer: HIDE_HINT.to_string(),
        width: SUBTITLE_SIZE.0,
        cap_height: SUBTITLE_CAP,
        accent: match sim.dialogue_line().map(|l| l.speaker) {
            Some(CharacterId::Tinker7) => GUN_ACCENT,
            _ => BOW_ACCENT,
        },
    };
    let menu_text = play
        .menu
        .as_ref()
        .map_or(String::new(), |m| menu_body(&m.items));
    let ms = menu_spec(&menu_text);
    let menu = PanelText {
        title: ms.title.to_string(),
        body: menu_text.clone(),
        footer: ms.footer.to_string(),
        width: ms.width,
        height: ms.height,
        cap_height: ms.cap_height,
        accent: ms.accent,
    };

    vec![
        world(
            "MAREN - RIDGE KEEPER",
            line_of(CharacterId::Maren, MinigameId::Bow),
            "Tap Maren to hear the next step again".to_string(),
            DIALOGUE_SIZE,
            BOW_ACCENT,
        ),
        world(
            "BEACON RIDGE - OBJECTIVES",
            format_objectives(&bow.objectives),
            format!("{storm}SCORE: {} | BEST: {}", bow.score, bow.best_score),
            BOW_OBJECTIVES_SIZE,
            BOW_ACCENT,
        ),
        world(
            "TINKER-7 - DEPOT BOT",
            line_of(CharacterId::Tinker7, MinigameId::Gun),
            "Tap Tinker-7 to hear the next step again".to_string(),
            DIALOGUE_SIZE,
            GUN_ACCENT,
        ),
        world(
            "RELAY DEPOT - OBJECTIVES",
            format_objectives(&gun.objectives),
            format!(
                "{gun_status} | W{} | SH {}/{} | SC {} | HI {}",
                gun.wave, gun.shield, gun.max_shield, gun.score, gun.best_score
            ),
            GUN_OBJECTIVES_SIZE,
            GUN_ACCENT,
        ),
        world(
            "MINIGAME PORTALS",
            "LEFT: BEACON RIDGE (BOW & FIRE/ROPE)\nRIGHT: RELAY DEPOT (PISTOL & DRONES)"
                .to_string(),
            "Press a pedestal button or step into a portal".to_string(),
            HUB_SIGN_SIZE,
            [140, 205, 255],
        ),
        exit_sign.clone(),
        exit_sign,
        wrist,
        subtitle,
        menu,
    ]
}

/// A panel's face in the world: its middle, the unit vectors across and up
/// it, and half its width and height, m.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    pub center: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub half: Vec2,
}

/// How finely [`Quad::off_sight_line`] walks a panel's face when only part
/// of it is nearer than the target: points across and up it. A 2 m panel
/// 2 m away is sampled every 1.5 cm, 0.4°.
const FACE_STEPS: (usize, usize) = (128, 64);

/// The hands' working space, in front of the head: from [`HANDS_NEAR`] to
/// [`HANDS_FAR`] m ahead of it (level, the way it faces), shoulder width
/// across ([`HANDS_HALF_WIDTH`] either side), from the eyes down to the
/// chest ([`HANDS_BELOW`] m under them). A bow is held and drawn here, a
/// pistol loaded and aimed, a lever reached for.
pub const HANDS_NEAR: f32 = 0.2;
pub const HANDS_FAR: f32 = 0.8;
pub const HANDS_HALF_WIDTH: f32 = 0.2;
pub const HANDS_BELOW: f32 = 0.45;

impl Quad {
    /// The face of a panel drawn with `model` (panels face their +Z, their
    /// middle at the origin), `size` m across and up.
    pub fn of(model: Mat4, size: (f32, f32)) -> Quad {
        Quad {
            center: model.transform_point3(Vec3::ZERO),
            right: model.transform_vector3(Vec3::X).normalize(),
            up: model.transform_vector3(Vec3::Y).normalize(),
            half: Vec2::new(0.5 * size.0, 0.5 * size.1),
        }
    }

    /// The point `u` across and `v` up the face, each -1..1.
    pub fn point(&self, u: f32, v: f32) -> Vec3 {
        self.center + self.right * (u * self.half.x) + self.up * (v * self.half.y)
    }

    /// Whether the straight line from `a` to `b` passes through the face.
    pub fn crossed_by(&self, a: Vec3, b: Vec3) -> bool {
        let n = self.right.cross(self.up);
        let d = b - a;
        let denom = d.dot(n);
        if denom.abs() < 1e-6 {
            return false;
        }
        let t = (self.center - a).dot(n) / denom;
        if !(0.0..=1.0).contains(&t) {
            return false;
        }
        let rel = a + d * t - self.center;
        rel.dot(self.right).abs() <= self.half.x && rel.dot(self.up).abs() <= self.half.y
    }

    /// The point of the face nearest `p`.
    pub fn nearest(&self, p: Vec3) -> Vec3 {
        let rel = p - self.center;
        self.center
            + self.right * rel.dot(self.right).clamp(-self.half.x, self.half.x)
            + self.up * rel.dot(self.up).clamp(-self.half.y, self.half.y)
    }

    fn corners(&self) -> [Vec3; 4] {
        [
            self.point(-1.0, -1.0),
            self.point(1.0, -1.0),
            self.point(1.0, 1.0),
            self.point(-1.0, 1.0),
        ]
    }

    /// The smallest angle, in degrees, between the ray from `eye` along
    /// `dir` (a unit vector) and any point of the face: 0 when the ray
    /// goes through it. Exact: off the face, the nearest point is on an
    /// edge, and along an edge the angle has one turning point.
    pub fn angle_off(&self, eye: Vec3, dir: Vec3) -> f32 {
        if self.crossed_by(eye, eye + dir * 1.0e4) {
            return 0.0;
        }
        let c = self.corners();
        let mut best = -1.0f32;
        for k in 0..4 {
            let a = c[k] - eye;
            let e = c[(k + 1) % 4] - c[k];
            let cos_at = |t: f32| {
                let p = a + e * t;
                dir.dot(p) / p.length().max(1e-6)
            };
            // Where d/dt of the cosine is zero (the quadratic terms cancel).
            let (da, de, ae, aa, ee) = (dir.dot(a), dir.dot(e), a.dot(e), a.dot(a), e.dot(e));
            let denom = de * ae - da * ee;
            let mut ts = [0.0, 1.0, 0.0];
            if denom.abs() > 1e-9 {
                ts[2] = ((da * ae - de * aa) / denom).clamp(0.0, 1.0);
            }
            for t in ts {
                best = best.max(cos_at(t));
            }
        }
        best.clamp(-1.0, 1.0).acos().to_degrees()
    }

    /// How far the face is off the line of sight from `eye` to `target`:
    /// the smallest angle, in degrees, between that line and any part of
    /// the face that is nearer the eye than the target is (0 when the line
    /// runs through it). `None` when all of it is farther than the target:
    /// a panel behind what is looked at is not in the way of it.
    pub fn off_sight_line(&self, eye: Vec3, target: Vec3) -> Option<f32> {
        let to = target - eye;
        let reach = to.length();
        if reach < 1e-4 || (self.nearest(eye) - eye).length() >= reach {
            return None;
        }
        if self.crossed_by(eye, target) {
            return Some(0.0);
        }
        let dir = to / reach;
        if self.corners().iter().all(|c| (*c - eye).length() < reach) {
            return Some(self.angle_off(eye, dir));
        }
        // Part of it is beyond the target: walk the face for the part
        // that is not.
        let mut best: Option<f32> = None;
        for i in 0..=FACE_STEPS.0 {
            for j in 0..=FACE_STEPS.1 {
                let u = 2.0 * i as f32 / FACE_STEPS.0 as f32 - 1.0;
                let v = 2.0 * j as f32 / FACE_STEPS.1 as f32 - 1.0;
                let p = self.point(u, v) - eye;
                let d = p.length();
                if d >= reach || d < 1e-4 {
                    continue;
                }
                let angle = dir.dot(p / d).clamp(-1.0, 1.0).acos().to_degrees();
                if best.is_none_or(|b| angle < b) {
                    best = Some(angle);
                }
            }
        }
        best
    }

    /// Whether the face is between the eyes of `head` and the hands'
    /// working space (or in it): whether any line from the eyes to a point
    /// of that space passes through it.
    pub fn between_eyes_and_hands(&self, head: Pose) -> bool {
        let eye = head.position;
        let turn = vp_sim::facing(head.yaw());
        const N: (usize, usize, usize) = (6, 6, 4);
        for i in 0..=N.0 {
            for j in 0..=N.1 {
                for k in 0..=N.2 {
                    let x = HANDS_HALF_WIDTH * (2.0 * i as f32 / N.0 as f32 - 1.0);
                    let y = -HANDS_BELOW * j as f32 / N.1 as f32;
                    let z = HANDS_NEAR + (HANDS_FAR - HANDS_NEAR) * k as f32 / N.2 as f32;
                    let p = eye + turn * Vec3::new(x, y, -z);
                    if self.crossed_by(eye, p) {
                        return true;
                    }
                }
            }
        }
        false
    }
}

/// One panel in a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    /// Which panel (`Shape::Panel(index)`).
    pub index: usize,
    pub name: &'static str,
    pub quad: Quad,
}

/// Every panel drawn this frame and where its face is: the world's
/// (`scene::minigame_parts`) and the ones near the player
/// (`scene::hud_parts`).
pub fn shown(play: &Play) -> Vec<Shown> {
    let texts = panel_texts(play);
    scene::minigame_parts(&play.sim, play.time)
        .into_iter()
        .chain(scene::hud_parts(play))
        .filter_map(|p| match p.shape {
            Shape::Panel(index) => {
                let t = &texts[index];
                Some(Shown {
                    index,
                    name: NAMES[index],
                    quad: Quad::of(p.model, (t.width, t.height)),
                })
            }
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facing_z(at: Vec3, size: (f32, f32)) -> Quad {
        Quad::of(Mat4::from_translation(at), size)
    }

    #[test]
    fn a_line_of_sight_through_a_panel_is_zero_off_it() {
        let q = facing_z(Vec3::new(0.0, 1.6, -2.0), (1.0, 0.5));
        let eye = Vec3::new(0.0, 1.6, 0.0);
        assert_eq!(q.off_sight_line(eye, Vec3::new(0.2, 1.7, -6.0)), Some(0.0));
        // Its right edge is atan(0.5 / 2) = 14.04° off ahead; a target
        // 56.31° off ahead is 42.27° past it.
        let off = q.off_sight_line(eye, Vec3::new(3.0, 1.6, -2.0)).unwrap();
        assert!((off - 42.27).abs() < 0.05, "{off}");
        // A target nearer than the panel's edges (2.02 m; they are 2.06 m
        // away): only the middle of the face, out to 0.29 m, is nearer
        // than it, so the gap is to there (8.2° off ahead), not to the
        // edge: 81.5° - 8.2°.
        let part = q.off_sight_line(eye, Vec3::new(2.0, 1.6, -0.3)).unwrap();
        let whole = q.angle_off(eye, Vec3::new(2.0, 0.0, -0.3).normalize());
        assert!(
            (part - 73.3).abs() < 0.5 && whole < part - 5.0,
            "{part} vs {whole}"
        );
        // What is looked at is nearer than the panel: nothing in the way.
        assert_eq!(q.off_sight_line(eye, Vec3::new(0.0, 1.6, -1.0)), None);
    }

    #[test]
    fn a_panel_at_arms_length_is_between_the_eyes_and_the_hands() {
        let head = Pose::new(Vec3::new(0.0, 1.6, 0.0), vp_sim::facing(0.0));
        let near = facing_z(Vec3::new(0.0, 1.4, -0.6), (0.4, 0.3));
        assert!(near.between_eyes_and_hands(head));
        // Beyond the hands, or off to the side: not.
        let far = facing_z(Vec3::new(0.0, 1.2, -1.8), (1.0, 0.4));
        assert!(!far.between_eyes_and_hands(head));
        let beside = facing_z(Vec3::new(0.9, 1.4, -0.6), (0.4, 0.3));
        assert!(!beside.between_eyes_and_hands(head));
        // Turned round, it is behind.
        let back = Pose::new(head.position, vp_sim::facing(std::f32::consts::PI));
        assert!(!near.between_eyes_and_hands(back));
    }
}
