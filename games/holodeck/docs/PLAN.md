# Holodeck: the plan

The design is `DESIGN.md`. This is the order it is built in and what is
built.

## Levels

The game is built a level at a time (`DESIGN.md`, *The shape of the
game*; DECISIONS H17). Each ends playable in the headset.

- **Level 1. Arrival.** The shuttle down to the pad, the pavilion and
  its people, the X at the desk, the watch and its arrow; Deck 7 bigger
  on the inside (a trail of ranges ending at a bell), the program ending
  to show the room; lunch in the cafeteria; the day done. Nothing goes
  wrong. *Built as the owner's second direction asked (H34 to H37);
  worn by the owner on 2026-12-11, and what that found is in (H42, H45,
  H46). Since then the opening is a six-sided glass shuttle with a
  quiet first six seconds (H49), the land falls away west of the
  pavilion to a much larger facility built down the hill (H48), and the
  pavilion has an upper floor (H50): none of that worn yet.*
- **Level 2. Deck 5, tentacles.** Day two: the trainee is in a mining
  suit whose arms are tentacles from the elbow, bending at the wrist with
  the hand and running on 18 inches past it, a spring-wire soft body
  (H38, H39). Its training is the owner's design: an ore belt, shiny
  rocks taken off it with the suckers at the right moment and dropped in
  bins (H40). *Worn by the owner on 2026-12-11; what that found is in
  (H43, H44, H47).*
- **Level 3. Deck 6, the Yard.** Day three: climbing by the hands up a
  rock face, a fall on purpose, over the top; then a line gun whose
  hook holds in marked plates and pulls its rider up the next two rocks
  to a summit over the quarry's rim (H51). *Built and played by the
  scripted body; not worn.*
- **Level 4 and on. More training decks** off the atrium: a power drill
  and screws, rope skills; and somewhere for the facility down the hill
  (H48) to be gone into. The owner's direction on the story comes
  first.
- **Later: the Rule, the incident and the river.** The first chapter as
  it was built (M1) is cut from the game (H34) and is in the history.
  What was planned after it still stands for when the story wants it:
  the deck that looks broken, a second space that twists the rope
  arrow, a second deck brought back online as a checkpoint with a
  second tool.

Before any level goes to the owner it is played without a headset
(`holodeck-quest-play`, DECISIONS H8) until a blind player gets through
it knowing why; what a headset session finds is tuned before anything
new is built.

The old milestones, for the record: **M1** the first deck and the river
(built, now `Chapter::Deck7`); **M2** in the headset (played once: the
session that asked for levels); **M3** the deck looks broken; **M4** a
second space for the rope arrow; **M5** a second deck, a second tool, a
checkpoint. M3 to M5 are the last item above.

## Built so far

**M1** (2026-12-08), all of it headless-tested, none of it worn:

