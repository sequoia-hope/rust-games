//! What to do next in a minigame, in words, without remembering a button.
//!
//! Each minigame's next step is the first objective not yet done; its hint
//! says how to do it with the props in front of you. The client shows the
//! hint on the wrist, and touching the area's character (Maren or Tinker-7)
//! with an empty hand makes them say it again.

use glam::Vec3;

use crate::area::AreaId;
use crate::lines::{self, Line};
use crate::minigame::{CharacterId, DialogueLine, MinigameId, MinigameState};
use crate::{Event, Sim};

/// How near a hand comes to a character's body to tap them, m
/// (horizontally, from the body's axis).
pub const TOUCH_REACH: f32 = 0.45;
/// The band of heights above a character's feet that counts as their body, m.
const TOUCH_LOW: f32 = 0.5;
const TOUCH_HIGH: f32 = 2.1;

/// A button the next step needs, lit on the hand that presses it: the
/// lower face button under that hand's thumb (the one the simulation reads
/// as [`crate::HandInput::button`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ButtonHint {
    pub hand: usize,
}

/// The objectives whose step needs the button on the bow hand (a rope
/// arrow).
const ROPE_STEPS: [&str; 2] = ["drawbridge", "zipline"];

/// The next step of minigame `id`: a short heading, and the script line
/// that says how to do it (`how` is its text).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guide {
    pub step: &'static str,
    pub how: &'static str,
    pub line: &'static Line,
}

const fn guide(step: &'static str, line: &'static Line) -> Guide {
    Guide {
        step,
        how: line.text,
        line,
    }
}

impl MinigameId {
    /// The character who guides this minigame.
    pub const fn guide_character(self) -> CharacterId {
        match self {
            MinigameId::Bow => CharacterId::Maren,
            MinigameId::Gun => CharacterId::Tinker7,
        }
    }
}

const BOW_WON: Guide = guide("You won!", &lines::MAREN_STEP_WON);
const BOW_LOST: Guide = guide("The glider turned back", &lines::MAREN_TURNED_BACK_2);
const GUN_WON: Guide = guide("You won!", &lines::TINKER_STEP_WON);

fn bow_hint(objective: &str) -> Guide {
    match objective {
        "beacon1" => guide("Light the watchtower beacon", &lines::MAREN_STEP_BEACON1),
        "drawbridge" => guide("Lower the drawbridge", &lines::MAREN_STEP_DRAWBRIDGE),
        "beacon2" => guide("Light the mid-ridge beacon", &lines::MAREN_STEP_BEACON2),
        "zipline" => guide("Ride the line down", &lines::MAREN_STEP_ZIPLINE),
        _ => guide("Light the landing beacons", &lines::MAREN_STEP_LANDING),
    }
}

fn gun_hint(objective: &str) -> Guide {
    match objective {
        "lockers" => guide("Shoot the cabinet padlocks", &lines::TINKER_STEP_LOCKERS),
        "power" => guide("Restore relay power", &lines::TINKER_STEP_POWER),
        "waves" => guide("Clear the drone waves", &lines::TINKER_STEP_WAVES),
        _ => guide("Disable the carrier drone", &lines::TINKER_STEP_CARRIER),
    }
}

impl Sim {
    /// What to do next in minigame `id`.
    pub fn guide(&self, id: MinigameId) -> Guide {
        let view = self.minigame_view(id);
        match view.state {
            MinigameState::Idle | MinigameState::Intro => match id {
                MinigameId::Bow => guide("Pick up the bow", &lines::MAREN_STEP_BOW),
                MinigameId::Gun => guide("Pick up the pistol", &lines::TINKER_STEP_PISTOL),
            },
            MinigameState::Won => match id {
                MinigameId::Bow => BOW_WON,
                MinigameId::Gun => GUN_WON,
            },
            MinigameState::Lost => match id {
                MinigameId::Bow => BOW_LOST,
                MinigameId::Gun => GUN_WON,
            },
            MinigameState::Playing => {
                let next = view
                    .objectives
                    .iter()
                    .find(|o| !o.done)
                    .map_or("", |o| o.id);
                match id {
                    MinigameId::Bow => bow_hint(next),
                    MinigameId::Gun => gun_hint(next),
                }
            }
        }
    }

    /// The button the next step needs, on the hand that presses it: the
    /// rope arrow's, on the hand holding the bow, while a step in Beacon
    /// Ridge wants one. `None` when no step needs a button.
    pub fn button_hint(&self) -> Option<ButtonHint> {
        if self.minigame_here() != Some(MinigameId::Bow) {
            return None;
        }
        let view = self.minigame_view(MinigameId::Bow);
        if view.state != MinigameState::Playing {
            return None;
        }
        let next = view.objectives.iter().find(|o| !o.done)?.id;
        if !ROPE_STEPS.contains(&next) {
            return None;
        }
        [crate::LEFT, crate::RIGHT]
            .into_iter()
            .find(|&h| {
                self.holding(h).is_some_and(|p| {
                    self.prop_kind(p) == crate::room::PropKind::Model(crate::model::Model::Bow)
                })
            })
            .map(|hand| ButtonHint { hand })
    }

