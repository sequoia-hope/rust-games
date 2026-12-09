//! The panels: the subtitle that follows the gaze, the objective at the
//! wrist (the watch's, in Level 1), the menu, the day's cards, and the
//! Dissolution Incident Form.
//!
//! Words keep out of the way (DECISIONS H28): the subtitle sits beside
//! the gaze and under it, as far off as the room allows, clear of what
//! the beat has the player look at, and B or Y hides it for the line
//! being said. `tests/sightlines.rs` plays every beat against [`shown`].

use glam::{Mat4, Vec2, Vec3};
use hd_sim::{Chapter, Game, lines};
use vp_quest::hud::{RAY_LENGTH, Ray, facing_eye};
use vp_quest::panels::Quad;
use vp_quest::text::{self, PanelSpec};
use vp_sim::{Pose, Sim};

use crate::sight::Solids;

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
    /// The day's card again (the menu offers it once the day is done).
    Card,
    /// Another chapter, from its beginning.
    Chapter(Chapter),
    /// From Level 1's end card: on into the rope lesson
    /// (`Game::next_module`).
    NextModule,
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
    /// A day's card: it is not left behind by a teleport (the menu is),
    /// because it is the only thing that says the day is over.
    pub stays: bool,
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
    /// Where a panel hangs for the head `head`: ahead of the way it
    /// faces, level whatever the head's pitch, a little below the eyes.
    fn place(head: Pose) -> Pose {
        let f = head.rotation * Vec3::NEG_Z;
        let flat = Vec3::new(f.x, 0.0, f.z).normalize_or(Vec3::NEG_Z);
        let at = head.position + flat * AHEAD - Vec3::Y * BELOW;
        Pose::new(at, facing_eye(at, head.position))
    }

    /// Hangs it in front of `head` again, as it is: a card that
    /// [`Panel::stays`] comes along when the player goes somewhere.
    pub fn bring(&mut self, head: Pose) {
        self.pose = Panel::place(head);
        self.rays = [None; 2];
        self.hover = None;
        self.down = [true; 2];
    }

    fn open(head: Pose) -> Panel {
        Panel {
            pose: Panel::place(head),
            stays: false,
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

    /// The menu, in front of the head `head` (in the world): what the
    /// guide said again, a way back to where this part began, the chapter
    /// over, and the chapters to pick from.
    pub fn menu(head: Pose, game: &Game) -> Panel {
        let row = |text: &'static str, pick| Row {
            text: text.into(),
            pick: Some(pick),
        };
        // The arch is where the Rule's chapter keeps its copy of the
        // player; Level 1 has no such place, only where each part began.
        let back = if game.rule_runs() {
            "Back to the arch"
        } else {
            "Back to where this part began"
        };
        Panel {
            title: "MENU",
            rows: vec![
                row("Say that again", Pick::Repeat),
                row(back, Pick::Checkpoint),
                row("Start over", Pick::StartOver),
                row("Day one: arrival", Pick::Chapter(Chapter::Arrival)),
                row(
                    "Deck 7: the river (earlier chapter)",
                    Pick::Chapter(Chapter::Deck7),
                ),
                row("Close", Pick::Close),
            ]
            .into_iter()
            // Once a day is done, its card can be had again.
            .chain(
                (game.day_report().is_some() || game.report().is_some())
                    .then(|| row("How the day went", Pick::Card)),
            )
            .collect(),
            size: (0.74, 0.52),
            cap: 0.026,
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
            stays: true,
            size: (0.70, 0.46),
            cap: 0.026,
            accent: [150, 230, 160],
            ..Panel::open(head)
        }
    }

    /// Level 1's end card, when the day is done and said: what was done,
    /// and what next. The same panel as [`Panel::report`], so nothing new
    /// to learn.
    pub fn day(head: Pose, r: &hd_sim::DayReport) -> Panel {
        let text = |t: String| Row {
            text: t.into(),
            pick: None,
        };
        let pick = |t: &'static str, pick| Row {
            text: t.into(),
            pick: Some(pick),
        };
        let secs = r.secs.round() as u32;
        Panel {
            title: "DAY ONE: DONE",
            rows: vec![
                text(if r.tidy_x {
                    "Signed in: with an X.".into()
                } else {
                    "Signed in: filed as an X.".into()
                }),
                text("Watch: issued, and worn.".into()),
                text(format!(
                    "Balloons: {} of 3, with {} arrow{}.",
                    r.balloons,
                    r.arrows,
                    if r.arrows == 1 { "" } else { "s" }
                )),
                text(format!("Since touchdown: {}:{:02}.", secs / 60, secs % 60)),
                pick("Carry on to the rope lesson", Pick::NextModule),
                pick("Play it again", Pick::StartOver),
                pick("Stay a while", Pick::Close),
            ],
            footer: "Rope work tomorrow.",
            stays: true,
            size: (0.70, 0.50),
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

    /// The body text: a row a line. A row that can be picked is marked
    /// with an arrowhead, so that what is told and what is offered do not
    /// look alike (a form's lines have their own tick boxes).
    pub fn body(&self) -> String {
        self.rows
            .iter()
            .map(|r| {
                if r.pick.is_some() && !r.text.starts_with('[') {
                    format!("> {}", r.text)
                } else {
                    r.text.to_string()
                }
            })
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

/// The subtitle is the playground's (its DECISIONS P31), so that the two
/// games' words sit alike: 1.2 m wide and as tall as its line needs, 5 cm
/// of cap height at the 1.8 m it stands off (2.5 cm a metre where it is
/// read from), the small print in its footer saying how to hide it.
pub use vp_quest::hud::{HIDE_HINT, SUBTITLE_CAP, SUBTITLE_SIZE, subtitle_height};
/// How far off it sits, m, in the open: beyond anything the hands hold or
/// reach for, and farther than the 1.3 m it began at (the owner, of the
/// playground's: "a little bit farther away"). Indoors it comes as near as
/// the room makes it ([`SUBTITLE_NEAREST`] at the least), and is drawn
/// smaller by as much, so that it looks the same size.
pub const SUBTITLE_AHEAD: f32 = vp_quest::hud::SUBTITLE_AHEAD;
pub const SUBTITLE_NEAREST: f32 = 0.9;
/// It sits this far to one side of the way the player faced when it was
/// placed (the right, unless the room or what the beat is about says the
/// left), and its middle this far below the eye line, degrees: beside
/// what is aimed at and under it, never over it.
pub const SUBTITLE_SIDE: f32 = vp_quest::hud::SUBTITLE_SIDE;
pub const SUBTITLE_DOWN: f32 = vp_quest::hud::SUBTITLE_DOWN;
/// How far its nearest edge keeps from the line of sight to anything the
/// beat is about (`Play::task_points`), degrees: a degree more than the 12
/// the play-test asks (`tests/sightlines.rs`).
pub const SUBTITLE_CLEAR: f32 = vp_quest::hud::SUBTITLE_CLEAR;
/// Where neither side is that clear, it moves only to one this much
/// clearer, degrees.
const BETTER: f32 = 3.0;
/// It follows the gaze only once the gaze has turned this far away from it
/// (degrees: away from its side, or as far past it, so that turning to
/// read it does not chase it off), until it is this near again; how fast
/// it eases, 1/s.
const DRIFT: f32 = 25.0;
const SETTLED: f32 = 4.0;
const EASE: f32 = 4.0;
/// How it comes nearer when a wall is in the way, m a step, and how much
/// farther it must be able to go before it goes back out, m.
const FIT_STEP: f32 = 0.15;
const FIT_SLACK: f32 = 0.3;
/// How much farther round than [`SUBTITLE_SIDE`] it may go when there is
/// no place for it there, degrees: tried in this order.
const WIDER: [f32; 3] = [0.0, 26.0, 50.0];

/// The subtitle's place: beside the gaze, following it lazily so that it
/// can be read and can be looked away from; out of the way of what the
/// beat is about; in front of the walls, not in them; hidden for a line
/// when the player says so.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Follow {
    /// The panel's place, while there is a line for it (shown or hidden).
    pub pose: Option<Pose>,
    /// How far off it is, m (it is drawn `distance / SUBTITLE_AHEAD` of
    /// its size), and how tall it is at full size.
    pub distance: f32,
    pub height: f32,
    /// The way the player faced when it was set, whether it is easing
    /// toward the gaze, and whether it sits to the left of that way.
    yaw: Option<f32>,
    moving: bool,
    left: bool,
    /// How much farther to the side than [`SUBTITLE_SIDE`] it sits,
    /// degrees: more than none only where there is no room nearer the
    /// gaze (a face at a window).
    wide: f32,
    /// The line being said and how far into it; and the line the player
    /// has hidden ([`Follow::toggle_hidden`]): hidden while they are the
    /// same.
    line: Option<&'static str>,
    at: f32,
    hidden: Option<&'static str>,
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
    /// Where the panel goes for a head at `head`, placed when the player
    /// faced `yaw`, to the left of that way or the right (`wide` degrees
    /// farther round than usual), `distance` off.
    fn place(head: Vec3, yaw: f32, left: bool, wide: f32, distance: f32) -> Pose {
        let side = if left { -1.0 } else { 1.0 };
        let to = yaw + side * (SUBTITLE_SIDE + wide).to_radians();
        let ahead = Vec3::new(to.sin(), 0.0, -to.cos());
        let at = head + ahead * distance - Vec3::Y * distance * SUBTITLE_DOWN.to_radians().tan();
        Pose::new(at, facing_eye(at, head))
    }

    /// The face of a panel at `pose`, `distance` off, `height` tall at
    /// full size.
    fn quad(pose: Pose, distance: f32, height: f32) -> Quad {
        let k = distance / SUBTITLE_AHEAD;
        Quad::of(
            Mat4::from_rotation_translation(pose.rotation, pose.position),
            (SUBTITLE_SIZE.0 * k, height * k),
        )
    }

    /// How far a panel there is off the nearest line of sight from `eye`
    /// to one of `points`, degrees.
    fn clearance(q: &Quad, eye: Vec3, points: &[Vec3]) -> f32 {
        points
            .iter()
            .filter_map(|&p| (p - eye).try_normalize())
            .map(|dir| q.angle_off(eye, dir))
            .fold(f32::INFINITY, f32::min)
    }

    /// Whether all of a panel there can be seen from `eye`: nothing solid
    /// between the eye and its face, tried at fifteen points of it (a
    /// desk's edge cuts a panel between its corners), each line run a
    /// little past the face (`Solids::blocks` leaves a line's ends out).
    fn in_the_open(q: &Quad, eye: Vec3, solids: &Solids) -> bool {
        [-1.0f32, -0.5, 0.0, 0.5, 1.0].into_iter().all(|u| {
            [-1.0f32, 0.0, 1.0].into_iter().all(|v| {
                let p = q.point(u, v);
                !solids.blocks(eye, eye + (p - eye) * 1.04, false)
            })
        })
    }

    /// The farthest a panel placed so can stand off and be in the open,
    /// from `from` inward; `None` if not even at [`SUBTITLE_NEAREST`].
    fn fit(
        eye: Vec3,
        (yaw, left, wide): (f32, bool, f32),
        from: f32,
        height: f32,
        solids: &Solids,
    ) -> Option<f32> {
        let mut d = from.min(SUBTITLE_AHEAD);
        loop {
            let q = Self::quad(Self::place(eye, yaw, left, wide, d), d, height);
            if Self::in_the_open(&q, eye, solids) {
                return Some(d);
            }
            if d <= SUBTITLE_NEAREST {
                return None;
            }
            d = (d - FIT_STEP).max(SUBTITLE_NEAREST);
        }
    }

    /// Follows the head `head` (in the world) for `dt` s while a line is
    /// `saying`, keeping off the lines of sight to `points` and in front
    /// of `solids`.
    pub fn step(
        &mut self,
        saying: Option<hd_sim::Saying>,
        head: Pose,
        points: &[Vec3],
        solids: &Solids,
        dt: f32,
    ) {
        let Some(saying) = saying else {
            *self = Follow::default();
            return;
        };
        // A hidden line stays hidden while it is the line being said; the
        // next line, or the same one said again, is shown.
        let id = saying.line.id;
        let again = self.line == Some(id) && saying.t < self.at;
        if again || self.hidden != Some(id) {
            self.hidden = None;
        }
        self.line = Some(id);
        self.at = saying.t;
        self.height = subtitle_height(saying.line.speaker.name(), saying.line.text);
        let eye = head.position;
        let gaze = head.yaw();
        let mut yaw = match self.yaw {
            None => gaze,
            Some(y) => {
                // How far the gaze has turned toward the panel's side.
                let gap = yaw_gap(gaze, y);
                let toward = if self.left { -gap } else { gap };
                if toward < -DRIFT || toward > SUBTITLE_SIDE + self.wide + DRIFT {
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
        if self.yaw.is_none() {
            self.distance = SUBTITLE_AHEAD;
        }
        // In front of the walls: where it is has something solid before
        // it, so it comes nearer, or goes to the other side of the gaze
        // if that leaves it farther off; and back out when there is room
        // again.
        let height = self.height;
        let mut wide = self.wide;
        let here = Self::fit(eye, (yaw, self.left, wide), self.distance, height, solids);
        let mut distance = match here {
            Some(d) if d >= self.distance => {
                // Room to go back out?
                let out = (self.distance + FIT_SLACK).min(SUBTITLE_AHEAD);
                match Self::fit(eye, (yaw, self.left, wide), out, height, solids) {
                    Some(far) if far >= out => {
                        (self.distance + FIT_STEP * (dt * 6.0).min(1.0)).min(SUBTITLE_AHEAD)
                    }
                    _ => d,
                }
            }
            Some(d) => d,
            None => SUBTITLE_NEAREST,
        };
        if here.is_none_or(|d| d < self.distance - 1e-4) {
            let other = Self::fit(eye, (gaze, !self.left, 0.0), SUBTITLE_AHEAD, height, solids);
            if let Some(far) = other
                && far > distance + FIT_SLACK
            {
                (yaw, self.left, wide, distance) = (gaze, !self.left, 0.0, far);
                self.moving = false;
            }
        }
        // Off the lines of sight to what the beat is about, and somewhere
        // it can be seen: where it is would be on one (or in a wall), so
        // it goes beside where the player faces now, to the right if that
        // is clear, else the left, else farther round to either side (at
        // a window there is no room beside the gaze: the wall is there),
        // else a place that is clearly clearer. It jumps: a slide would
        // cross the view.
        let clear_at = |yaw: f32, left: bool, wide: f32, d: f32| {
            let q = Self::quad(Self::place(eye, yaw, left, wide, d), d, height);
            Self::clearance(&q, eye, points)
        };
        let now = clear_at(yaw, self.left, wide, distance);
        let lost = here.is_none()
            && Self::fit(eye, (yaw, self.left, wide), distance, height, solids).is_none();
        if now < SUBTITLE_CLEAR || lost {
            let mut best = (
                if lost { -1.0 } else { now },
                yaw,
                self.left,
                wide,
                distance,
            );
            'search: for round in WIDER {
                for left in [false, true] {
                    let Some(d) =
                        Self::fit(eye, (gaze, left, round), SUBTITLE_AHEAD, height, solids)
                    else {
                        continue;
                    };
                    let c = clear_at(gaze, left, round, d);
                    if c >= SUBTITLE_CLEAR {
                        best = (c, gaze, left, round, d);
                        break 'search;
                    }
                    if c > best.0 + BETTER {
                        best = (c, gaze, left, round, d);
                    }
                }
            }
            if best.0 > now || lost {
                (yaw, self.left, wide, distance) = (best.1, best.2, best.3, best.4);
                self.moving = false;
            }
        } else if wide > 0.0 && !self.moving {
            // Farther round than it need be? Back beside the gaze once
            // there is room there, with something to spare.
            for left in [false, true] {
                let Some(d) = Self::fit(eye, (gaze, left, 0.0), SUBTITLE_AHEAD, height, solids)
                else {
                    continue;
                };
                if d >= SUBTITLE_NEAREST + FIT_SLACK
                    && clear_at(gaze, left, 0.0, d) >= SUBTITLE_CLEAR + BETTER
                {
                    (yaw, self.left, wide, distance) = (gaze, left, 0.0, d);
                    break;
                }
            }
        }
        self.wide = wide;
        self.yaw = Some(yaw);
        self.distance = distance;
        self.pose = Some(Self::place(eye, yaw, self.left, wide, distance));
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

    /// The panel's model matrix, while shown: its place, and its size for
    /// how far off it is.
    pub fn model(&self) -> Option<Mat4> {
        self.pose.filter(|_| self.hidden.is_none()).map(|p| {
            Mat4::from_rotation_translation(p.rotation, p.position)
                * Mat4::from_scale(Vec3::splat(self.distance / SUBTITLE_AHEAD))
        })
    }

    /// Its face in the world, while shown.
    pub fn face(&self) -> Option<Quad> {
        self.pose
            .filter(|_| self.hidden.is_none())
            .map(|p| Self::quad(p, self.distance, self.height))
    }
}

/// The wrist panel's size and its text's cap height, m (read from 0.4 m).
pub const WRIST_SIZE: (f32, f32) = (0.34, 0.20);
pub const WRIST_CAP: f32 = 0.012;
/// How long the wrist is held in view before its panel shows, s.
pub const WRIST_DWELL: f32 = 0.35;

/// A watch being read: as `vp_quest::scene::wrist_candidate` has a bare
/// wrist (its numbers, which are that crate's own), but of one hand and
/// whatever that hand holds: a watch is read with a bow in the fist.
/// How squarely the back of the wrist faces the eyes (cosine) and how near
/// it is, m; how far below the eyes it may be, m; how near the middle of
/// the view (cosine); how far the panel sits out to that hand's side and
/// toward the eyes, m.
const WATCH_FACING: f32 = 0.45;
const WATCH_NEAR: f32 = 0.5;
const WATCH_LOW: f32 = 0.6;
const WATCH_GAZE: f32 = 0.88;
const WATCH_OUT: f32 = 0.19;
const WATCH_TOWARD: f32 = 0.04;

/// Where the watch's panel goes if hand `h`'s wrist is raised, turned to
/// the eyes and looked at; `None` otherwise.
pub fn watch_candidate(sim: &Sim, h: usize) -> Option<Mat4> {
    let head = sim.head();
    let eye = head.position;
    let hp = sim.hand_views()[h].pose?;
    let wrist = hp.apply(hd_sim::level::WRIST);
    let to_eye = eye - wrist;
    let d = to_eye.length();
    if d > WATCH_NEAR || d < 1e-3 || wrist.y < eye.y - WATCH_LOW {
        return None;
    }
    let ahead = head.rotation * Vec3::NEG_Z;
    if ahead.dot(-to_eye / d) < WATCH_GAZE {
        return None;
    }
    if (hp.rotation * Vec3::Y).dot(to_eye / d) < WATCH_FACING {
        return None;
    }
    let side = if h == vp_sim::RIGHT { 1.0 } else { -1.0 };
    let right = head.rotation * Vec3::X;
    let out = Vec3::new(right.x, 0.0, right.z).normalize_or(Vec3::X) * side;
    let at = wrist + out * WATCH_OUT + to_eye / d * WATCH_TOWARD;
    Some(Mat4::from_rotation_translation(facing_eye(at, eye), at))
}

/// The wrist panel: shown once a wrist has been raised and looked at for
/// [`WRIST_DWELL`]: an empty hand's in the first chapter
/// (`vp_quest::scene::wrist_candidate`), the watch's in Level 1
/// ([`watch_candidate`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wrist {
    hand: Option<usize>,
    held: f32,
    pub shown: Option<Mat4>,
}

impl Wrist {
    fn dwell(&mut self, candidate: Option<(usize, Mat4)>, dt: f32) {
        match candidate {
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

    /// Any empty wrist.
    pub fn step(&mut self, sim: &Sim, dt: f32) {
        self.dwell(vp_quest::scene::wrist_candidate(sim), dt);
    }

    /// The wrist of hand `h`, which wears the watch.
    pub fn step_watch(&mut self, sim: &Sim, h: usize, dt: f32) {
        self.dwell(watch_candidate(sim, h).map(|m| (h, m)), dt);
    }

    /// The hand whose wrist is being read, while its panel shows.
    pub fn hand(&self) -> Option<usize> {
        self.shown.and(self.hand)
    }
}

/// A text panel as it is in a frame: what it is, and its face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub name: &'static str,
    pub quad: Quad,
}

/// The text panels that show by themselves this frame, and where: the
/// subtitle and the wrist's. (The menu, the day's cards and the form are
/// opened to be pointed at, and shut the same way.)
pub fn shown(play: &crate::play::Play) -> Vec<Shown> {
    let mut out = Vec::new();
    if let Some(quad) = play.subtitle.face() {
        out.push(Shown {
            name: "subtitle",
            quad,
        });
    }
    if let Some(m) = play.wrist.shown {
        out.push(Shown {
            name: "wrist panel",
            quad: Quad::of(m, WRIST_SIZE),
        });
    }
    out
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

    fn day() -> hd_sim::DayReport {
        hd_sim::DayReport {
            secs: 754.0,
            arrows: 10,
            balloons: 3,
            tidy_x: false,
        }
    }

    #[test]
    fn the_panels_show_all_their_text_a_row_a_line() {
        let tuning = vp_sim::Tuning::default;
        let arrival = Game::chapter(tuning(), Chapter::Arrival);
        let deck7 = Game::chapter(tuning(), Chapter::Deck7);
        for p in [
            Panel::menu(head(), &arrival),
            Panel::menu(head(), &deck7),
            Panel::form(head()),
            Panel::day(head(), &day()),
        ] {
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
    fn the_menu_picks_a_chapter_and_the_days_card_goes_on() {
        let g = Game::chapter(vp_sim::Tuning::default(), Chapter::Arrival);
        let picks = |p: &Panel| p.rows.iter().filter_map(|r| r.pick).collect::<Vec<_>>();
        let menu = picks(&Panel::menu(head(), &g));
        assert!(menu.contains(&Pick::Chapter(Chapter::Arrival)));
        assert!(menu.contains(&Pick::Chapter(Chapter::Deck7)));
        assert_eq!(
            picks(&Panel::day(head(), &day())),
            vec![Pick::NextModule, Pick::StartOver, Pick::Close]
        );
    }

    #[test]
    fn every_line_fits_the_subtitle() {
        for l in LINES {
            // As tall as the line needs, and no taller than the panel may
            // be; with the small print that says how to hide it.
            let height = subtitle_height(l.speaker.name(), l.text);
            assert!(height <= SUBTITLE_SIZE.1 + 1e-4, "{}: {height}", l.id);
            let spec = PanelSpec {
                title: l.speaker.name(),
                body: l.text,
                footer: HIDE_HINT,
                width: SUBTITLE_SIZE.0,
                height,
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

    fn saying(k: usize) -> Option<hd_sim::Saying> {
        Some(hd_sim::Saying {
            line: &LINES[k],
            t: 0.5,
            total: 4.0,
        })
    }

    /// The subtitle's place was pinned at 1.3 m, 32 degrees to the right
    /// and 14 down. It is the playground's now (H28): 1.8 m off, 38
    /// degrees to the side and 24 down, so the numbers here are the new
    /// rule's; what they protect is the same (beside the gaze and under
    /// it, readable by turning, brought round when turned away from).
    #[test]
    fn the_subtitle_sits_beside_the_gaze_and_can_be_turned_to() {
        let dt = 1.0 / 72.0;
        let at = |yaw: f32| Pose::new(Vec3::new(0.0, 1.6, 0.0), facing(yaw));
        let open = Solids::none();
        let mut f = Follow::default();
        f.step(saying(0), at(0.0), &[], &open, dt);
        let p = f.pose.expect("shown").position;
        // To the right of straight ahead (-Z), below the eyes: nothing
        // straight ahead or down by the hands is behind it.
        let off = p.x.atan2(-p.z).to_degrees();
        assert!((off - SUBTITLE_SIDE).abs() < 0.5, "{off}");
        assert!((p.x.hypot(p.z) - SUBTITLE_AHEAD).abs() < 1e-3, "1.8 m off");
        // Its top edge is under eye level: what is aimed at shows over it.
        assert!(p.y + 0.5 * f.height < 1.6 && p.y > 0.6);
        let half_width = (0.5 * SUBTITLE_SIZE.0 / SUBTITLE_AHEAD).atan().to_degrees();
        assert!(off - half_width > 12.0, "clear of the middle of the view");
        // Beyond the hands' working space.
        let q = f.face().expect("shown");
        assert!(!q.between_eyes_and_hands(at(0.0)));
        // Turning to read it leaves it where it is.
        for _ in 0..144 {
            f.step(saying(0), at(SUBTITLE_SIDE.to_radians()), &[], &open, dt);
        }
        assert!((f.pose.unwrap().position - p).length() < 1e-4);
        // Turning well away brings it round.
        for _ in 0..288 {
            f.step(saying(0), at(-1.2), &[], &open, dt);
        }
        let q = f.pose.unwrap().position;
        let off = yaw_gap(q.x.atan2(-q.z), -1.2);
        assert!((off - SUBTITLE_SIDE).abs() < 5.0, "{off}");
        f.step(None, at(0.0), &[], &open, dt);
        assert!(f.pose.is_none());
    }

    #[test]
    fn b_or_y_hides_the_line_being_said_and_the_next_one_shows() {
        let dt = 1.0 / 72.0;
        let h = head();
        let open = Solids::none();
        let mut f = Follow::default();
        f.toggle_hidden();
        f.step(saying(0), h, &[], &open, dt);
        assert!(f.showing(), "nothing to hide before a line");
        f.toggle_hidden();
        f.step(saying(0), h, &[], &open, dt);
        assert!(!f.showing() && f.model().is_none() && f.face().is_none());
        // Pressed again, it comes back.
        f.toggle_hidden();
        assert!(f.showing());
        f.toggle_hidden();
        f.step(saying(0), h, &[], &open, dt);
        assert!(!f.showing());
        // The next line shows again.
        f.step(saying(1), h, &[], &open, dt);
        assert!(f.showing());
    }

    #[test]
    fn the_subtitle_keeps_off_what_the_beat_is_about() {
        let dt = 1.0 / 72.0;
        let h = head();
        let open = Solids::none();
        // Something to look at exactly where the panel would sit.
        let there = Follow::place(h.position, 0.0, false, 0.0, SUBTITLE_AHEAD).position;
        let mut f = Follow::default();
        f.step(saying(0), h, &[there], &open, dt);
        let q = f.face().expect("shown");
        let dir = (there - h.position).normalize();
        assert!(q.angle_off(h.position, dir) >= SUBTITLE_CLEAR, "moved off");
    }

    #[test]
    fn the_subtitle_comes_in_front_of_a_wall_and_looks_the_same_size() {
        let dt = 1.0 / 72.0;
        let solids = Solids::of_level();
        // In the shuttle's cabin, 2.4 m wide: 1.8 m to the side is
        // outside the hull.
        let (at, yaw) = hd_sim::Beat::Descent.spot();
        let h = Pose::new(at + Vec3::Y * 1.6, facing(yaw));
        let mut f = Follow::default();
        f.step(saying(0), h, &[], &solids, dt);
        assert!(f.distance < SUBTITLE_AHEAD, "nearer: {}", f.distance);
        assert!(f.distance >= SUBTITLE_NEAREST);
        let q = f.face().expect("shown");
        assert!(Follow::in_the_open(&q, h.position, &solids));
        // Drawn smaller by as much as it is nearer.
        let wide = (q.point(1.0, 0.0) - q.point(-1.0, 0.0)).length();
        assert!((wide - SUBTITLE_SIZE.0 * f.distance / SUBTITLE_AHEAD).abs() < 1e-3);
    }

    #[test]
    fn the_clock_counts_in_minutes() {
        assert_eq!(clock(240.0), "4:00");
        assert_eq!(clock(59.2), "1:00");
        assert_eq!(clock(8.5), "0:09");
        assert_eq!(clock(-3.0), "0:00");
    }
}
