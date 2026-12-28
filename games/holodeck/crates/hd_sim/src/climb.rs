//! Deck 6: climbing, falling, and the line gun.
//!
//! **Climbing.** A hand that closes within reach of a grip (`level::grips`:
//! the holds, and the lip of each step) holds it, and from then on the
//! body goes wherever that hand is not: pull the hand down and the body
//! rises, as on a real wall. The game moves the player to keep the hand
//! where it closed ([`GameEvent::Moved`], the way it moves them into Deck
//! 7's program). With both hands on, the one that closed last leads.
//!
//! **Falling.** With neither hand on, off the ground, the body falls at
//! g to whatever floor is under it, to a top speed. A deck's floor is
//! kind: nothing is hurt, the fall is only felt and counted. Letting go
//! with the head over a ledge and the feet less than [`MANTLE`] below it
//! stands the player on the ledge instead: that is how a top is got
//! over. Stepping off an edge on one's own feet falls too.
//!
//! **The line gun** is the playground's harpoon. Its hook holds only in
//! the yard's orange plates (`level::yard_anchors`); when it holds, the
//! line pulls the player up to that plate's step and lets go.
//!
//! The lesson is [`Stage`]: up the holds to the band, let go, up and over
//! the top, the gun and its two plates, the summit.

use glam::Vec3;
use vp_sim::{Event, Input, Pose};

use crate::{Beat, Game, GameEvent, level};

/// How hard a hand closes to take a grip, and how far it opens to leave.
pub const GRIP_ON: f32 = 0.6;
pub const GRIP_OFF: f32 = 0.35;
/// Falling: g, and the fastest a fall gets, m/s.
pub const GRAVITY: f32 = 9.81;
pub const TERMINAL: f32 = 9.0;
/// How far below a ledge the feet may be for letting go, head over it, to
/// be a step up onto it, m.
pub const MANTLE: f32 = 1.7;
/// How fast the line pulls, on average along the way, m/s.
pub const PULL_SPEED: f32 = 5.0;
/// The farthest the body is moved to follow a hand in one frame, m.
const FOLLOW_MOST: f32 = 0.35;
/// A hand on a ledge's edge, pulled down until the feet are this far
/// under the ledge or less (the hand at the waist), takes the climber
/// over the top, m.
pub const PULL_OVER: f32 = 1.15;
/// How long the summit's card waits for a hand on the pennant before
/// it comes anyway, s.
pub const CARD_AFTER: f32 = 45.0;
/// How near the pennant's pole a palm is to be on it, m.
const POLE_REACH: f32 = 0.16;
/// A drop this far or more is a fall worth a word, m.
pub const A_FALL: f32 = 1.0;

/// Where the lesson is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    /// Up the holds as far as the band.
    #[default]
    Wall,
    /// Told to let go, and not yet fallen.
    LetGo,
    /// All the way up and over the top of the first step.
    Top,
    /// On the first step: the line gun, and the plate on the second.
    Gun,
    /// On the second step: the plate on the third.
    Tower,
    /// On the summit.
    Done,
}

/// Something that happened on the wall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ClimbEvent {
    /// Hand `hand` closed on a grip.
    Gripped {
        hand: usize,
    },
    /// Both hands are off, in the air.
    LetGo,
    /// Landed after falling `fell` m, at `at`.
    Fell {
        fell: f32,
        at: Vec3,
    },
    /// Stood up onto a ledge at `at`.
    ToppedOut {
        at: Vec3,
    },
    /// The line began to pull, to plate `anchor`'s step.
    PullBegan {
        anchor: usize,
    },
    /// And set the player down there.
    PullEnded {
        anchor: usize,
    },
    /// Hand `hand` is on the summit's pennant.
    Flagged {
        hand: usize,
    },
    Stage(Stage),
}

/// How the climb went, for its card.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    /// Metres gained hand over hand.
    pub climbed: f32,
    pub falls: u32,
    /// The longest of them, m.
    pub longest: f32,
    /// Plates hooked.
    pub hooks: u32,
    pub secs: f32,
}

