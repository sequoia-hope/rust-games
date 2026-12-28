//! Every line anyone says, in one table: the words shown as subtitles and
//! on the wrist, and recorded, by id. Keep ids stable: a recording is
//! found by its line's id and played only while its words are the ones
//! it was made from (`audio/voices/index.json`), so a reworded line
//! babbles until it is recorded again. `cargo run -p hd_sim --example
//! script` prints the table as JSON for the voice tools.
//!
//! The guide is breezy and helpful; the company is petty rather than evil
//! (`docs/DESIGN.md`). Day one has no danger in it and not a word about
//! the Rule: nothing goes wrong on the first day (a test checks every
//! line). An instruction names the thing by what the player can see and
//! says the gesture.

/// Who is speaking.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Speaker {
    /// The orientation lead: a projection in the deck, a voice at the
    /// wrist outside it.
    Guide,
    /// The shuttle's pilot, on the cabin's intercom.
    Pilot,
    /// The clerk at the sign-in desk.
    Clerk,
    /// The cook behind the cafeteria's counter.
    Cook,
}

impl Speaker {
    pub const fn name(self) -> &'static str {
        match self {
            Speaker::Guide => "TAMSIN",
            // Nobody has named these yet: what they are, for now.
            Speaker::Pilot => "PILOT",
            Speaker::Clerk => "DESK",
            Speaker::Cook => "COOK",
        }
    }
}

/// One line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    pub id: &'static str,
    pub speaker: Speaker,
    pub text: &'static str,
}

const fn guide(id: &'static str, text: &'static str) -> Line {
    Line {
        id,
        speaker: Speaker::Guide,
        text,
    }
}

const fn pilot(id: &'static str, text: &'static str) -> Line {
    Line {
        id,
        speaker: Speaker::Pilot,
        text,
    }
}

const fn clerk(id: &'static str, text: &'static str) -> Line {
    Line {
        id,
        speaker: Speaker::Clerk,
        text,
    }
}

const fn cook(id: &'static str, text: &'static str) -> Line {
    Line {
        id,
        speaker: Speaker::Cook,
        text,
    }
}

