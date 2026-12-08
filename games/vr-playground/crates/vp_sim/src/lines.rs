//! Every line the characters speak: one table, so the same words are shown
//! as subtitles, read on the wrist, and recorded as voice clips.
//!
//! `cargo run -p vp_sim --example script` prints the table as JSON for the
//! voice tools (`tools/voices/`), which record `audio/voices/<id>.wav` from
//! it. A line's `id` names its clip, so ids are stable: edit a line's text
//! and its clip is recorded again; rename it and the old clip is orphaned.
//!
//! **Maren Ridgekeeper** has kept Beacon Ridge's beacons for thirty years.
//! Tonight a storm is closing over the pass, a supply glider carrying
//! medicine for the valley village is circling blind in the clouds, and her
//! knee has given out, so the player climbs for her. Weathered and warm, dry
//! about her own troubles, proud of the old ways, a little lonely up there.
//!
//! **Tinker-7** is Relay Depot's maintenance unit: earnest, chipper, and
//! anxious, because the malfunctioning drones are its coworkers. They are
//! only ever switched off, never harmed, and it apologises for the mess.
//!
//! Punctuation shapes the recorded delivery: commas and periods carry most
//! lines, and `!` is kept for real peaks.

use crate::minigame::CharacterId;

/// How a line is delivered: each mood is recorded from its own reference
/// clip of the same voice (`tools/voices/voices.json`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mood {
    // Maren's.
    Warm,
    Urgent,
    Proud,
    Wry,
    // Tinker-7's (and `Proud`).
    Chipper,
    Anxious,
    Apologetic,
}

impl Mood {
    /// Its name in `lines.json`.
    pub const fn name(self) -> &'static str {
        match self {
            Mood::Warm => "warm",
            Mood::Urgent => "urgent",
            Mood::Proud => "proud",
            Mood::Wry => "wry",
            Mood::Chipper => "chipper",
            Mood::Anxious => "anxious",
            Mood::Apologetic => "apologetic",
        }
    }
}

/// One spoken line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Line {
    /// Stable kebab-case id: its clip is `audio/voices/<id>.wav`.
    pub id: &'static str,
    pub who: CharacterId,
    pub mood: Mood,
    pub text: &'static str,
}

impl Line {
    /// How long its subtitle stays up, s: about 2.5 words a second, plus a
    /// beat, never under 2.5 s.
    pub fn secs(&self) -> f32 {
        let words = self.text.split_whitespace().count() as f32;
        (words / 2.5 + 0.8).max(2.5)
    }

    /// Its index in [`ALL`] (which names its voice clip's slot).
    pub fn index(&self) -> usize {
        index_of(self.id).expect("every line is in the table")
    }
}

/// The index in [`ALL`] of the line `id`.
pub fn index_of(id: &str) -> Option<usize> {
    ALL.iter().position(|l| l.id == id)
}

/// The line `id`.
pub fn get(id: &str) -> Option<&'static Line> {
    ALL.iter().find(|l| l.id == id)
}

/// `CharacterId` as `lines.json` names it.
pub const fn who_name(who: CharacterId) -> &'static str {
    match who {
        CharacterId::Maren => "maren",
        CharacterId::Tinker7 => "tinker7",
    }
}

/// The table as JSON (`{"clips": [{"id", "who", "mood", "text"}, ...]}`),
/// for `tools/voices/`.
pub fn to_json() -> String {
    let esc = |s: &str| {
        let mut o = String::with_capacity(s.len() + 2);
        for c in s.chars() {
            match c {
                '"' => o.push_str("\\\""),
                '\\' => o.push_str("\\\\"),
                '\n' => o.push_str("\\n"),
                c => o.push(c),
            }
        }
        o
    };
    let mut out = String::from("{\n  \"clips\": [\n");
    for (k, l) in ALL.iter().enumerate() {
        out.push_str(&format!(
            "    {{\"id\": \"{}\", \"who\": \"{}\", \"mood\": \"{}\", \"text\": \"{}\"}}{}\n",
            l.id,
            who_name(l.who),
            l.mood.name(),
            esc(l.text),
            if k + 1 < ALL.len() { "," } else { "" }
        ));
    }
    out.push_str("  ]\n}\n");
    out
}