/// The line's pull: the feet's way, and how far along it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pull {
    anchor: usize,
    path: [Vec3; 3],
    at: Vec3,
    t: f32,
    total: f32,
}

impl Pull {
    fn point(&self, s: f32) -> Vec3 {
        let (a, b) = (
            (self.path[1] - self.path[0]).length(),
            (self.path[2] - self.path[1]).length(),
        );
        let d = s.clamp(0.0, 1.0) * (a + b);
        if d < a {
            self.path[0].lerp(self.path[1], d / a.max(1e-6))
        } else {
            self.path[1].lerp(self.path[2], (d - a) / b.max(1e-6))
        }
    }
}

/// The state of Deck 6.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Climb {
    pub stage: Stage,
    /// Where each hand's controller was when it closed on a grip.
    grip: [Option<Vec3>; 2],
    /// How hard each hand was closed last frame.
    was: [f32; 2],
    /// The hand that closed last.
    lead: usize,
    /// How high the feet are, while they are off the ground (a hand on,
    /// falling, on the line). `None`: standing.
    feet: Option<f32>,
    /// Whether a hand has been on a grip since the feet left the ground:
    /// only then is a ledge stood up onto.
    climbing: bool,
    /// The fall's speed (down is negative) and where it began.
    vy: f32,
    from: f32,
    pull: Option<Pull>,
    /// How far the head is over the feet, as last seen standing.
    tall: Option<f32>,
    pub tally: Tally,
    pub events: Vec<ClimbEvent>,
    done_at: Option<f32>,
    /// Whether a hand has been put on the summit's pennant.
    flagged: bool,
}

impl Climb {
    /// Whether the player is off the ground: a hand on a grip, falling,
    /// or on the line.
    pub fn off_the_ground(&self) -> bool {
        self.feet.is_some() || self.pull.is_some()
    }

    /// Whether hand `h` holds a grip.
    pub fn holds(&self, h: usize) -> bool {
        self.grip[h].is_some()
    }

    /// Whether the body is falling.
    pub fn falling(&self) -> bool {
        self.feet.is_some() && self.pull.is_none() && self.grip == [None, None]
    }

    /// Whether the line is pulling.
    pub fn pulled(&self) -> bool {
        self.pull.is_some()
    }

    /// How high the feet are, off the ground.
    pub fn feet(&self) -> Option<f32> {
        self.feet
    }

    /// How far the head is over the feet.
    fn tall(&self) -> f32 {
        self.tall.unwrap_or(1.6)
    }

    pub fn done(&self) -> bool {
        self.stage == Stage::Done
    }
}

/// How far `p` is from the box about `c` of half size `h`.
fn off_box(p: Vec3, c: Vec3, h: Vec3) -> f32 {
    ((p - c).abs() - h).max(Vec3::ZERO).length()
}

/// Whether a hand at `palm` can close on a grip.
pub fn in_reach(palm: Vec3) -> bool {
    level::grips()
        .into_iter()
        .any(|(c, h)| off_box(palm, c, h) < level::HOLD_REACH)
}

impl Stage {
    /// What is said again after a while with nothing happening.
    pub const fn hint(self) -> Option<&'static str> {
        match self {
            Stage::Wall => Some("hint.climb.wall"),
            Stage::LetGo => Some("hint.climb.letgo"),
            Stage::Top => Some("hint.climb.top"),
            Stage::Gun | Stage::Tower => Some("hint.climb.gun"),
            Stage::Done => None,
        }
    }

    /// What to do now, in a few words: the watch's line.
    pub const fn objective(self) -> &'static str {
        match self {
            Stage::Wall => "Climb the yellow holds.",
            Stage::LetGo => "Let go.",
            Stage::Top => "Climb up and over the top.",
            Stage::Gun => "Take the line gun. Hook the orange plate.",
            Stage::Tower => "Hook the plate on the last rock.",
            Stage::Done => "That is the Yard.",
        }
    }

    /// Where the guide stands for it.
    pub fn guide_spot(self) -> Vec3 {
        let on = |k: usize, x: f32| {
            let (face, _, top) = level::STEPS[k];
            Vec3::new(level::DECK6.x + x, top, face - 1.6)
        };
        match self {
            Stage::Wall | Stage::LetGo | Stage::Top => {
                level::YARD_SPOT + Vec3::new(-1.9, 0.0, -0.6)
            }
            Stage::Gun => on(0, -2.2),
            Stage::Tower => on(1, 2.2),
            Stage::Done => on(2, -2.2),
        }
    }
}

