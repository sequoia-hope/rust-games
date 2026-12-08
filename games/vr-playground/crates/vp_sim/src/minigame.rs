//! Shared minigame state machine, objective tracking, dialogue queue, and
//! friendly character controllers (`Maren` the ridge keeper and `Tinker-7` the
//! maintenance robot).

use std::collections::VecDeque;
use std::f32::consts::PI;

use glam::Vec3;

use crate::area::{AreaId, BOW_START_SPOT, GUN_START_SPOT, MAREN_POS, TINKER7_POS};
use crate::{Pose, facing};

/// Which outdoor minigame a tracker or view describes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MinigameId {
    Bow,
    Gun,
}

impl MinigameId {
    /// Human-readable title for HUD panels.
    pub const fn name(self) -> &'static str {
        match self {
            MinigameId::Bow => "Beacon Ridge",
            MinigameId::Gun => "Relay Depot",
        }
    }

    /// World area where this minigame takes place.
    pub const fn area(self) -> AreaId {
        match self {
            MinigameId::Bow => AreaId::BeaconRidge,
            MinigameId::Gun => AreaId::RelayDepot,
        }
    }
}

/// Lifecycle state of a minigame session.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MinigameState {
    #[default]
    Idle,
    Intro,
    Playing,
    Won,
    /// The run ran out of time (Beacon Ridge's storm closed the pass): the
    /// objectives stop counting until the game is restarted.
    Lost,
}

/// One checklist objective shown on a minigame's panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Objective {
    pub id: &'static str,
    pub label: &'static str,
    pub done: bool,
}

impl Objective {
    pub const fn new(id: &'static str, label: &'static str) -> Self {
        Self {
            id,
            label,
            done: false,
        }
    }
}

/// Read-only snapshot of a minigame's current status for rendering and HUDs.
#[derive(Clone, Debug, PartialEq)]
pub struct MinigameView {
    pub id: MinigameId,
    pub state: MinigameState,
    pub score: u32,
    pub best_score: u32,
    pub elapsed: f32,
    pub objectives: Vec<Objective>,
    pub wave: u32,
    pub shield: u32,
    pub max_shield: u32,
    pub stunned: bool,
}

/// State-change events emitted by [`MinigameTracker`] so `Sim` can forward them
/// to audio, haptics, and logs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MinigameEvent {
    EnteredIntro {
        id: MinigameId,
    },
    Started {
        id: MinigameId,
    },
    ObjectiveCompleted {
        id: MinigameId,
        objective_id: &'static str,
    },
    Won {
        id: MinigameId,
        score: u32,
        best_score: u32,
    },
    Reset {
        id: MinigameId,
    },
    Lost {
        id: MinigameId,
    },
}

/// Manages one minigame's lifecycle (`Idle -> Intro -> Playing -> Won`), score,
/// persistent `best_score`, timer, objectives, and optional wave/shield status.
#[derive(Clone, Debug, PartialEq)]
pub struct MinigameTracker {
    pub id: MinigameId,
    pub state: MinigameState,
    pub score: u32,
    pub best_score: u32,
    pub elapsed: f32,
    pub objectives: Vec<Objective>,
    pub wave: u32,
    pub shield: u32,
    pub max_shield: u32,
    pub stunned: bool,
}

impl MinigameTracker {
    pub fn new(id: MinigameId, objectives: Vec<Objective>) -> Self {
        Self {
            id,
            state: MinigameState::Idle,
            score: 0,
            best_score: 0,
            elapsed: 0.0,
            objectives,
            wave: 0,
            shield: 0,
            max_shield: 0,
            stunned: false,
        }
    }

    /// Configures a shield pool (e.g. 3 pips for the Relay Depot blaster game).
    pub fn with_shield(mut self, max_shield: u32) -> Self {
        self.max_shield = max_shield;
        self.shield = max_shield;
        self
    }

    /// Transitions `Idle -> Intro` when the player arrives at a minigame area.
    pub fn begin_intro(&mut self) -> Option<MinigameEvent> {
        if self.state != MinigameState::Idle {
            return None;
        }
        self.clear_run_progress();
        self.state = MinigameState::Intro;
        Some(MinigameEvent::EnteredIntro { id: self.id })
    }

