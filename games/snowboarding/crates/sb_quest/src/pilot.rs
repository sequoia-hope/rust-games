//! A scripted player: a head and two controllers that ride a run, so the
//! headset's game can be played where there is no headset. It asks one of
//! the simulation's CPU brains what to do, and does it as a person would
//! have to: by leaning, crouching and squeezing (`Style::Body`), with a
//! head that takes time to get anywhere, or on the sticks (`Style::Sticks`).
//!
//! What it proves is that the body's controls reach every input the game
//! needs, in time to ride a course; not that they feel good.

use glam::{Quat, Vec2, Vec3};
use pk_xr::touch::{Hand, LEFT, RIGHT, Touch, button};
use pk_xr::view::Pose;
use sb_sim::ai::Brain;
use sb_sim::race::State;
use sb_sim::rider::{Input, Phase};

use crate::play::{Body, Play, ROWS, Screen};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// Sitting still, thumbs on the sticks.
    Sticks,
    /// Standing: leaning to carve and tuck, crouching to jump. The sticks
    /// only in the air, as the game asks.
    Body,
    /// Standing still with the hands down: what the ride does to a player
    /// who does nothing.
    Idle,
}

impl Style {
    pub fn parse(s: &str) -> Option<Style> {
        match s {
            "sticks" => Some(Style::Sticks),
            "body" => Some(Style::Body),
            "idle" => Some(Style::Idle),
            _ => None,
        }
    }
}

/// How fast a head gets about: across, and down into a crouch or up out of
/// one (m/s).
const HEAD_SPEED: f32 = 1.1;
const CROUCH_SPEED: f32 = 1.6;

pub struct Pilot {
    pub style: Style,
    brain: Brain,
    /// Where the player stands in the room, and the way they face.
    pub home: Pose,
    /// The head from there: right, up, ahead.
    lean: Vec3,
    pressing: bool,
    /// What the brain last asked for.
    pub want: Input,
}

impl Pilot {
    pub fn new(style: Style, skill: f32, seed: u32) -> Pilot {
        Pilot {
            style,
            brain: Brain::new(skill, seed),
            home: Pose::new(Vec3::new(0.0, 1.7, 0.0), Quat::IDENTITY),
            lean: Vec3::ZERO,
            pressing: false,
            want: Input::default(),
        }
    }

    /// The player's body for the next frame of `play`, `dt` seconds on.
    pub fn body(&mut self, play: &Play, dt: f32) -> Body {
        let mut touch = Touch::default();
        let t = &play.tuning;
        let hand = |side: f32, lean: Vec3| {
            Some(Pose::new(
                self.home.apply(lean + Vec3::new(0.25 * side, -0.75, -0.15)),
                self.home.orientation,
            ))
        };
        match play.screen {
            Screen::Menu => {
                // Down to Start, then A (pressed on one frame, let go the next).
                self.pressing = !self.pressing;
                if play.row + 1 < ROWS.len() {
                    touch.hands[LEFT].stick.y = if self.pressing { -1.0 } else { 0.0 };
                } else if self.pressing {
                    touch.buttons = button::A;
                }
                self.lean = Vec3::ZERO;
            }
            Screen::Results => self.lean = Vec3::ZERO,
            Screen::Riding => {
                let me = &play.session.player().rider;
                let want = if self.style == Style::Idle {
                    Input::default()
                } else {
                    self.brain.think(me, &play.session.course, dt)
                };
                self.want = want;
                let mut target = Vec3::ZERO;
                let unzone = |v: f32, full: f32, zone: f32| {
                    if v == 0.0 {
                        0.0
                    } else {
                        v.signum() * (zone + v.abs() * (full - zone))
                    }
                };
                match self.style {
                    Style::Idle => {}
                    Style::Sticks => {
                        touch.hands[LEFT].stick = Vec2::new(want.steer, want.pitch);
                        if want.jump {
                            touch.buttons |= button::A;
                        }
                    }
                    Style::Body => {
                        if me.airborne() {
                            touch.hands[LEFT].stick = Vec2::new(want.steer, want.pitch);
                        } else {
                            target.x = unzone(want.steer, t.lean_full, t.lean_dead);
                            if want.pitch >= 0.0 {
                                target.z = -unzone(want.pitch, t.pitch_full, t.pitch_dead);
                            } else {
                                touch.hands[RIGHT].trigger = -want.pitch;
                            }
                        }
                        if want.jump {
                            target.y = -(t.crouch_down + 0.06);
                        }
                    }
                }
                if want.grab {
                    touch.hands[RIGHT].squeeze = 1.0;
                }
                let step = |from: f32, to: f32, speed: f32| {
                    from + (to - from).clamp(-speed * dt, speed * dt)
                };
                self.lean = Vec3::new(
                    step(self.lean.x, target.x, HEAD_SPEED),
                    step(self.lean.y, target.y, CROUCH_SPEED),
                    step(self.lean.z, target.z, HEAD_SPEED),
                );
            }
        }
        for (i, side) in [(LEFT, -1.0), (RIGHT, 1.0)] {
            touch.hands[i] = Hand {
                pose: hand(side, self.lean),
                ..touch.hands[i]
            };
        }
        Body {
            head: Pose::new(self.home.apply(self.lean), self.home.orientation),
            touch,
        }
    }
}

