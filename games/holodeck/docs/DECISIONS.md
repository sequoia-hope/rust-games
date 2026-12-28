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

## H17. The game is levels, and the first is only arrival (2026-12-09)

The owner, after the first headset session: the first level "is just
training", and nothing goes wrong in it (`DESIGN.md`). So `Game::new`
now plays `Chapter::Arrival`: eight beats from `Descent` to `DayDone`,
in which the power never goes, nothing is unmade at a threshold and no
line of the Rule's is ever said (`lines::LEVEL_ONE` is the list of what
may be, and the tests hold every run to it). The first chapter as it was
is `Chapter::Deck7`, whole, with its tests unchanged but for how they
construct the game; `Game::next_module` goes from `DayDone` into its
rope lesson, so the two are one story when the story wants them to be.
One flag inside the game (`level_one`, read by a client as
`Game::rule_runs`) is the whole difference: nothing in the old chapter
was rewritten to make room.

## H18. A shut door, not a rule (2026-12-09)

What keeps the bow in Deck 7 in Level 1 is a door: shut from the bow in
hand until Tamsin has said the day is done, when the program ends and
takes its things with it (`GameEvent::ProgramEnded`), "which is only
what a holodeck does". The door is a slab on a kinematic body, so a hand
stops at it and an arrow sticks in it. A teleport arc knows only a
level's fixed pieces, so the game refuses the landing instead
(`Game::may_land`), both ways. A player can still walk through it in
their own room: then the door opens to let them back, the deck's things
that went with them are back where the deck keeps them
(`GameEvent::PutBack`: no shimmer, no word), and the bow answers a glove
only from inside. The door is also shut before the lesson, until the
player has the watch on and comes within 4.5 m: nobody finds the bench
before the desk. Known: like every wall here, a controller pushed more
than `hand_snap` (40 cm) past the slab takes the hand through.

## H19. The shuttle has landed all along (2026-12-09)

The descent is 16 s on a straight line from 40 m up and 60 m back, ease
out, no rotation (`level::descent`). (It was 24 s with a longer ease,
which hung the cabin a hand's breadth over the pad for its last four
seconds: all four blind players took it for landed and locked, H33.) It was first built by moving the
player with `Sim::shift` each frame; the hands are bodies chased by
their controllers, and a rig that starts 72 m from where the simulation
put them drags and snaps them. So the simulation's shuttle is on its pad
from the first frame, cabin walls, windows and shut hatch real to the
hands, and `Game::descent` is only where the client *shows* it: the
cabin and what rides in it moved by the offset (or the world by its
opposite). `Game::landed_input` brings a moved rig's input back. Nothing
on the ground can tell the difference, and a hand can lean on the glass
on the way down. No teleport until the hatch opens.

## H20. An X is two lines that cross; a second try is anything (2026-12-09)

`sign::is_x`: somewhere two pieces of ink cross at more than 30 degrees
with at least 1 cm of each line past the crossing on both sides and 4 cm
of each line in all; one stroke that comes back across itself counts. It
is taken the moment the pen lifts. Anything else is an attempt once the
ink has been still for 2.5 s: the first gets one remark (`desk.mark`),
and from the second on 20 cm of ink is let pass with a dry line
(`desk.close`, `Signed { tidy: false }`). Specks never pass. The sheet
is a `vp_sim` board tipped 30 degrees toward the signer, its middle
92 cm up, so the pen is the playground's marker and the ink is
`Sim::strokes` (playground P33). A pen or a watch dropped or carried off
is back on the desk 3 s later.

## H21. The watch goes on where the arm is (2026-12-09)

