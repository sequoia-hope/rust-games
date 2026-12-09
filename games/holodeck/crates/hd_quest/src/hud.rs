//! The panels: the subtitle that follows the gaze, the objective at the
//! wrist, the menu, and the Dissolution Incident Form.

use glam::{Mat4, Vec2, Vec3};
use hd_sim::lines;
use vp_quest::hud::{RAY_LENGTH, Ray, facing_eye};
use vp_quest::text::{self, PanelSpec};
use vp_sim::{Pose, Sim};

/// How far the trigger goes to pick, and back to pick again.
const TRIGGER_ON: f32 = 0.75;
const TRIGGER_OFF: f32 = 0.4;

/// What a row of a panel does when picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    /// The guide says what to do again.
    Repeat,
    /// Back to the arch of Deck 7.
    Checkpoint,
    /// The whole thing from the start.
    StartOver,
    Close,
    /// The form's signature.
    Sign,
    /// One of the form's boxes, by its row: ticked or cleared.
    Tick(usize),
}

/// One body line of a panel, and what picking it does (nothing: it is
/// only text).
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub text: std::borrow::Cow<'static, str>,
    pub pick: Option<Pick>,
}

/// A panel in the world to point at: the menu, the form.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    /// Its middle and turn (it faces the player), in the world.
    pub pose: Pose,
    pub title: &'static str,
    pub rows: Vec<Row>,
    pub footer: &'static str,
    pub size: (f32, f32),
    pub cap: f32,
    pub accent: [u8; 3],
    pub rays: [Option<Ray>; 2],
    /// The row a ray is on, for the highlight.
    pub hover: Option<usize>,
    /// Whether each trigger was down, so a pull picks once.
    down: [bool; 2],
}

/// How far ahead of the eyes a panel opens and how far below them, m.
const AHEAD: f32 = 0.8;
const BELOW: f32 = 0.25;

impl Panel {
    fn open(head: Pose) -> Panel {
        let f = head.rotation * Vec3::NEG_Z;
        let flat = Vec3::new(f.x, 0.0, f.z).normalize_or(Vec3::NEG_Z);
        let at = head.position + flat * AHEAD - Vec3::Y * BELOW;
        Panel {
            pose: Pose::new(at, facing_eye(at, head.position)),
            title: "",
            rows: Vec::new(),
            footer: "",
            size: (0.52, 0.40),
            cap: 0.032,
            accent: [110, 225, 235],
            rays: [None; 2],
            hover: None,
            // A trigger already held when it opens picks nothing until it
            // is let go.
            down: [true; 2],
        }
    }

