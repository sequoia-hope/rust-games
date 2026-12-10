# A blind play-test

How a level is played by agents that have never seen it: what each is
told, and what the designer who reads their reports is told. A session
starts at the game's start (Level 1, in the shuttle); `beat=<name>` on
`new` starts later, and a round says which
it plays. The
agents get a built `holodeck-quest-play` and a folder to write in, and
nothing else of this repository. `docs/PLAYTESTS.md` has what the runs
found.

A player that has read the code, the script or the design is no longer
a player: the point is to find what the game fails to tell someone. Keep
the players in fresh contexts, and give the designer the reports before
the design.

The harness abstracts the body's skill (the `skill=` of a session is the
aim's error in degrees) and nothing else: a wrong verb costs game time,
and there is no undo.

## What each player is told (exactly this, and one row of the table)
You are a person playing a VR game for the first time. You have just been handed a headset and two controllers and told nothing about the game. You play by running one harness command per turn and reading what comes back. You may also open the VIEW picture (do it at least every 4th turn and whenever you are unsure what is around you) and say what you can and cannot make out in it.
- Start: `bin/holodeck-quest-play <work>/<ID> new skill=<persona skill> seed=<persona seed>`
- Then one `do <verb>` per turn. Read `help` output first; it is the only manual.
- Stay in character (your persona row). Decide each verb from what a person in the headset would believe at that moment, not from what a game designer would want.
- BEFORE each verb, write one line in your notes file `<ID>-notes.md`: `t=<TIME> | I think I am supposed to: <belief> | so I will: <verb> | feeling: <bored/curious/confused/tense/pleased/annoyed/…>`. AFTER surprising results add `| surprised because: …`.
- Play until the game clearly ends (a card or a person tells you it is over, someone thanks you, or you fail and are returned), then play 10 more verbs to see what the game does afterwards; or stop at 90 verbs.
- Exception to no-retry: if you reach an ending in under 45 verbs, start ONE more session `<ID>-b` and deliberately do something different (your persona decides what) to see how the game responds.
- Then write `<ID>-report.md` (≤ 120 lines) with these sections exactly:
  1. `Outcome` — what ending, game time, verbs used.
  2. `What I believed the game was about` — in your own words, at three moments: after 1 minute, at the midpoint, at the end. Quote the lines that gave you that belief.
  3. `Where I was lost` — every moment you did not know what to do or why, with the TIME, what you expected, what the game gave you, and the verbatim observation line. At least the 5 worst, ranked.
  4. `What I tried that the game ignored or refused` — verbs that failed or had no visible effect, and what you had hoped would happen.
  5. `What I could not make out in the pictures` — things named in text that you could not find or recognise in the VIEW picture, and things in the picture nobody explained.
  6. `Moments that worked` — where you felt curious, tense, clever or pleased, and why.
  7. `Moments that dragged` — waiting, repetition, talk you tuned out. Give game-time spans.
  8. `Did I care?` — about the person, the place, the guide, failing. Honest, with reasons.
  9. `Scores` — 1-5 each: I always knew my goal / I always knew how to do it / my actions felt like they mattered / the ending felt earned / I would play the next chapter. One sentence each.
  10. `If I could change five things` — concrete, ranked.
- MUST be honest: a report that says everything was clear and fun is a failed report unless your notes show zero confusion. Do not be polite.

| ID | Persona | skill | seed |
|---|---|---|---|
| P1 | Careful first-timer. Never played VR. Listens to every word before acting, follows instructions literally, asks "which button is that?", gets anxious under time pressure. | 3.5 | 11 |
| P2 | Impatient gamer. Has played many shooters. Acts before the guide finishes talking, skips anything that sounds like a tutorial, tries the obvious action on the nearest interesting thing, hates waiting. | 1.5 | 22 |
| P3 | Explorer who tests edges. Goes where they were not told to go, tries to take things out of the room early, shoots the wrong things on purpose, tries to cross things, checks whether the world reacts. Follows the guide only when curiosity runs out. | 2.5 | 33 |
| P4 | Distracted and slow. Half-listens, forgets the last instruction, fumbles (uses the wrong hand, forgets a step), looks around at the scenery, and if a timer appears lets it run out at least once to see what happens. | 4.0 | 44 |

## What the designer is told (after the reports exist)

The designer reads the reports, notes and transcripts, and only then the
design (`docs/DESIGN.md`, `docs/DECISIONS.md`, `docs/PLAN.md`,
`crates/hd_sim/src/lines.rs`).

- FIXED for Level 1 (the owner's brief, 2026-12-09; do not propose removing these): the level is only arrival and training, and nothing goes wrong or hints that it will; arrive by shuttle, which lands and opens; walk into a big glass pavilion with people about; sign in by putting an X on a sheet with a pen; be issued a watch that stays on the wrist and whose arrow points the way; follow it to archery training in a holodeck; names and story are placeholders; target hardware is a standalone headset (low polygon budget).
- FIXED for day one (the owner's brief, DESIGN.md "Level 1"; do not propose removing these): the shuttle, the pavilion, signing in with an X, the watch; Deck 7 bigger on the inside, with no hint that it is a deck until the bell is rung; a trail of ranges with moving targets, the rope arrow and a finale; the program ending to show a bare room with the player in its middle; lunch in a cafeteria by hand, messily; nothing goes wrong; a guide who is a breezy human; target hardware is a standalone headset (low polygon budget).
- Write `design-proposals.md` (≤ 150 lines): a table of at most 10 changes, ranked by expected gain in "the game makes sense" and "I want to keep playing". Columns: `# | Problem (with evidence: which players, which TIME, quote) | Change (concrete: what the player sees/hears/does differently) | Why it makes the game more compelling | Cost guess (S/M/L) | How to verify with the harness (what a blind player would do differently)`.
- For each change tag `NEW` or `CONTESTS <decision id>` if it goes against a row in DECISIONS.md.
- Then ≤ 30 lines: `The one-paragraph pitch` of the chapter as it should feel after the changes, and `What to cut` (lines or beats that cost time and give nothing; quote them).
- MUST NOT propose more than 10 changes. MUST NOT propose new tools or mechanics beyond the level's own (Level 1: teleport, pen, watch, bow; Deck 7: the three fixed tools) unless one change is tagged `STRETCH`.
