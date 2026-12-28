# VR Interaction Playground: working rules for agents

A test level for hand interactions in VR, after the owner's plan (the
"VR Interaction Playground" doc): stations that each prove one kind of
interaction, tuned until it feels right. It lives in the rust-games
monorepo at `games/vr-playground/`. Read the root `CLAUDE.md` (two levels
up) first: its rules (worktrees, `scripts/land.sh`, `status/`, ports)
override anything here.

**The brief is `docs/PLAN.md`**, the owner's plan (the canonical copy; it
began as a claude.ai doc, which is no longer kept up). Build its stations
in order, and update its *Built so far* section when one lands or when the
build departs from the plan.

The target is a **Quest 1** with Touch controllers (no finger curl), on the
kit's `pk_xr`; the Index comes later.

## Principles

1. **`vp_sim` is the only physics and the only game logic.** It has no
   engine, clock or GPU (`deps.toml` bans Bevy). The client hands it the
   controllers in world space and draws its views; every interaction is
   tested headless in `vp_sim/tests/interactions.rs` with scripted hands
   (`vp_sim::script`).
2. **Every feel number is in `Tuning`** (`vp_sim/src/tuning.rs`), and each
   can be overridden in the headset's `dev.txt` without a rebuild.
3. **The room is data**: `vp_sim::room` (pieces, props, buttons, stations,
   the window and the orb's circle). The client draws `room::pieces()`, so
   what you see is what the hands touch.
4. Why it is built as it is: `docs/DECISIONS.md`. Add an entry when you
   make a choice the code can't explain.

## Layout

| Where | What |
|---|---|
| `crates/vp_sim` | `room.rs` (the level), `sim.rs` (Rapier world: physics hands, grabbing, throwing, gloves, crushing, the bucket, buttons, the orb), `tuning.rs`, `script.rs` (scripted hands for tests and pictures) |
| `crates/vp_quest` | the headset client: `play.rs` (controllers to hands, stations, the rig, passthrough wanted), `scene.rs` (what a frame draws), `hud.rs` (the menu, the subtitle, the wrist guide's dwell), `panels.rs` (every text panel's words, size and place, without a GPU; `tests/sightlines.rs` plays each step of the games on it and fails if a panel is in the way), `mesh.rs`, `render.rs` + `glsl/` (multiview GLES; the same shaders compile for Vulkan), `render_vk.rs` (the same renderer on `pk_xr::vulkan`, Linux: keep the two drawing alike, scene code uploads through `MeshStore`), `draw.rs`, `app.rs` (Android loop); `playground-quest-shot` draws frames headless on Linux |
| `quest.sh` | builds `dist/quest/vr-playground.apk` (`--install` puts it on the headset) |

## Checks

`cargo nextest run -p vp_sim -p vp_quest`, then the workspace checks in the
root `CLAUDE.md`. Look at a change with
`cargo run --release -p vp_quest --bin playground-quest-shot -- shots/x.png scene=pull`
(`shots/` is ignored).