The watch is worn when, held, it comes within 10 cm of the other hand's
wrist: `level::WRIST` (the playground's `scene::wrist_candidate` offset)
from that hand's *controller*, not its body, which the watch itself may
be shoving about. Either wrist. From then `Game::watch` is that hand for
good, and `Game::waypoint` has somewhere to point; before then the
client marks the thing itself (`Game::marker_hint`: the doors, the pen,
the sheet, the watch).

## H22. The arrow points at what can be walked straight to (2026-12-09)

`route::Net`: some forty points over the pad, the path, the atrium, the
concourse and the lawns, joined wherever `level::line_of_walk` is clear
of every wall footprint, each with its distance to the goal. The arrow
points at the visible point that leaves the least way to go, so it never
points through a wall and is right from anywhere a player can stand
(tested from a 0.7 m grid of the whole place, followed to the deck).
`Waypoint::left` is the distance by that way, for the watch's face. Not
a navigation mesh: the place is boxes, and a point list is something a
level's author can read.

## H23. The crowd is seen, not met (2026-12-09)

Twelve walkers on three looped ways and three pairs who stand and talk
(`people`), with no colliders and no randomness. What they owe the
player: a walker whose next metre would bring it within 0.9 m stops, and
the ones behind stop 0.9 m behind it; none goes into a doorway it cannot
get right through, and one met in a doorway backs out of it; no way
passes the hatch, the sign-in spot or Deck 7's arch, or enters a deck;
the ways keep clear of each other. The clerk is the game's
(`Game::clerk`), not the crowd's. Until the shuttle is down nobody minds
the player at all.

## H24. The atrium's blank wall is two more decks (2026-12-09)

Glass on the north (with the doors) and the east (the lawn and the
river); the west wall is the fronts of Decks 5 and 6, their doors shut,
with glass above them, and the south is the concourse's opening beside
Deck 7's own hull. The brief asked for glass walls and two more shut
deck doors; the doors needed a wall, and the west is where a new arrival
looks last.


## H25. The rope arrow's line runs to a reel on the belt (2026-12-09)

The owner, on the first build: "the rope just sort of hovers in space in
front of you... I dragged the box out of the room and at one point I got
the box just kind of dangling off of the end of the rope, which is
floating in the air, and that's not real." The line's near end was a
point in the world where the arrow was loosed. It is now a reel on the
player's belt, which the sister game's simulation provides for both
games (its DECISIONS P32 has the mechanics and what was not chosen): the
line comes along on a teleport, is taken at the hip, and a case over the
bank hangs from the player. Nothing here changed for it: the river's
hauling reads `Sim::rope_len`, which still counts only what hands haul
and what the river takes back (H11), not the line the reel lets out as
the player moves.

The belt is drawn only while a line is on the reel. The owner floated a
belt as issued equipment ("the belt is where the arrow will clip to
later"): when the story reaches the rope lesson, the Institute issues it
as it issues the watch, and the reel has its reason for being there.


## H26. The descent is the world drawn lower, not the player moved (2026-12-09)

H19 made the shuttle's way down a number the simulation shows and does
not live through. The client draws it the same way round: the cabin, the
hatch, the hands, what they hold and every panel are drawn where the
simulation has them, and everything else (the land, the pavilion, the
river, the crowd, the marker) is drawn moved by minus `Game::descent()`,
with the haze thicker the higher the cabin is. The eyes are never moved,
so nothing in the headset's own tracking is touched and a hand on the
window ledge stays on it. `Sim::shift` is not used for it. The props on
the ground are not drawn at all until the pad is under the floor (the
nearest is forty metres off, indoors). The land's fixed mesh goes on past
`level::LAND` to 420 m, where the haze has it, so that from forty metres
up nothing of the world ends in view; no tree stands within ten metres
of the glide slope's line, so the cabin passes through none.

## H27. The crowd is one mesh, built again every frame (2026-12-09)

A figure is seventeen boxes and a head: about 250 triangles, posed by
`Person::stride` (thighs, shins that bend, arms against the legs; a pair
talking sways and one of them moves a hand). The eighteen of the crowd
and the clerk as parts would be over 300 draw calls, four times what the
whole of the old chapter drew. So `meshes::people` writes all of them
into one mesh each frame (4,700 triangles, about 260 kB of vertices
uploaded) and the stage draws it in one call. The same is done for the
deck's wall grid (H29). Instancing was the other way: the renderer has
none, and a figure's parts each need their own matrix anyway.
Twelve looks come from four tables indexed by `Person::look` (a top, legs,
skin, hair; a height and a breadth; a coat, a skirt, a bag or none); the
clerk is a thirteenth, in the desk's dark jacket and cap. Everyone has
two dark eyes, which is what says which way a figure faces from across
the atrium.

## H28. Words keep out of the way, and can be sent away (2026-12-09)

The owner, from the headset (the sister game's P31): the subtitle was
"too close to my face", and in the way of the work. The subtitle now
sits where the playground's does (1.8 m off, 38 degrees to the side, 24
down, 5 cm capitals) and B or Y hides it for the line being said; the
line is still spoken, the next line shows, and the objective is on the
watch. B and Y do nothing else; X and A are still the rope arrow.

Three things are this game's own. It keeps 13 degrees off the lines of
sight to what the beat is about (`Play::task_points`: the marker, the
things to take, the windows on the way down, whoever is speaking), and
jumps rather than slides when it must move. It stays in front of walls:
in the shuttle (2.4 m wide) it comes nearer, drawn smaller by as much,
so the words subtend what they did; and where there is no room beside
the gaze at all (a face at a window) it goes farther round, to 64 or 88
degrees, and comes back when there is room. And `tests/sightlines.rs`
holds it to the playground's two rules at every beat of both chapters,
from three head heights: nothing within 12 degrees of what is looked
at, nothing between the eyes and the hands' working space. Its first run
found seven places (the land through the shuttle's window, the foot of
the glass doors from the pad's edge, the guide and the arch from two
spots in the deck); each was a thing the beat's points had not named.

## H29. A running program is a place, and its walls show only where they are touched (2026-12-09)

*Superseded by H34 (2026-12-10): the program is now a world apart, with
no walls to touch.*

In Level 1, from the bow being taken to `ProgramEnded`, Deck 7 is not
drawn: neither its floor, walls and ceiling nor the world outside them.
What is drawn is an archery range on a knoll (`meshes::range`, 3,900
triangles): mown ground level with the deck's floor out to seven metres,
then falling five metres to a valley with butts at 15, 26, 42 and 60 m,
pennants, a marquee, trees on the slopes, hills behind and to the sides
and a low horizon to the north, so that the balloons hang against sky.
The bench, the stand and the gantry are the room's and stay, since an
arrow can strike them; the gantry stands on four legs there, a lookout.

The room's real walls are still walls. They are shown as the deck's
metre grid in a round patch (1.45 m across at the wall) wherever a hand,
the head or a loosed arrow is within 70 cm of one, and nowhere else:
enough to stop a reach or explain an arrow hanging in the air. Going
over and back, the grid flares, the place is there, and the lines die
away over it in a second.

Only a player inside the deck sees the place: from outside its door
there is the door. In `Chapter::Deck7`, and before the program and after
it, the deck is the grid room it was. Not chosen: drawing the range over
the room with the walls faded (two worlds' worth of triangles, and the
far jungle showing through the hills); a skybox picture (no parallax,
and the renderer has no textures).

## H30. Level 1's sounds (2026-12-09)

First built with stand-ins from the playground's set; then given its own
in `vp_audio` (procedural, each judged by listeners that can hear:
`tools/listening/l1-*.json`), every one calm: nothing on this day may
sound like a warning. Each plays where the thing happens
(`sound::story_sounds`):

| Event | Sound | Where | In the hands |
|---|---|---|---|
| `Touchdown` | `ShuttleTouchdown` | the cabin's floor under the head | a jolt in both |
| `HatchOpened` | `HatchOpen` | the hatch | a tick in both |
| `Signed` | `FormStamp` and `SignedChime` | the sheet | a tick in the pen's hand |
| `WatchOut` | `Seat` | where the clerk sets it down | |
| `WatchOn` | `WatchOn` | that wrist | a jolt there, a tick in the other |
| `Door` | `DeckDoor` | Deck 7's door | |
| the bow taken (`Beat::Balloons`) | `ProgramStart` | all round | |
| `ProgramEnded` | `ProgramEnd` | all round | |
| `PutBack` | `Stash` | where it is put | |

What the deck takes back when its program ends makes no sound of its
own in Level 1: `DeckDissolve` is the Rule's, glassy and a little wrong,
and is kept for the chapter where things are unmade.

The shuttle's cabin is `ShuttleCabin` from the tail, louder the higher
it is, running down after touchdown and gone when the hatch is open; the
atrium is `CrowdMurmur`, overhead in the middle of the hall. The pilot's
voice comes from the intercom over the hatch and the clerk's from the
clerk (recorded: `tools/voices`, placeholder voices until the story is
settled).

The loops know where they are. The river is heard within 16 m of its
bank and fades to nothing at 34 m; nothing of the land is heard in the
shuttle until its hatch opens, and little behind the atrium's glass. The
threshold hums only while `rule_runs()`.

## H31. The scripted body signs with strokes, and wears by bringing (2026-12-09)

H8: the body has motor skill and no knowledge of the objective. So it
has no verb that signs and none that wears a watch. `stroke <a> <b>`
draws one line on a sheet in reach between two points given in the
sheet's own terms (hundredths across and up from its near left corner),
with a wobble that grows with `skill`; a player has to decide to make
two that cross, and the fumbler's first is a scribble along the top.
`bring <hand> <place>` takes a hand and what it holds to a named place
on the body (either wrist, the chest, the face, a shoulder, a hip); the
watch goes on because the game sees it at the other wrist (H21).
`follow` takes one teleport the way the watch's arrow points, which the
body reads as a person would: "to your left", "ahead and a little to
your right". On the way down `go` shows no arc, as the stick shows none.

## H32. The watch has the way; a marker is only for what can be seen (2026-12-09)

Before the watch exists there is no wrist panel in Level 1, and the
thing the player has been told about is marked in the world
(`Game::marker_hint`): the glass doors from the pad, the pen, the watch
on the desk. The doors' mark goes out within 3.5 m (it was in the face
of whoever walked through them) and the sheet's within arm's reach (the
box printed on it is the mark).

Once the watch is on, it is drawn on that wrist always, and raising it
shows the objective, the place's name and the metres to go, and a needle
lying level over the watch that points along `Game::waypoint`, like a
compass. A beam then stands only on a place that is in line of sight
from the eyes (`Play::blocked`: the level's boxes, Deck 7's door until
it is open, the hatch until it is up): never through a wall at a door
the arrow is already leading round to.

## H33. What the first blind round of day one changed (2026-12-09)

`docs/PLAYTESTS.md` has the round. The choices in it that the code does
not explain:

- **The day's card stays with the player.** The menu is left behind by
  a teleport on purpose (walk away from it and it is gone). The card is
  the only thing that says the day is over, so it is brought in front of
  the player again instead (`Panel::stays`), until they pick from it;
  "Stay a while" puts it away and the menu's "How the day went" brings
  it back. While it is up the triggers point, as with any panel.
- **Nothing in Level 1 may sound like a warning.** Two players read "for
  as long as you're ours" as a threat. The clerk and the guide can be
  dry; they cannot be sinister until the story says so.
- **The descent is 16 s and never hovers** (H19). The pilot's two lines
  fit in it; the windows show land from the first second.
- **Signs before arrows.** The watch's arrow is right (H22) and was
  still fought, because it pointed at a way out nobody had noticed. The
  board over the walk says what the opening is; the arrow then agrees
  with something seen.
- **A shut door says why.** Deck 7's door reads "INTAKE FIRST", unlit,
  until the watch is on; lit and shut it is a program running (H18).


## H34. Day one rebuilt: the river cut, a deck bigger on the inside (2026-12-10)

The owner's second direction (DESIGN.md, *Level 1*). The Deck 7
chapter (M1: the Rule, the incident, the river, the hut, the surveyor,
the storm, the form) is cut from the game, not kept on the menu: its
code is in the history (`cf49859` and before) for when the story wants
a river. `Chapter` is gone; `Play::new` is day one and `beat=` starts
anywhere in it.

**The program is a world apart.** Deck 7's program is built at
`level::PROGRAM`, a kilometre north (`PZ`), as ordinary `vp_sim::room`
pieces: the room's collision there is the range's ground, its ledge and
its ridge, with the deck's own walls nowhere near. Stepping through the
arch (`Game::through_arch`, the head past its plane) starts the program
and moves the player by `PROGRAM` (`GameEvent::Moved`): the client adds
the move to its rig, the way a teleport does, and the eye sees the same
arch behind it, now standing in a meadow. When the program ends the
player is moved back to the middle of the room (`ROOM_MIDDLE`),
wherever on the range they were: the treadmill is implied by that and
never said. A teleport into the deck from outside was refused at first
(the arch had to be walked); since H52 an arc through the open arch
lands in the program. One out of the range's bounds (`RANGE`) is
refused; props
that leave it are put back (`keep_in`). Not chosen: drawing the range
over the room and fading the walls (H29: two worlds' triangles, and
every collider of the room still in the way of a 70 m walk); a portal
camera (the renderer has one view).

**No hint until the end.** While the program runs nothing is drawn of
the deck: no grid where a wall is touched (H29's patches are gone, as
there are no walls to touch), no curtain, no flicker. The arch's
curtain of light (H36) is all there is, from the atrium side. The end
is the reveal: the world dims over 1.6 s (`ProgramEnding`), there is a
blink, and the grid room comes up round the player over 0.6 s with its
lines flared (`Play::revealed`), and Tamsin says what it was.

## H35. The trail of ranges (2026-12-10)

Five stops on a mown trail with a pennant at each, the watch's arrow
leading from one to the next: three balloons at the start (as before);
four drifting balloons crossing the meadow at 1.3 m/s, three wanted;
a case on a ledge, roped and hauled down to the feet; five paper birds
out of the case, flapping on curving paths, three wanted; a bell 30 m
off on the ridge. Each moving target is a game balloon steered once a
frame (P34), so the playground's pop, the aim assist and the arrow
code are all as they were. The assist grows with misses as before
(H12: 1.5 degrees a miss, to 7.5) and leads a moving target (P34); the
bell has its own 1.5 degrees so that a long shot is possible at all.
Not wanted: a score, or a timer. A player who ropes the case from down
the trail is not then shown it (the ledge's lines are dropped once it
is roped).

## H36. The arch's curtain is opaque while the program runs (2026-12-10)

From the atrium, Deck 7's open arch shows pale light at 0.92 alpha,
not the room behind it, from the door opening until the reveal: the
room behind is a bare grid and would give the deck away (H34). The
light is a block, not a sheet: 2.5 m deep into the room, 1.5 m wider
than the arch each side and as tall as the room, because a head in the
arch is inside the wall's thickness and looked past a sheet to the
floor (a blind player did, round 2). The grid is not drawn at all
before the reveal. After the reveal the arch is an arch into the room.
Still seen from the threshold looking straight down: a strip of plain
dark floor. In the
harness, standing in it is "in the open arch of Deck 7: the doorway is
filled with a sheet of pale blue light".

## H37. Lunch (2026-12-10)

A cafeteria off the atrium (`level::CAFE`): a counter with four pans
(chickpeas, tofu, roast veg, salad), a cook behind it (a voice of her own,
`cook-canteen` in `tools/voices`), a stack of trays at the counter's end, two tables by the
window. Each pan holds whole handfuls; a handful put down (let go of
over anything) comes apart into four bits (`place_prop`, P34),
and a bit falls where it falls. The cook asks for a tray first, says
"put, not throw" to food that lands on the floor, and sends the player
to sit once every food is on the tray. Sitting is being within
`SEATED` (0.9 m) of a seat; a bite is a bit brought within
`MOUTH_REACH` (14 cm) of the mouth, three of them. The day's card
counts bites and bits on the floor. Nothing says the food is vegan.

The scripted body got what lunch needed, as a player has it: `put
<hand> <thing>` (lower what is held onto it and let go), `step to
<thing>` and `step <dir> <m>` (walk without turning, as along a counter
with a tray: a teleport and a snap turn swing a held tray hard enough
to throw its food), the arc thrown from the free hand when the other
holds the tray, slow turns with a tray, the nearest of a numbered
kind, and a grab that comes up with what was on top (a bit of salad
over the tofu) and says so.

## H38. Tentacles: a chain of beads, held from past the wrist (2026-12-10)

The owner asked for tentacles about a hand across that run 18 inches
past the hand to a blunt point, flop from the hand with soft-body
physics, and go up the forearm a bit past the wrist; the hands not
drawn, the watch on the tentacle.

- **Position-based dynamics on a chain of beads** (`hd_sim::tentacle`),
  not Rapier: the playground's simulation stays as it is, and a chain of
  eighteen beads is cheap enough to step four times a frame on a Quest
  1. It is game logic, so it is in `hd_sim` and tested headless.
- **Four beads are held by the hand** (superseded by H39), from 9 cm past the watch to the
  knuckles, low enough in the hand frame that the watch rests on top of
  the tentacle as it rests on a wrist; the watch and its needle are
  drawn where they always were, with a longer strap.
- **The bend pulls each bead toward going on straight from the two
  before it**, firm at the root (0.03 a pass) and all but limp at the
  tip; the links are held both ends at once. A chain whose links only
  moved the outer bead was tried first: it crumpled into stable zigzags
  and never hung. Held out level, the tip hangs about 30 cm below the
  knuckles and 20 cm out.
- **It touches Deck 5's floor and walls and the other tentacle**, as
  boxes and balls, with drag where it touches (wet, a little sticky).
  It does not touch props yet: what a tentacle can do is the deck's
  training, still to be designed with the owner. The simulation's hands
  are still there, unseen, so the gloves still grab and the arc still
  throws from where the hand is.
- **Deck 5 is a place apart**, Deck 7's room again a kilometre north,
  reached by a menu row so the owner can go straight to it; the day's
  card offers it at the end of day one ("Deck 5 tomorrow").

## H39. The tentacle from the elbow, a spring wire, still when still (2026-12-10)

Worn, the first tentacles were a delight and shivered: the owner asked
for them to start at the elbow, bend at the wrist with the hand, and
behave like a spring wire, and for a test that a still arm is still.

- **The shiver had two causes.** The bend pulled each bead toward going
  on straight and nothing else: a force that does not push back on the
  beads behind it puts energy in (a follower load; the chain fluttered
  at its tip whatever the damping). And Deck 5 sits at z = -1000, where
  an f32 resolves 60 micrometres, while gravity moves a bead 43 in a
  1/480 s step: the rounding alone kept it moving by a centimetre a
  frame. Tests at the origin passed; the game in Deck 5 did not, and is
  now tested there too.
- **The bend is now balanced**: each three beads are drawn toward a
  straight line, the middle one way and its neighbours the other, so it
  conserves momentum, inside each of the solver's passes so it can be
  stiff. Stiffness falls from the wrist (1.05 a pass) to the tip (0.05).
  Held level, the tip is 26 cm below the wrist and 54 cm out.
- **A fixed solver step** (1/480 s) whatever the frame rate, and the
  solver works from an origin at the arm, giving the world its beads
  each frame.
- **The elbow is a guess**: a shoulder 25 cm below and 19 cm beside the
  eyes, a two-bone reach (30 cm and 27 cm) to the wrist with the elbow
  down and out, swung halfway toward the line the hand's own axis gives.
  The forearm is held straight; the tentacle leaves the wrist 1.6 times
  as bent as the hand is from the forearm (the owner: "more curvature,
  just to give a little fidelity").
- **It is a suit.** A white cuff with a steel collar ends the sleeve at
  the elbow, where the tentacle starts: canonically the tentacles are a
  mining suit's manipulators.

## H40. Deck 5's training is an ore belt (2026-12-10)

The owner's design: a conveyor alongside the trainee, rocks of
different sizes on it, shiny and dull; the shiny ones grabbed with the
tentacles, the trigger firing the suckers, timed; as many shiny ones as
can be had.

- **The belt runs across in front of the trainee at the waist**, left to
  right, so both arms reach it; it is "alongside" as a sorting line is.
- **The suckers bite for 0.35 s after the trigger is pulled**, on a rock
  the tentacle touches in that time, nearest first; holding the trigger
  holds the rock; firing too soon bites nothing (Tamsin says so once).
  The timing is the skill the owner asked for, and keeping a tentacle
  lying on a passing rock is the easy way to get it right.
- **The ore goes in a bin**, one at each side: grabbing alone would end
  each catch at the moment it is made; carrying it, heavy on a floppy
  arm, and dropping it in is the second half of the fun. Slag in a bin
  counts against; ore that rides off the end is lost. The bins are this
  build's addition, easily dropped if grabbing alone plays better.
- **The rocks are not the playground's props**: they ride the belt, hang
  from a bead, or fall, in `hd_sim::mine` alone, deterministic and
  tested headless. A held rock's mass is hung on its bead, so a big one
  drags the tentacle down.


## H41. Lines are recorded a sentence at a time, with pauses (2026-12-10)

The owner heard the lines run together: "Oh good, a person! Welcome to
Deck Seven" with no breath after the exclamation, and the same wherever a
line opens with one. The model renders a line in one breath (and its
mood references were made with their internal pauses tightened).

- **`render.py` records each sentence on its own** when `voices.json`
  has `pauses` (Holodeck's: 0.38 s after ! and ?, 0.30 s after .), and
  joins them with that much silence; each exclamation ends as one. Colons
  and semicolons are left to the model: a sentence cut there would end
  with the wrong fall. The playground's voices, which have no `pauses`,
  are recorded as before.
- **A line is held as long as its recording**, plus 0.4 s
  (`lines::hold`, reading `audio/voices/index.json`): the pauses made a
  third of the lines longer than their reading time, and the next line
  would have cut them off (`arrive.1` already was cut, by half a second).

## H42. The range is seen through Deck 7's arch before the program (2026-12-11)

The owner, in the headset: looking into the open arch from the atrium,
they want to see inside, not a sheet of light, and the doorway should
read as a way through a thick wall. This replaces H36's curtain while
the door is open before the program; the room behind is still never seen
before the reveal (H34).

- **A portal, not a stencil** (`vp_quest::render::Portal`,
  `Renderer::draw_portal`, `portal_rect`): the range is drawn first,
  moved onto the arch (`-level::PROGRAM`), over the sky and clipped by a
  scissor to the arch's rectangle on screen (both eyes' union); its depth
  is cleared; then the arch's room-side face is drawn into the depth
  alone (`meshes::arch_plug`), so the room behind the arch fails the
  depth test there; then the station as always. Whatever of the station
  has something to show covers the range, so it shows only through the
  opening, and a hand or a person in front of the arch is in front of
  it. The plug is on the room side of the wall, so a head leaning into
  the arch is still in front of it. No stencil: the eyes' buffers have
  none, and this costs the range's 4,000 triangles in one beat.
- **The arch has a casing** on the atrium side (`arch_casing`), 5 cm
  proud and 12 cm wide, over the jambs the wall already had.
- The curtain stays for a client that draws without the portal.

## H43. The belt is sorting, quickening, and ends on a card (2026-12-11)

The owner: only taking the shiny rocks is boring; sort shiny from dull,
one bin for each; go faster once the player has it, a little chaotic;
the level did not seem to end, and nothing on its menu led out of it.

- **Every rock goes in a bin:** ore in the yellow bin on the right
  (`mine::ORE_BIN`), slag in the grey one on the left, each named on the
  wall that faces the trainee. A rock in the wrong bin is a mistake (a
  buzz in both hands); any rock off the end is missed. Half the rocks
  are ore.
- **The pace** (`Mine::pace`, 1.0 to 2.2) rises 0.08 with each rock
  sorted and falls 0.12 with a mistake or a miss: the belt's speed and
  how often rocks come both go with it, and past 1.45 a third of the
  rocks come in pairs. The first time it passes that, Tamsin says the
  trainee has the knack. The board shows sorted, wrong, missed, the time
  left and the pace.
- **The end:** when the shift is over and the talking done, a card
  (`Panel::shift`) gives the tally, with "Run the belt again", "Leave
  Deck 5" and "Stay a while". The menu offers "Leave Deck 5" all the
  time in Deck 5; it goes to where day one ends (`Beat::DayDone`), the
  station, whose card leads back to Deck 5.

## H44. A snap turn or a teleport carries the tentacles (2026-12-11)

The owner: turning or teleporting with the stick set the tentacles
flopping. The client moves its rig and the hands jump with it; the
tentacles saw a wrist moved half a metre in a frame. `Game::shift`
(which a client now calls in place of `sim.shift`) turns and moves every
bead, its last position and the arm with the rig (`Tentacle::carry`), so
the tentacle arrives as it hung, swinging only as it was. Without it a
snap turn moved a bead 32 cm in a frame; with it, under half a
millimetre (`tests/deck5.rs`).

## H45. The bench teaches a full draw, to the chin (2026-12-11)

The owner: the archery's difficulty is right, but a novice will not know
that how far the string is drawn sets how far and how flat the arrow
flies. The draw is already capped (`model::DRAW_MAX`, 0.6 m, about hand
to chin), and speed goes with it.

- **The lesson** (`bow.anchor`, after "reach back… pull, and let go"):
  pull right back until the hand is at the chin, every shot; same pull,
  same flight; then only the aim is left to learn.
- **Reminders:** an arrow loosed short of 85 % of a full draw, or the
  last four draws differing by more than a fifth of it, and Tamsin says
  so in the next quiet moment (`draw.short`, `draw.short2`,
  `draw.vary`), no more than once in 40 s.
- **The hand feels it:** the string's buzz jumps to 0.5 at full draw
  (`vp_sim`, both games), so the stop can be felt.

## H46. Lunch is scooped by the handful (2026-12-11)

The owner loved lunch, but taking one block of food in a hand was not
the act they wanted: they wanted to scoop it up with their hands. The
tray was flat and hard to keep food on, and they wanted more kinds of
food, with shapes of their own (carrots, halved fingerling potatoes).

- **Five foods, in bits**: chickpeas (small lumps), tofu (cubes), carrots
  (rounds), potatoes (fingerlings cut in half, cut face down) and salad
  (curled leaves, now and then a red one), each bit a shade of its own.
  A pan is kept heaped with 22 of its 36 (`level::PAN_FILL`, `BITS`),
  topped up a bit at a time, while no hand is in it, from those out of
  sight or lying about anywhere but on the tray. The handful blocks that
  fell apart are gone.
- **A handful** (`Game::handfuls`): a hand closing over food gathers up
  to seven bits within 7.5 cm of its palm; so does a palm turned up and
  lifted in it (a hand cannot get under food lying on something, so a
  palm lifted low in it takes what is about it). The handful stays while
  the hand is closed or its palm up; opened and turned down, it tips out,
  moving as the hand was. A handful at the mouth, seated with lunch
  served, is a bite. A hand cannot take a bit of food on its own
  (`set_takeable`).
- **Food beats the tray**: a hand closing over food on the tray takes
  the food, not the tray (the playground's hands take what is nearest,
  which there was the tray's plate).
- **The tray has a rim** (the playground's `Model::Tray`), and food grips
  and rolls little, so a tray carried level keeps its lunch.
## H47. Deck 5's program is an ore bay on an asteroid (2026-12-11)

The owner: Deck 5 needs an environment; space, asteroid mining or a
dirty factory. It is all three: a grimy steel bay on an asteroid, with
a long window onto its surface (`hd_quest::mine_bay`).

- **The bay is the deck's room dressed**, its walls and floor where the
  deck's are (the tentacles still meet those; nothing new to collide
  with): worn steel plates with oil stains, hazard stripes along the
  belt's foot, ribbed walls with pipes and amber work lights, girders
  and two cold light strips overhead, a skip past the belt's end where
  missed rocks would go, rubble, drums and the belt's lamp panel.
- **The ore comes from somewhere**: a rusty tube runs from the nearest
  rig across the surface, in through the wall, down to a hopper over the
  belt's left end, where the rocks appear.
- **Through the window**: the asteroid's surface, cratered and strewn
  with boulders, curving away fast as a small world's does; lattice
  rigs with lamps; a banded, ringed planet low on the right; the stars.
- **Space's light** (`stage::light` in Deck 5): a black sky, no haze, a
  hard white sun low through the window (the sky shader draws its
  disc), and the bay's warm lamps as the light the sun misses.
- No grid in Deck 5 now: the program is all round. Deck 7 keeps its
  grid, as the place that is a deck.

This is one prototype's dressing, not the game's look: the owner means
to build more prototypes before the decks share a theme.

## H48. The pavilion is the top of something much larger (2026-12-24)

The owner: make it look as if there is a much larger facility
underground; keep the river on one side, and let the other side, a wall
of trees until now, go downhill and show more structure below.

- **West of the pavilion the land ends at a rim** (`level::RIM_X`) and
  falls 48 m to a valley (`level::hill_y`: steepest at the top, so the
  rim is an edge). No arc lands on the hillside (it is `Surface::Wall`
  slabs along the hill's line, `Part::Hill`); the far land beyond it
  goes on as before.
- **The Works** (`hd_quest::works`) is what the hill shows: five levels
  stepped down it, each one's roof the next one's terrace (B1 to B5,
  lit window bands, deck hulls on the roofs like the three above), then
  yards on the valley floor: hangars, tanks, landing pads with a parked
  shuttle, stacks with red beacons, a rail line, lamps. All drawn, none
  of it collided with: it is a view, under 6,000 triangles (by test).
- **It is seen three times before anyone goes looking**: from the
  shuttle on the way down (the pilot says so), from the pad (the trees
  between the pad and the rim are gone), and from the pavilion's upper
  floor (H50).
- **An overlook runs out from the rim over B1's roof** to its edge
  (`level::OVERLOOK`), glass under a steel rail. From the rim itself the
  first roof hid everything below it: a stair of roofs at 35 degrees is
  steeper than the line of sight. A lift house by it, marked LOWER
  LEVELS / STAFF ONLY, with its cars on rails down the hill, says how
  the staff get down; the trainee does not, yet.
- **The haze is thinner** (`stage::light`: 0.0042 from 0.0054 outside
  the program), so the valley is seen and not guessed at.

Nothing down there can be gone to. It is a promise the later levels can
keep; where the story takes the trainee down is the owner's to say.

## H49. A six-sided glass shuttle, and a pilot who waits (2026-12-24)

The owner: the opening is flat; the cabin is too restrictive, a box;
make it a hexagon with a lot of glass; and the pilot's line plays too
early, before the player has looked round, and is not said right.

- **The cabin is six-sided, 4 m across the flats** (`level::CABIN_HALF`
  is its corner radius and its apothem; `cabin_side`, `cabin_window`,
  `in_cabin_plan`), glass in every side from 0.42 m to 2.25 m and in the
  hatch, six corner posts. The floor and roof collide as three crossed
  boxes and are drawn as six-sided plates.
- **The descent is 24 s** (from 16), so there is time to turn round in
  it.
- **Nobody speaks for the first 6 s** (`hd_sim::FIRST_WORD`): the game
  begins with the land under glass and the engines. The pilot is done
  more than a second before touchdown (`tests/arrival.rs`).
- **The pilot's first line is new words, recorded again**, and names
  what the hill shows: the pavilion is only the top of it. Its
  intonation has been checked by a recogniser for its words only: how it
  sounds is the owner's to judge in the headset.

## H50. The pavilion has an upper floor (2026-12-24)

The owner: add a second level to the main building.

- **A gallery over the decks' hulls** along the west wall
  (`level::GALLERY_Y`, 3.8 m up), a balcony out over the hall, glass
  balustrades, benches, glass to the west and north: the place the hill
  and the Works are looked at from indoors.
- **The stair is a ramp** along the south wall (27 degrees, under the
  playground's 30 for a landing), drawn with nosings as steps: a
  teleport arc needs a floor to land on, and a flight of real steps has
  no tread deep enough for a standing body. It is got up an arc at a
  time (`tests/pavilion.rs`); nothing arcs onto the gallery from the
  hall floor.
- Nothing has to be done up there. It is somewhere to go that is not on
  the watch.

## H51. Deck 6 is the Yard: climbing, falling, and a line gun (2026-12-24)

The owner: something with climbing and falling; basic climbing first,
then a grappling hook.

- **Deck 6 is a third training deck**, got to from the menu as Deck 5
  is, its program a quarry yard open to the sky with three steps of
  sandstone against its far wall (4.6, 9.6 and 15 m; `level::STEPS`).
  The pavilion's new height was the other candidate; a deck was chosen
  because a fall there needs no explaining (the deck catches you) and
  the decks are where tools are taught. Whether the main building gets
  something to climb is open.
- **Climbing is the hand's own** (`hd_sim::climb`): a hand that closes
  within 14 cm of a grip (a yellow hold, or the lip of a step) holds
  it, and the game moves the player to keep that hand where it closed,
  so pulling the hand down lifts the body. The last hand to close
  leads; the other, if shut, holds on wherever it now is, so nothing
  jumps when the leader opens. Nothing is simulated for it: there is no
  body to collide, so it is pure arithmetic on the controllers, and
  tested headless.
- **Falling**: with neither hand on, off the ground, the body falls at
  g to at most 9 m/s onto the floor under the head; a step walked off
  on one's own feet is a fall too. Nothing is hurt; a fall is counted
  and felt (a thump in both hands, the view dimmed a quarter while in
  the air).
- **The top is got over by pulling its edge down to the waist**: with a
  hand on a ledge's edge and the feet no more than 1.15 m under it, the
  player is stood on the ledge, hand still shut. Letting go near the
  top (feet no more than 1.7 m under, head at the ledge or just short)
  does the same. The first build had only the letting go, and both
  blind players hung at the edge not knowing it: opening the hands is
  how you fall everywhere else on the rock. A real mantle (pressing
  down on a ledge) needs a body the game does not have.
- **She has the trainee fall on purpose first.** At the yellow band she
  says to let go; the lesson is that the deck catches you, learned at
  2 m and not at 15. That drop is not counted on the card. A trainee
  who goes straight over the top instead is not stopped, and one who
  has already fallen a metre is not asked to.
- **The line gun is the playground's harpoon** (P36): the hook holds
  only in the orange plates, one high on each step's face, and a held
  hook pulls its rider up over the edge to that step and lets go. The
  first step's plate is beside its holds and is for whoever has the gun
  and is on the ground again: a fall after the gun is not a climb
  again. A hook aimed at a plate the rock hides, or one too far, is
  told so ("the nearer plate first"), not lectured on plates; a hook
  sent at the guide gets a word from her.
- **Nobody teleports up** in the Yard (`Game::may_land`), nor at all
  while off the ground. Down is free.
- **The summit looks out**: the walls stop at 13 m, so the last step
  stands above the rim and the land the yard is cut into is seen all
  round, with a pennant on a pole that is seen from the ground as the
  thing to get to. A hand on the pennant's pole brings the card (the
  time, the metres climbed by hand, the falls); left alone, the card
  waits 45 s, so it does not come up over the view she has just said
  to look at.

Played by the scripted body from the ground to the card
(`playtests/deck6.txt`), which has verbs for it: `grab` on a hold or an
edge, `heave`, `let go`, `fire`; then by two agents who had not read
the code (PLAYTESTS, *Deck 6, round 1 blind*), whose findings the
entries above already carry.

## H52. An arc goes through Deck 7's open arch (2026-12-27)

The owner, in the headset: at the first deck the walking teleport would
not go inside, "which makes it awkward". It was a rule, not a bug
(H18's and the program's notes: "the arch must be walked"), made when
the only way to start the program was a head crossing the arch's plane.
A player who moves by the stick everywhere else has no reason to guess
that this one doorway wants a step of their own feet, and a seated one
cannot take it.

- **The landing is the room's, judged as the range's.** The arc is cast
  in the room (it has to pass the arch, which only the room's walls
  prove), and `Game::may_land` then asks whether the same spot of the
  program is somewhere to stand (`stands_in_program`: an arc dropped on
  it there): the room's floor is bare where the range has its bench and
  its gate's posts.
- **The program starts where they land**: `Game::story` starts it for a
  head anywhere in the room while the door is open, not only one just
  past the arch, and moves the player by `PROGRAM` as it always did. The
  blink of the teleport covers the move.
- **The arc is drawn with the range.** The room past the arch is hidden
  by the portal's plug (H42), and the arc with it: what of the arc is
  past the arch's plane, and its mark, are drawn solid in the portal's
  pass (`stage::arc_through_arch`), over the range's ground, which is
  where they will be.
- **After the program the room is a room**: in and out by an arc while
  its door is open (it was out only).

Not changed: a shut door still refuses an arc both ways (H18).

## H53. The menu opens on a click of the left stick too (2026-12-28)

The owner, in the Linux program on the Quest 1 under SteamVR: "start"
(the left menu button) "launches the SteamOS menu", so the game's own
menu, and with it the skips to Deck 5 and Deck 6, could not be reached.
It is not a binding of ours gone wrong: that system's SteamVR driver
gives the left menu button to a program only while one of its Android
games runs, and to SteamVR's dashboard at all other times. The APK got
the button there; the Linux program never will, and a Steam Frame's own
menu buttons may be kept the same way.

So the menu has a second way in that no runtime takes: a click of the
left stick while it is at rest (the playground's P37, in
`vp_quest::play::controls`, which this game reads its controls through).
Pushed forward the left stick aims a teleport, and a click then is
ignored, so a hard thumb on an arc does not pop the menu. The menu
button stays, for Horizon OS and for the APK anywhere.

Considered and left: asking the driver for the button (it decides by
the name of the Android layer's process, which is not ours to wear), and
a chord of face buttons (X and A are the bow's and the pistol's, B and Y
hide the words: design rule 7 keeps system actions off them).