pub const LINES: &[Line] = &[
    // The pilot, on the way down and on the pad.
    pilot(
        "pilot.1",
        "Morning. That's the Institute, down below us. The glass pavilion by the river is only the top of it. The rest goes down into the hill.",
    ),
    pilot(
        "pilot.2",
        "Stay on your feet if you like. I do this twice a day and nobody has spilled a thing.",
    ),
    pilot(
        "pilot.down",
        "And we're down. Hatch is opening. Mind the ramp.",
    ),
    pilot(
        "pilot.go",
        "To get about, push a thumbstick forward, aim at the ground and let go. Intake is through the glass doors, straight ahead.",
    ),
    // The clerk at the sign-in desk.
    clerk(
        "desk.hail",
        "New arrival? Over here, at the desk! Welcome to the Institute.",
    ),
    clerk(
        "desk.ask",
        "Sign in, please. Close your hand on the pen by the sheet, and put a big X on the sheet in front of you.",
    ),
    clerk(
        "desk.mark",
        "Nearly. An X is two lines that cross. Have another go; the sheet has seen worse.",
    ),
    clerk(
        "desk.close",
        "We'll call that an X. It's whatever I file it as.",
    ),
    clerk(
        "desk.signed",
        "That's an X. You're in the system now. It's a very thorough system.",
    ),
    clerk(
        "desk.watch.1",
        "This is your watch, and it's yours to keep. Don't lose it; there's a form.",
    ),
    clerk(
        "desk.watch.2",
        "Pick it up off the desk and press it to your other wrist. It holds on by itself.",
    ),
    clerk(
        "desk.on",
        "There. Raise it and look: the arrow points to where you're due. That's Deck Seven, archery. Off you go.",
    ),
    clerk(
        "desk.dropped",
        "It's back on the desk. Everybody drops something on day one.",
    ),
    // Deck 7: the bench and the first three balloons.
    guide(
        "arrive.1",
        "Oh good, a person! Welcome to Deck Seven. I'm Tamsin. I do orientation.",
    ),
    guide(
        "arrive.2",
        "Lovely day for it. The range goes on a fair way; we'll start small.",
    ),
    guide(
        "arrive.3",
        "There's a bow on the bench, under the marker. Point at it, close your hand and flick your wrist back. Your gloves fetch small things.",
    ),
    guide(
        "bow.1",
        "Lovely. It stays in your hand, so relax your grip. Squeeze and hold if you ever want rid of it.",
    ),
    guide(
        "door.shut",
        "Don't mind the gate. It shuts itself. Keeps the sheep off the range.",
    ),
    guide(
        "bow.2",
        "See the balloons? Arrows live over your shoulder. Reach back, close your hand, bring the arrow to the string, pull, and let go.",
    ),
    guide(
        "bow.anchor",
        "One trick: pull right back until your hand is at your chin. Every shot. Same pull, same flight. Then only the aim is left to learn.",
    ),
    guide(
        "bow.3",
        "Pop all three. Nobody is timing you. I'm timing you a little.",
    ),
    // Reminders, now and then, when the draw is short or wanders.
    guide(
        "draw.short",
        "That was a short pull. Bring your hand right back to your chin, or the arrow drops early.",
    ),
    guide(
        "draw.short2",
        "To your chin, every shot. Same pull, same flight.",
    ),
    guide(
        "draw.vary",
        "Your pulls are all different lengths. Chin every time, and then only the aim changes.",
    ),
    guide("pop.1", "One."),
    guide("pop.2", "Two. You're a natural. Statistically."),
    guide("pop.3", "Three! Wonderful."),
    // The trail: on into the range.
    guide(
        "trail.1",
        "There's a lot more range than this. Follow the flags down the trail; I'll meet you at the meadow.",
    ),
    guide(
        "trail.2",
        "Thumbstick forward, aim at the ground, let go. Your watch points the way too.",
    ),
    guide(
        "drift.1",
        "These ones won't hold still. The wind brings them across, so aim a little ahead of them. Three, please.",
    ),
    guide(
        "drift.done",
        "Three! You led them. Nobody teaches that; I just did.",
    ),
    guide("drift.next", "Next stop, the big rock. Follow the flags."),
    guide(
        "ledge.1",
        "See the case up on that rock? There are no stairs. Stairs were last year's budget.",
    ),
    guide(
        "rope.2",
        "Your bow hand has two buttons under its thumb. Hold the lower one as you reach back for an arrow. That makes it a rope arrow.",
    ),
    guide(
        "rope.3",
        "Put it in the case, then take the line and haul the case in to your feet, hand over hand.",
    ),
    guide(
        "rope.attached",
        "It's in! Now pull. Use your back. Not literally.",
    ),
    guide(
        "rope.plain",
        "That was a plain arrow. For one with a line on it, hold the lower thumb button on your bow hand as you reach back.",
    ),
    guide(
        "rope.short",
        "It's down! Now bring it in. Keep hauling till it's at your feet.",
    ),
    guide("rope.done", "There. You have just outperformed the stairs."),
    guide(
        "birds.1",
        "Oh! That case was full of birds. Paper ones. Three of them, if you'd be so kind.",
    ),
    guide("bird.1", "One!"),
    guide(
        "bird.2",
        "Two. They're folded by hand, you know. Not by mine.",
    ),
    guide("bird.3", "Three. The rest can fly home."),
    guide(
        "bell.1",
        "Last one, and it's a long one. See the bell up on the ridge? Ring it.",
    ),
    guide("bell.rung", "Listen to that! That's the range, done."),
    // The program ends: the room as it is.
    guide("reveal.1", "And that's the program finished."),
    guide(
        "reveal.2",
        "Same room you walked into. It just does a lot with it.",
    ),
    guide(
        "reveal.3",
        "That's your morning. Lunch is in the cafeteria, off the atrium. Your watch knows the way.",
    ),
    // The cafeteria.
    cook(
        "cook.hail",
        "Next! Tray first. Trays are at the end of the counter.",
    ),
    cook(
        "cook.tray",
        "Chickpeas, tofu, carrots, potatoes, salad. Scoop up a handful of each and tip it onto your tray.",
    ),
    cook(
        "cook.notray",
        "Tray first! Then food. That's the order. I didn't make the order.",
    ),
    cook("cook.splat", "Put, I said. Not throw. Everyone throws."),
    cook(
        "cook.done",
        "That's a lunch! Go and sit at a table by the window, and enjoy it.",
    ),
    cook(
        "cook.early",
        "Sit down first! Tables are by the window. Nobody eats at my counter.",
    ),
    // Lunch, and the end of the day: the guide, from the watch.
    guide("eat.1", "How is it? Don't answer. Chew."),
    guide(
        "eat.2",
        "Everything on that tray was grown here. Mostly here. Near here.",
    ),
    guide(
        "done.1",
        "That's lunch, and that's day one. Well done, you.",
    ),
    guide(
        "done.2",
        "Tomorrow it's Deck Five. Wear something you don't mind getting a little wet.",
    ),
    // Day two, Deck 5: the hands are tentacles.
    guide(
        "deck5.1",
        "Morning! Deck Five. Today you're in the suit. The suit is the lesson.",
    ),
    guide(
        "deck5.2",
        "Have a look at your arms. Go on. Then give them a good shake.",
    ),
    guide(
        "deck5.3",
        "Mining arms. Heavier than they look, aren't they? You'll soon get the hang of them.",
    ),
    guide(
        "deck5.4",
        "Here comes the belt. The shiny rocks are ore. The dull ones are slag. Every rock goes in a bin.",
    ),
    guide(
        "deck5.5",
        "Touch a rock, then squeeze the trigger. The suckers only bite for a moment, so time it.",
    ),
    guide(
        "deck5.6",
        "Ore in the yellow bin on your right. Slag in the grey bin on your left. Let go of the trigger over the bin.",
    ),
    guide(
        "deck5.end",
        "And that's the shift! Not bad at all. Run it again, or call it a day.",
    ),
    // Day three, Deck 6: the Yard. Climbing, falling, the line gun.
    guide(
        "deck6.1",
        "Morning! Deck Six. We call this one the Yard. Today, you go up.",
    ),
    guide(
        "deck6.2",
        "See the yellow holds on the rock? Step right up to it. Close your hand on a hold and pull it down, and up you go. Then reach for the next.",
    ),
    guide(
        "deck6.3",
        "Squeeze the grip to hold on. Open your hand to let go. That's all there is to it.",
    ),
    guide(
        "deck6.letgo",
        "That's high enough for now. Now let go. Both hands. Go on, the deck will catch you.",
    ),
    guide(
        "deck6.fell",
        "There! That's the worst it gets in here, and now you know.",
    ),
    guide(
        "deck6.top",
        "Back on the wall, and this time, go all the way up.",
    ),
    guide(
        "deck6.over",
        "At the top, grab the edge and pull it right down to your waist. That takes you over.",
    ),
    guide(
        "deck6.early",
        "Straight over the top! Well, that was the next thing anyway.",
    ),
    guide(
        "deck6.gun",
        "Now the easy way. Take the line gun from the stand. Point it at the orange plate on the next rock up, and squeeze the trigger.",
    ),
    guide(
        "deck6.hooked",
        "It's in! Keep hold of the gun. The line does the rest.",
    ),
    guide(
        "deck6.refused",
        "The hook only holds in the orange plates. Anywhere else, it just comes back.",
    ),
    guide(
        "deck6.next",
        "One more. There's a plate on the last rock, higher up. Same again.",
    ),
    guide("deck6.me", "Not at me, thank you!"),
    guide(
        "deck6.on",
        "You've had your fall already, so on you go. All the way up.",
    ),
    guide(
        "deck6.far",
        "Good aim, but the line can't get to that one from there. The nearer plate first.",
    ),
    guide(
        "deck6.fall",
        "Down you go! No harm done. Back up when you're ready.",
    ),
    guide(
        "deck6.done",
        "And that's the top of the Yard! Have a look around, you've earned it. Put a hand on the pennant's pole when you've seen enough.",
    ),
    // Remarks at the belt, once each.
    guide(
        "deck5.ore",
        "That's it! Shiny ones on the right. Keep them coming.",
    ),
    guide("deck5.slag", "Slag in the slag bin. Lovely."),
    guide(
        "deck5.wrong",
        "Wrong bin! Shiny on the right. Dull on the left.",
    ),
    guide(
        "deck5.missed",
        "Don't let them ride off the end! Every rock gets sorted.",
    ),
    guide(
        "deck5.faster",
        "You've got the knack. Let's speed things up!",
    ),
    guide(
        "deck5.whiff",
        "Missed! Touch the rock first, then squeeze. Not before.",
    ),
    // Remarks, once each.
    guide(
        "gloves.heavy",
        "The gloves only fetch what one hand can carry. Anything bigger wants a rope.",
    ),
    guide(
        "hint.closer",
        "A bit far? Push a thumbstick forward, aim at the floor and let go. Closer counts.",
    ),
    guide(
        "guide.hey",
        "Oi! That went right past my ear. It's going in your file.",
    ),
    // What is said when nothing has happened for a while.
    pilot(
        "hint.descent",
        "Nothing to do yet but look out of the windows. We're nearly down.",
    ),
    pilot(
        "hint.disembark",
        "Out of the hatch and down the path: thumbstick forward, aim at the ground, let go. The glass doors are straight ahead.",
    ),
    clerk(
        "hint.signin",
        "The pen is on the desk beside the sheet. Close your hand on it, then draw two lines that cross on the sheet.",
    ),
    clerk(
        "hint.watch",
        "The watch is on the desk. Close your hand on it, then press it against your other wrist.",
    ),
    clerk(
        "hint.finddeck",
        "Raise your wrist and look at the watch. Its arrow points the way to Deck Seven. Thumbstick forward to move.",
    ),
    guide(
        "hint.bow",
        "The bow's on the bench, under the marker. Pick it up, or point at it, close your hand and flick.",
    ),
    guide(
        "hint.balloons",
        "Reach over your shoulder for an arrow, put its end on the string, draw back and open your hand.",
    ),
    guide(
        "hint.trail",
        "Follow the flags down the trail. Raise your watch: its arrow points the way.",
    ),
    guide(
        "hint.drift",
        "Aim a little ahead of a balloon, where it's going to be, not where it is.",
    ),
    guide(
        "hint.rope",
        "Hold the lower of the two buttons under your bow thumb while you reach back: that's a rope arrow. Then haul on the line.",
    ),
    guide(
        "hint.haul",
        "Take the end of the line by your chest and pull it back. Take it with the other hand before you let go.",
    ),
    guide(
        "hint.birds",
        "The paper birds are circling over the rock. Lead them, like the balloons.",
    ),
    guide(
        "hint.bell",
        "The bell's up on the ridge, past the rock. Aim high; it's further than it looks.",
    ),
    guide(
        "hint.lunch",
        "Lunch is in the cafeteria, through the atrium on the river side. Follow your watch.",
    ),
    cook(
        "hint.serve",
        "Close your hand in the pan, and tip it out over the tray. One of each. It's a balanced lunch.",
    ),
    guide(
        "hint.eat",
        "Sit at a table, pick something up off your tray, and bring it to your mouth.",
    ),
    guide(
        "hint.climb.wall",
        "Stand right at the rock. Close your hand on a yellow hold and pull it down to your waist. Then reach up for the next with your other hand.",
    ),
    guide(
        "hint.climb.letgo",
        "Open both hands and let go. The deck will catch you.",
    ),
    guide(
        "hint.climb.top",
        "Climb the yellow holds to the edge at the top. Grab the edge and pull it right down to your waist.",
    ),
    guide(
        "hint.climb.gun",
        "Hold the line gun, point it at an orange plate on the rock above you, and squeeze the trigger.",
    ),
    guide(
        "hint.tentacles",
        "Touch a rock with a tentacle, squeeze the trigger, and let go over its bin: shiny on the right, dull on the left.",
    ),
];

