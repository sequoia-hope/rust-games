//! What there is to read in the headset: the menu at the gate, the dash
//! under the view while riding, the countdown and the callouts over the
//! slope ahead, and the results. Panels are placed round the player's seat
//! (where they stood, facing as they faced), never on their face, and are
//! plain data: `quads` turns them into triangles of the font's sheet.

use glam::{Quat, Vec2, Vec3};
use pk_xr::view::Pose;
use sb_sim::race::{CHARACTERS, Mode, State};

use crate::play::{CALLOUT_SECS, Play, ROWS, Screen, clock};
use crate::text::{Atlas, CAP};

/// An sRGB colour and how solid it is.
pub type Rgba = [f32; 4];

pub const WHITE: Rgba = [1.0, 1.0, 1.0, 1.0];
pub const DIM: Rgba = [0.72, 0.8, 0.9, 1.0];
pub const GOLD: Rgba = [1.0, 0.82, 0.2, 1.0];
/// Nearly solid: the picture is blended as light, where a tenth of bright
/// snow let through is still a third grey to the eye.
pub const PLATE: Rgba = [0.02, 0.05, 0.11, 0.98];
pub const PICKED: Rgba = [0.12, 0.38, 0.9, 1.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Centre,
    Right,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    /// A flat rectangle, about `centre`.
    Plate {
        centre: Vec2,
        size: Vec2,
        color: Rgba,
    },
    /// A line of words: `at` is on its baseline, `size` a capital's height.
    Text {
        at: Vec2,
        size: f32,
        color: Rgba,
        align: Align,
        text: String,
    },
}

/// A panel: where it is in the seat (x right, y up from the floor, -z
/// ahead) and what is on it (x right, y up, metres, about its middle).
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub name: &'static str,
    pub pose: Pose,
    /// Its extent, for where it sits in the view.
    pub size: Vec2,
    pub items: Vec<Item>,
}

/// Where a seated or standing player's eyes are taken to be, for facing
/// panels at them.
pub const EYES: Vec3 = Vec3::new(0.0, 1.6, 0.0);

/// A panel at `at` in the seat, turned to face the eyes.
fn facing(at: Vec3) -> Pose {
    let to = (EYES - at).normalize_or(Vec3::Z);
    let yaw = to.x.atan2(to.z);
    let pitch = -to.y.asin();
    Pose::new(
        at,
        Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch),
    )
}

fn text(at: (f32, f32), size: f32, color: Rgba, align: Align, text: impl Into<String>) -> Item {
    Item::Text {
        at: Vec2::new(at.0, at.1),
        size,
        color,
        align,
        text: text.into(),
    }
}

fn plate(centre: (f32, f32), size: (f32, f32), color: Rgba) -> Item {
    Item::Plate {
        centre: Vec2::new(centre.0, centre.1),
        size: Vec2::new(size.0, size.1),
        color,
    }
}

fn fade(mut c: Rgba, k: f32) -> Rgba {
    c[3] *= k.clamp(0.0, 1.0);
    c
}

fn ordinal(place: usize) -> &'static str {
    match place {
        1 => "1st",
        2 => "2nd",
        3 => "3rd",
        _ => "4th",
    }
}

/// Every panel up this frame.
pub fn panels(play: &Play) -> Vec<Panel> {
    match play.screen {
        Screen::Menu => vec![menu(play), how_to()],
        Screen::Riding => riding(play),
        Screen::Results => vec![results(play)],
    }
}

