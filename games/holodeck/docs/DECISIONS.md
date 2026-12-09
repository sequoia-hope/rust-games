# Decisions

Why Holodeck is built as it is. Newest last.

## H1. The game stands on the playground's crates (2026-12-08)

`hd_sim` depends on `vp_sim`, and `hd_quest` on `vp_quest` and `vp_audio`:
the VR Interaction Playground is the lab where the hands, the bow and the
rope arrow are tuned, and this game is a consumer of what it tunes. The
playtest notes say "fix hand-feel bugs before adding anything new": with
one simulation a fix lands once, and the playground's interaction tests
guard this game's hands too.

What it took was a handful of additions to the playground, none of which
changes it (its DECISIONS, *A level of its own*): `room::Level` and
`Sim::with_level` (the same simulation over other pieces and props, with
the playground's own stations, minigames, whiteboard and portals off),
`put_back`/`show_prop`/`vanish`/`fix_prop`/`move_fixed`/
`set_prop_velocity`/`roped` for a game that makes and unmakes things,
`scene::sim_parts` and `draw::Scene::for_level` to draw another level with
the same props and hands, `play::event_sfx` for their sounds, and an `app`
feature on `vp_quest` so that a second APK can link it without its
`android_main`.

Not chosen: **forking** the simulation (15,000 lines that would drift
apart the first week), making this **another area of the playground** (a
test level's menus, stations and portals are not this game's, and its APK
should not grow with every game), or **rewriting** the hands on something
else (the feel is the asset). **Later**, if a third game wants the hands,
the interaction core moves to `crates/` as a shared library with a
changelog; until then the two games' tests are the contract.

## H2. The gloves fetch what a hand can carry (2026-12-08)

The gravity gloves are worn from the start and are the first thing
taught (the bow comes to a pointed, closed, flicked hand). They fetch
small things: the bow, an arrow, the canister. The case and the log are
marked too heavy (`Sim::set_callable`), because a hand that could call
them would need no rope, and the level's whole point is a problem only
the rope solves. A hand that points and closes on one of them gets
nothing, and the guide says why, once (`gloves.heavy`). First built with
the gloves off altogether; the owner asked for them back with limits,
and they also give back a bow dropped in the river.

## H3. The log is taken by the mouth, not wedged (2026-12-08)

The log is a dynamic box on a rope joint until it floats within
`MOUTH_REACH` (2.2 m) of the cut's mouth; then the game takes it (fixed,
eased into place across the mouth over 0.7 s, the line cut, a jolt in both
hands). Leaving it to physics to wedge a 3 m box across a 1.4 m gap fails
in ways a player reads as "I did it and nothing happened", which is the
feeling the notes are written against. The river helps the same way: once
the log is pulled free it drifts downstream and, within 3.6 m of the open
cut, toward it, so a haul from anywhere on the bank ends at the mouth, and
a log let go fetches up on the boom's posts, never lost. (5 m at first;
narrowed when the haul was made a fight, H11.)

## H4. The river cannot be crossed, by data (2026-12-08)

`vp_sim` lands a teleport only on `Surface::Floor`. The river's bed, the
cut, the hollow and the far bank are `Surface::Wall`: there is no rule to
forget, and `tests/level.rs` throws arcs at all of them. The grass is a
floor to the simulation and turf to the eye (`meshes::statics` draws it
without a floor's metre lines).

## H5. Failing is the form (2026-12-08)

If the hut goes under, the story is not over: the Dissolution Incident
Form comes up, signing it puts the river back and the player at the arch
with the bow, and the guide carries on as if this were routine. It is the
notes' respawn (holodecks are the spawn points, the game-over screen is
the form) at its smallest. The form's checkboxes are text for now; only
the signature is picked.

## H6. Words go where they can be read (2026-12-08)

Every line is spoken (a chirp until there are recordings), subtitled on a
panel beside the gaze (32° to the right, a little below the eyes, so that
it is over neither the target nor the hands; it follows lazily and stays
put when turned to), and logged; the objective is
on the wrist when an empty wrist is raised and looked at, with the water's
clock. Nothing is pinned between the eyes and the hands, and no panel
stands by a character 5 m away. The objective also has a marker in the
world. All from the notes' Maren and depot sessions.

## H7. One line to a thing (2026-12-08)

A second rope arrow into a prop replaces the first line (in `vp_sim`,
for both games). Two lines to the log from two places on the bank held it
between them, and the older one could not be reached to haul.

## H8. The game is played before it is worn (2026-12-08)

`hd_quest::body` is a scripted body: a head, two controllers, sticks and
buttons, handed to `Play::update` exactly as the headset hands them. It
knows how to move (look, teleport, reach, flick a glove, draw from the
quiver, shoot as well as its `skill` allows, haul) and nothing about what
the game wants. `holodeck-quest-play` gives its verbs to whoever is
deciding, a line at a time, and reports what a player would have seen,
heard and felt, with a picture; a session is its list of verbs, replayed
from the start each call (the game is deterministic), so nothing runs
between calls. Three uses: `playtests/*.txt` run as tests of the whole
chapter (`tests/playthrough.rs`); an agent that has never seen the game
plays it blind and writes up where it was lost (`docs/PLAYTESTS.md`);
`film` renders a run as a video with subtitles.

It abstracts motor skill and nothing else: the body does not know the
objective, the names it reports are what a person would call the things
in view, and a verb that fails costs game time. What it cannot tell is
anything about comfort, scale, reach on a real arm, or whether a sound is
heard as what it is.