/// The line with this id. Panics on an id the table doesn't have: every id
/// in the code is tested against it.
pub fn line(id: &str) -> &'static Line {
    LINES
        .iter()
        .find(|l| l.id == id)
        .unwrap_or_else(|| panic!("no line {id}"))
}

/// How long a line stays up: time to read it, s.
pub fn duration(text: &str) -> f32 {
    (1.4 + 0.052 * text.chars().count() as f32).clamp(2.0, 9.0)
}

/// What the recordings were made from (`tools/voices/render.py` writes
/// it): each clip's length, for holding its line as long as it is said.
const RECORDED: &str = include_str!("../../../audio/voices/index.json");

/// How long line `id`'s recording runs, s, if it has one.
pub fn recorded_secs(id: &str) -> Option<f32> {
    // The index is written one key to a line, sorted: a clip's id at two
    // spaces in, its length on a line of its own below.
    let head = format!("  \"{id}\": {{");
    let lines = RECORDED.lines().skip_while(|l| *l != head).skip(1);
    lines
        .take_while(|l| !l.starts_with("  }"))
        .find_map(|l| l.trim().strip_prefix("\"secs\": "))
        .and_then(|v| v.trim_end_matches(',').parse().ok())
}

/// How long line `l` stays up: long enough to read, and long enough for
/// its recording to be said with a moment after.
pub fn hold(l: &Line) -> f32 {
    duration(l.text).max(recorded_secs(l.id).map_or(0.0, |s| s + 0.4))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_lines_fit_a_subtitle() {
        for (k, l) in LINES.iter().enumerate() {
            assert!(
                LINES[..k].iter().all(|o| o.id != l.id),
                "{} is there twice",
                l.id
            );
            assert!(l.text.len() <= 140, "{} is too long to read", l.id);
            assert!(l.text.is_ascii(), "{}: the panel's font is ASCII", l.id);
        }
    }

    #[test]
    fn every_line_is_held_as_long_as_its_recording() {
        let clips = RECORDED.matches("\"secs\": ").count();
        let found = LINES
            .iter()
            .filter(|l| recorded_secs(l.id).is_some())
            .count();
        assert_eq!(found, clips, "every recording's length is read");
        for l in LINES {
            if let Some(s) = recorded_secs(l.id) {
                assert!(s > 0.2 && hold(l) >= s, "{}: {s} s", l.id);
            }
        }
    }

    #[test]
    fn day_one_says_nothing_of_the_rule_or_of_anything_going_wrong() {
        for l in LINES {
            let text = l.text.to_lowercase();
            for word in [
                "rule",
                "threshold",
                "unmade",
                "unmake",
                "dissol",
                "misfire",
                "power",
                "danger",
                "emergency",
                "treadmill",
                "vegan",
            ] {
                assert!(!text.contains(word), "{} says \"{word}\"", l.id);
            }
        }
    }
}