    /// Where the next step of the minigame you are in is done, for a marker
    /// over it.
    pub fn objective_marker(&self) -> Option<Vec3> {
        match self.minigame_here()? {
            MinigameId::Bow => self.bow_marker(),
            MinigameId::Gun => None,
        }
    }

    /// The minigame of the area the head is in, if any.
    pub fn minigame_here(&self) -> Option<MinigameId> {
        match self.area_of_head() {
            AreaId::Hub => None,
            AreaId::BeaconRidge => Some(MinigameId::Bow),
            AreaId::RelayDepot => Some(MinigameId::Gun),
        }
    }

    /// The character of minigame `id` says its next step again.
    pub fn repeat_guide(&mut self, id: MinigameId) {
        let g = self.guide(id);
        let speaker = id.guide_character();
        self.dialogue.replace_lines([DialogueLine::of(g.line)]);
        self.events.push(Event::DialogueNext { speaker });
    }

    /// Whether `at` is on the body of character `id`.
    fn on_character(&self, id: CharacterId, at: Vec3) -> bool {
        let base = self.characters.get(id).base_pos;
        let up = at.y - base.y;
        let flat = Vec3::new(at.x - base.x, 0.0, at.z - base.z).length();
        flat < TOUCH_REACH && (TOUCH_LOW..TOUCH_HIGH).contains(&up)
    }

    /// An empty hand that comes onto the area's character makes them repeat
    /// the next step (once per touch).
    pub(crate) fn touch_guides(&mut self) {
        let Some(id) = self.minigame_here() else {
            self.guide_touch = [false; 2];
            return;
        };
        let ch = id.guide_character();
        for h in [crate::LEFT, crate::RIGHT] {
            let touching = self.holding(h).is_none() && self.on_character(ch, self.palm(h));
            if touching && !self.guide_touch[h] {
                self.repeat_guide(id);
            }
            self.guide_touch[h] = touching;
        }
    }
}

/// Every guide a minigame can show, for checking that each one fits its
/// panel.
pub fn all_guides(sim: &Sim) -> Vec<Guide> {
    let mut out = Vec::new();
    for id in [MinigameId::Bow, MinigameId::Gun] {
        out.push(sim.guide(id));
    }
    for o in ["beacon1", "drawbridge", "beacon2", "zipline", "beacon3"] {
        out.push(bow_hint(o));
    }
    for o in ["lockers", "power", "waves", "carrier"] {
        out.push(gun_hint(o));
    }
    out.push(BOW_WON);
    out.push(GUN_WON);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Tuning;

    #[test]
    fn the_next_step_is_the_first_objective_not_done() {
        let mut s = Sim::new(Tuning::default());
        s.bow_game.start();
        assert_eq!(s.guide(MinigameId::Bow).step, "Light the watchtower beacon");
        s.bow_game.complete_objective("beacon1");
        assert_eq!(s.guide(MinigameId::Bow).step, "Lower the drawbridge");
        for o in ["drawbridge", "beacon2", "zipline"] {
            s.bow_game.complete_objective(o);
        }
        assert_eq!(s.guide(MinigameId::Bow).step, "Light the landing beacons");
        s.bow_game.complete_objective("beacon3");
        s.bow_game.win();
        assert_eq!(s.guide(MinigameId::Bow), BOW_WON);

        s.gun_game.start();
        s.gun_game.complete_objective("lockers");
        assert_eq!(s.guide(MinigameId::Gun).step, "Restore relay power");
    }

    #[test]
    fn the_rope_steps_light_the_button_on_the_bow_hand() {
        use crate::area::{BOW_START_SPOT, BOW_STATION};
        use crate::model::Model;
        use crate::room::PropKind;
        use crate::script::input;
        use crate::{GRAB_POINT, LEFT, Pose, facing};
        let mut s = Sim::new(Tuning::default());
        let head = Pose::new(BOW_START_SPOT + Vec3::Y * 1.6, facing(0.0));
        let bow = s
            .props_of(BOW_STATION)
            .into_iter()
            .find(|&i| s.prop_kind(i) == PropKind::Model(Model::Bow))
            .expect("the ridge's bow");
        let c = s.prop_pose(bow).position;
        let r = facing(0.0);
        let over = |up: f32| Pose::new(c + Vec3::Y * up - r * GRAB_POINT, r);
        for (up, grip, n) in [(0.14, 0.0, 2), (0.03, 0.0, 8), (0.03, 1.0, 4)] {
            for _ in 0..n {
                s.advance(1.0 / 72.0, &input(head, Some((over(up), grip)), None));
            }
        }
        assert_eq!(s.holding(LEFT), Some(bow));
        assert_eq!(s.button_hint(), None, "lighting a beacon needs no button");
        s.bow_game.complete_objective("beacon1");
        assert_eq!(s.button_hint(), Some(ButtonHint { hand: LEFT }));
        for o in ["drawbridge", "beacon2"] {
            s.bow_game.complete_objective(o);
        }
        assert_eq!(
            s.button_hint(),
            Some(ButtonHint { hand: LEFT }),
            "the zipline"
        );
        s.bow_game.complete_objective("zipline");
        assert_eq!(s.button_hint(), None);
    }
}