Its first hour found: a bow that snagged on the hauled case and was
silently dropped (H9); the lesson's rope trailing after the player for
the rest of the game, and the nearest "loose end" being the stale one
(the case's line is now taken off when it lands on the pad); a teleport
beside a small stand sweeping the canister off it with the bow.

## H9. A sticky thing is never dropped by accident (2026-12-08)

In `vp_sim`, for both games: when a physics hand is held back more than
`hand_snap` from its controller it jumps to it, and used to let go of
whatever it held. A bow (or a pistol) caught on a post, a bench or a
hauled case fell without a sound, and the player found an empty hand a
minute later. Now a sticky thing jumps with the hand; only a plain grip
is broken.

## H10. Weather is in the shader (2026-12-08)

Three looks were added to the playground's world shader (P30): leaves
and boughs that sway by a weight carried in the normal's length, and
rain and motes as quads wrapped round the eye in the vertex shader, so
the weather is two draw calls and no per-frame work. The trees you stand
among have boughs that each carry their own leaves and sway in their own
time; reeds stand at the water's edge; the wind rises with the storm
(`Light::wind`). Rain is drawn only when the head is outdoors: looking
out of the dead deck through the arch shows none.

## H11. The haul fights back, and cannot be lost (2026-12-08)

Played by the scripted body, the chapter's climax was eight seconds: one
arrow, ten pulls, and the river did the rest from 5 m out. Nothing in it
asked for what the deck had taught. Now:

- **The log is wedged.** The first `WEDGE_HAUL` (1.2 m, three pulls) of
  line wins nothing: the log rocks in the gravel, the line trembles in the
  hand, and the guide has said it is stuck and to keep at it. Then it
  lurches free with a splash and a jolt (`GameEvent::Freed`).
- **The river takes line back.** Afloat, a line no hand is closed on runs
  out at `SLIP` (0.5 m/s), never past the length it bit at, and the
  current (0.45 m/s) carries the log off on it. A hand closed on the line
  holds it, pulling or not. So "hand over hand", taught on the case where
  it does not matter, is what the river asks for: take the line with the
  other hand before letting go. One-handed hauling still wins, slower; the
  guide says what is happening the first time a metre is lost.
- **The line pulls**: a steady tremor in the hand that has it
  (`Game::strain`), harder against the gravel than against the water.

H3 stands: nothing here can be failed except by the water's clock, a log
let go is on the boom, and the mouth still takes the log in. What the
fight costs a player who fumbles is time, with Ines calling up as it goes.
The seams are in `vp_sim` (`rope_len`, `rope_hand`, `pay_out`).

## H12. The game helps a player who keeps missing, and never the first shot (2026-12-08)

Blind play-testers with a shaky aim (3.5° and 4° of scatter) spent a
third of their session missing the far balloon and the supply case; one
never left the lessons. Three changes:

- the case is bigger (`CASE_HALF` 0.3) and sits on the gantry's near
  corner, clear of the lip that ate shots from below; the balloons are
  nearer;
- a rope arrow has a small cone of its own onto the case and the log
  (`ROPE_ASSIST`, 3°): a line that almost bites, bites;
- every arrow loosed without a hit widens a cone on the marks still
  standing by `MISS_ASSIST` (1.5°, to 7.5° at most), and a hit closes it
  again. A first arrow is the player's own.

The help is in the simulation (`vp_sim`'s aim assist, off in the
playground), so the scripted body, the tests and the headset all get the
same arrow.

## H13. A remark never costs an instruction (2026-12-08)

Lines are queued. `say_now` is for what the lesson was waiting for (it
drops what was queued, but never Ines's calls); `react` is for what the
player did that nobody asked for: it is said at once, once a game, and
what it interrupted is begun again. The remarks: out of the door before
the lesson (`arrive.out`), the bow unmade early (`rule.early`), a plain
arrow in the thing that wants a rope (`rope.plain`), an arrow through the
guide or by Ines (`guide.hey`, `ines.hey`), and Ines to whoever comes
down afterwards (`ines.thanks`). A world that notices what was not asked
of it was what every blind tester looked for first.

Nothing is said to someone it does not fit: no "pop back inside" to a
player standing in the deck, no "the bench beside you" (the bench is
"under the marker"), and someone who runs out with the bow hears about
the hut before the log.

## H14. The day has an end (2026-12-08)

Every tester who saved the hut then stood in a silent world wondering if
it was over. Now Ines calls them down, and when the talk is done a card
comes up: the hut, the time from lights-out to log-in, how near the water
came, the line the river took back; "Play it again" or "Stay a while";
and one line about the decks still dark. It is the same panel as the
menu, so nothing new to learn.

## H15. Only the arch is a way out (2026-12-08)

A teleport arc is thrown only from a hand the eye can see
(`teleport_arc_seen`): a hand pushed through the deck's wall throws
nothing. A thing the deck made is still the deck's a hand's reach
through a wall (`level::deck_keeps`); the threshold is a plane only in
the arch. Found by the scripted body, which stepped up to the wall and
reached through it; a person can do the same.

## H16. The case comes to whoever hauls it (2026-12-08)

The rope lesson ended only when the case lay on the pad, a condition
three of four blind players in round 2 missed without knowing it: the
case came off the gantry, lay short, and nobody said anything. The
lesson now ends when the case is hauled in to the player's feet
(`HAULED_IN`), wherever they stand, or on the pad; the pad is only the
marker for somewhere good to stand. A case lying short for a moment is
told so (`rope.short`).
