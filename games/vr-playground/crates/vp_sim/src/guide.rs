//! What to do next in a minigame, in words, without remembering a button.
//!
//! Each minigame's next step is the first objective not yet done; its hint
//! says how to do it with the props in front of you. The client shows the
//! hint on the wrist, and touching the area's character (Maren or Tinker-7)
//! with an empty hand makes them say it again.

use glam::Vec3;

use crate::area::AreaId;
use crate::minigame::{CharacterId, DialogueLine, MinigameId, MinigameState};
use crate::{Event, Sim};

/// How near a hand comes to a character's body to tap them, m
/// (horizontally, from the body's axis).
pub const TOUCH_REACH: f32 = 0.45;
/// The band of heights above a character's feet that counts as their body, m.
const TOUCH_LOW: f32 = 0.5;
const TOUCH_HIGH: f32 = 2.1;

/// The next step of minigame `id`: a short heading and how to do it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guide {
    pub step: &'static str,
    pub how: &'static str,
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

const WON: Guide = Guide {
    step: "You won!",
    how: "Press the green Start button to play again, or walk through the glowing door to go back to the hub.",
};

fn bow_hint(objective: &str) -> Guide {
    match objective {
        "beacon1" => Guide {
            step: "Light the watchtower beacon",
            how: "Reach over your shoulder for an arrow. Hold its tip in the brazier until it burns, then shoot the beacon.",
        },
        "drawbridge" => Guide {
            step: "Lower the drawbridge",
            how: "Hold the face button on your bow hand while you take an arrow: that's a rope arrow. Shoot the top of the raised bridge, then pull the rope toward you, hand over hand.",
        },
        "beacon2" => Guide {
            step: "Light the mid-ridge beacon",
            how: "Cross the drawbridge. Light an arrow in the fire pit there, then shoot the beacon on top of the rock pillar.",
        },
        "zipline" => Guide {
            step: "Ride the lift line up",
            how: "Shoot a rope arrow (bow hand's face button held) at the summit post, then grab the line by its low post with both hands.",
        },
        _ => Guide {
            step: "Light the summit beacon",
            how: "Light an arrow in the summit fire pit and shoot the summit beacon.",
        },
    }
}

fn gun_hint(objective: &str) -> Guide {
    match objective {
        "lockers" => Guide {
            step: "Shoot the cabinet padlocks",
            how: "Load the pistol: magazine from over your shoulder, push it into the grip, pull the slide back. Shoot both padlocks off the cabinets.",
        },
        "power" => Guide {
            step: "Restore relay power",
            how: "Flip the Breaker lever up and turn the Coolant valve open.",
        },
        "waves" => Guide {
            step: "Clear the drone waves",
            how: "Shoot the drones. When one glows it fires a slow orb: step aside or shoot it.",
        },
        _ => Guide {
            step: "Disable the carrier drone",
            how: "Shoot the carrier drone's three glowing weak points.",
        },
    }
}

impl Sim {
    /// What to do next in minigame `id`.
    pub fn guide(&self, id: MinigameId) -> Guide {
        let view = self.minigame_view(id);
        match view.state {
            MinigameState::Idle | MinigameState::Intro => match id {
                MinigameId::Bow => Guide {
                    step: "Pick up the bow",
                    how: "Take the bow from the bench to begin. To leave, walk through the glowing door behind the start.",
                },
                MinigameId::Gun => Guide {
                    step: "Pick up the pistol",
                    how: "Take the pistol from the workbench to begin. To leave, walk through the glowing door behind the start.",
                },
            },
            MinigameState::Won => WON,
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
        self.dialogue
            .replace_lines([DialogueLine::new(speaker, g.how, 6.0)]);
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
    out.push(WON);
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
        assert_eq!(s.guide(MinigameId::Bow).step, "Light the summit beacon");
        s.bow_game.complete_objective("beacon3");
        s.bow_game.win();
        assert_eq!(s.guide(MinigameId::Bow), WON);

        s.gun_game.start();
        s.gun_game.complete_objective("lockers");
        assert_eq!(s.guide(MinigameId::Gun).step, "Restore relay power");
    }
}
