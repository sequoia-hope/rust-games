//! Every line anyone says, in one table: the words shown as subtitles and
//! on the wrist, and (later) recorded, by id. Keep ids stable; edit words
//! freely. `cargo run -p hd_sim --example script` prints the table as JSON
//! for the voice tools.
//!
//! The guide is breezy, helpful, and confirms very dangerous things in
//! passing; the company is petty rather than evil (`docs/DESIGN.md`).

/// Who is speaking.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Speaker {
    /// The orientation lead: a projection in the deck, a voice at the
    /// wrist outside it.
    Guide,
    /// The surveyor in the hut.
    Surveyor,
}

impl Speaker {
    pub const fn name(self) -> &'static str {
        match self {
            Speaker::Guide => "TAMSIN",
            Speaker::Surveyor => "INES",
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

const fn surveyor(id: &'static str, text: &'static str) -> Line {
    Line {
        id,
        speaker: Speaker::Surveyor,
        text,
    }
}

/// The script.
pub const LINES: &[Line] = &[
    guide(
        "arrive.1",
        "Oh good, a person! Welcome to Deck Seven. I'm Tamsin. I do orientation.",
    ),
    guide(
        "arrive.2",
        "Everything in here is made by the deck. It's solid, it's real, and it's on a budget.",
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
        "bow.2",
        "See the balloons? Arrows live over your shoulder. Reach back, close your hand, bring the arrow to the string, pull, and let go.",
    ),
    guide(
        "bow.3",
        "Pop all three. Nobody is timing you. I'm timing you a little.",
    ),
    guide("pop.1", "One."),
    guide("pop.2", "Two. You're a natural. Statistically."),
    guide("pop.3", "Three! Wonderful."),
    guide(
        "rope.1",
        "Now the fun one. There's a supply case up on the gantry and no stairs. Stairs were last year's budget.",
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
    guide("rope.done", "There. You have just outperformed the stairs."),
    guide(
        "rule.1",
        "Last thing, and it's the important one. There's a sample canister on the stand by the arch.",
    ),
    guide(
        "rule.2",
        "Take it out through the arch. To get about, push a thumbstick forward, aim at the floor and let go.",
    ),
    guide(
        "rule.gone",
        "And it's gone. That's the Rule: what the deck makes, the deck keeps. Anything of ours that crosses the threshold is unmade.",
    ),
    guide(
        "rule.3",
        "Completely painless! For canisters. We did have a few misfires with people. Real personnel issues.",
    ),
    guide(
        "rule.4",
        "Anyway! Pop back inside. One more module and then it's lunch.",
    ),
    guide(
        "rule.early",
        "That's gone. It'll be back where the deck keeps it. What the deck makes, the deck keeps; we'll get to that.",
    ),
    guide(
        "arrive.out",
        "Oh, you've found the outdoors! That part's real. Orientation's in here, when you're ready.",
    ),
    guide(
        "guide.hey",
        "That went straight through me. I'm a projection; it's fine. It's also going in your file.",
    ),
    guide(
        "rope.short",
        "It's down! Now bring it in. Keep hauling till it's at your feet.",
    ),
    guide(
        "hint.closer",
        "A bit far? Push a thumbstick forward, aim at the floor and let go. Closer counts.",
    ),
    guide(
        "rope.plain",
        "That was a plain arrow. For one with a line on it, hold the lower thumb button on your bow hand as you reach back.",
    ),
    guide(
        "incident.1",
        "So, the next module is about ladders, and... oh.",
    ),
    guide(
        "incident.2",
        "That was main power. That's fine. Decks have their own... that's not fine, is it.",
    ),
    guide(
        "incident.3",
        "The spill gates fail open when the power drops. Which was a design decision.",
    ),
    guide(
        "incident.4",
        "The river is coming down the old cut into the hollow. There's a survey hut in the hollow, and its light is on.",
    ),
    guide("incident.5", "Go. Take the bow. I know. Just try it."),
    guide(
        "persist.1",
        "You're still holding it. You should not still be holding it. Nobody tell Compliance.",
    ),
    guide(
        "persist.2",
        "I can't seem to follow you out there. Odd; I've never tried. I'm on your wrist, apparently.",
    ),
    guide(
        "river.1",
        "See the log across the water? It used to block the cut. Put a rope arrow in it and haul it back into the mouth.",
    ),
    guide(
        "river.attached",
        "You've got it! Now haul. It's wedged in the gravel, so keep at it.",
    ),
    guide(
        "river.free",
        "It's off the gravel! Keep a hand on that line, or the river takes it back.",
    ),
    guide(
        "river.swing",
        "That's it! The current has it now. Let it swing in!",
    ),
    guide(
        "river.slip",
        "It's getting away! Hand over hand: take it with the other hand before you let go.",
    ),
    guide(
        "river.loose",
        "The line's off. Put another rope arrow in it.",
    ),
    guide(
        "river.lodged",
        "It's in. The cut's blocked. Look at the hollow. Look! It's going down.",
    ),
    // Ines, the surveyor at the hut: met before the incident by anyone
    // who goes out and looks, and heard from as the water comes up.
    surveyor(
        "ines.hello",
        "Morning! You must be the new one. I'm Ines. Mind the cut; it's deeper than it looks.",
    ),
    surveyor(
        "ines.water",
        "Deck Seven? Hello? There's water coming down the cut. A lot of water!",
    ),
    surveyor(
        "ines.step",
        "It's over the step! I'm taking the instruments up on the roof.",
    ),
    surveyor(
        "ines.roof",
        "I'm on the roof now. Whatever you're doing up there, do it faster!",
    ),
    surveyor(
        "ines.near",
        "You're from the deck? It's the cut! Block the mouth of the cut, or all this goes under!",
    ),
    surveyor("ines.hey", "Hey! Mind where you point that thing!"),
    surveyor(
        "ines.thanks",
        "That was you? Thank you. Properly. I owe you a lunch, and the deck owes me an explanation.",
    ),
    surveyor(
        "saved.1",
        "Hey! Up there! That was you? Thank you! Come over to the edge where I can see you!",
    ),
    guide(
        "saved.2",
        "You saved somebody on your first day. That's eleven loyalty points. Ten, after the bow.",
    ),
    guide(
        "saved.3",
        "Main power's still out, though. Which means the other decks are... one thing at a time. Lunch.",
    ),
    guide(
        "lost.1",
        "The hut's gone under. I'm going to log that as weather.",
    ),
    guide(
        "lost.2",
        "Good news: the deck kept a copy of you from a few minutes ago, when the hut was dry. Legal says that's still you. There's a form.",
    ),
    guide(
        "again.1",
        "There you are. Again. The river's back where it was; don't think about it. Go!",
    ),
    // What she says when nothing has happened for a while.
    guide(
        "hint.bow",
        "The bow's on the bench in the deck, under the marker. Pick it up, or point at it, close your hand and flick.",
    ),
    // A hand held at something the gloves will not call.
    guide(
        "gloves.heavy",
        "The gloves only fetch what one hand can carry. Anything bigger wants a rope.",
    ),
    guide(
        "hint.balloons",
        "Reach over your shoulder for an arrow, put its end on the string, draw back and open your hand.",
    ),
    guide(
        "hint.rope",
        "Hold the lower of the two buttons under your bow thumb while you reach back: that's a rope arrow. Then haul on the line.",
    ),
    guide(
        "hint.rule",
        "Take the canister from the stand and carry it out through the arch. A thumbstick forward gets you about.",
    ),
    guide("hint.return", "Come back inside the deck."),
    guide("hint.leave", "Take the bow and go out through the arch."),
    guide(
        "hint.river",
        "Go to the bank by the mouth of the cut, and put a rope arrow in the log across the water.",
    ),
    guide(
        "hint.haul",
        "Take the end of the line by your chest and pull it back. Take it with the other hand before you let go.",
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

/// The Dissolution Incident Form, as the wrist and the panel show it.
pub const FORM_TITLE: &str = "DISSOLUTION INCIDENT FORM 7-C";
pub const FORM_BODY: &str = "To be completed by the reconstituted party.\n\
[ ] The dissolved party was wearing approved footwear.\n\
[ ] The dissolved party had read the Rule.\n\
[ ] The loss was weather.\n\
Point here and pull the trigger to sign.";
pub const FORM_FOOTER: &str = "Signing confirms that you are still you.";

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
}