    /// Starts active gameplay (`Idle` / `Intro` / `Won` -> `Playing`), clearing
    /// run score and objectives while preserving `best_score`.
    pub fn start(&mut self) -> Option<MinigameEvent> {
        if self.state == MinigameState::Playing {
            return None;
        }
        self.clear_run_progress();
        self.state = MinigameState::Playing;
        self.wave = 1;
        Some(MinigameEvent::Started { id: self.id })
    }

    /// Advances the session timer while actively playing.
    pub fn tick(&mut self, dt: f32) {
        if self.state == MinigameState::Playing && dt > 0.0 {
            self.elapsed += dt;
        }
    }

    /// Adds points to the active run and updates `best_score` immediately.
    pub fn add_score(&mut self, points: u32) {
        self.score = self.score.saturating_add(points);
        if self.score > self.best_score {
            self.best_score = self.score;
        }
    }

    /// Marks the objective with matching `id` as complete, returning an event
    /// the first time it flips from incomplete to done.
    pub fn complete_objective(&mut self, objective_id: &'static str) -> Option<MinigameEvent> {
        let obj = self
            .objectives
            .iter_mut()
            .find(|o| o.id == objective_id && !o.done)?;
        obj.done = true;
        Some(MinigameEvent::ObjectiveCompleted {
            id: self.id,
            objective_id,
        })
    }

    /// True if there is at least one objective and every objective is done.
    pub fn all_objectives_done(&self) -> bool {
        !self.objectives.is_empty() && self.objectives.iter().all(|o| o.done)
    }

    /// Transitions `Playing -> Won` and locks in `best_score`.
    pub fn win(&mut self) -> Option<MinigameEvent> {
        if self.state != MinigameState::Playing {
            return None;
        }
        self.state = MinigameState::Won;
        if self.score > self.best_score {
            self.best_score = self.score;
        }
        Some(MinigameEvent::Won {
            id: self.id,
            score: self.score,
            best_score: self.best_score,
        })
    }

    /// Transitions `Playing -> Lost`: the run ran out of time.
    pub fn lose(&mut self) -> Option<MinigameEvent> {
        if self.state != MinigameState::Playing {
            return None;
        }
        self.state = MinigameState::Lost;
        Some(MinigameEvent::Lost { id: self.id })
    }

    /// Returns to [`MinigameState::Idle`] and clears run progress while keeping
    /// `best_score` intact.
    pub fn reset(&mut self) -> Option<MinigameEvent> {
        let dirty = self.state != MinigameState::Idle
            || self.score > 0
            || self.elapsed > 0.0
            || self.wave > 0
            || self.stunned
            || self.objectives.iter().any(|o| o.done);
        self.clear_run_progress();
        self.state = MinigameState::Idle;
        if dirty {
            Some(MinigameEvent::Reset { id: self.id })
        } else {
            None
        }
    }

    /// Produces a [`MinigameView`] snapshot for the client renderer.
    pub fn view(&self) -> MinigameView {
        MinigameView {
            id: self.id,
            state: self.state,
            score: self.score,
            best_score: self.best_score,
            elapsed: self.elapsed,
            objectives: self.objectives.clone(),
            wave: self.wave,
            shield: self.shield,
            max_shield: self.max_shield,
            stunned: self.stunned,
        }
    }

    fn clear_run_progress(&mut self) {
        self.score = 0;
        self.elapsed = 0.0;
        self.wave = 0;
        self.shield = self.max_shield;
        self.stunned = false;
        for obj in &mut self.objectives {
            obj.done = false;
        }
    }
}

/// Which friendly NPC guide is speaking or being rendered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CharacterId {
    Maren,
    Tinker7,
}

impl CharacterId {
    /// Display name shown on dialogue banners.
    pub const fn name(self) -> &'static str {
        match self {
            CharacterId::Maren => "Maren",
            CharacterId::Tinker7 => "Tinker-7",
        }
    }

    /// Voice pitch multiplier for procedural speech babble.
    pub const fn voice_pitch(self) -> f32 {
        match self {
            CharacterId::Maren => 1.0,
            CharacterId::Tinker7 => 1.45,
        }
    }

    const fn index(self) -> usize {
        match self {
            CharacterId::Maren => 0,
            CharacterId::Tinker7 => 1,
        }
    }
}