fn menu(play: &Play) -> Panel {
    let s = &play.setup;
    let pipe = play.session.course.pipe.is_some();
    let values = [
        s.course.name().to_string(),
        if pipe {
            Mode::TrickAttack.name().to_string()
        } else {
            s.mode.name().to_string()
        },
        format!(
            "{}  ({})",
            CHARACTERS[s.character].name, CHARACTERS[s.character].style
        ),
        s.view.name().to_string(),
    ];
    let mut items = vec![
        plate((0.0, 0.0), (1.8, 1.24), PLATE),
        text((0.0, 0.44), 0.11, WHITE, Align::Centre, "SNOWBOARDING"),
    ];
    for (i, value) in values.iter().enumerate() {
        let y = 0.27 - 0.125 * i as f32;
        let picked = play.row == i;
        if picked {
            items.push(plate((0.0, y + 0.025), (1.66, 0.11), PICKED));
        }
        items.push(text((-0.78, y), 0.05, DIM, Align::Left, ROWS[i]));
        let shown = if picked {
            format!("<  {value}  >")
        } else {
            value.clone()
        };
        items.push(text((0.2, y), 0.06, WHITE, Align::Centre, shown));
    }
    let y = -0.27;
    let picked = play.row == ROWS.len() - 1;
    items.push(plate(
        (0.0, y + 0.035),
        (0.7, 0.15),
        if picked { PICKED } else { PLATE },
    ));
    items.push(text(
        (0.0, y),
        0.08,
        if picked { GOLD } else { WHITE },
        Align::Centre,
        "START",
    ));
    let blurb = match play.row {
        1 if pipe => "The pipe is ridden for tricks.".to_string(),
        1 => s.mode.blurb().to_string(),
        _ => format!(
            "{}  {}",
            s.course.blurb(),
            "*".repeat(usize::from(s.course.difficulty()))
        ),
    };
    items.push(text((0.0, -0.43), 0.038, DIM, Align::Centre, blurb));
    items.push(text(
        (0.0, -0.53),
        0.034,
        DIM,
        Align::Centre,
        "Stick: choose      A or trigger: go",
    ));
    Panel {
        name: "menu",
        pose: facing(Vec3::new(0.0, 1.45, -2.4)),
        size: Vec2::new(1.8, 1.24),
        items,
    }
}

/// How to ride, beside the menu.
fn how_to() -> Panel {
    let lines = [
        ("Lean", "to carve"),
        ("Crouch, then spring up", "to jump"),
        ("Squeeze a grip", "to grab the board"),
        ("Pull a trigger", "to brake"),
        ("Sticks", "spin and flip in the air"),
        ("Sitting down?", "the sticks and A do it all"),
        ("Sideways on?", "face downhill, then Start"),
        ("B", "on the board or chase view"),
        ("Stick click", "stand here, face this way"),
    ];
    let mut items = vec![
        plate((0.0, 0.0), (1.56, 1.12), PLATE),
        text((0.0, 0.43), 0.06, GOLD, Align::Centre, "HOW TO RIDE"),
    ];
    for (i, (what, does)) in lines.iter().enumerate() {
        let y = 0.3 - 0.092 * i as f32;
        items.push(text((-0.1, y), 0.038, WHITE, Align::Right, *what));
        items.push(text((-0.05, y), 0.038, DIM, Align::Left, *does));
    }
    Panel {
        name: "how",
        pose: facing(Vec3::new(1.9, 1.4, -1.9)),
        size: Vec2::new(1.56, 1.12),
        items,
    }
}