- `hd_sim`: the level as data (Deck 7 with its arch, bench, gantry, pad
  and stand; the concourse; the meadow; a river 8 m wide that no arc
  crosses; the cut, the hollow and the hut on stilts; the boom
  downstream); 40-odd lines for the guide and the surveyor; `Game`, the
  story over the playground's simulation: ten beats from `Arrive` to
  `Saved`/`Lost`, the Rule (anything of the deck's outside it is unmade,
  and made again on its spot 2 s later, until the power goes), hints after
  35 s of nothing, the river's current, the log taken by the mouth, the
  water (240 s to the hut's floor, 30 s to drain), the form's way back.
- `hd_quest`: the client. Teleport and snap turn as in the playground; a
  menu on the menu button and the left stick's click; subtitles beside the gaze; the objective and
  the water's clock on a raised wrist; a marker on the objective; the
  deck's grid of light, steady, guttering, then emergency red; the
  threshold's sheet of light; the guide's projection; water in the river,
  the cut and the hollow; a jungle; the light going
  from a fair day to a storm's dusk as the water rises; the playground's
  sounds for hands and props, a chirp for each line, wind with the storm;
  jolts in the hands when the power goes and the log lodges.
- Tests: the whole of M1 with hands alone (every arrow from the quiver,
  every haul a hand on the line), the Rule, both endings, the level's
  landings and non-landings, determinism, the panels, the menu and the
  form. Pictures of every beat from `holodeck-quest-shot`.

Found on the way and fixed in the playground, for both games: a hand
reaching for a rope's end beside the bow took the bow out of the other
hand (the line now comes first); a bow hand closing on a rope's end now
slings the bow as it does on a zipline; a second rope arrow into a thing
replaces the first line.

**Since** (2026-12-08, the same day; none of it worn either):

- **The gloves** are on, and fetch what a hand can carry (H2).
- **A body that plays the game** (`hd_quest::body`, `holodeck-quest-play`):
  verbs in, what a player would perceive out, a picture a verb, a film a
  run; `playtests/expert.txt` and `idle.txt` are tests. Blind play-tests
  by agents that have not read the code: `docs/PLAYTESTS.md`.
- **Ines**, the surveyor: she greets whoever goes out to look on the fair
  day, calls up three times as the water rises, and goes up on her roof
  when it is over the step.
- **Weather**: swaying trees and reeds, motes in the deck's light and the
  meadow's sun, rain with the storm, wind that rises with it (H10).
- **Sound** of its own: voices for the guide and Ines, the river, rain,
  the threshold, the incident (`tools/`, `audio/`).
- **The haul is a fight** (H11): the log is wedged, comes off with a
  lurch, and the river takes line back through open hands; hand over
  hand anywhere along the held line.
- **After the first blind round** (`docs/PLAYTESTS.md`): help for an aim
  that keeps missing (H12); remarks for what nobody asked the player to
  do, and no line said to someone it does not fit (H13); Ines's porch,
  lantern and last word, and the day's card (H14); only the arch is a way
  out (H15); the incident says where and "Go" before why.
- Fixed in the playground for both games: a sticky bow dropped without a
  sound when its hand snapped (H9); the lesson's rope following the
  player out of the deck.
- `pk_xr` finds a runtime that is not Meta's (`docs/steam-frame.md` at
  the repo root): untried on a Steam Frame.

**Level 1, the simulation** (2026-12-09; headless-tested, none of it
seen in a headset or drawn by the client yet):

- The world north of the concourse (`level`): a landing pad and a
  shuttle (cabin 2.4 by 4 m, windows either side and in the hatch, a
  ramp under 12 degrees), a path, an atrium 16 by 16 by 7.5 m with glass
  to the north and east, the sign-in desk with its tilted sheet, Decks 5
  and 6 shut along the west wall, the ground and the river carried on
  north. `level::parts` says which pieces are glass, shuttle or a deck's
  door; `pieces()` is still all that collides.
- `Chapter::Arrival`, eight beats (H17): the descent as a shown offset
  (H19), the hatch, the clerk's hail, the X and what passes for one
  (H20), the watch on either wrist (H21), its arrow to Deck 7 (H22), the
  welcome on walking in, the door shut on the running program (H18), two
  closing lines, the program ended, a day's report.
- A crowd (H23) and a clerk; twenty-two new lines for the pilot, the
  clerk and Tamsin, appended after the old ones.
- In the playground: a level says where its board is (P33).
- Tests (`tests/arrival.rs`, `pavilion.rs`, `people.rs`, with the unit
  tests of `sign`, `route` and `lines`): the whole day with hands alone,
  every move a teleport arc the game takes; each rule above; arcs that
  must land and arcs that must not (through glass, into the river, out
  of a shut shuttle); the arrow from everywhere; the crowd for ten
  minutes alone and round a player in the way; determinism.
- Not done: the pavilion stands, empty, in `Chapter::Deck7` too. A hand
  shoved 40 cm past a shut door or hatch goes through it, as through
  any wall here.

**Level 1, the client** (2026-12-09; played by the scripted body and
looked at in pictures, not worn):

- `Play::new` is the whole game from the shuttle; `Play::chapter` and a
  row of the menu pick the earlier chapter (`chapter=deck7` in
  `dev.txt` and the tools). The old chapter's three scripts end as they
  did.
- **The descent** (H26): the world drawn lower and farther back, the
  cabin where it is; no teleport until the hatch opens; a jolt in both
  hands at touchdown. The shuttle has a tail, engines, wings, a rail
  and an intercom; its hatch has its window.
- **The pavilion**: see-through glass in steel mullions, the desk with
  its printed sheet and the ink on it, the pen, the watch, the other
  decks' numbered doors, Deck 7's own door. **The crowd** and the clerk
  (H27): one mesh a frame, a walk cycle, a dozen looks, an arm up to
  hail and a hand out to offer.