/// One queued subtitle/dialogue beat spoken by a character: a line of the
/// script ([`crate::lines`]), on screen for `duration` seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DialogueLine {
    pub speaker: CharacterId,
    /// The script line's id, which names its voice clip.
    pub id: &'static str,
    pub text: &'static str,
    pub duration: f32,
}

impl DialogueLine {
    /// Line `l` of the script, up for as long as it takes to say.
    pub fn of(l: &'static crate::lines::Line) -> Self {
        Self {
            speaker: l.who,
            id: l.id,
            text: l.text,
            duration: l.secs(),
        }
    }
}

/// Timed FIFO queue of dialogue lines with support for immediate manual advance
/// (e.g. pressing A/X while a hand is open).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DialogueQueue {
    lines: VecDeque<DialogueLine>,
    pub current_time: f32,
}

impl DialogueQueue {
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends lines to the end of the queue.
    pub fn push_lines(&mut self, lines: impl IntoIterator<Item = DialogueLine>) {
        let was_empty = self.lines.is_empty();
        self.lines.extend(lines);
        if was_empty {
            self.current_time = 0.0;
        }
    }

    /// Replaces any pending dialogue with `lines`, restarting the timer at 0.
    pub fn replace_lines(&mut self, lines: impl IntoIterator<Item = DialogueLine>) {
        self.lines.clear();
        self.current_time = 0.0;
        self.lines.extend(lines);
    }

    /// Clears all queued lines and resets `current_time`.
    pub fn clear(&mut self) {
        self.lines.clear();
        self.current_time = 0.0;
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    pub fn len(&self) -> usize {
        self.lines.len()
    }

    /// The currently active dialogue line, if any.
    pub fn current(&self) -> Option<&DialogueLine> {
        self.lines.front()
    }

    /// Which character is currently speaking, if any.
    pub fn active_speaker(&self) -> Option<CharacterId> {
        self.current().map(|l| l.speaker)
    }

    /// Advances the active line's timer by `dt` seconds. Returns `true` if the
    /// active line changed (either advancing to the next line or finishing).
    pub fn step(&mut self, dt: f32) -> bool {
        if dt <= 0.0 || self.lines.is_empty() {
            return false;
        }
        self.current_time += dt;
        let mut changed = false;
        while let Some(front) = self.lines.front() {
            let duration = front.duration.max(0.0);
            if self.current_time >= duration {
                self.current_time -= duration;
                self.lines.pop_front();
                changed = true;
                if self.lines.is_empty() {
                    self.current_time = 0.0;
                    break;
                }
            } else {
                break;
            }
        }
        changed
    }

    /// Immediately skips past the current line (e.g. on A/X button press with
    /// an open hand). Returns `true` if a line was dismissed.
    pub fn advance(&mut self) -> bool {
        if self.lines.pop_front().is_some() {
            self.current_time = 0.0;
            true
        } else {
            false
        }
    }
}

/// Simulated animation and look-at state for one friendly NPC.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CharacterState {
    pub id: CharacterId,
    pub base_pos: Vec3,
    pub body_yaw: f32,
    /// World yaw of the character's head (positive right from -Z, matching
    /// [`crate::facing`]).
    pub head_yaw: f32,
    /// Normalized arm gesture amplitude in `0.0..=1.0` driven while speaking.
    pub gesture: f32,
    pub idle_phase: f32,
    pub breath_offset: f32,
    pub speaking: bool,
}

/// Client-facing view of a character for rendering and subtitle display.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CharacterView {
    pub id: CharacterId,
    pub name: &'static str,
    pub pose: Pose,
    pub head_yaw: f32,
    pub gesture: f32,
    pub speaking: bool,
    pub line: Option<&'static str>,
    pub voice_pitch: f32,
}

/// Tracks both minigame characters (`Maren` at Beacon Ridge and `Tinker-7` at
/// Relay Depot), smoothly turning them to face the player's head and driving
/// idle breathing and speaking gestures.
#[derive(Clone, Debug, PartialEq)]
pub struct CharacterTracker {
    characters: [CharacterState; 2],
}

