# Rover: working rules for agents

A crawler sim of the owner's four-wheel-drive robot, Rover: a VR game and,
from the same code, a headless physics environment for training a driving
policy. It lives in the rust-games monorepo at `games/rover/`. Read the root
`CLAUDE.md` (two levels up) first: its rules (branches and worktrees,
`scripts/land.sh`, `status/`, ports) override anything here.

**The brief is the owner's milestone plan** (M1 test pad, M2 workshop and
yard, M3 forest and rock garden, M4 atmosphere, M5 hilltop; M1 to M3 are
built). Build in that
order and don't jump ahead: the driving feel comes first. Each milestone
ends with something the owner can drive and look at.

## Principles

1. **`rv_sim` is the only physics.** The game draws it and hands it inputs;
   training will step it headless. It has no engine, clock, threads or
   ambient randomness (`deps.toml` bans Bevy there).
2. **Determinism**: fixed step (`sim.physics_hz`), fixed solver iterations,
   the workspace's one Rapier version with `enhanced-determinism`. A test
   checks the same actions give the same bits.
3. **Every vehicle number is in `assets/rover.toml`.** No dimension, mass,
   spring, motor or tire figure in code. The real robot's numbers and STEP
   geometry drop in there (`docs/STEP-IMPORT.md`).
4. **What you see is what the wheels touch**: the test pad is drawn from the
   sim's own colliders (`Sim::static_meshes`); the workshop and its hillside
   are one list of parts (`rv_sim::workshop::parts`) that is both the
   colliders and the picture, in both clients. The trees and ferns
   (`workshop::forest::flora`) are a second list: only a tree's foot is
   solid.
   **After changing the workshop or the forest, bake its light again**
   (Commands): a test fails until you do.
5. Why the physics is built as it is: `docs/DECISIONS.md` (R1 the choice of
   Rapier and the multibody, R2 the wheels as rigid bodies, R7 the hold at
   rest), and where the place comes from: R6 (the owner's direction for the
   forest: Skyline Boulevard, fog, redwoods). Add an entry when you make a
   choice the code can't explain.
6. **Two clients, one simulation.** `rv_game` (Bevy: desktop and web) and
   `rv_quest` (the headset: its own GLES renderer, R3) each draw Rover's
   parts from `RoverPose`; a change to how Rover looks goes in both.

## Layout

| Where | What |
|---|---|
| `assets/rover.toml` | the vehicle model's numbers, embedded as the default config |
| `crates/rv_sim` | the simulation: `sim.rs` (the Rapier world and Rover's bodies and joints), `drive.rs` (throttle and steer to wheel speeds and angles: skid, front, four-wheel), `level.rs` (the two levels and every spot to start from, in the clients' order), `pad.rs` (the test pad and surfaces), `parts.rs` (the solids and paints a level is built of), `workshop/` (milestone 2: `building`, `shop`, `lounge`, `yard`, `robots`; milestone 3: `land` the hillside's height field, its roads and trail, `forest` the trees, ferns, logs and the rock garden; `mesh` the clients' meshes of it all; `light` its lamps, the baked `light.bin` and the probes that light Rover and the trees), `obs.rs` (the observation), `config.rs` |
| `crates/rv_sim/tests` | `vehicle.rs` (how it sits, drives, turns, climbs, stops), `headless.rs` (stepping, reset, determinism, observations), `workshop.rs` (the door, the map's edge, the roads and the trail driven end to end, every spot, the floor, the bake is current) |
| `crates/rv_sim/examples` | `probe` (the model's numbers and headless speed; run after changing `rover.toml`), `wall` (a drive into the wall, step by step), `bake` (the workshop's light) |
| `crates/rv_game` | the Bevy client: `drive.rs` (inputs, the fixed-rate stepping, spawns), `camera.rs` (chase, orbit, ride), `scene.rs` (what is drawn), `workshop.rs` + `lit.wgsl` (the workshop's material: baked light under Bevy's sun; the looks are `rv_quest`'s `world.frag`'s, keep them alike), `hud.rs`, `web.rs` (the page's glue, status global `__rover`); `web/` the kit's loader page |
| `crates/rv_quest` | the headset client on `pk_xr` (the kit's OpenXR shell), no Bevy: `play.rs` (controllers to an action, stepping, where the player stands or rides), `mesh.rs` (the pad from the colliders, Rover's parts), `scene.rs` (the parts placed), `render.rs` + `glsl/` (GLES 3, both eyes in one multiview pass), `app.rs` (Android's loop); `bin/rover_quest_shot.rs` pictures of it on the desktop; `android/` the manifest; its README |
| `quest.sh` | the headset's APK (`pk_xr/apk.sh`): `./quest.sh --install` |
| `xtask/` | `cargo xtask` here: the web build (`pk_xtask`) |
| `tools/` | `serve.py` (the registered server), `shot.mjs` (pictures of the web build, no server needed), `motion.mjs` (how evenly the web build moves what it draws) |

## Commands

| What | Command (from `games/rover/`) |
|---|---|
| Tests | `cargo nextest run -p rv_sim -p rv_game -p rv_quest` |
| The model's numbers | `cargo run --release -p rv_sim --example probe [-- other.toml]` |
| The workshop's light, after changing its parts, the forest or lamps | `~/.claude/bin/reserve -c 12 -- cargo run --release -p rv_sim --example bake` (a minute on 3 cores; writes `light.bin`, commit it) |
| Native client | `cargo run --release -p rv_game -- [--mode skid\|front\|four_wheel] [--spawn workshop\|yard\|lounge\|garden\|road\|grove\|gate\|start\|ramp\|ledges\|rocks\|bumps\|wall] [--door 0\|1] [--eye x,y,z,yaw,pitch] [--camera chase\|orbit\|ride] [--config file.toml]` |
| Web build into `dist/web/` | `cargo xtask web --release` |
| Pictures of the web build | `npm install` once, then `node tools/shot.mjs --query "spawn=ramp&drive=0.5,0" --name x` (into `shots/`) |
| Motion of the web build (run after any change to the frame loop, the camera or how Rover is drawn: pictures and tests cannot see a judder) | `node tools/motion.mjs --query "spawn=road&drive=0.8,0" --name road --limit 0.2`, and `--query "spawn=yard&pan=1" --name pan --limit 0.2` (R8) |
| Serve | `./serve.sh` (registered as `rover`) |
| The headset's APK, installed | `./quest.sh --install` (`crates/rv_quest/README.md`) |
| Pictures of the headset's frames | `cargo run --release -p rv_quest --bin rover-quest-shot -- out.png spawn=rocks stance=ride drive=0.5,0` (`eye=x,y,z look=yaw,pitch` from anywhere; it prints the triangles drawn) |

The page takes the same options as the native client as a query string
(`?mode=front&spawn=rocks&camera=ride&drive=0.4,0`).

## Not built yet

- **The headset client on the owner's Quest 1 as it is now.** That headset
  runs SteamOS, where a native program must draw with Vulkan (`pk_xr`'s
  D14 and D15) and an APK needs that system's Android layer. `rv_quest`
  draws with OpenGL ES and ships as an APK: until it has a Vulkan path
  (as Holodeck has) or the layer is set up, it is checked only by
  `rover-quest-shot`'s pictures. Its frame rate there is not known.
- **VR on a PC headset** (through a desktop OpenXR loader): the headset
  client is for standalone Quests only. Its HUD and sound are not written
  (`crates/rv_quest/README.md`, Not yet).
- The RL harness (gym wrapper, rewards, parallel envs): later, per the brief.