impl Game {
    /// Runs the Yard again from the ground, once the summit is reached:
    /// the gun is back on its stand. The client stands the player at
    /// `level::YARD_SPOT`.
    pub fn another_climb(&mut self) {
        if self.beat == Beat::Climb {
            self.start_climb();
        }
    }

    pub(crate) fn start_climb(&mut self) {
        self.sim.let_go_hook();
        let gun = self.props.gun;
        for h in 0..2 {
            if self.sim.holding(h) == Some(gun) {
                self.sim.vanish(gun);
            }
        }
        self.sim.put_back(gun);
        self.climb = Climb::default();
    }

    /// Deck 6's state.
    pub fn climb(&self) -> &Climb {
        &self.climb
    }

    /// How the climb went, once the summit is reached and the talking is
    /// done: for its card. `None` before then, and outside Deck 6.
    pub fn climb_report(&self) -> Option<Tally> {
        let waited = self
            .climb
            .done_at
            .is_some_and(|t| self.time - t > CARD_AFTER);
        (self.beat == Beat::Climb
            && self.climb.done()
            && (self.climb.flagged || waited)
            && self.saying.is_none()
            && self.queue.is_empty())
        .then_some(self.climb.tally)
    }

    /// A frame of Deck 6, after the simulation's: hands take and leave
    /// grips, the body follows, falls, or rides the line; the lesson
    /// moves on.
    pub(crate) fn ascend(&mut self, dt: f32, input: &Input) {
        self.climb.events.clear();
        let head = input.head.position;
        if self.beat != Beat::Climb || !level::in_deck6(head) {
            return;
        }
        if !self.climb.done() {
            self.climb.tally.secs += dt;
        }
        self.take_and_leave(input);
        if !self.ride(dt, head) && !self.follow(input) {
            self.fall(dt, input.head);
        }
        self.lesson(head);
        let events = self.climb.events.clone();
        self.events.extend(events.into_iter().map(GameEvent::Climb));
    }

    /// Hands close on grips and open off them.
    fn take_and_leave(&mut self, input: &Input) {
        let head = input.head.position;
        for h in 0..2 {
            let now = input.hands[h].grip;
            let was = std::mem::replace(&mut self.climb.was[h], now);
            let Some(pose) = input.hands[h].pose else {
                self.climb.grip[h] = None;
                continue;
            };
            if self.climb.grip[h].is_some() {
                if now < GRIP_OFF {
                    self.climb.grip[h] = None;
                    if self.climb.grip == [None, None] {
                        self.climb.events.push(ClimbEvent::LetGo);
                    }
                }
            } else if now >= GRIP_ON
                && was < GRIP_ON
                && self.sim.holding(h).is_none()
                && self.climb.pull.is_none()
                && in_reach(self.sim.palm(h))
            {
                self.climb.grip[h] = Some(pose.position);
                self.climb.lead = h;
                self.climb.climbing = true;
                if self.climb.feet.is_none() {
                    self.climb.feet = Some(head.y - self.climb.tall());
                }
                self.climb.vy = 0.0;
                self.climb.events.push(ClimbEvent::Gripped { hand: h });
            }
        }
    }