fn riding(play: &Play) -> Vec<Panel> {
    let ses = &play.session;
    let me = ses.player();
    let mut out = Vec::new();

    // The dash: low, under the line down the slope.
    let kmh = me.rider.speed() * 3.6;
    let time = clock((ses.time * 10.0).floor() / 10.0);
    let right = match ses.mode {
        Mode::Race => ordinal(ses.place(0)).to_string(),
        Mode::TrickAttack => format!("{}", me.score),
        Mode::TimeAttack => format!("{:.0}%", ses.progress(0) * 100.0),
    };
    let label = match ses.mode {
        Mode::Race => "PLACE",
        Mode::TrickAttack => "SCORE",
        Mode::TimeAttack => "DOWN",
    };
    out.push(Panel {
        name: "dash",
        pose: facing(Vec3::new(0.0, 0.62, -1.75)),
        size: Vec2::new(1.1, 0.2),
        items: vec![
            plate((0.0, 0.0), (1.1, 0.2), PLATE),
            text((-0.5, 0.04), 0.03, DIM, Align::Left, "TIME"),
            text(
                (-0.5, -0.06),
                0.07,
                WHITE,
                Align::Left,
                &time[..time.len() - 1],
            ),
            text((0.0, 0.04), 0.03, DIM, Align::Centre, "KM/H"),
            text((0.0, -0.06), 0.08, GOLD, Align::Centre, format!("{kmh:.0}")),
            text((0.5, 0.04), 0.03, DIM, Align::Right, label),
            text((0.5, -0.06), 0.07, WHITE, Align::Right, right),
        ],
    });

    // The countdown, over the gate.
    let count = match ses.state {
        State::Countdown(t) => Some((format!("{}", t.ceil().max(1.0) as u32), 1.0)),
        _ => play
            .since_go
            .filter(|t| *t < 1.0)
            .map(|t| ("GO!".to_string(), 1.0 - (t - 0.6).max(0.0) / 0.4)),
    };
    if let Some((word, solid)) = count {
        out.push(Panel {
            name: "count",
            pose: facing(Vec3::new(0.0, 2.3, -5.0)),
            size: Vec2::new(1.5, 0.9),
            items: vec![text(
                (0.0, -0.25),
                0.5,
                fade(GOLD, solid),
                Align::Centre,
                word,
            )],
        });
        if play.runs <= 1 {
            out.push(Panel {
                name: "hint",
                pose: facing(Vec3::new(0.0, 1.2, -2.6)),
                size: Vec2::new(1.9, 0.26),
                items: vec![
                    plate((0.0, 0.0), (1.9, 0.26), PLATE),
                    text(
                        (0.0, 0.03),
                        0.05,
                        WHITE,
                        Align::Centre,
                        "Lean to carve.  Crouch, then spring up, to jump.",
                    ),
                    text(
                        (0.0, -0.08),
                        0.04,
                        DIM,
                        Align::Centre,
                        "Grip grabs, trigger brakes, sticks spin in the air.",
                    ),
                ],
            });
        }
    }

    // A trick, a split or a wipeout: up over the slope ahead.
    if let Some((title, sub, age)) = &play.callout {
        let solid = (age / 0.12).min(1.0) * ((CALLOUT_SECS - age) / 0.5).min(1.0);
        // A long trick's name is written smaller, to stay as wide.
        let size = 0.2 * (16.0 / title.len().max(1) as f32).min(1.0);
        let mut items = vec![text(
            (0.0, 0.14),
            size,
            fade(WHITE, solid),
            Align::Centre,
            title.clone(),
        )];
        if !sub.is_empty() {
            items.push(text(
                (0.0, -0.24),
                0.18,
                fade(GOLD, solid),
                Align::Centre,
                sub.clone(),
            ));
        }
        out.push(Panel {
            name: "callout",
            pose: facing(Vec3::new(0.0, 3.6, -6.0)),
            size: Vec2::new(3.6, 0.9),
            items,
        });
    }
    out
}

fn results(play: &Play) -> Panel {
    let ses = &play.session;
    let me = ses.player();
    let mut items = vec![plate((0.0, 0.0), (1.7, 1.2), PLATE)];
    let title = match (ses.mode, ses.place(0)) {
        (Mode::Race, 1) => "YOU WIN",
        (Mode::Race, _) => "BEATEN TO IT",
        _ => "FINISH",
    };
    items.push(text((0.0, 0.4), 0.11, GOLD, Align::Centre, title));
    let mut rows: Vec<(String, String)> = vec![(
        "Time".into(),
        me.finish.map_or("did not finish".into(), clock),
    )];
    if let (Mode::Race, Some(rival)) = (ses.mode, ses.entrants.get(1)) {
        rows.push((
            rival.name().into(),
            rival.finish.map_or("still riding".into(), clock),
        ));
    }
    rows.push(("Score".into(), format!("{}", me.score)));
    if let Some(best) = &me.best {
        rows.push((
            "Best trick".into(),
            format!("{}  +{}", best.name, best.points),
        ));
    }
    rows.push(("Wipeouts".into(), format!("{}", me.crashes)));
    for (i, (what, value)) in rows.iter().enumerate() {
        let y = 0.22 - 0.12 * i as f32;
        items.push(text((-0.04, y), 0.05, DIM, Align::Right, what.clone()));
        items.push(text((0.04, y), 0.055, WHITE, Align::Left, value.clone()));
    }
    items.push(text(
        (0.0, -0.5),
        0.04,
        DIM,
        Align::Centre,
        "A or trigger: ride again      B: menu",
    ));
    Panel {
        name: "results",
        pose: facing(Vec3::new(0.0, 1.45, -2.4)),
        size: Vec2::new(1.7, 1.2),
        items,
    }
}

/// One vertex of the words: 24 bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct HudVertex {
    pub pos: [f32; 3],
    pub uv: [f32; 2],
    pub color: [u8; 4],
}

impl HudVertex {
    pub const SIZE: usize = 24;
}