impl Default for CharacterTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl CharacterTracker {
    pub fn new() -> Self {
        let maren_yaw = yaw_toward(MAREN_POS, BOW_START_SPOT);
        let tinker_yaw = yaw_toward(TINKER7_POS, GUN_START_SPOT);
        Self {
            characters: [
                CharacterState {
                    id: CharacterId::Maren,
                    base_pos: MAREN_POS,
                    body_yaw: maren_yaw,
                    head_yaw: maren_yaw,
                    gesture: 0.0,
                    idle_phase: 0.0,
                    breath_offset: 0.0,
                    speaking: false,
                },
                CharacterState {
                    id: CharacterId::Tinker7,
                    base_pos: TINKER7_POS,
                    body_yaw: tinker_yaw,
                    head_yaw: tinker_yaw,
                    gesture: 0.0,
                    idle_phase: 1.3,
                    breath_offset: 0.0,
                    speaking: false,
                },
            ],
        }
    }

    pub fn get(&self, id: CharacterId) -> &CharacterState {
        &self.characters[id.index()]
    }

    pub fn get_mut(&mut self, id: CharacterId) -> &mut CharacterState {
        &mut self.characters[id.index()]
    }

    /// Moves a character's stand position (for example, to a new perch).
    pub fn set_position(&mut self, id: CharacterId, pos: Vec3) {
        self.get_mut(id).base_pos = pos;
    }

    /// Steps look-at tracking, idle breathing/bobbing, and speaking gestures.
    pub fn step(&mut self, dt: f32, player_head: Vec3, speaking_char: Option<CharacterId>) {
        if dt <= 0.0 {
            return;
        }
        const HEAD_TURN_RATE: f32 = 6.0;
        const BODY_TURN_RATE: f32 = 2.2;
        const GESTURE_RATE: f32 = 8.0;

        let head_alpha = 1.0 - (-HEAD_TURN_RATE * dt).exp();
        let body_alpha = 1.0 - (-BODY_TURN_RATE * dt).exp();
        let gesture_alpha = 1.0 - (-GESTURE_RATE * dt).exp();

        for ch in &mut self.characters {
            let dx = player_head.x - ch.base_pos.x;
            let dz = player_head.z - ch.base_pos.z;
            if dx * dx + dz * dz > 1e-4 {
                let target_yaw = dx.atan2(-dz);
                let head_diff = wrap_angle(target_yaw - ch.head_yaw);
                ch.head_yaw = wrap_angle(ch.head_yaw + head_diff * head_alpha);

                let body_diff = wrap_angle(ch.head_yaw - ch.body_yaw);
                ch.body_yaw = wrap_angle(ch.body_yaw + body_diff * body_alpha);
            }

            let (idle_freq, breath_amp) = match ch.id {
                CharacterId::Maren => (2.1, 0.014),
                CharacterId::Tinker7 => (3.2, 0.018),
            };
            ch.idle_phase += dt * idle_freq;
            ch.breath_offset = ch.idle_phase.sin() * breath_amp;

            ch.speaking = speaking_char == Some(ch.id);
            let target_gesture = if ch.speaking {
                0.6 + 0.4 * (ch.idle_phase * 2.6).sin()
            } else {
                0.0
            };
            ch.gesture += (target_gesture - ch.gesture) * gesture_alpha;
        }
    }

    /// Builds a [`CharacterView`] for one character, attaching the active line
    /// text when that character is the current speaker.
    pub fn view(&self, id: CharacterId, current_line: Option<&DialogueLine>) -> CharacterView {
        let ch = self.get(id);
        let line = current_line.filter(|l| l.speaker == ch.id).map(|l| l.text);
        CharacterView {
            id: ch.id,
            name: ch.id.name(),
            pose: Pose::new(
                ch.base_pos + Vec3::Y * ch.breath_offset,
                facing(ch.body_yaw),
            ),
            head_yaw: ch.head_yaw,
            gesture: ch.gesture,
            speaking: ch.speaking,
            line,
            voice_pitch: ch.id.voice_pitch(),
        }
    }