- **The watch** (H32): on the wrist that wears it; raised, the
  objective, the place and the metres to go, and a level arrow over it.
  Before it exists, markers in the world; after, a beam only on what is
  in sight.
- **Deck 7 as a place** (H29) while its program runs: an archery range
  in open country, the room's walls as grid only where touched.
- **Words** (H28): the subtitle at 1.8 m, off the lines of sight, in
  front of walls, hidden by B or Y. `tests/sightlines.rs` checks every
  beat of both chapters (seven findings on its first run, none now).
- **Sounds** (H30): its own for every new event (touchdown, hatch,
  the sign-in chime, the watch's clasp, the deck's door, the program
  starting and ending), the cabin in flight and the atrium's murmur;
  the river and the threshold only where they make sense. The new lines
  play from their recordings (a pilot and a clerk, placeholder voices).
- **The end card** of day one: what was done, "Carry on to the rope
  lesson" (`Game::next_module`), "Play it again", "Stay a while". It
  comes along with the player, and the menu has it again (H33).
- **A first blind round** (`docs/PLAYTESTS.md`, H33): all four players
  finished the day; what they tripped on is changed (the card, two
  lines, a 16 s descent, a board to Deck 7, a door that says "INTAKE
  FIRST", the gantry's struts).
- **The rope arrow's line** runs to a reel on the belt (H25), drawn
  with the belt while a line is out.
- **The scripted body** (H31): `stroke`, `bring`, `follow`, the watch
  read as a person reads it. `playtests/arrival.txt` (35 verbs, 2:26 of
  game time) and `arrival-fumbler.txt` (57 verbs, 3:01: a scribble, a
  dropped watch, a wander, three missed arrows) both end at `DayDone`,
  as tests.
- Measured with the picture tool: the heaviest view of day one is
  45,300 triangles in 73 draw calls; the earlier chapter's is 41,800 in
  79 (it was 37,200 in 70 before the pavilion stood north of it). The
  land's fixed mesh is 29,700 triangles, under the test's 30,000.

**Level 1, rebuilt** (2026-12-10; played by the scripted body, not
worn), the owner's second direction:

- **The river chapter is cut** (H34): the Rule, the incident, the storm,
  the surveyor, the form, `Chapter` and its menu row, and the three
  scripts that played it.
- **Deck 7 is bigger on the inside** (H34): the program is a world of
  its own at `PROGRAM`, entered by walking through the arch and left,
  wherever the player is, in the middle of a bigger room; nothing of the
  deck shows until the end (H36), then the reveal.
- **A trail of ranges** (H35): balloons, drifting balloons, the rope
  arrow at a case on a ledge, paper birds out of the case, the bell.
  Moving targets are steered game balloons the assist leads (P34).
- **Lunch** (H37): the cafeteria, the cook, trays, four pans of
  handfuls that come apart, eating by hand; the card counts bites and
  bits on the floor.
- New lines for Tamsin, and a cook with a voice of her own (`tools/voices`).
- The scripted body learned `put`, `step`, `step to`, the free hand's
  arc with a tray held, and to take the nearest of a kind (H37).
  `playtests/arrival.txt` (5:11 of game time) and `arrival-fumbler.txt`
  (7:01: a scribble, a dropped watch, the right wrist, 29 arrows for 9
  targets, six bits on the floor) end at `DayDone`, as tests.

**Level 2, Deck 5's first cut** (2026-12-10; played by the scripted
body and pictured, not worn), the owner's direction: tentacles about a
hand across that run 18 inches past the hand to a blunt point, flop with
soft-body physics, up the forearm a bit past the wrist; no hands drawn;
the watch on the tentacle (H38).

- `hd_sim::tentacle`: a chain of beads, four held by the hand from past
  the wrist to the knuckles, fourteen free; position-based dynamics with
  a bend that is firm at the root and limp at the tip; kept out of
  Deck 5's floor and walls and out of the other arm's tentacle; dragging
  where it touches. Tests: it sags held level, swings behind a moving
  hand and settles, comes down on the floor and never through it, the
  two never pass through each other, a teleport carries it and a wild
  arm never breaks it.
- Deck 5 is Deck 7's room built again a kilometre north
  (`level::DECK5`), its arch a shut door, its name on the far wall; the
  guide stands in it. `Beat::Tentacles` is reached from the day's card
  (*On to Deck 5*) or from the menu anywhere (*Skip to Deck 5*).
