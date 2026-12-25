# Holodeck: play-tests

The chapter is played before anyone wears it (DECISIONS H8). Two kinds of
player use the same harness, `holodeck-quest-play`: scripts that must
keep working (`playtests/*.txt`, run by `cargo nextest run -p hd_quest
--test playthrough`), and agents that have not read the code, playing
blind and writing up where they were lost. This file is what the blind
rounds found and what was changed for it.

## How a blind round is run

`playtests/BLIND.md` is everything a blind player is told. Each player
gets a frozen copy of the binary, a persona, an aim (`skill`, degrees of
scatter) and a seed; it plays one verb a turn, writes one line of notes
before each verb (what it believes it is supposed to do, and how it
feels), and afterwards a report in ten fixed sections with five scores.
A designer agent then reads the reports and may read the design
documents; the players may not. Nothing a blind player writes is taken as
true about the code: every finding below was reproduced with the harness
before anything was changed, and several turned out to be the harness's
own (listed last).

The four personas, the same every round so that rounds compare:

| | Persona | Aim scatter |
|---|---|---|
| P1 | careful first-timer: listens to every word, follows literally, anxious under a clock | 3.5° |
| P2 | impatient gamer: acts before the guide finishes, skips tutorials | 1.5° |
| P3 | explorer: goes where not told, takes things out early, shoots the wrong things | 2.5° |
| P4 | distracted and slow: half-listens, fumbles, lets a timer run out | 4.0° |

## Round 1 (2026-12-08, the first playable build)

| | Ending | Game time | Knew my goal | Knew how | Actions mattered | Ending earned | Would play on |
|---|---|---|---|---|---|---|---|
| P1 | hut saved | 3:19 | 4 | 3 | 4 | 4 | 4 |
| P2 | hut saved | 2:01 | 2 | 3 | 4 | 3 | 4 |
| P3 | hut saved | 3:14 | 3 | 3 | 3 | 4 | 4 |
| P4 | ran out of turns in the lessons | 2:33 | 3 | 2 | 3 | 1 | 4 |