    /// With a hand on a grip, the body goes where the hand does not.
    /// Whether one is.
    fn follow(&mut self, input: &Input) -> bool {
        let lead = self.climb.lead;
        let Some((h, grip)) = [lead, 1 - lead]
            .into_iter()
            .find_map(|h| self.climb.grip[h].map(|g| (h, g)))
        else {
            return false;
        };
        let Some(pose) = input.hands[h].pose else {
            return false;
        };
        let by = (grip - pose.position).clamp_length_max(FOLLOW_MOST);
        if by.length() > 1e-5 {
            self.move_player(by);
            self.climb.tally.climbed += by.y.max(0.0);
        }
        // The other hand, if it is shut too, holds on where it now is:
        // when the leading hand opens, nothing jumps.
        if let (Some(_), Some(other)) = (self.climb.grip[1 - h], input.hands[1 - h].pose) {
            self.climb.grip[1 - h] = Some(other.position + by);
        }
        let feet = self.climb.feet.unwrap_or(0.0) + by.y;
        self.climb.feet = Some(feet);
        self.climb.vy = 0.0;
        self.climb.from = feet;
        // A ledge just behind the grip, and the hand pulled down to the
        // waist: over the top, to stand a step in from its edge.
        let ledge = level::yard_floor(grip.x, grip.z - 0.3);
        if ledge > 0.5 && (grip.y - ledge).abs() < 0.3 && feet >= ledge - PULL_OVER {
            let head = input.head.position + by;
            let over = Vec3::new(0.0, ledge - feet, grip.z - 0.45 - head.z);
            self.move_player(over);
            self.climb.tally.climbed += over.y.max(0.0);
            self.climb.grip = [None, None];
            self.climb.feet = None;
            self.climb.events.push(ClimbEvent::ToppedOut {
                at: Vec3::new(head.x, ledge, head.z + over.z),
            });
        }
        true
    }

    /// The line's pull, begun when the hook holds. Whether it is pulling.
    fn ride(&mut self, dt: f32, head: Vec3) -> bool {
        if self.climb.pull.is_none() {
            let hooked = self.sim.events.iter().find_map(|e| match *e {
                Event::Hooked { anchor, .. } => Some(anchor),
                _ => None,
            });
            let Some(anchor) = hooked else {
                return false;
            };
            let Some(a) = self.sim.anchors().get(anchor).copied() else {
                return false;
            };
            let feet = self.climb.feet.unwrap_or(head.y - self.climb.tall());
            let from = Vec3::new(head.x, feet, head.z);
            // Up the face clear of the edge, then in over it.
            let over = Vec3::new(a.plate.x, a.stand.y + 0.25, a.plate.z) + a.normal * 0.9;
            let path = [from, over, a.stand];
            let length = (over - from).length() + (a.stand - over).length();
            self.climb.pull = Some(Pull {
                anchor,
                path,
                at: from,
                t: 0.0,
                total: (length / PULL_SPEED).max(0.4),
            });
            self.climb.grip = [None, None];
            self.climb.feet = Some(feet);
            self.climb.vy = 0.0;
            self.climb.tally.hooks += 1;
            self.climb.events.push(ClimbEvent::PullBegan { anchor });
        }
        let Some(mut pull) = self.climb.pull else {
            return false;
        };
        pull.t += dt;
        let s = (pull.t / pull.total).clamp(0.0, 1.0);
        let to = pull.point(s * s * (3.0 - 2.0 * s));
        let by = to - pull.at;
        pull.at = to;
        self.move_player(by);
        if pull.t >= pull.total {
            self.sim.let_go_hook();
            self.climb.pull = None;
            self.climb.feet = None;
            self.climb.events.push(ClimbEvent::PullEnded {
                anchor: pull.anchor,
            });
        } else {
            self.climb.pull = Some(pull);
            self.climb.feet = Some(to.y);
        }
        true
    }

