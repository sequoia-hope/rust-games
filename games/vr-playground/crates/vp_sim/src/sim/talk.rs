//! The characters answering what you do: a word on a shot near the target
//! or far off it, one on each drone switched off, and, after a while with
//! no progress, a memory and then the next step. Alternates are picked so
//! the same line never comes twice running.

use crate::lines::{self, Line};
use crate::minigame::{MinigameId, MinigameState};
use crate::{Event, HitKind, Sim};

/// How long without progress, and without anyone speaking, before the
/// character nudges, s.
pub const IDLE_NUDGE: f32 = 25.0;
/// The least time between two reactions to shots, s.
const REACT_GAP: f32 = 8.0;
/// How near the target a shot counts as close, and as a hit on it, m.
const CLOSE: f32 = 2.5;
const ON_TARGET: f32 = 1.2;

/// What the characters' chatter remembers.
#[derive(Clone, Debug)]
pub(crate) struct Talk {
    /// A deterministic generator for picking alternates (xorshift).
    rng: u32,
    /// Each alternate set's last pick, by its first line's id.
    last: Vec<(&'static str, usize)>,
    /// Per minigame (`Bow`, `Gun`): time without progress, the objectives
    /// done when last looked, time until the next reaction may play.
    idle: [f32; 2],
    done: [usize; 2],
    gap: [f32; 2],
    /// Shots far off the target since the last wry word about one.
    misses: u32,
    /// Drones flying when last looked.
    drones: usize,
}

impl Default for Talk {
    fn default() -> Self {
        Self {
            rng: 0x9E37_79B9,
            last: Vec::new(),
            idle: [0.0; 2],
            done: [0; 2],
            gap: [0.0; 2],
            misses: 0,
            drones: 0,
        }
    }
}

const fn slot(id: MinigameId) -> usize {
    match id {
        MinigameId::Bow => 0,
        MinigameId::Gun => 1,
    }
}

impl Sim {
    /// One of the alternates in `set`, never the one picked from it last.
    pub fn pick_line(&mut self, set: &'static [Line]) -> &'static Line {
        let t = &mut self.talk;
        t.rng ^= t.rng << 13;
        t.rng ^= t.rng >> 17;
        t.rng ^= t.rng << 5;
        let key = set[0].id;
        let prev = t.last.iter().find(|(k, _)| *k == key).map(|&(_, i)| i);
        let mut k = t.rng as usize % set.len();
        if set.len() > 1 && Some(k) == prev {
            k = (k + 1 + (t.rng as usize >> 8) % (set.len() - 1)) % set.len();
        }
        match t.last.iter_mut().find(|(k2, _)| *k2 == key) {
            Some(e) => e.1 = k,
            None => t.last.push((key, k)),
        }
        &set[k]
    }

    /// Says `lines` now, in place of anything pending.
    fn say_over(&mut self, lines: &[&'static Line]) {
        let Some(first) = lines.first() else { return };
        self.dialogue
            .replace_lines(lines.iter().map(|&l| crate::minigame::DialogueLine::of(l)));
        self.events.push(Event::DialogueNext { speaker: first.who });
    }

    pub(crate) fn step_talk(&mut self, dt: f32) {
        let Some(id) = self.minigame_here() else {
            return;
        };
        let k = slot(id);
        let view = self.minigame_view(id);
        if view.state != MinigameState::Playing {
            self.talk.idle[k] = 0.0;
            self.talk.done[k] = 0;
            return;
        }
        self.talk.gap[k] = (self.talk.gap[k] - dt).max(0.0);
        // A drone switched off: fewer flying than before, and not because a
        // stun restarted the wave.
        let flying = self.active_drone_count();
        let switched_off = flying < self.talk.drones && !self.gun_game.stunned;
        self.talk.drones = flying;
        let done = view.objectives.iter().filter(|o| o.done).count();
        let quiet = self.dialogue.is_empty();
        if done != self.talk.done[k] || !quiet {
            self.talk.done[k] = done;
            self.talk.idle[k] = 0.0;
        } else {
            self.talk.idle[k] += dt;
        }
        if self.talk.idle[k] >= IDLE_NUDGE {
            self.talk.idle[k] = 0.0;
            let set = match id {
                MinigameId::Bow => lines::MAREN_IDLE,
                MinigameId::Gun => lines::TINKER_IDLE,
            };
            let memory = self.pick_line(set);
            let step = self.guide(id).line;
            self.say_over(&[memory, step]);
            return;
        }
        if !quiet || self.talk.gap[k] > 0.0 {
            return;
        }
        let reaction = match id {
            MinigameId::Bow => {
                let next = view.objectives.iter().find(|o| !o.done).map(|o| o.id);
                self.shot_reaction(next)
            }
            MinigameId::Gun => switched_off.then_some(lines::TINKER_DOWN),
        };
        if let Some(set) = reaction {
            let l = self.pick_line(set);
            self.say_over(&[l]);
            self.talk.gap[k] = REACT_GAP;
        }
    }

    /// Maren's word on this frame's arrow, when the next step is a beacon:
    /// an unlit arrow on it, one close to it, or (every other time) one far
    /// off.
    fn shot_reaction(&mut self, next: Option<&str>) -> Option<&'static [Line]> {
        let beacon_step = next.is_some_and(|o| o.starts_with("beacon"));
        let target = self.objective_marker().filter(|_| beacon_step)?;
        let (at, kind) = self.events.iter().find_map(|e| match *e {
            Event::Impact { at, kind, .. }
                if matches!(kind, HitKind::Arrow | HitKind::FireArrow) =>
            {
                Some((at, kind))
            }
            _ => None,
        })?;
        let d = at.distance(target);
        if d < ON_TARGET && kind == HitKind::Arrow {
            Some(lines::MAREN_UNLIT)
        } else if d < CLOSE {
            Some(lines::MAREN_CLOSE)
        } else {
            self.talk.misses += 1;
            self.talk
                .misses
                .is_multiple_of(2)
                .then_some(lines::MAREN_MISS)
        }
    }

    /// Forgets the chatter's timers (a station reset).
    pub(crate) fn reset_talk(&mut self) {
        self.talk.idle = [0.0; 2];
        self.talk.done = [0; 2];
        self.talk.gap = [0.0; 2];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Tuning;

    #[test]
    fn alternates_never_repeat_back_to_back() {
        let mut s = Sim::new(Tuning::default());
        for set in [
            lines::MAREN_CLOSE,
            lines::MAREN_MISS,
            lines::MAREN_UNLIT,
            lines::MAREN_PRAISE,
            lines::MAREN_IDLE,
            lines::TINKER_DOWN,
            lines::TINKER_IDLE,
        ] {
            let mut prev = "";
            let mut seen = std::collections::HashSet::new();
            for _ in 0..40 {
                let l = s.pick_line(set);
                assert_ne!(l.id, prev, "{} twice running", l.id);
                prev = l.id;
                seen.insert(l.id);
            }
            assert_eq!(seen.len(), set.len(), "every alternate comes up");
        }
    }

    #[test]
    fn picks_are_deterministic() {
        let mut a = Sim::new(Tuning::default());
        let mut b = Sim::new(Tuning::default());
        for _ in 0..10 {
            assert_eq!(
                a.pick_line(lines::MAREN_IDLE).id,
                b.pick_line(lines::MAREN_IDLE).id
            );
        }
    }
}