- Drawn: a tube on a smooth curve through the beads, rounded at both
  ends, wet (the shiny look), paler beneath, two rows of suckers from the
  knuckles out; the hands are not drawn on a tentacle arm, and the
  watch's strap is let out round it.
- Four new lines for Tamsin, recorded (77 of 77).
- For agent testers: a missed arrow now says how far it passed from the
  target and which way (left or right, high or low); the body reads its
  tentacles and can `swing` its arms; `tests/playthrough.rs` goes to
  Deck 5 from the card and from the menu.

**Level 2, the suit and the belt** (2026-12-10; played by the scripted
body and pictured, not worn), the owner's direction after wearing the
first cut: the tentacle up to the elbow, the forearm straight, a bend at
the wrist as the hand bends (more than it), then a spring wire stiff by
the wrist and limp at the tip; no shivering when still; the tentacles
part of a space suit; a conveyor of rocks, shiny ones grabbed with the
suckers on the trigger, timed.

- The shiver the owner saw was two things: the old bend pulled each bead
  without pushing back on the ones before it (energy fed in each frame,
  a flutter), and Deck 5 is a kilometre out, where an f32 resolves 60
  micrometres, more than gravity moves a bead in a step. Both are fixed
  (H39) and tested: held still, nothing moves more than that rounding in
  a frame, in the tentacle's own tests and in the game in Deck 5
  (`tests/deck5.rs`); knocked, it swings and is still again within two
  seconds.
- The arm: an elbow guessed from the head and the hand (`Arm::estimate`),
  the forearm held straight to the wrist, the tentacle leaving the wrist
  1.6 times as bent as the hand is; a white suit cuff with a steel collar
  at the elbow; the watch on the forearm at the wrist.
- `hd_sim::mine`, the belt (H40): rocks of 6 to 15 cm, about two in five
  shiny, come every 1.4 to 2.6 s for a 90 s shift at 0.28 m/s; the
  trigger fires a tentacle's suckers for 0.35 s; a rock touched in that
  time sticks while the trigger is held, and weighs the tentacle down by
  its size; ore let go over either bin is banked, slag there is counted
  against, ore off the end or on the floor is lost. A board over the belt
  keeps the tally and the time; the menu runs another shift.
- Ten lines for Tamsin (four of them rewritten for the suit), recorded.
- For agent testers: the body reads the belt and the board, and can
  `slap` a tentacle down across a passing rock (squeezing at a chosen
  moment of the downswing), `bin` what it holds, `squeeze` and `ease`;
  a squeeze that bites on nothing says how far the nearest rock was.
  `tests/playthrough.rs` plays a shift through and runs another.

**The facility, the opening, the upper floor and Deck 6** (2026-12-24),
headless-tested and played by the scripted body, none of it worn:

- The shuttle (H49): six sides of glass, a 24 s descent, the pilot
  silent for the first 6 s and finished before touchdown; his first
  line reworded and recorded again.
- The hill and the Works (H48): `level::hill_y`, the rim at
  `RIM_X`, hillside slabs no arc lands on; `hd_quest::works` draws five
  stepped levels, the valley's yards, the lift's rails and cars; an
  overlook out over the first roof; thinner haze.
- The gallery (H50): the pavilion's upper floor over the decks' hulls,
  a balcony, a ramp drawn as a stair.