    /// Builds views for both Maren and Tinker-7.
    pub fn views(&self, current_line: Option<&DialogueLine>) -> [CharacterView; 2] {
        [
            self.view(CharacterId::Maren, current_line),
            self.view(CharacterId::Tinker7, current_line),
        ]
    }
}

fn yaw_toward(from: Vec3, to: Vec3) -> f32 {
    let dx = to.x - from.x;
    let dz = to.z - from.z;
    dx.atan2(-dz)
}

fn wrap_angle(mut a: f32) -> f32 {
    while a > PI {
        a -= 2.0 * PI;
    }
    while a < -PI {
        a += 2.0 * PI;
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn f1_minigame_state_and_best_score() {
        let mut tracker = MinigameTracker::new(
            MinigameId::Bow,
            vec![
                Objective::new("drawbridge", "Lower the valley drawbridge"),
                Objective::new("beacon", "Light the summit beacon"),
            ],
        );
        assert_eq!(tracker.state, MinigameState::Idle);
        assert_eq!(tracker.score, 0);
        assert_eq!(tracker.best_score, 0);

        // Idle -> Intro
        assert_eq!(
            tracker.begin_intro(),
            Some(MinigameEvent::EnteredIntro {
                id: MinigameId::Bow
            })
        );
        assert_eq!(tracker.state, MinigameState::Intro);
        assert_eq!(tracker.begin_intro(), None);

        // Intro -> Playing
        assert_eq!(
            tracker.start(),
            Some(MinigameEvent::Started {
                id: MinigameId::Bow
            })
        );
        assert_eq!(tracker.state, MinigameState::Playing);
        assert_eq!(tracker.start(), None);

        // Score accumulation, timer, and objective completion
        tracker.tick(1.5);
        tracker.add_score(250);
        assert_eq!(
            tracker.complete_objective("drawbridge"),
            Some(MinigameEvent::ObjectiveCompleted {
                id: MinigameId::Bow,
                objective_id: "drawbridge",
            })
        );
        assert_eq!(tracker.complete_objective("drawbridge"), None);
        assert!(!tracker.all_objectives_done());

        tracker.tick(2.5);
        tracker.add_score(400);
        assert_eq!(
            tracker.complete_objective("beacon"),
            Some(MinigameEvent::ObjectiveCompleted {
                id: MinigameId::Bow,
                objective_id: "beacon",
            })
        );
        assert!(tracker.all_objectives_done());

        // Playing -> Won
        assert_eq!(
            tracker.win(),
            Some(MinigameEvent::Won {
                id: MinigameId::Bow,
                score: 650,
                best_score: 650,
            })
        );
        assert_eq!(tracker.state, MinigameState::Won);
        assert_eq!(tracker.best_score, 650);
        assert!((tracker.elapsed - 4.0).abs() < 1e-5);

        let won_view = tracker.view();
        assert_eq!(won_view.id, MinigameId::Bow);
        assert_eq!(won_view.state, MinigameState::Won);
        assert_eq!(won_view.score, 650);
        assert_eq!(won_view.best_score, 650);
        assert!(won_view.objectives.iter().all(|o| o.done));

        // Reset returns to Idle, clears run score/objectives, and preserves best_score
        assert_eq!(
            tracker.reset(),
            Some(MinigameEvent::Reset {
                id: MinigameId::Bow
            })
        );
        assert_eq!(tracker.state, MinigameState::Idle);
        assert_eq!(tracker.score, 0);
        assert_eq!(tracker.elapsed, 0.0);
        assert_eq!(tracker.best_score, 650);
        assert!(tracker.objectives.iter().all(|o| !o.done));

        // Second lower-scoring run still preserves higher best_score
        tracker.start();
        tracker.add_score(300);
        tracker.win();
        assert_eq!(tracker.score, 300);
        assert_eq!(tracker.best_score, 650);
    }

    #[test]
    fn f2_dialogue_advances_timed_and_manual() {
        let mut queue = DialogueQueue::new();
        assert!(queue.is_empty());
        assert_eq!(queue.current(), None);
        assert!(!queue.advance());

        let timed = |l: &'static crate::lines::Line, secs: f32| DialogueLine {
            duration: secs,
            ..DialogueLine::of(l)
        };
        queue.push_lines([
            timed(&crate::lines::MAREN_INTRO_1, 3.0),
            timed(&crate::lines::MAREN_STEP_BEACON1, 2.5),
            timed(&crate::lines::TINKER_INTRO_1, 4.0),
        ]);
        assert_eq!(queue.len(), 3);
        assert_eq!(queue.active_speaker(), Some(CharacterId::Maren));

        // Timed advance: stays on line 1 before duration elapses
        assert!(!queue.step(1.5));
        assert_eq!(queue.len(), 3);
        assert!((queue.current_time - 1.5).abs() < 1e-5);

        // Timed advance: crosses 3.0 s duration -> moves to line 2
        assert!(queue.step(1.6));
        assert_eq!(queue.len(), 2);
        assert!(
            queue
                .current()
                .expect("second line active")
                .text
                .contains("brazier")
        );

        // Manual advance (e.g. A/X button) skips immediately to line 3
        assert!(queue.advance());
        assert_eq!(queue.len(), 1);
        assert_eq!(queue.current_time, 0.0);
        assert_eq!(queue.active_speaker(), Some(CharacterId::Tinker7));

        // Manual advance clears the final line
        assert!(queue.advance());
        assert!(queue.is_empty());
        assert_eq!(queue.active_speaker(), None);

        // Character look-at, idle breathing, and gesture animation while speaking
        let mut chars = CharacterTracker::new();
        let initial_maren = *chars.get(CharacterId::Maren);
        // Move player to the east (+X) of Maren
        let player_head = initial_maren.base_pos + Vec3::new(3.0, 1.6, 0.0);
        let expected_yaw = yaw_toward(initial_maren.base_pos, player_head);

        let speaking_line = DialogueLine::of(&crate::lines::MAREN_DONE_BEACON1);
        for _ in 0..60 {
            chars.step(1.0 / 60.0, player_head, Some(CharacterId::Maren));
        }

        let maren_view = chars.view(CharacterId::Maren, Some(&speaking_line));
        let tinker_view = chars.view(CharacterId::Tinker7, Some(&speaking_line));
        let yaw_err = wrap_angle(maren_view.head_yaw - expected_yaw).abs();
        assert!(
            yaw_err < 0.05,
            "Maren head_yaw should face player head (err={yaw_err})"
        );
        assert!(
            (maren_view.pose.position.y - initial_maren.base_pos.y).abs() > 1e-4,
            "Maren should exhibit idle breathing motion"
        );
        assert!(maren_view.speaking);
        assert!(
            maren_view.gesture > 0.15,
            "Maren should gesture while speaking, got {}",
            maren_view.gesture
        );
        assert_eq!(maren_view.line, Some(speaking_line.text));
        assert!(!tinker_view.speaking);
        assert_eq!(tinker_view.line, None);
        assert!(tinker_view.gesture.abs() < 1e-3);

        // Stopping speech relaxes gesture back toward 0
        for _ in 0..60 {
            chars.step(1.0 / 60.0, player_head, None);
        }
        let relaxed = chars.view(CharacterId::Maren, None);
        assert!(!relaxed.speaking);
        assert!(
            relaxed.gesture < 0.05,
            "gesture should relax when silent, got {}",
            relaxed.gesture
        );
    }

    #[test]
    fn f2_dialogue_replace_lines_resets_queue() {
        let mut queue = DialogueQueue::new();
        let mut first = DialogueLine::of(&crate::lines::MAREN_INTRO_1);
        first.duration = 5.0;
        queue.push_lines([first]);
        queue.step(2.0);
        assert!((queue.current_time - 2.0).abs() < 1e-5);

        queue.replace_lines([DialogueLine {
            duration: 3.0,
            ..DialogueLine::of(&crate::lines::TINKER_WIN_1)
        }]);
        assert_eq!(queue.len(), 1);
        assert_eq!(queue.current_time, 0.0);
        assert_eq!(queue.active_speaker(), Some(CharacterId::Tinker7));
    }
}