/// The panels as triangles in the world: `seat` is the seat there.
pub fn quads(atlas: &Atlas, panels: &[Panel], seat: Pose) -> Vec<HudVertex> {
    let mut out = Vec::new();
    for p in panels {
        let at = seat.then(p.pose);
        let mut quad = |rect: [f32; 4], uv: [f32; 4], color: Rgba| {
            let c = color.map(|x| (x.clamp(0.0, 1.0) * 255.0).round() as u8);
            let v = |x: f32, y: f32, u: f32, w: f32| HudVertex {
                pos: at.apply(Vec3::new(x, y, 0.0)).to_array(),
                uv: [u, w],
                color: c,
            };
            let [l, b, r, t] = rect;
            let (lb, rb) = (v(l, b, uv[0], uv[3]), v(r, b, uv[2], uv[3]));
            let (rt, lt) = (v(r, t, uv[2], uv[1]), v(l, t, uv[0], uv[1]));
            out.extend([lb, rb, rt, lb, rt, lt]);
        };
        for item in &p.items {
            match item {
                Item::Plate {
                    centre,
                    size,
                    color,
                } => {
                    let s = atlas.solid();
                    let h = *size * 0.5;
                    quad(
                        [
                            centre.x - h.x,
                            centre.y - h.y,
                            centre.x + h.x,
                            centre.y + h.y,
                        ],
                        [s[0], s[1], s[0], s[1]],
                        *color,
                    );
                }
                Item::Text {
                    at,
                    size,
                    color,
                    align,
                    text,
                } => {
                    let em = size / CAP;
                    let x0 = at.x
                        - match align {
                            Align::Left => 0.0,
                            Align::Centre => 0.5,
                            Align::Right => 1.0,
                        } * atlas.width(text)
                            * em;
                    for q in atlas.line(text) {
                        quad(
                            [
                                x0 + q.rect[0] * em,
                                at.y + q.rect[1] * em,
                                x0 + q.rect[2] * em,
                                at.y + q.rect[3] * em,
                            ],
                            q.uv,
                            *color,
                        );
                    }
                }
            }
        }
    }
    out
}