    /// The menu, in front of the head `head` (in the world).
    pub fn menu(head: Pose) -> Panel {
        let row = |text: &'static str, pick| Row {
            text: text.into(),
            pick: Some(pick),
        };
        Panel {
            title: "DECK 7",
            rows: vec![
                row("Say that again", Pick::Repeat),
                row("Back to the arch", Pick::Checkpoint),
                row("Start over", Pick::StartOver),
                row("Close", Pick::Close),
            ],
            ..Panel::open(head)
        }
    }

    /// The Dissolution Incident Form: its last line is where to sign.
    pub fn form(head: Pose) -> Panel {
        let mut rows: Vec<Row> = lines::FORM_BODY
            .lines()
            .enumerate()
            .map(|(k, text)| Row {
                text: text.into(),
                pick: text.starts_with("[ ]").then_some(Pick::Tick(k)),
            })
            .collect();
        if let Some(last) = rows.last_mut() {
            last.pick = Some(Pick::Sign);
        }
        Panel {
            title: lines::FORM_TITLE,
            rows,
            footer: lines::FORM_FOOTER,
            size: (0.94, 0.34),
            cap: 0.022,
            accent: [240, 200, 110],
            ..Panel::open(head)
        }
    }

    /// The day's report, when the hut is saved and the talking is done:
    /// how it went, and the two things to do next.
    pub fn report(head: Pose, r: &hd_sim::Report) -> Panel {
        let text = |t: String| Row {
            text: t.into(),
            pick: None,
        };
        let pick = |t: &'static str, pick| Row {
            text: t.into(),
            pick: Some(pick),
        };
        let secs = r.saved_after.round() as u32;
        let mut rows = vec![
            text(if r.ines_on_roof {
                "Hut: dry. Ines: on the roof, coming down.".into()
            } else {
                "Hut: dry. Ines: dry.".into()
            }),
            text(format!(
                "Lights out to log in: {}:{:02}.",
                secs / 60,
                secs % 60
            )),
            text(format!(
                "The water stopped {:.0} cm under her floor.",
                (r.water_short * 100.0).round()
            )),
        ];
        if r.line_lost >= 0.5 {
            rows.push(text(format!(
                "Line the river took back: {:.1} m.",
                r.line_lost
            )));
        }
        if r.forms > 0 {
            rows.push(text(format!(
                "Dissolution Incident Forms signed: {}.",
                r.forms
            )));
        }
        rows.push(pick("Play it again", Pick::StartOver));
        rows.push(pick("Stay a while", Pick::Close));
        Panel {
            title: "DECK 7: FIRST DAY",
            rows,
            footer: "The other decks are still dark.",
            size: (0.70, 0.46),
            cap: 0.026,
            accent: [150, 230, 160],
            ..Panel::open(head)
        }
    }

    /// Ticks or clears the box on row `k` (of the form).
    pub fn tick(&mut self, k: usize) {
        if let Some(row) = self.rows.get_mut(k) {
            let rest = row.text[3..].to_string();
            let mark = if row.text.starts_with("[ ]") {
                "[x]"
            } else {
                "[ ]"
            };
            row.text = format!("{mark}{rest}").into();
        }
    }

    /// The body text: a row a line.
    pub fn body(&self) -> String {
        self.rows
            .iter()
            .map(|r| r.text.as_ref())
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn spec<'a>(&'a self, body: &'a str) -> PanelSpec<'a> {
        PanelSpec {
            title: self.title,
            body,
            footer: self.footer,
            width: self.size.0,
            height: self.size.1,
            cap_height: self.cap,
            accent: self.accent,
            bg: [22, 26, 34],
        }
    }

    pub fn model(&self) -> Mat4 {
        Mat4::from_rotation_translation(self.pose.rotation, self.pose.position)
    }

    /// Where on the face a ray from `from` along `dir` lands, in the
    /// world and in the panel's frame, if it does.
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
        let inside = local.x.abs() <= 0.5 * self.size.0 && local.y.abs() <= 0.5 * self.size.1;
        inside.then_some((at, Vec2::new(local.x, local.y)))
    }

    /// The middle of row `k` on the face, and half its height.
    pub fn row_y(&self, k: usize) -> (f32, f32) {
        let body = self.body();
        let spec = self.spec(&body);
        (
            text::body_line_center_y(&spec, k),
            0.5 * text::body_line_step(&spec),
        )
    }

    /// The row to pick at height `y` on the face, if there is one.
    fn row_at(&self, y: f32) -> Option<usize> {
        (0..self.rows.len()).find(|&k| {
            let (c, half) = self.row_y(k);
            self.rows[k].pick.is_some() && (c - y).abs() <= half
        })
    }

    /// Where row `k` is in the world, for a test or a picture to point at.
    pub fn row_point(&self, k: usize) -> Vec3 {
        self.pose.apply(Vec3::new(0.0, self.row_y(k).0, 0.0))
    }

    /// Follows the hands' rays and triggers (`trigger` a hand, 0..1): the
    /// row picked this frame, if any.
    pub fn step(&mut self, sim: &Sim, trigger: [f32; 2]) -> Option<Pick> {
        let mut picked = None;
        let hands = sim.hand_views();
        for h in [vp_sim::LEFT, vp_sim::RIGHT] {
            let ray = hands[h].target.map(|p| {
                let dir = p.rotation * Vec3::NEG_Z;
                let from = p.apply(Vec3::new(0.0, 0.0, -0.06));
                match self.hit(from, dir) {
                    Some((at, local)) => Ray {
                        from,
                        to: at,
                        item: self.row_at(local.y),
                    },
                    None => Ray {
                        from,
                        to: from + dir * RAY_LENGTH,
                        item: None,
                    },
                }
            });
            self.rays[h] = ray;
            let was = self.down[h];
            let now = trigger[h] > if was { TRIGGER_OFF } else { TRIGGER_ON };
            self.down[h] = now;
            if let Some(k) = ray.and_then(|r| r.item) {
                self.hover = Some(k);
                if now && !was {
                    picked = self.rows[k].pick;
                }
            }
        }
        if self.rays.iter().all(|r| r.is_none_or(|r| r.item.is_none())) {
            self.hover = None;
        }
        picked
    }
}