/// Defines each line as a `const` and lists them all in [`ALL`], so no line
/// can be spoken that the table (and the voice tools) do not know.
macro_rules! lines {
    ($($name:ident = $id:literal, $who:ident, $mood:ident, $text:literal;)*) => {
        $(
            pub const $name: Line = Line {
                id: $id,
                who: CharacterId::$who,
                mood: Mood::$mood,
                text: $text,
            };
        )*
        /// Every line, in script order.
        pub const ALL: &[Line] = &[$($name),*];
    };
}

lines! {
    // ── Maren: Beacon Ridge ─────────────────────────────────────────────
    // Arriving, before the game.
    MAREN_INTRO_1 = "maren-intro-1", Maren, Warm,
        "There you are. Thirty years I've kept these beacons, and tonight of all nights, my knee gives out.";
    MAREN_INTRO_2 = "maren-intro-2", Maren, Urgent,
        "There's a supply glider up in that storm, carrying medicine for the village. It can't find the landing field without the beacons.";
    MAREN_INTRO_3 = "maren-intro-3", Maren, Warm,
        "So you'll climb, and I'll talk. Take the bow from the bench when you're ready.";
    MAREN_INTRO_4 = "maren-intro-4", Maren, Wry,
        "And if it's all too much, the glowing door behind you goes back to the hub. No shame in it. Much.";
    // Picking up the bow.
    MAREN_START_1 = "maren-start-1", Maren, Warm,
        "That's it. She's an old bow, but she's honest.";
    MAREN_START_2 = "maren-start-2", Maren, Warm,
        "Lose track, and you can look at the back of your wrist, or tap me on the shoulder. I'll say it again.";
    // The next step, said again on a tap and shown on the wrist.
    MAREN_STEP_BOW = "maren-step-bow", Maren, Warm,
        "Take the bow from the bench to begin. To leave, walk through the glowing door behind the start.";
    MAREN_STEP_BEACON1 = "maren-step-beacon1", Maren, Warm,
        "Reach over your shoulder for an arrow. Hold its tip in the brazier until it burns, then shoot the watchtower beacon.";
    MAREN_STEP_DRAWBRIDGE = "maren-step-drawbridge", Maren, Warm,
        "Hold the glowing button under your bow-hand thumb as you take an arrow. That's a rope arrow. Shoot the top of the raised bridge, then pull the rope toward you, hand over hand.";
    MAREN_STEP_BEACON2 = "maren-step-beacon2", Maren, Warm,
        "Cross the drawbridge. Light an arrow in the fire pit there, then shoot the beacon on top of the rock pillar.";
    MAREN_STEP_ZIPLINE = "maren-step-zipline", Maren, Warm,
        "From the cliff edge, shoot a rope arrow down at the post on the landing field. The glowing button under your bow-hand thumb. Then grab the line with both hands, and ride it down.";
    MAREN_STEP_LANDING = "maren-step-landing", Maren, Urgent,
        "Light an arrow in the fire pit on the landing field, then shoot both landing beacons beside the strip.";
    MAREN_STEP_WON = "maren-step-won", Maren, Warm,
        "To go again, open the menu and choose Restart. Or walk through the glowing door to go back to the hub.";
    // A step done.
    MAREN_DONE_BEACON1 = "maren-done-beacon1", Maren, Proud,
        "Look at her burn. First time in thirty years I didn't light that one myself.";
    MAREN_DONE_DRAWBRIDGE = "maren-done-drawbridge", Maren, Proud,
        "Latched. My father built that bridge, and it still comes down sweet as anything.";
    MAREN_DONE_BEACON2 = "maren-done-beacon2", Maren, Proud,
        "Two lit! They'll see that one from the village. They'll know we're working.";
    MAREN_RIGGED = "maren-rigged", Maren, Urgent,
        "Line's anchored. Grab it with both hands and go. Your bow rides on your back.";
    MAREN_RIDE = "maren-ride", Maren, Wry,
        "Down you go! Hold on, and don't look at the gorge. Or do. It's lovely.";
    MAREN_LANDING_ONE = "maren-landing-one", Maren, Urgent,
        "One side of the strip is burning. Now the other, quick.";
    // Winning.
    MAREN_WIN_1 = "maren-win-1", Maren, Proud,
        "Both landing beacons, burning bright. Hear that? The glider's coming in.";
    MAREN_WIN_2 = "maren-win-2", Maren, Warm,
        "She's down, safe. Look at the valley, all those lanterns. That's the village, saying thank you.";
    // The storm: the timer.
    MAREN_GLIDER_HEARD = "maren-glider-heard", Maren, Wry,
        "Hear that drone up in the cloud? That's the glider. Poor pilot can't see her own hands.";
    MAREN_STORM_1 = "maren-storm-1", Maren, Urgent,
        "Feel the wind turn? The storm's coming down the pass. We've time, but not a lot.";
    MAREN_STORM_2 = "maren-storm-2", Maren, Urgent,
        "Snow's thickening, and the glider's still circling. Keep going.";
    MAREN_STORM_3 = "maren-storm-3", Maren, Urgent,
        "It's nearly on us. Whatever's left, light it now!";
    MAREN_TURNED_BACK_1 = "maren-turned-back-1", Maren, Warm,
        "That's it. The storm's closed the pass, and the glider's had to turn back.";
    MAREN_TURNED_BACK_2 = "maren-turned-back-2", Maren, Warm,
        "Don't hang your head. They'll try again, and so will we. Open the menu and choose Restart when you're ready.";
    // Maren arriving at each part of the ridge, ahead of you.
    MAREN_ARRIVE_WATCHTOWER = "maren-arrive-watchtower", Maren, Warm,
        "Back at the watchtower. Thirty years, and it still feels like home.";
    MAREN_ARRIVE_MID = "maren-arrive-mid", Maren, Wry,
        "There. I took the long way round, knee and all. Don't tell anyone.";
    MAREN_ARRIVE_FIELD = "maren-arrive-field", Maren, Wry,
        "I came down the goat path, mostly sitting. Right. The landing field.";
    // Shots near the target, and far off it.
    MAREN_CLOSE_1 = "maren-close-1", Maren, Warm,
        "Close. Breathe out, then let it go.";
    MAREN_CLOSE_2 = "maren-close-2", Maren, Warm,
        "Nearly. Same again, a hair to the side.";
    MAREN_CLOSE_3 = "maren-close-3", Maren, Warm,
        "Oh, that kissed it. Again.";
    MAREN_MISS_1 = "maren-miss-1", Maren, Wry,
        "Well. The mountain had that coming.";
    MAREN_MISS_2 = "maren-miss-2", Maren, Wry,
        "That one's for the crows.";
    MAREN_MISS_3 = "maren-miss-3", Maren, Wry,
        "Don't fret. My first season, I shot my own hat.";
    MAREN_UNLIT_1 = "maren-unlit-1", Maren, Warm,
        "Dead on! Shame it wasn't burning. Light the tip in the fire first.";
    MAREN_UNLIT_2 = "maren-unlit-2", Maren, Wry,
        "Lovely shot. Now try it with fire on the end.";
    MAREN_PRAISE_1 = "maren-praise-1", Maren, Proud,
        "Ha! Right in the coals.";
    MAREN_PRAISE_2 = "maren-praise-2", Maren, Proud,
        "Beautiful. My old teacher would have wept.";
    MAREN_PRAISE_3 = "maren-praise-3", Maren, Proud,
        "Now that's a shot.";
    // A while without progress: a memory, then the step.
    MAREN_IDLE_1 = "maren-idle-1", Maren, Wry,
        "My mother lit these with a flint and a bad temper. I kept the temper.";
    MAREN_IDLE_2 = "maren-idle-2", Maren, Warm,
        "Thirty winters up here. You learn the wind's moods, like an old friend's.";
    MAREN_IDLE_3 = "maren-idle-3", Maren, Warm,
        "The pilot's called Ines. She's landed on that field in worse weather. Not much worse.";
    MAREN_IDLE_4 = "maren-idle-4", Maren, Wry,
        "No hurry. Well. Some hurry.";
    // Things found along the way.
    MAREN_DAMPER = "maren-damper", Maren, Proud,
        "Draft damper's open. That keeps the brazier roaring, wind or no wind.";
    MAREN_DRAWER = "maren-drawer", Maren, Wry,
        "My supply drawer. Take whatever helps. Leave the biscuits.";
    MAREN_GLOVES = "maren-gloves", Maren, Proud,
        "You pulled that torch clean off the crag. Thirty years, and I've never seen that.";
    MAREN_BARRICADE = "maren-barricade", Maren, Warm,
        "The brush barricade's gone up. Trail's clear, and it smells like autumn.";

    // ── Tinker-7: Relay Depot ───────────────────────────────────────────
    TINKER_INTRO_1 = "tinker-intro-1", Tinker7, Chipper,
        "Oh! A visitor. Hello. I am Tinker-7, maintenance unit for Relay Depot.";
    TINKER_INTRO_2 = "tinker-intro-2", Tinker7, Apologetic,
        "Please excuse the mess. The security drones caught a bad update, and they've locked up all our gear.";
    TINKER_INTRO_3 = "tinker-intro-3", Tinker7, Anxious,
        "They're my coworkers, you understand. We only switch them off, gently. Nobody gets hurt.";
    TINKER_INTRO_4 = "tinker-intro-4", Tinker7, Chipper,
        "The pistol is on the workbench, whenever you're ready. The glowing door behind you goes back to the hub.";
    TINKER_START_1 = "tinker-start-1", Tinker7, Anxious,
        "Here they come! And the pistol starts empty. I'm so sorry.";
    TINKER_START_2 = "tinker-start-2", Tinker7, Chipper,
        "If you forget a step, look at the back of your wrist, or tap my chassis. I love repeating myself.";
    TINKER_STEP_PISTOL = "tinker-step-pistol", Tinker7, Chipper,
        "Take the pistol from the workbench to begin. To leave, walk through the glowing door behind the start.";
    TINKER_STEP_LOCKERS = "tinker-step-lockers", Tinker7, Chipper,
        "Reach over your shoulder for a magazine, push it up into the grip, and pull the slide back. Then shoot the padlocks off both cabinets.";
    TINKER_STEP_POWER = "tinker-step-power", Tinker7, Chipper,
        "Flip the breaker lever up, then turn the coolant valve until it's open.";
    TINKER_STEP_WAVES = "tinker-step-waves", Tinker7, Anxious,
        "Switch the drones off. When one glows, it's about to fire a slow orb. Step aside, or shoot the orb down.";
    TINKER_STEP_CARRIER = "tinker-step-carrier", Tinker7, Anxious,
        "Shoot the carrier drone's three glowing weak points.";
    TINKER_STEP_WON = "tinker-step-won", Tinker7, Chipper,
        "To go again, open the menu and choose Restart. Or walk through the glowing door to go back to the hub.";
    TINKER_STUNNED = "tinker-stunned", Tinker7, Apologetic,
        "Shield overloaded! Rebooting the wave. That one's on me, I should have warned you.";
    TINKER_LOCKERS = "tinker-lockers", Tinker7, Proud,
        "Both cabinets open! Spare magazines inside. Next, the breaker lever, and the coolant valve.";
    TINKER_POWER = "tinker-power", Tinker7, Proud,
        "Relay power restored! Hear that hum? That's the valley's radio coming back on.";
    TINKER_WAVE1 = "tinker-wave1", Tinker7, Anxious,
        "Wave one is resting. Oh no, three patrol units, coming in fast. Watch for their charge glow!";
    TINKER_WAVE2 = "tinker-wave2", Tinker7, Anxious,
        "Patrols are resting. And that rumble is the heavy carrier. Aim for its three glowing weak points.";
    TINKER_CARRIER_DOWN = "tinker-carrier-down", Tinker7, Proud,
        "The carrier is offline! Now the cabinets and the power, and the depot is ours again.";
    TINKER_WIN_1 = "tinker-win-1", Tinker7, Proud,
        "All drones offline, and relay power is steady. You saved the whole depot!";
    TINKER_WIN_2 = "tinker-win-2", Tinker7, Chipper,
        "When they reboot, they'll be themselves again. I'll tell them you were very gentle.";
    TINKER_DOWN_1 = "tinker-down-1", Tinker7, Apologetic,
        "Sorry, Unit Twelve. Just a little nap.";
    TINKER_DOWN_2 = "tinker-down-2", Tinker7, Chipper,
        "Gently does it. Good shot.";
    TINKER_DOWN_3 = "tinker-down-3", Tinker7, Anxious,
        "One more resting. Thank you for being careful with them.";
    TINKER_IDLE_1 = "tinker-idle-1", Tinker7, Chipper,
        "Fun fact. I have swept this courtyard forty thousand times. It is still dusty.";
    TINKER_IDLE_2 = "tinker-idle-2", Tinker7, Anxious,
        "No pressure! Except the drones. And the relay. Some pressure.";
    TINKER_IDLE_3 = "tinker-idle-3", Tinker7, Apologetic,
        "I would help, but my arms are only rated for brooms.";
}