/// How a scripted run went, and how the view behaved through it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub finished: bool,
    pub time: f32,
    pub score: u32,
    pub crashes: u32,
    pub tricks: usize,
    pub top_speed: f32,
    /// The fastest the view turned (rad/s), and how much of the run it
    /// spent turning faster than a slow look round (0.5 rad/s).
    pub peak_turn: f32,
    pub turning_share: f32,
    /// The hardest the floor was pushed up or down under the player
    /// (m/s², frame to frame) while riding the snow (half a second or
    /// more since the last landing), and how much of that riding was over
    /// 1 g; and the hardest in all, which is the biggest landing's.
    pub peak_heave_riding: f32,
    pub heave_share: f32,
    pub peak_heave: f32,
    /// The darkest the edge of the view went.
    pub peak_vignette: f32,
    pub frames: u32,
}

/// Rides one whole run of what `play` has set up, from the menu to the
/// results (or `limit` seconds), at `hz` frames a second.
pub fn ride(play: &mut Play, pilot: &mut Pilot, hz: f32, limit: f32) -> Report {
    let dt = 1.0 / hz;
    let mut rep = Report::default();
    let (mut y, mut vy) = (None::<f32>, None::<f32>);
    let mut turning = 0u32;
    let mut heaving = 0u32;
    let mut settled = 0u32;
    let mut grounded = 0.0f32;
    let mut ridden = 0u32;
    while rep.frames < (limit * hz) as u32 {
        let body = pilot.body(play, dt);
        play.update(dt, &body);
        rep.frames += 1;
        if play.screen == Screen::Results {
            break;
        }
        if play.screen != Screen::Riding {
            continue;
        }
        ridden += 1;
        let me = &play.session.player().rider;
        grounded = if me.phase == Phase::Ground && play.session.state == State::Running {
            grounded + dt
        } else {
            0.0
        };
        rep.top_speed = rep.top_speed.max(me.speed());
        rep.peak_turn = rep.peak_turn.max(play.turning().abs());
        turning += u32::from(play.turning().abs() > 0.5);
        rep.peak_vignette = rep.peak_vignette.max(play.vignette);
        // The floor's heave: the second difference of the room's height.
        let now = play.rig().position.y;
        if let Some(before) = y {
            let v = (now - before) / dt;
            if let Some(vb) = vy {
                let a = ((v - vb) / dt).abs();
                // A tumble puts the rider back on the course: not a heave.
                if a < 1000.0 {
                    rep.peak_heave = rep.peak_heave.max(a);
                    if grounded > 0.5 {
                        rep.peak_heave_riding = rep.peak_heave_riding.max(a);
                        heaving += u32::from(a > 9.81);
                        settled += 1;
                    }
                }
            }
            vy = Some(v);
        }
        y = Some(now);
    }
    let e = play.session.player();
    rep.finished = e.finish.is_some();
    rep.time = e.finish.unwrap_or(play.session.time);
    rep.score = e.score;
    rep.crashes = e.crashes;
    rep.tricks = e.tricks.len();
    rep.turning_share = turning as f32 / ridden.max(1) as f32;
    rep.heave_share = heaving as f32 / settled.max(1) as f32;
    rep
}
