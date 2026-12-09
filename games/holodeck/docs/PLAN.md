# Holodeck: the plan

The design is `DESIGN.md`. This is the order it is built in and what is
built. Each milestone ends playable in the headset.

## Milestones

- **M1. The first deck and the river.** Deck 7's three lessons, the
  incident, one river, one log, one hut; saved or the form. *Built; not
  yet tried in a headset.*
- **M2. In the headset.** The owner plays M1. Tune what the session finds
  (the haul's length and weight, the arc's reach across the meadow, text
  sizes, the four minutes), fix the hand-feel bugs it finds in `vp_sim`
  before anything new. Before that session, the chapter is played without
  a headset (`holodeck-quest-play`, DECISIONS H8) until a blind player
  gets through it knowing why.
- **M3. The deck looks broken.** The notes' art target: grid walls that
  flicker and tear after the incident with the jungle behind them, props
  that glitch between wireframe and solid as they are made. *Done ahead
  of it: rain, motes, trees with boughs that sway, reeds, recorded voices
  and a river that sounds like one (H10, `tools/`).*
- **M4. A second space that twists the rope arrow** (a dam of several
  logs, or a thing that must be held while another is hauled), and the
  form with checkboxes that are ticked.
- **M5. A second deck, a second tool, a checkpoint**: a damaged deck found
  in the land, brought back online to become the spawn point, issuing the
  next tool (the notes' candidates: vines, the gravity glove, the
  netherworld orb), in a space only it solves.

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
  menu on the menu button; subtitles beside the gaze; the objective and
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

**Known gaps**: a session started at `beat=river` has no bow in hand;
a glove's catch at the arch can be told twice (caught, then unmade); the
form's checkboxes are text; the log and the case are
plain boxes; the guide outside the deck is a voice with no wrist figure;
nothing here has been measured on a Quest 1 (the heaviest picture is
under 30,000 triangles of statics, by test).
