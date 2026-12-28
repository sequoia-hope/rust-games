# Holodeck: working rules for agents

A VR adventure for the Quest 1 (working title): you arrive at a mining
company's training institute for orientation, and are trained a deck at
a time (archery in Deck 7, a mining suit's tentacles in Deck 5, climbing
in Deck 6). The story it began with (the power goes, and what the
holodeck made stops being unmade at its door) is cut for now
(DECISIONS H34) and kept for when the owner wants it. It lives in the
rust-games monorepo at `games/holodeck/`. Read the root `CLAUDE.md` (two
levels up) first: its rules (worktrees, `scripts/land.sh`, `status/`,
ports) override anything here.

**The brief is `docs/DESIGN.md`** (the owner's playtest notes of
2026-12-08, distilled: the world, the rules of the holodecks, the guide,
the company, what a level must do). **`docs/PLAN.md`** is the milestones
and what is built; update its *Built so far* when something lands.
`docs/DECISIONS.md` is why it is built as it is: add an entry when you make
a choice the code can't explain.

## Principles

1. **The hands are the playground's.** `hd_sim` runs `vp_sim` (the VR
   Interaction Playground's simulation) with a level of its own
   (`Sim::with_level`); the bow, the quiver, the rope arrow, grabbing and
   teleporting are that crate's, tuned in that game's stations. A hand-feel
   bug is fixed there, for both games (DECISIONS H1). Don't copy its code
   here.
2. **`hd_sim` is the only game logic**: the level (`level.rs`), the script
   (`lines.rs`) and the story (`lib.rs`: the beats, the Rule, the water).
   No engine, clock or GPU (`deps.toml`). Everything a player can do is
   tested headless with scripted hands (`tests/`): `hands.rs` plays the
   whole of M1 with nothing but hands.
3. **Every space has one problem only its tool solves, and something at
   stake** (DESIGN, *What a level must do*). If a teleport or a walk solves
   it, the level is wrong: make the test that proves it isn't
   (`tests/level.rs`).
4. **Nothing sits between the eyes and the hands**: words are spoken,
   subtitled beside the gaze, and on the wrist when it is raised
   (DECISIONS H28). `tests/sightlines.rs` computes it for every beat:
   when a beat has the player look at something new, give it a step
   there and name the thing in `Play::task_points`. System actions are
   in the menu (the menu button or the left stick's click, never a
   gameplay button); B and Y only hide the words.
5. **Budget for a Quest 1**: `meshes.rs` has a test on its triangle
   counts; the picture tool prints draw calls and triangles.
6. **Play it before asking anyone to wear it.** A change to the story, the
   level or what the player is told is played with `holodeck-quest-play`
   (README, *Without a headset*): by the scripts in `playtests/`, which
   must still end as they did, and, for anything a player has to
   understand, by an agent that has not read the code (`docs/PLAYTESTS.md`
   has the brief). The body is not told the objective: if a script needs a
   step the game never tells a player to take, the game is wrong.

## Layout

| Where | What |
|---|---|
| `crates/hd_sim` | `level.rs` (the pad and shuttle, the pavilion, Deck 7 and its program's range at `PROGRAM`, the cafeteria, the land, as `vp_sim::room` data), `lines.rs` (every spoken line; `examples/script.rs` prints them as JSON), `lib.rs` (`Game`: day one's beats, the range's targets, the program's start and end, lunch, Deck 5), `tentacle.rs` (day two's tentacles: a soft body of beads from the elbow), `mine.rs` (Deck 5's ore belt, its rocks and bins), `climb.rs` (Deck 6's yard: climbing by the hands, falling, the line gun's pull) |
| `crates/hd_quest` | the headset client: `play.rs` (controllers to hands, teleport and turn, the panels, sounds, haptics, the move into the program and back), `hud.rs` (subtitle, wrist and watch, menu, the day's cards), `sight.rs` (what blocks a line of sight), `meshes.rs` + `stage.rs` (what is drawn beyond the playground's props and hands: the land, the pavilion, the shuttle, the crowd, the deck as a room and as a place), `works.rs` (the hill west of the pavilion and the facility built down it: a view), `mine_bay.rs` and `yard.rs` (Deck 5's and Deck 6's programs), `app.rs` (the loop, and what Android's activity and a Linux program each bring to it: the APK, and the `holodeck` binary for a Linux OpenXR runtime); `holodeck-quest-shot` draws frames headless on Linux |
| `crates/hd_quest/src/body.rs`, `bin/holodeck_quest_play.rs` | the scripted body and the tool that plays the game with it, a verb at a time; `playtests/*.txt` are whole runs, `tests/playthrough.rs` plays them |
| `tools/`, `audio/` | the voices and sounds: how they are made (`tools/voices`), and what the APK carries (`audio/`) |
| `quest.sh` | builds `dist/quest/holodeck.apk` (`--install` puts it on the headset) |
| `linux.sh` | builds `dist/linux/holodeck-aarch64/` (the Linux program for a headset's processor, its sounds, `xr-probe`, and the launcher for a Quest 1 running SteamOS) |

## Checks

`cargo nextest run -p hd_sim -p hd_quest`, and, since the simulation is
the playground's, `-p vp_sim -p vp_quest` whenever those crates were
touched; then the workspace checks in the root `CLAUDE.md`. Look at a
change with
`cargo run -p hd_quest --bin holodeck-quest-shot -- shots/x.png beat=ledge`
(`shots/` is ignored), and read the picture: the tool's `do=` plays the
scripted body's verbs first, so any moment of a level can be looked at.
