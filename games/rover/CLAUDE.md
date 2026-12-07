# Rover: working rules for agents

A crawler sim of the owner's four-wheel-drive robot, Rover: a VR game and,
from the same code, a headless physics environment for training a driving
policy. It lives in the rust-games monorepo at `games/rover/`. Read the root
`CLAUDE.md` (two levels up) first: its rules (branches and worktrees,
`scripts/land.sh`, `status/`, ports) override anything here.

**The brief is the owner's milestone plan** (M1 test pad, M2 workshop and
yard, M3 forest and rock garden, M4 atmosphere, M5 hilltop). Build in that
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
4. **What you see is what the wheels touch**: the scene draws the sim's own
   colliders (`Sim::static_meshes`), in both clients.
5. Why the physics is built as it is: `docs/DECISIONS.md` (R1 the choice of
   Rapier and the multibody, R2 the wheels as rigid bodies). Add an entry
   when you make a choice the code can't explain.
6. **Two clients, one simulation.** `rv_game` (Bevy: desktop and web) and
   `rv_quest` (the headset: its own GLES renderer, R3) each draw Rover's
   parts from `RoverPose`; a change to how Rover looks goes in both.

## Layout

| Where | What |
|---|---|
| `assets/rover.toml` | the vehicle model's numbers, embedded as the default config |
| `crates/rv_sim` | the simulation: `sim.rs` (the Rapier world and Rover's bodies and joints), `drive.rs` (throttle and steer to wheel speeds and angles: skid, front, four-wheel), `pad.rs` (the test pad and surfaces), `obs.rs` (the observation), `config.rs` |
| `crates/rv_sim/tests` | `vehicle.rs` (how it sits, drives, turns, climbs, stops), `headless.rs` (stepping, reset, determinism, observations) |
| `crates/rv_sim/examples` | `probe` (the model's numbers and headless speed; run after changing `rover.toml`), `wall` (a drive into the wall, step by step) |
| `crates/rv_game` | the Bevy client: `drive.rs` (inputs, the fixed-rate stepping, spawns), `camera.rs` (chase, orbit, ride), `scene.rs` (what is drawn), `hud.rs`, `web.rs` (the page's glue, status global `__rover`); `web/` the kit's loader page |
| `crates/rv_quest` | the headset client on `pk_xr` (the kit's OpenXR shell), no Bevy: `play.rs` (controllers to an action, stepping, where the player stands or rides), `mesh.rs` (the pad from the colliders, Rover's parts), `scene.rs` (the parts placed), `render.rs` + `glsl/` (GLES 3, both eyes in one multiview pass), `app.rs` (Android's loop); `bin/rover_quest_shot.rs` pictures of it on the desktop; `android/` the manifest; its README |
| `quest.sh` | the headset's APK (`pk_xr/apk.sh`): `./quest.sh --install` |
| `xtask/` | `cargo xtask` here: the web build (`pk_xtask`) |
| `tools/` | `serve.py` (the registered server), `shot.mjs` (pictures of the web build, no server needed) |

## Commands

| What | Command (from `games/rover/`) |
|---|---|
| Tests | `cargo nextest run -p rv_sim -p rv_game -p rv_quest` |
| The model's numbers | `cargo run --release -p rv_sim --example probe [-- other.toml]` |
| Native client | `cargo run --release -p rv_game -- [--mode skid\|front\|four_wheel] [--spawn start\|ramp\|ledges\|rocks\|bumps\|wall] [--camera chase\|orbit\|ride] [--config file.toml]` |
| Web build into `dist/web/` | `cargo xtask web --release` |
| Pictures of the web build | `npm install` once, then `node tools/shot.mjs --query "spawn=ramp&drive=0.5,0" --name x` (into `shots/`) |
| Serve | `./serve.sh` (registered as `rover`) |
| The headset's APK, installed | `./quest.sh --install` (`crates/rv_quest/README.md`) |
| Pictures of the headset's frames | `cargo run --release -p rv_quest --bin rover-quest-shot -- out.png spawn=rocks stance=ride drive=0.5,0` |

The page takes the same options as the native client as a query string
(`?mode=front&spawn=rocks&camera=ride&drive=0.4,0`).

## Not built yet

- **VR on a PC headset** (through a desktop OpenXR loader): the headset
  client is for standalone Quests only. Its HUD and sound are not written
  (`crates/rv_quest/README.md`, Not yet).
- The RL harness (gym wrapper, rewards, parallel envs): later, per the brief.