What worked, in all four reports: the Rule taught by losing something at
the arch; the power going and the bow coming out whole ("Nobody tell
Compliance"); the log swinging into the cut and the hollow draining;
Tamsin's voice. All four would play the next chapter.

What did not, and what was done:

| Found | Who | Change |
|---|---|---|
| Shaky aim spent a third of the session missing the far balloon and the case; shots from the pad hit the gantry's lip | P1, P3, P4 (P4 never got past it) | Case bigger and on the gantry's near corner, balloons nearer, a rope arrow's own cone, help that grows with each miss and never touches a first shot (H12) |
| "The lower button under your bow thumb": which button? | P1 | "Your bow hand has two buttons under its thumb. Hold the lower one…" |
| A plain arrow in the case: no word that it was the wrong arrow | P3, P4 | Tamsin says so, once (`rope.plain`) |
| Nobody taught teleporting before "take it outside" | P1 | The line that sends the player out now says how to get about |
| "The bench beside you" said to someone at the river; no reaction to leaving mid-lesson | P2, P3, P4 | The bench is "under the marker"; leaving early gets a remark and the lesson waits (`arrive.out`, H13) |
| The person on the hut's porch: unnamed, silent, hidden under the roof | P2, P3, P4 | She is Ines: a porch clear of the roof, a hello on the fair day, calls as the water rises, onto the roof with her instruments |
| "Pop back inside" said to someone already inside; 20 s stuck waiting | P2 | Not said to anyone inside; the wrist reads "Stand by." |
| A rusher reached the river thinking the log was a bridge: nobody had mentioned the flood | P2 | Out with the bow, the hut is told before the log |
| The haul was a formality: pull ten times | replaying the scripted expert | The log is wedged, comes free, and the river takes line back through open hands; cannot be lost, can be slow (H11) |
| After the thank-you: silence, no way to tell it was over | P1, P2, P3 | Ines calls the player down and has a word there; the day's card with times and "Play it again" (H14) |
| Shooting the guide or Ines: nothing | P2, P3 | Each has one line for it |
| Half a minute of talk indoors before "Go", about water nobody could see from there | P1, and the round's designer | What and where, then "Go"; why the gates opened is said on the way to the bank |
| The seconds after the last haul, the log drifting in and nobody saying anything | P2, P3 | "The current has it now. Let it swing in!" |
| "Its light is on", and no light | P1, P3 | A lantern under the hut's eave |
| Captions over the thing being aimed at | P1, P3 | The panel sits wholly below eye level, beside the gaze |
| "Nearest first" for the balloons, which nothing enforced | P1 | Cut |
| White gaps under the land at the hollow | P4 | The ground goes down as far as the hollow does |
| A hand pushed through the wall could teleport out, and a bow pushed through it was unmade | found reproducing P3's "walked through a wall" | No arc from a hand the eye cannot see; only the arch is the threshold (H15) |

The harness's own faults, fixed in `body.rs` and not the game's: the
menu's lines were not listed and could not be picked (`pick`); `go
<place>` stopped short of floor markers and left the gaze on the floor;
`go ahead` went looking for a door; the river's posts and the person on
the porch were not named; the room was still "a glowing grid" after the
power went.

Not changed: the first words still arrive at a talking pace (P2 and P4
found the waits long; a person in the headset hears a voice, a blind
agent pays a turn to wait); the rope's end is a ball to grab, which in a
flat picture half a metre from the face looks huge.

## Round 2 (2026-12-08, with round 1's changes)

| | Ending | Game time | Knew my goal | Knew how | Actions mattered | Ending earned | Would play on |
|---|---|---|---|---|---|---|---|
| P1 | hut saved | 3:37 | 4 | 3 | 5 | 4 | 5 |
| P2 | hut saved | 2:59 | 3 | 4 | 4 | 4 | 4 |
| P3 | hut saved | 3:25 | 4 | 3 | 3 | 4 | 5 |
| P4 | hut lost once, form signed, then saved | 7:17 | 4 | 2 | 3 | 3 | 4 |
| mean (round 1) | | | 3.75 (3.0) | 3.0 (2.75) | 3.75 (3.5) | 3.75 (3.0) | 4.5 (4.0) |

All four finished; the shakiest aim, who never left the lessons in round
1, roped the case first time and was the first blind player to lose the
hut, sign the form and go again. The round's designer compared it with
round 1 problem by problem: 11 gone, 11 still there, 1 worse, 1 not met.

Gone: the case that could not be hit; the plain arrow nobody named; the
menu that could not be picked; the missing ending; the unnamed stranger;
"pop back inside" to someone inside; floor markers that could not be
stood on.

Worse, and new, and what was done:

| Found | Who | Change |
|---|---|---|
| The bow fell out of the hand while hauling, without a word | P2, P4 | Real, and in the simulation: the bow hand, taking its turn on the line and missing it, was squeezing long enough to "drop the bow". A squeeze beside a hauling line no longer drops it (playground P30); reproduced with P4's verbs, then tested |
| "Come down and meet me properly", and no way down | P1, P2 (worse than round 1) | "Come over to the edge where I can see you"; said only to someone who is not already beside her |
| Ines silent to someone standing next to her during the flood | P1 | She tells them what would stop it (`ines.near`) |
| The case hauled off the gantry short of the pad: nothing said, lesson stuck | P2, P3, P4 | The lesson is "haul it in to your feet", wherever the player stands; a case lying short gets a word (`rope.short`) |
| Arrows past the guide and Ines still unremarked | P3 | The check follows the arrow's flight past them, not where it stuck |
| Movement taught only at the Rule | P1, P4 | Three misses at the balloons: "A bit far? … Closer counts." (`hint.closer`) |
| The day's card cut its last line short, and after a lost hut showed the lost try's water | P1-P4 | Card resized, numbers reset by the form, forms signed counted |
| The form's boxes did nothing | P4 | They tick |
| Rain fell through the concourse roof | P3 | None is drawn under it |
| A gloves remark while aiming at the case | found replaying P4 | Not while an arrow is on the string |

The harness's own: things on the floor could not be reached (it bends
now); `go` into or out of the deck went at the wall, not the arch;
`look balloon` did not find `balloon-1`; a tilted head stayed tilted
through `look left`.

Still there, and left: no word on which way an arrow missed; the first
lines arrive at talking pace; the line's loose end hangs where the arrow
was loosed and does not follow a teleport (it is the playground's rope;
"to your feet" removes the reason to walk away from it); putting the bow
back on the bench afterwards earns nothing; the gloves' refusal of the
case is explained only to a hand that points for most of a second.

## Day one (2026-12-09): scripts only, no blind round yet

Level 1 has been played by two scripts and by nobody blind. The scripts
were written from what the pilot, the clerk and the guide say and what
the watch shows, a verb at a time, and neither needed a step the game
does not tell a player to take.

| | Verbs | Game time | Ends | Of note |
|---|---|---|---|---|
| `arrival.txt` (aim scatter 0.6) | 35 | 2:26 | `DayDone` | no hint line heard; three arrows, three balloons; the watch on the left wrist |
| `arrival-fumbler.txt` (3.0) | 57 | 3:01 | `DayDone` | tries to teleport in the air (no arc comes: the body says so and nothing in the game does); a scribble before the X ("Nearly. An X is two lines that cross", `desk.mark`); drops the watch and has it put back (`desk.dropped`); wanders to Deck 5's door; six arrows for three balloons |

What the scripts cannot say and a blind round should: whether "put a big
X on the sheet" is enough to make someone draw two strokes; whether
anyone raises the watch without being told twice; whether the arrow's
"left and a little behind you" is followed or fought; what a player
makes of the people. The harness is ready for it: `stroke`, `bring` and
`follow` are motor verbs, and `playtests/BLIND.md` needs only its first
paragraph changed to start in the shuttle.

## Day one, round 1 blind (2026-12-09)

Four fresh players (the same four personas) played from the shuttle,
told only `playtests/BLIND.md`. All four reached the end of day one; two
carried on into the rope lesson and the Deck 7 chapter behind it.

| | Ending | Day one took | Knew my goal | Knew how | Actions mattered | Ending earned | Would play on |
|---|---|---|---|---|---|---|---|
| P1 | day one, then on: hut saved | 2:19 | 3 | 2 | 4 | 4 | 5 |
| P2 | day one | 1:15 | 3 | 3 | 2 | 1 | 3 |
| P3 | day one | 2:25 | 4 | 3 | 3 | 2 | 4 |
| P4 | day one, then on: out of turns at the river | 2:35 | 2 | 2 | 3 | 2 | 4 |

What they said worked: the pavilion as a place ("sunlit glass pavilion",
"the holodeck illusion against the grid"), Tamsin, the clerk's dryness,
the deck turning into open country. What it lacked for them: stakes (it
is a day on which nothing goes wrong, by the owner's brief), and anything
to do once the three balloons were popped.

Reproduced with the harness and changed (DECISIONS H33):

| Found | By | Was | Now |
|---|---|---|---|
| The day's card never seen | P2, P3 | it opened while they were mid-teleport, was left behind like the menu, and never came back; they went looking for lunch | the card comes along after a teleport, and the menu has "How the day went" once a day is done (`the_days_card_comes_along_and_can_be_had_again`) |
| "Go and find lunch" | P2, P3 | read as a quest: a cafeteria to find | "That's you finished for today. Rope work tomorrow." |
| "It's yours for as long as you're ours" | P1, P2 | read as ominous, on a day that must not hint at anything | "This is your watch, and it's yours to keep." |
| Landed, and locked in | all four | the cabin hung a hand's breadth over the pad for four seconds before the bump (24 s, cubic ease), and the harness called it "on the ground" | 16 s, a shorter ease, moving until it is down; the harness says "on the ground" only after the bump |
| The way to Deck 7 | P1, P2, P4 | the watch's arrow was followed to a glass wall and to Deck 6: nothing in the atrium says where the decks are | a "DECK 7" board over the atrium's open side onto the covered walk |
| Deck 7's door, shut, says nothing | P2 (went straight there, unsigned) | a lit cyan 7 that did nothing | to someone with no watch: numeral unlit, red bars, "INTAKE FIRST" |
| The gantry floats | P1, P3, P4 | a shelf in the air with a stub under it | two struts to the wall (in the room; in the place it stands on legs) |
| The card's choices look like its facts | P1 (picture) | plain lines | choices marked `>` |

Seen and left:

- **Arrows missing a balloon at 0.6 to 3 m** (P1 five times, P3 twice):
  the scripted body aims from the eye and looses from the bow, which at
  arm's length is a different line. A harness fault, to mend before the
  next round; a person aims with their own hands.
- **Silence after a step** (P4): a blind player's clock moves only when
  they act, so a two-second pause before the next line is a wasted turn.
  In a headset it is two seconds.
- **Tutorial lines after the fact** (P2): "Lovely. It stays in your
  hand" to empty hands, the teleport lesson to someone who has
  teleported. H13 (a remark never costs an instruction) queues them; a
  later pass should drop an instruction whose deed is already done.
- **`go desk` behind the desk, `sign` at the sheet** (P3, P4): the
  harness's, not the game's.
- **Nothing reacts once the day is done** (P2, P3): the desk, Ines and
  the other decks have one beat each. Wanted, and waits for the owner's
  story.
- The designer's ten proposals also covered the Deck 7 chapter (the
  river's "let it swing in", Ines's ending): kept for when that chapter
  is next worked on.

## Day one rebuilt, round 2 blind (2026-12-10)

The same four personas, told only `playtests/BLIND.md`, played the
rebuilt day one (H34 to H37) on Gemini (`gemini-4-neon-high` players,
a `gemini-4-carbon-high` designer). None reached the end of the day in
the 90 verbs a player is given: the day is now 120 verbs for a player
who knows it (`arrival.txt`), and all four spent many of theirs on
missed arrows. Blindness held for all four.

| | Got to | Game time | Knew my goal | Knew how | Actions mattered | Ending earned | Would play on |
|---|---|---|---|---|---|---|---|
| P1 | the case, half hauled | 3:43 | 3 | 2 | 3 | 1 | 3 |
| P2 | the bell, missed | 3:23 | 2 | 3 | 2 | 1 | 2 |
| P3 | the drifting balloons (1 of 3), the case roped down early and carried | 3:19 | 3 | 3 | 2 | 1 | 3 |
| P4 | the rock, just arrived | 3:15 | 3 | 2 | 2 | 1 | 2 |

("Ending earned" is 1 for all four because none reached one.)

Reproduced and changed:

| Found | By | Was | Now |
|---|---|---|---|
| Lines from the old design said "deck" in the program | P1, P4 | "Everything in here is made by the deck", "It does that while a program is running", "I'm a projection" | "Lovely day for it…", "Don't mind the gate. It shuts itself. Keeps the sheep off the range.", "Oi! That went right past my ear." (re-recorded) |
| The room seen from the arch | P4 | standing in the arch looking down, the grid floor behind the curtain | the grid is not drawn before the reveal; the light is a block (H36) |

Not yet acted on, for the owner (the designer's ten, `design-proposals.md`
of the round, condensed): a miss says nothing about where the arrow
went (in the harness: "hits the scenery"), so players could not correct
their aim, and `go balloon` lands close enough (0.6 m) that a shot
misses; fewer targets per stop (contests the owner's "more archery");
trail stops named alike ("the meadow" while in a meadow) and a stop
that triggers only within a metre or so of its pennant; `follow` at the
desk takes one short hop toward the cafeteria; the shuttle's 16 s of
haze; subtitle cards clipped at the frame's edge; the pen not drawn in
the hand, so three players carried it into Deck 7; greybox rock, ridge
and case; a case roped down early is carried in one hand, and does not burst; out-of-order pokes (early bell, early lunch) answered with
nothing. Each needs reproducing in the harness before it is changed.

Since, by the owner's word (2026-12-10: "i can see arrows fine but add a
helper for agent testers"): the miss is a harness gap, not the game's.
A player sees the arrow fly; the body is now told where it went: "It
misses the balloon: at its nearest it passes 0.4 m from it, 0.1 m left
and 0.3 m high." The game is unchanged.

## The owner in the headset, day one and Deck 5 (2026-12-11)

What the owner reported after playing it through, and what was done:

| Found | Done |
|---|---|
| Looking into the archery arch from the atrium shows a sheet, not inside; the door frame looks like a surface | The range is drawn through the arch, and the arch has a casing (H42) |
| Deck 5 needs surroundings: space, asteroid mining, a dirty factory | An ore bay on an asteroid (H47) |
| Lunch was a favourite; it should feel like scooping with the hands, the tray needs a rim, the food more kinds and shapes | Handfuls scooped and tipped out, a rimmed tray, five foods of their own shapes (H46) |
| A snap turn or teleport sets the tentacles flopping | Carried with the rig (H44) |
| Only taking shiny rocks is boring; sort both, one bin each; speed up once the player has it | Sorting, the pace (H43) |
| The tentacle level does not end, and its menu has no way out | The shift's card, "Leave Deck 5" (H43) |
| A novice will not know a full draw is what flies true | The chin lesson and reminders (H45) |

## Deck 6, round 1 blind (2026-12-24)

Two agents with the play tool and `BLIND.md`, started in the Yard
(`beat=climb`), neither having read the code: a careful first-timer and
an explorer told to try what a curious player would.

Both reached the summit (58 s and 77 s of game time). Both understood
"go up", the holds, the ordered drop ("the best teaching in the
session") and the line gun ("the best moment so far"). Scores out of 5,
first-timer / explorer: knew my goal 4 / 4; knew how to do it 2 / 2;
my actions mattered 2 / 2; the ending felt earned 2 / 2; would play the
next chapter 3 / 4.

(The first-timer was then told, wrongly, that day one's card after
"Leave Deck 6" was a fault in the test setup, and rescored without it:
mattered 3, earned 3. It was the game's, so the first scores stand
here. Neither player saw a reason for the climb: "a lesson, not a
story".)

| Found | Done |
|---|---|
| Both hung at the top edge: nothing said opening the hands is the way over, and the explorer got over only by obeying "let go" meant for the drop | Pulling the edge down to the waist goes over, hand shut; her line and the watch's hint say so; whoever skips the drop is told at the edge |
| On the summit, "call it a day" with no way to do it; then the card came up by itself over the view | A hand on the pennant's pole brings the card; she says so; the card hangs beside the pole |
| The first try failed: "close your hand on one" from 2.4 m away | She says to step right up to the rock first |
| The ordered drop was booked as a fall | Not counted |
| Asked to let go 25 s after falling 2 m unasked | Whoever has fallen is sent on up |
| A hook aimed at the far plate, hidden by the middle rock: "the hook only holds in the orange plates" | "Good aim, but the line can't get to that one from there." |
| With the gun, on the ground again: no plate in reach | A plate on the first step, beside the holds |
| A hook through the guide: nothing | "Not at me, thank you!" |
| Leaving Deck 6 gave day one's card with day one's numbers, the gun still in hand | No card, and the gun stays in the Yard. Arriving at lunch with nothing said is still so |
| The card's last line was cut off | Shortened |
| Stepping off the back of the summit is a 2 m drop onto the plateau outside the yard | Left (the explorer was delighted); the body now says where it is |
| "Which button is the grip?", never shown | Open |
| The hands could not be seen on the wall in the pictures; the yard "reads as a hangar with the roof off, not a quarry" | Open: the first is for the headset to say, the second is the plain boxes PLAN lists |
| No reason given for the climb; after the drop, height has no stakes | Open: the story's, not this round's |

The harness's own: a hand holding the rock was reported "empty"; the
canteen's pans were listed a kilometre off; a hold's listed distance was
from the eye and the refusal's from the shoulder (each hold now says
whether an arm reaches it); `heave` opened the other hand without
saying.

Not played blind since: every change in the table. The scripts and the
tests play them.

## What only a headset can say

Every round so far is text and flat pictures. Not exercised by any of
it: whether the haul's strain and slip read in the hands, whether the
caption's place is comfortable, the scale of the meadow, loudness, and
anything about comfort.