/// The vertices' bytes, as the GPU takes them.
pub fn bytes(v: &[HudVertex]) -> Vec<u8> {
    let mut out = Vec::with_capacity(v.len() * HudVertex::SIZE);
    for v in v {
        for x in v.pos.iter().chain(&v.uv) {
            out.extend_from_slice(&x.to_le_bytes());
        }
        out.extend_from_slice(&v.color);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::{Body, Setup};
    use crate::tuning::Tuning;
    use pk_xr::touch::Touch;

    fn body() -> Body {
        Body {
            head: Pose::new(Vec3::new(0.0, 1.7, 0.0), Quat::IDENTITY),
            touch: Touch::default(),
        }
    }

    /// The panel's corners as the eyes see them: degrees right and up.
    fn corners(p: &Panel) -> Vec<(f32, f32)> {
        let h = p.size * 0.5;
        [(-h.x, -h.y), (h.x, -h.y), (h.x, h.y), (-h.x, h.y)]
            .into_iter()
            .map(|(x, y)| {
                let d = p.pose.apply(Vec3::new(x, y, 0.0)) - EYES;
                (
                    d.x.atan2(-d.z).to_degrees(),
                    d.y.atan2(Vec2::new(d.x, d.z).length()).to_degrees(),
                )
            })
            .collect()
    }

    #[test]
    fn panels_face_the_player_and_are_big_enough_to_read() {
        let mut play = Play::new(Tuning::default(), Setup::default());
        let b = body();
        play.update(1.0 / 72.0, &b);
        let mut all = panels(&play);
        play.start(b.head);
        play.update(1.0 / 72.0, &b);
        all.extend(panels(&play));
        assert!(all.iter().any(|p| p.name == "dash") && all.iter().any(|p| p.name == "count"));
        for p in &all {
            let normal = p.pose.orientation * Vec3::Z;
            let to_eyes = (EYES - p.pose.position).normalize();
            assert!(normal.dot(to_eyes) > 0.999, "{} faces the eyes", p.name);
            let far = (EYES - p.pose.position).length();
            for item in &p.items {
                if let Item::Text { size, text, .. } = item {
                    // A capital no smaller than 1.2 cm a metre away: about
                    // nine of a Quest 1's pixels tall.
                    assert!(
                        size / far > 0.012,
                        "{}: {text:?} is too small to read",
                        p.name
                    );
                }
            }
        }
    }

    #[test]
    fn nothing_stands_in_the_way_of_the_slope_while_riding() {
        let mut play = Play::new(Tuning::default(), Setup::default());
        let b = body();
        play.start(b.head);
        // Past the countdown and its hint.
        for _ in 0..(72 * 6) {
            play.update(1.0 / 72.0, &b);
        }
        let up = panels(&play);
        assert_eq!(up.iter().map(|p| p.name).collect::<Vec<_>>(), ["dash"]);
        for (_, el) in corners(&up[0]) {
            assert!(
                el < -20.0,
                "the dash is under the line down the slope: {el}°"
            );
        }
        // A callout is over it.
        play.callout = Some(("Backflip 360 Indy".into(), "+1200".into(), 0.5));
        let up = panels(&play);
        let call = up.iter().find(|p| p.name == "callout").expect("a callout");
        for (_, el) in corners(call) {
            assert!(
                el > 12.0,
                "the callout is over the line down the slope: {el}°"
            );
        }
    }

    #[test]
    fn every_word_is_on_its_own_panel() {
        // Each screen's panels, with the longest things they are asked to
        // say: no line runs off the plate it is written on.
        let atlas = Atlas::new();
        let b = body();
        let mut all = Vec::new();
        for course in sb_sim::course::CourseId::ALL {
            for mode in Mode::ALL {
                let setup = Setup {
                    course,
                    mode,
                    character: 1,
                    ..Setup::default()
                };
                let mut play = Play::new(Tuning::default(), setup);
                for row in 0..ROWS.len() {
                    play.row = row;
                    all.extend(panels(&play));
                }
                play.start(b.head);
                play.update(1.0 / 72.0, &b);
                play.callout = Some((
                    "Switch Backside Rodeo 1080 Stalefish".into(),
                    "+12340".into(),
                    0.5,
                ));
                all.extend(panels(&play));
                play.screen = Screen::Results;
                all.extend(panels(&play));
            }
        }
        for p in &all {
            let half = p.size * 0.5;
            for item in &p.items {
                let (l, r, y) = match item {
                    Item::Plate { centre, size, .. } => {
                        (centre.x - size.x * 0.5, centre.x + size.x * 0.5, centre.y)
                    }
                    Item::Text {
                        at,
                        size,
                        align,
                        text,
                        ..
                    } => {
                        let w = atlas.width(text) * size / CAP;
                        let l = at.x
                            - w * match align {
                                Align::Left => 0.0,
                                Align::Centre => 0.5,
                                Align::Right => 1.0,
                            };
                        assert!(
                            at.y - 0.3 * size > -half.y && at.y + size < half.y,
                            "{}: {text:?} is off the top or bottom",
                            p.name
                        );
                        (l, l + w, at.y)
                    }
                };
                let _ = y;
                assert!(
                    l >= -half.x - 1e-3 && r <= half.x + 1e-3,
                    "{}: {item:?} runs from {l} to {r} on a panel {} wide",
                    p.name,
                    p.size.x
                );
            }
        }
    }

    #[test]
    fn words_become_triangles_on_their_panel() {
        let atlas = Atlas::new();
        let play = Play::new(Tuning::default(), Setup::default());
        let ps = panels(&play);
        let seat = Pose::new(Vec3::new(100.0, 50.0, -20.0), Quat::from_rotation_y(0.4));
        let v = quads(&atlas, &ps, seat);
        assert!(v.len() > 600 && v.len().is_multiple_of(6));
        assert_eq!(bytes(&v).len(), v.len() * HudVertex::SIZE);
        // Every vertex of the menu is on the menu's plane, within its plate.
        let menu = &ps[0];
        let at = seat.then(menu.pose);
        let n = at.orientation * Vec3::Z;
        let menu_quads: usize = menu
            .items
            .iter()
            .map(|i| match i {
                Item::Plate { .. } => 1,
                Item::Text { text, .. } => atlas.line(text).len(),
            })
            .sum();
        for x in &v[..menu_quads * 6] {
            let d = Vec3::from(x.pos) - at.position;
            assert!(d.dot(n).abs() < 1e-3);
            let local = at.orientation.inverse() * d;
            assert!(
                local.x.abs() < 0.95 && local.y.abs() < 0.66,
                "{local} is off the menu"
            );
        }
    }
}