/// Alternates for moments that come round again: one is picked at a time,
/// never the same one twice running (`Sim::pick_line`).
pub const MAREN_CLOSE: &[Line] = &[MAREN_CLOSE_1, MAREN_CLOSE_2, MAREN_CLOSE_3];
pub const MAREN_MISS: &[Line] = &[MAREN_MISS_1, MAREN_MISS_2, MAREN_MISS_3];
pub const MAREN_UNLIT: &[Line] = &[MAREN_UNLIT_1, MAREN_UNLIT_2];
pub const MAREN_PRAISE: &[Line] = &[MAREN_PRAISE_1, MAREN_PRAISE_2, MAREN_PRAISE_3];
pub const MAREN_IDLE: &[Line] = &[MAREN_IDLE_1, MAREN_IDLE_2, MAREN_IDLE_3, MAREN_IDLE_4];
pub const TINKER_DOWN: &[Line] = &[TINKER_DOWN_1, TINKER_DOWN_2, TINKER_DOWN_3];
pub const TINKER_IDLE: &[Line] = &[TINKER_IDLE_1, TINKER_IDLE_2, TINKER_IDLE_3];

/// Lines for beats the simulation does not play yet (the storm timer, the
/// glider turning back, the landing field's two beacons, Maren arriving at
/// the field): written for Beacon Ridge's rework, recorded with the rest.
pub const NOT_YET_SPOKEN: &[Line] = &[
    MAREN_GLIDER_HEARD,
    MAREN_STORM_1,
    MAREN_STORM_2,
    MAREN_STORM_3,
    MAREN_TURNED_BACK_1,
    MAREN_TURNED_BACK_2,
    MAREN_LANDING_ONE,
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn ids_are_unique_and_kebab_case() {
        let mut seen = HashSet::new();
        for l in ALL {
            assert!(seen.insert(l.id), "duplicate id {}", l.id);
            assert!(
                l.id.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
                "{}",
                l.id
            );
            let prefix = match l.who {
                CharacterId::Maren => "maren-",
                CharacterId::Tinker7 => "tinker-",
            };
            assert!(l.id.starts_with(prefix), "{}", l.id);
        }
    }

    #[test]
    fn moods_belong_to_their_speaker() {
        for l in ALL {
            let ok = match l.who {
                CharacterId::Maren => {
                    matches!(l.mood, Mood::Warm | Mood::Urgent | Mood::Proud | Mood::Wry)
                }
                CharacterId::Tinker7 => matches!(
                    l.mood,
                    Mood::Chipper | Mood::Anxious | Mood::Proud | Mood::Apologetic
                ),
            };
            assert!(ok, "{}: {:?}", l.id, l.mood);
        }
    }

    #[test]
    fn lines_are_speakable() {
        for l in ALL {
            // About 2.7 words a second spoken: nine seconds at most.
            let words = l.text.split_whitespace().count();
            assert!(words <= 34, "{} is {words} words", l.id);
            assert!(!l.text.contains("Press"), "{}: no button names", l.id);
            assert!(!l.text.contains("Start button"), "{}", l.id);
            assert!(l.secs() >= 2.5);
        }
    }

    #[test]
    fn the_json_lists_every_line() {
        let j = to_json();
        for l in ALL {
            assert!(j.contains(&format!("\"id\": \"{}\"", l.id)), "{}", l.id);
        }
        assert_eq!(j.matches("\"id\":").count(), ALL.len());
        assert!((70..=110).contains(&ALL.len()), "{} lines", ALL.len());
    }
}