/// The subtitle's size and cap height, m: 2.5 cm a metre at 1.3 m, room
/// for the longest line.
pub const SUBTITLE_SIZE: (f32, f32) = (0.90, 0.40);
pub const SUBTITLE_CAP: f32 = 0.032;
/// It sits this far off, this far to the right of where the player faces
/// and this far below the eye line (degrees): beside what is being aimed
/// at and above the hands, never over either.
const SUBTITLE_AHEAD: f32 = 1.3;
pub const SUBTITLE_SIDE: f32 = 32.0;
const SUBTITLE_DOWN: f32 = 14.0;
/// It follows the gaze only once the gaze has turned this far away from it
/// (degrees: to the left of where it was set, or as far past the panel on
/// the right, so that turning to read it does not chase it off), until it
/// is this near again; how fast it eases, 1/s.
const DRIFT: f32 = 25.0;
const SETTLED: f32 = 4.0;
const EASE: f32 = 4.0;

/// The subtitle's place: beside the gaze, following it lazily so that it
/// can be read and can be looked away from.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Follow {
    pub pose: Option<Pose>,
    /// The way the player faced when it was set.
    yaw: Option<f32>,
    moving: bool,
}

/// The angle from yaw `b` to yaw `a`, degrees, -180..180 (positive: `a` is
/// to the right).
fn yaw_gap(a: f32, b: f32) -> f32 {
    let d = (a - b).rem_euclid(std::f32::consts::TAU);
    let d = if d > std::f32::consts::PI {
        d - std::f32::consts::TAU
    } else {
        d
    };
    d.to_degrees()
}

impl Follow {
    /// Follows the head `head` (in the world) for `dt` s while `shown`.
    pub fn step(&mut self, shown: bool, head: Pose, dt: f32) {
        if !shown {
            *self = Follow::default();
            return;
        }
        let gaze = head.yaw();
        let yaw = match self.yaw {
            None => gaze,
            Some(y) => {
                let gap = yaw_gap(gaze, y);
                if gap < -DRIFT || gap > SUBTITLE_SIDE + DRIFT {
                    self.moving = true;
                }
                if self.moving {
                    let y = y + (gap * (1.0 - (-EASE * dt).exp())).to_radians();
                    if yaw_gap(gaze, y).abs() < SETTLED {
                        self.moving = false;
                    }
                    y
                } else {
                    y
                }
            }
        };
        self.yaw = Some(yaw);
        let to = yaw + SUBTITLE_SIDE.to_radians();
        let ahead = Vec3::new(to.sin(), 0.0, -to.cos());
        let at = head.position + ahead * SUBTITLE_AHEAD
            - Vec3::Y * SUBTITLE_AHEAD * SUBTITLE_DOWN.to_radians().tan();
        self.pose = Some(Pose::new(at, facing_eye(at, head.position)));
    }

    pub fn model(&self) -> Option<Mat4> {
        self.pose
            .map(|p| Mat4::from_rotation_translation(p.rotation, p.position))
    }
}

/// The wrist panel's size and its text's cap height, m (read from 0.4 m).
pub const WRIST_SIZE: (f32, f32) = (0.34, 0.20);
pub const WRIST_CAP: f32 = 0.012;
/// How long the wrist is held in view before its panel shows, s.
pub const WRIST_DWELL: f32 = 0.35;

/// The wrist panel: shown once an empty hand's wrist has been raised and
/// looked at for [`WRIST_DWELL`] (`vp_quest::scene::wrist_candidate`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wrist {
    hand: Option<usize>,
    held: f32,
    pub shown: Option<Mat4>,
}

impl Wrist {
    pub fn step(&mut self, sim: &Sim, dt: f32) {
        match vp_quest::scene::wrist_candidate(sim) {
            Some((h, m)) => {
                if self.hand == Some(h) {
                    self.held += dt;
                } else {
                    self.hand = Some(h);
                    self.held = 0.0;
                }
                self.shown = (self.held >= WRIST_DWELL).then_some(m);
            }
            None => *self = Wrist::default(),
        }
    }
}