    /// Neither hand on and no line: by a ledge the feet are just under,
    /// up onto it; in the air, down; standing, a step off an edge begins
    /// a fall.
    fn fall(&mut self, dt: f32, head: Pose) {
        let at = head.position;
        let Some(feet) = self.climb.feet else {
            // Standing: the head is as far over the floor as the player
            // is tall. Much farther, and the floor has gone from under
            // them: they walked off an edge.
            let tall = at.y - level::yard_floor(at.x, at.z);
            if tall > self.climb.tall() + 0.6 {
                let feet = at.y - self.climb.tall();
                self.climb.feet = Some(feet);
                self.climb.from = feet;
                self.climb.vy = 0.0;
                self.climb.climbing = false;
                self.climb.events.push(ClimbEvent::LetGo);
            } else if tall > 0.3 {
                self.climb.tall = Some(tall);
            }
            return;
        };
        // A ledge at the head or just ahead of it, the feet not far under
        // it: up onto it, a step in from its edge.
        let ahead = (head.rotation * Vec3::NEG_Z * Vec3::new(1.0, 0.0, 1.0)).normalize_or_zero();
        let reaches: &[f32] = if self.climb.climbing {
            &[0.0, 0.3, 0.6]
        } else {
            &[]
        };
        for &reach in reaches {
            let p = at + ahead * reach;
            let ledge = level::yard_floor(p.x, p.z);
            if ledge > 0.5 && ledge >= feet - 0.3 && ledge <= feet + MANTLE {
                let mut by = ahead * (reach + 0.25);
                by.y = ledge - feet;
                self.move_player(by);
                self.climb.feet = None;
                self.climb.vy = 0.0;
                self.climb.events.push(ClimbEvent::ToppedOut {
                    at: Vec3::new(at.x + by.x, ledge, at.z + by.z),
                });
                return;
            }
        }
        // In the rock (a head leant through its face): out of it, the way
        // its face looks, before anything else.
        if let Some(k) = level::step_at(at.x, at.z)
            && level::STEPS[k].2 > feet + 0.3
        {
            self.move_player(Vec3::Z * (level::STEPS[k].0 + 0.3 - at.z));
            return;
        }
        let ground = level::yard_floor(at.x, at.z);
        self.climb.vy = (self.climb.vy - GRAVITY * dt).max(-TERMINAL);
        let next = feet + self.climb.vy * dt;
        if next > ground {
            self.move_player(Vec3::Y * (next - feet));
            self.climb.feet = Some(next);
            return;
        }
        self.move_player(Vec3::Y * (ground - feet));
        self.climb.feet = None;
        self.climb.vy = 0.0;
        let fell = self.climb.from - ground;
        if fell >= 0.3 {
            // The drop she asks for is the lesson, not a fall to count.
            if self.climb.stage != Stage::LetGo {
                self.climb.tally.falls += 1;
                self.climb.tally.longest = self.climb.tally.longest.max(fell);
            }
            self.climb.events.push(ClimbEvent::Fell {
                fell,
                at: Vec3::new(at.x, ground, at.z),
            });
        }
    }

