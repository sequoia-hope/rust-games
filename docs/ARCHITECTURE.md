# Architecture

How the crates and games in this repo fit together. The rules for working
here are in the root `CLAUDE.md`; each crate's and game's own docs go
deeper.

## Dependency direction

```
games/midnight-playground (mp_*)      games/snowboarding (sb_*)
        │        │                            │
        │        └──────────────┐             │ (patches only, today;
        ▼                       ▼             ▼  pk_shell adoption planned)
 crates/music (music)      crates/engine (pk_*) ──► crates/engine/patches
                                                    (wgpu, wgpu-hal,
                                                     bevy_ui_render)
```

Games depend on the shared crates; the shared crates never depend on a
game. `deps.toml` holds each crate's allowed workspace dependencies and
banned dependency sets, and `cargo xtask check-deps` enforces them.

## The shared crates

**crates/engine — Playground Kit**, carved from Midnight Playground so its
sister games build on one library instead of copies (`docs/PLAN.md` there):

| Crate | Layer | What |
|---|---|---|
| `pk_math` | 0 | the math kernel (libm with ECMAScript semantics), rng, noise, vectors: deterministic on every platform |
| `pk_lockstep` | 0 | lockstep simulation traits and helpers: recording, hashing, fuzz |
| `pk_canvas` | 0 | Canvas 2D on tiny-skia with runtime fonts |
| `pk_shell` | 1 | the Bevy client shell: plugins, params, load status, settings store, web glue, warm-up, debug overlay, recorder |
| `pk_xr` | 1 | the headset shell for a game's own GLES renderer: OpenXR on a standalone Quest with no loader, the eyes' multiview swapchain, the Touch controllers, a headless GLES context for pictures; the APK script (`apk.sh`) |
| `pk_xtask` | tools | the library behind each game's `cargo xtask`: web build, size, profiling build, check-deps, imgdiff |

Midnight Playground uses all of them. Snowboarding's web client uses the
patches today (its headset client is on `pk_xr` and `pk_canvas`);
its adoption of `pk_shell` is planned (`crates/engine/docs/handoff-snowboarding.md`,
now simply a task for whichever session does it).

**crates/music — the music engine** (package `music`): procedural music
from the Music Lab, per sample, also built as a standalone AudioWorklet
wasm (`music.wasm` and its shim `crates/music/web/music-worklet.js`). Both
games' radios play it, each with its own station table (a JSON file the
game passes in); its redesign is `crates/music/PLAN.md`.

## The games

- **games/midnight-playground** — the street racer: simulation crates
  (`mp_track`, `mp_levels`, `mp_vdyn`, `mp_sim`), world generation
  (`mp_scene`, `mp_worldgen`, `mp_builder`, `mp_atlas`), audio
  (`mp_exhaust`, `mp_audio`), networking (`mp_net`, `mp_host`) and the Bevy
  client `mp_game`; also the legacy JS game (frozen). Docs:
  `docs/rust-port/SPEC.md`, `ROADMAP.md`, `DECISIONS.md` there.
- **games/snowboarding** — the 1080°-style snowboarding game: `sb_sim`
  (simulation), `sb_radio` (announcers), `sb_game` (Bevy client; its radio is the
  shared music engine) and `sb_quest` (the headset client: the same
  simulation in first person on `pk_xr`, its words drawn with `pk_canvas`,
  its radio the music engine too).
- **games/mech-works** — a mech game whose mech walks on a learned,
  damage-tolerant locomotion policy (Rapier sim, PPO training through
  PyO3, a hand-rolled MLP in the browser). Spec only so far:
  `docs/SPEC.md` there; crates will be `mw_*`.
- **games/vr-playground** — the VR Interaction Playground, stations for
  hand interactions in a Quest: `vp_sim` (Rapier hands, props, gloves; no
  engine) and `vp_quest` (the headset client on `pk_xr`, with
  passthrough).
- **games/holodeck** — Holodeck (working title), a VR adventure for a
  Quest: `hd_sim` (its level, script and story over `vp_sim`, which it
  runs with a level of its own) and `hd_quest` (the headset client, on
  `vp_quest`'s renderer, meshes and hands, and `vp_audio`). The one game
  that depends on another's crates: the playground is the lab its hands
  are tuned in (`games/holodeck/docs/DECISIONS.md`, H1).

## One workspace

The root `Cargo.toml` is the only workspace manifest, because Cargo honours
`[patch]` and `[profile]` only at the root: every game gets the same patched
wgpu and the same profiles. One `Cargo.lock` means every game builds on the
same dependency versions, and `cargo check --workspace` proves a change to
a shared crate against every consumer here. Build output is one shared
`target/` per checkout; each game's web build goes to its own `dist/`
(`pk_xtask::set_root`).

## Outside consumers

Known today: `~/Software/render/bevy_runtime` patches wgpu from
`crates/engine/patches`. New games may live outside the repo and depend on
the shared crates by path or git URL; that is why their APIs are kept stable
and changes logged in each crate's `CHANGELOG.md`. Nothing in this repo
refers to code outside it.