/// `secs` as m:ss.
pub fn clock(secs: f32) -> String {
    let s = secs.max(0.0).ceil() as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use hd_sim::lines::LINES;
    use vp_sim::facing;

    fn head() -> Pose {
        Pose::new(Vec3::new(0.0, 1.6, 0.0), facing(0.0))
    }

    #[test]
    fn the_panels_show_all_their_text_a_row_a_line() {
        for p in [Panel::menu(head()), Panel::form(head())] {
            let body = p.body();
            let spec = p.spec(&body);
            assert!(text::fits(&spec), "{} fits its panel", p.title);
            // No row wraps: a row's place is its line's.
            let pad = (spec.width * 0.05).clamp(0.03, 0.08);
            let cols = ((spec.width - 2.0 * pad) / (spec.cap_height * 0.68)).floor() as usize;
            for r in &p.rows {
                assert!(r.text.len() <= cols, "\"{}\" is one line", r.text);
            }
            assert!(p.rows.iter().any(|r| r.pick.is_some()));
        }
    }

    #[test]
    fn every_line_fits_the_subtitle() {
        for l in LINES {
            let spec = PanelSpec {
                title: l.speaker.name(),
                body: l.text,
                footer: "",
                width: SUBTITLE_SIZE.0,
                height: SUBTITLE_SIZE.1,
                cap_height: SUBTITLE_CAP,
                accent: [0; 3],
                bg: [0; 3],
            };
            assert!(text::fits(&spec), "{} fits the subtitle", l.id);
        }
    }

    #[test]
    fn a_ray_on_the_forms_last_line_signs_it_once() {
        let mut sim = Sim::new(vp_sim::Tuning::default());
        let h = head();
        let mut form = Panel::form(h);
        let sign = form.rows.len() - 1;
        let target = form.row_point(sign);
        // The right controller a little out from the chest, pointing at
        // the line.
        let from = Vec3::new(0.2, 1.2, -0.2);
        let aim = glam::Quat::from_rotation_arc(Vec3::NEG_Z, (target - from).normalize());
        let mut input = vp_sim::Input {
            head: h,
            ..Default::default()
        };
        input.hands[vp_sim::RIGHT] =
            vp_sim::HandInput::from_hand(vp_sim::RIGHT, Pose::new(from, aim), 0.0);
        sim.advance(1.0 / 72.0, &input);
        // Open with the trigger held: nothing, until it has been let go.
        assert_eq!(form.step(&sim, [0.0, 1.0]), None);
        assert_eq!(form.hover, Some(sign));
        assert_eq!(form.step(&sim, [0.0, 0.0]), None);
        assert_eq!(form.step(&sim, [0.0, 1.0]), Some(Pick::Sign));
        assert_eq!(form.step(&sim, [0.0, 1.0]), None);
        // The lines above it are only text.
        assert_eq!(form.row_at(form.row_y(0).0), None);
    }

    #[test]
    fn the_forms_boxes_tick_and_clear() {
        let mut form = Panel::form(Pose::new(Vec3::new(0.0, 1.6, 0.0), glam::Quat::IDENTITY));
        let k = form
            .rows
            .iter()
            .position(|r| r.text.starts_with("[ ]"))
            .expect("a box");
        assert_eq!(form.rows[k].pick, Some(Pick::Tick(k)));
        let said = form.rows[k].text[3..].to_string();
        form.tick(k);
        assert_eq!(form.rows[k].text, format!("[x]{said}"));
        form.tick(k);
        assert_eq!(form.rows[k].text, format!("[ ]{said}"));
        // The signature is still the last line, and still signs.
        assert_eq!(form.rows.last().expect("rows").pick, Some(Pick::Sign));
    }

    #[test]
    fn the_subtitle_sits_beside_the_gaze_and_can_be_turned_to() {
        let dt = 1.0 / 72.0;
        let at = |yaw: f32| Pose::new(Vec3::new(0.0, 1.6, 0.0), facing(yaw));
        let mut f = Follow::default();
        f.step(true, at(0.0), dt);
        let p = f.pose.expect("shown").position;
        // To the right of straight ahead (-Z), a little below the eyes:
        // nothing straight ahead or down by the hands is behind it.
        let off = p.x.atan2(-p.z).to_degrees();
        assert!((off - SUBTITLE_SIDE).abs() < 0.5, "{off}");
        // Its top edge is under eye level: what is aimed at shows over it.
        assert!(p.y + 0.5 * SUBTITLE_SIZE.1 < 1.6 && p.y > 1.2);
        let half_width = (0.5 * SUBTITLE_SIZE.0 / SUBTITLE_AHEAD).atan().to_degrees();
        assert!(off - half_width > 8.0, "clear of the middle of the view");
        // Turning to read it leaves it where it is.
        for _ in 0..144 {
            f.step(true, at(SUBTITLE_SIDE.to_radians()), dt);
        }
        assert!((f.pose.unwrap().position - p).length() < 1e-4);
        // Turning well away brings it round.
        for _ in 0..288 {
            f.step(true, at(-1.2), dt);
        }
        let q = f.pose.unwrap().position;
        let off = yaw_gap(q.x.atan2(-q.z), -1.2);
        assert!((off - SUBTITLE_SIDE).abs() < 5.0, "{off}");
        f.step(false, at(0.0), dt);
        assert!(f.pose.is_none());
    }

    #[test]
    fn the_clock_counts_in_minutes() {
        assert_eq!(clock(240.0), "4:00");
        assert_eq!(clock(59.2), "1:00");
        assert_eq!(clock(8.5), "0:09");
        assert_eq!(clock(-3.0), "0:00");
    }
}