    /// The lesson: what each stage waits for, and what is said.
    fn lesson(&mut self, head: Vec3) {
        let events = self.climb.events.clone();
        let fell = events
            .iter()
            .any(|e| matches!(e, ClimbEvent::Fell { fell, .. } if *fell >= A_FALL));
        let on_step = |k: usize| {
            let (face, back, top) = level::STEPS[k];
            head.x > level::STEP_X.0
                && head.x < level::STEP_X.1
                && head.z < face
                && head.z > back
                && head.y > top + 0.8
        };
        let standing = !self.climb.off_the_ground();
        let before = self.climb.stage;
        // A hand on the first step's lip: how a top is got over, if it
        // has not been said (to whoever would not let go when asked).
        let lip = level::STEPS[0].2 - 0.1;
        if self.climb.stage <= Stage::Top
            && self.climb.grip.iter().flatten().any(|g| g.y >= lip)
            && !self.said.contains(&"deck6.over")
        {
            self.say_now("deck6.over");
        }
        // The hook sent at her.
        // (She is a projection: the hook goes through her. It was sent at
        // her if its way from the gun passed within half a metre.)
        let guide = self.climb.stage.guide_spot() + Vec3::Y * 1.1;
        let gun = self.sim.prop_pose(self.props.gun).position;
        let at_her = |e: &Event| match *e {
            Event::HookRefused { at, .. } => {
                let way = at - gun;
                let t = ((guide - gun).dot(way) / way.length_squared().max(1e-6)).clamp(0.0, 1.0);
                (gun + way * t - guide).length() < 0.5
            }
            _ => false,
        };
        if self.sim.events.iter().any(at_her) {
            self.react("deck6.me");
        }
        match self.climb.stage {
            Stage::Wall => {
                let high = self
                    .climb
                    .grip
                    .iter()
                    .flatten()
                    .any(|g| g.y >= level::BAND_Y);
                if standing && on_step(0) {
                    self.say_now("deck6.early");
                    self.say("deck6.gun");
                    self.climb.stage = Stage::Gun;
                } else if high && self.climb.tally.longest >= A_FALL {
                    // Fallen already, and so knows: no drop to ask for.
                    self.say_now("deck6.on");
                    self.say("deck6.over");
                    self.climb.stage = Stage::Top;
                } else if high {
                    self.say_now("deck6.letgo");
                    self.climb.stage = Stage::LetGo;
                } else if fell {
                    self.react("deck6.fall");
                }
            }
            Stage::LetGo => {
                if fell {
                    self.say_now("deck6.fell");
                    self.say("deck6.top");
                    self.say("deck6.over");
                    self.climb.stage = Stage::Top;
                } else if standing && on_step(0) {
                    self.say_now("deck6.early");
                    self.say("deck6.gun");
                    self.climb.stage = Stage::Gun;
                }
            }
            Stage::Top => {
                if standing && on_step(0) {
                    self.say_now("deck6.gun");
                    self.climb.stage = Stage::Gun;
                } else if fell {
                    self.react("deck6.fall");
                }
            }
            Stage::Gun | Stage::Tower => {
                // A hook that fell short of a plate, or met rock on its
                // way to one, was well aimed: say what was wrong.
                let plates = self.sim.anchors().to_vec();
                let short = |at: Vec3| {
                    let way = at - gun;
                    let went = way.length();
                    let dir = way / went.max(1e-6);
                    plates.iter().any(|a| {
                        let t = (a.plate - gun).dot(dir);
                        t > went + 0.3 && (gun + dir * t - a.plate).length() < 0.6
                    })
                };
                let refused = self.sim.events.iter().find_map(|e| match *e {
                    Event::HookRefused { at, .. } if !at_her(e) => Some(at),
                    _ => None,
                });
                match refused {
                    Some(at) if short(at) => self.react("deck6.far"),
                    Some(_) => self.react("deck6.refused"),
                    None => {}
                }
                if events
                    .iter()
                    .any(|e| matches!(e, ClimbEvent::PullBegan { .. }))
                {
                    self.react("deck6.hooked");
                }
                if fell {
                    self.react("deck6.fall");
                }
                if standing && level::on_summit(head) {
                    self.say_now("deck6.done");
                    self.climb.stage = Stage::Done;
                    self.climb.done_at = Some(self.time);
                } else if self.climb.stage == Stage::Gun && standing && on_step(1) {
                    self.say_now("deck6.next");
                    self.climb.stage = Stage::Tower;
                }
            }
            Stage::Done => {
                if !self.climb.flagged {
                    let pole = level::PENNANT;
                    for h in 0..2 {
                        let p = self.sim.palm(h);
                        let off = Vec3::new(p.x - pole.x, 0.0, p.z - pole.z).length();
                        if off < POLE_REACH && p.y > pole.y && p.y < pole.y + level::PENNANT_POLE {
                            self.climb.flagged = true;
                            self.climb.events.push(ClimbEvent::Flagged { hand: h });
                        }
                    }
                }
            }
        }
        if self.climb.stage != before {
            self.quiet = 0.0;
            self.climb.events.push(ClimbEvent::Stage(self.climb.stage));
        }
    }
}