- Deck 6 (H51): `level::yard` (three steps, nine holds, the gun's
  stand, two anchor plates), `hd_sim::climb` (grips, the body following
  the hand, falling, standing up onto a ledge, the line's pull, the
  lesson's six stages, a tally), 18 lines for Tamsin, recorded;
  `hd_quest::yard` draws it, with the land round the rim and a pennant
  on the summit; the menu skips to it, starts it again and leaves it;
  its card at the top. The playground's harpoon now takes its plates
  from the level (playground P36).
- For agent testers: `grab` works on a hold or an edge, `heave` pulls
  the holding hand down to the hip, `let go` opens both hands, `fire`
  points what a hand holds at a thing and squeezes once; the body says
  where it is on the rock. `playtests/deck6.txt` is the run,
  `tests/playthrough.rs` plays it.

Two blind players then played Deck 6 (PLAYTESTS, *Deck 6, round 1
blind*); what they found is in: the edge is pulled over, the card waits
for a hand on the pennant, a plate on the first step, three more of her
lines.

**A Linux program too** (2026-12-27; drawn into a simulated headset's
eyes, worn by nobody):
- `holodeck` (`hd_quest`'s new binary) is the game on a Linux OpenXR
  runtime: `app.rs` is one loop, with Android's activity or a plain
  `main` under it (README, *On Linux*; the kit's DECISIONS, D13). For
  SteamOS on a Quest 1 and, in the long run, a Steam Frame
  (`docs/steam-frame.md`).
- `frames=<n>` and, on Linux, `shot=<file.png>`: a test run that ends by
  itself and leaves its last frame as the runtime got it.
- `linux.sh` builds it for the headsets' processor (arm64 Linux) into a
  folder to copy over, with `xr-probe`.
- On a Quest 1 with SteamOS (2026-12-27): the native program gets a
  GLES session from SteamVR and no images to draw to (Qualcomm's driver
  lacks `GL_EXT_semaphore`; the kit's DECISIONS, D14), so it would need
  Vulkan there. The APK runs there too, in that system's Encore,
  after a fix to `pk_xr`'s EGL loading: started from its log's
  evidence, not yet played through the lenses.
- **It draws with Vulkan** (the same day; the kit's DECISIONS, D15):
  `app.rs`'s loop takes a `Screen`, OpenGL ES's or Vulkan's
  (`vp_quest::render_vk` on `pk_xr::vulkan`), Vulkan first on Linux,
  `gfx=` to say. On the Quest 1 the native program now runs under
  SteamVR, from Steam's library, at the panels' 72 frames a second at
  `scale=0.7` (the launcher's default there) in every beat tried, where
  the APK in Encore, at 1216 × 1344, has over half its frames
  reprojected; at that size the native one matches it with `ffr=3`.
  Measured with the panels held on and the dashboard hidden (the first
  figure, half rate, was taken with the dashboard up).
- The first worn tries found choppy sound and no hands (D15). The
  sound's buffer is fixed and measured clean. The hands: SteamVR there
  writes a controller's position without vouching for it, and the game
  dropped it; `pk_xr` takes it now. Proved unworn with the driver's
  simulated controllers (`crates/engine/pk_xr/quest1-bench.sh`, and
  `hands=1` here): hands located and following, a teleport from each
  hand, trigger, grip, a button and a snap turn, and a picture with both
  hands and the arc.
- Not done: the native program played by a person since the fix; a
  Frame's answers (does GLES draw there, how fast is Vulkan).

**An arc goes through Deck 7's open arch** (2026-12-27, H52; the owner,
wearing the native build: the walking teleport would not go inside).
`Game::may_land` takes a landing in the room where the range has ground
to stand on, the program starts where it comes down, and the arc past
the arch is drawn with the range seen through it. After the program the
room is entered by an arc as it is left. Tested headless (the story, the
client's controls, the arc's drawing); the scripted days now go in by
the arrow's last hop. Not yet worn.

**The menu opens on a click of the left stick too** (2026-12-28, H53;
the owner, wearing the Linux program: the menu button opened SteamVR's
dashboard, so the skips could not be reached). The stick has to be at
rest, so a click while aiming a teleport is not the menu. Tested
headless (both clients' controls); not yet worn.

**Known gaps**: the changes made after the blind round have been played
by the scripts but not by a second blind round; leaving Deck 6 sets the
player down at lunch as Deck 5 does, with nothing said; the plateau
round the yard can be stepped onto from the summit (a 2 m drop, and the
teleport brings one back); the buttons ("the grip", "the trigger") are
named but never shown on the controller; nothing of H48 to H51 has been
worn, so how the fall,
the line's pull and the climb feel (and whether they sit well) is not
known; the Works cannot be gone down to; Deck 6 is entered from the
menu, not through its door; the yard's rock is plain boxes; walkers go round the pad while the shuttle is still
coming down onto it; the pavilion's people have no voices; the watch's
panel is the old wrist panel with an arrow beside it, not a face drawn
on the watch; the case is a plain box; the guide outside the deck is a
voice with no wrist figure, and inside the program she is drawn as the
same hologram she is in the room; nothing here has been measured on a Quest 1 (the heaviest picture is
under 32,000 triangles of statics, by test).
