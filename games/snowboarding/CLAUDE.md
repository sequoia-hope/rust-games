# Snowboarding: working rules for agents

A 1080°-style snowboarding game: Rust + Bevy 0.19.1 + wasm. Since
2026-10-18 it lives in the rust-games monorepo at `games/snowboarding/`:
read the root `CLAUDE.md` (two levels up) first; its rules (one agent
follows a task into the shared crates, branches and worktrees,
`scripts/land.sh`, `status/`) override anything here. The sister game is
`../midnight-playground`, which this one borrows from: when you need a Bevy
0.19 idiom, its `crates/mp_game` is the best reference, and so is
`~/.cargo/registry/src/*/bevy_*-0.19.1`. The shared engine (Playground
Kit) is `crates/engine/` at the repo root; adopting its `pk_shell`
(`crates/engine/docs/handoff-snowboarding.md`) is open work. The radio is
the shared music engine (`crates/music`) playing this game's station
table, `crates/sb_game/stations.json`.

## Principles

1. **The simulation is a library** (`sb_sim`): no Bevy, no clock, no
   threads. It steps a `Session` one fixed tick (`TICK`, 1/120 s) at a time
   through its countdown, scripted start-ramp drop-in, run and results.
   The client only reads it and feeds it `Input`.
2. **What is drawn is what is ridden**: the client meshes `Course::height`
   at `Course::mesh_rows`/`mesh_columns`; never invent terrain in the client.
3. Only `sb_game` depends on Bevy. Keep `ClientPlugins` (`plugins.rs`) in
   step with Bevy features you turn on.
4. **Two clients, one simulation.** `sb_game` (Bevy: the web and the
   desktop) and `sb_quest` (the headset: its own GLES renderer on `pk_xr`,
   first person, steered by leaning; `crates/sb_quest/README.md`) both
   draw `sb_sim`. A change to a course's look (`world.rs` in each: the
   light, the trees, the gates) goes in both; a change to how the game
   plays goes in `sb_sim` and reaches both.

## Commands

| What | Command |
|---|---|
| Tests (this game's crates; the whole workspace: root `CLAUDE.md`) | `cargo nextest run -p sb_sim -p sb_radio -p sb_game -p sb_quest` |
| Lints | `cargo clippy -p sb_sim -p sb_radio -p sb_game -p sb_quest --all-targets` |
| Web build into `dist/web/` | `cargo xtask web --release` (`--only webgpu\|webgl2`) |
| Wasm sizes | `cargo xtask size` |
| Headless CPU race, for tuning physics | `cargo run --release -p sb_sim --bin sb-sim -- <course> <mode>` |
| Native client | `cargo run --release -p sb_game -- --course pipe --go [--auto]` |
| The headset's APK, installed | `./quest.sh --install` (`crates/sb_quest/README.md`) |
| Pictures of the headset's frames | `cargo run --release -p sb_quest --bin snowboarding-quest-shot -- out.png course=timber secs=12 look=0,-40` |
| Whole headset runs by a scripted player (time, wipeouts, how calm the view stayed) | `cargo run --release -p sb_quest --bin snowboarding-quest-play -- style=body` |
| The whole test suite (`--web`: also the browser checks, server up) | `cargo xtask check [--web]` |
| Random screen changes in the browser, failing on errors, freezes, heap growth | `node tools/stress.mjs [--steps 200] [--seed 1] [--backend webgl2] [--touch --size 844x390]` |
| The wasm heap across rides, restarts, course changes | `node tools/heap-probe.mjs [webgl2\|webgpu] [ride restart course long]` |
| Every course ridden, failing on heap growth or GPU buffers re-made every frame | `node tools/courses.mjs [--backend webgl2] [--touch --size 390x844]` |
| A cheap Android phone stood in for: every course's frame time, draw calls, triangles, canvas and heap, at the quality tier the game picks for it (reads `dist/web/` from disk: no server, works in a worktree) | `node tools/perf-phone.mjs [--device low\|mid\|high] [--gpu software] [--query quality=high] [--runs 3] [--portrait]` |
| The music sounds and the announcers talk (web) | `node tools/radio-check.mjs [--backend webgl2]` |
| The announcers' script as JSON (after editing `sb_radio/src/script.rs`) | `cargo run -p sb_radio --example script > tools/announcers/lines.json` |
| Record the announcers' new or changed lines; check them by ASR | `/mnt/carson/qwen3-speech-bench/tts-venv/bin/python tools/announcers/render.py`, then `.../asr-venv/bin/python tools/announcers/check.py --model /mnt/carson/qwen3-speech-bench/models/Qwen3-ASR-1.7B` |
| A picture of the web build (needs the server up) | `node tools/shot.mjs --query "course=timber&go=1&auto=1&skip=20" --name x [--backend webgl2] [--touch]` |

Toolchain: Rust 1.99.0 with `wasm32-unknown-unknown` (`rust-toolchain.toml`),
`wasm-bindgen-cli` at exactly the `wasm-bindgen` version in `Cargo.lock`
(0.2.129; `cargo xtask web` checks it), `wasm-opt` for release builds.

## Tests to keep

- A crash "on a screen change" is caught by `sb_game/src/tests.rs`: add a
  test there that drives it by keys or touch, and let `Harness::check`
  hold the invariants. Headless frames are of even length; a bug that
  depends on uneven frame times (as the glyph-atlas leak did) needs them
  jittered (`tests/leak.rs` shows how).
- Nothing may be re-uploaded every frame in bulk: on an iPhone a fresh
  200 KB buffer a frame (Avalanche Bowl's falling snow, a mesh rebuilt on
  the CPU) killed the tab within seconds, though Chrome never minded. Move
  things with transforms or in a shader (`snowfall.wgsl`, `wind.wgsl`). Held by
  `every_course_uploads_little_per_frame` and `tools/courses.mjs`.
- Never animate a `TextFont` size: every distinct size gets glyph atlases
  that are never freed (it leaked about 8 MB a run until a phone killed the
  tab). Scale with `UiTransform` instead.
- The announcers' voices must stay unlike midnight-playground's DJs (and
  Dani and Wren are friends and old rivals, not a couple). Check a new
  voice with `tools/announcers/compare.py ../midnight-playground/tools/dj-voice/voices`
  (the tts venv's python).
- The announcers are a high-energy **television** sports booth
  (play-by-play and analyst), not radio DJs: in the words, and in the
  reference clips their voices are cloned from (the clone copies the
  delivery). When designing or tuning reference voices in
  `tools/announcers/voices.json` (`design.py` $\to$ `render.py`), design
  directly with `VoiceDesign` (avoid double-cloning via `"clone"`), anchor
  vocal register in `instruct` rather than putting `!` on every sentence
  (which shifts F0 up an octave into a shrill 400 Hz voice), end `ref_text`
  at peak landing excitement (because Base ICL cloning's causal recency bias
  makes short action calls copy the energy of the final 2–3 seconds of
  `ref_audio`), and set `"max_pause_s": 0.14` to tighten pauses. See the
  headers of `tools/announcers/design.py` and `render.py` and `"about"` in
  `tools/announcers/voices.json` for full notes. A line must be true of what
  happened: one that assumes something (a tree hit, a clean run) goes in a
  topic the director picks only when it did (`lose-trees`, `win-clean`),
  never in a generic one.
- Audio is presentation: the announcers' director draws its own random
  numbers, never the session's.

## Low-end Android: the quality tiers

`crates/sb_game/src/quality.rs` has three tiers (its table says what each
draws) and picks one for the device. **High is the game as it was tuned on
the owner's iPhone and on desktops, and everything that is not an Android
phone gets it: nothing may change what High draws.** Medium and Low are for
Android phones, picked by the GPU's name, then memory and cores
(`quality::pick`); a picked tier steps down by itself when frames stay over
36 ms (`quality::Governor`). Anyone can ask for a tier instead: the title
menu's QUALITY row (AUTO, the pick, is where it starts; the web keeps the
choice in `localStorage`, `sb.quality`), or `?quality=auto|low|medium|high`,
which overrides what the menu kept. An asked tier stays, on any device.

- **Measure before and after** with `tools/perf-phone.mjs` (its header says
  what a desktop standing in for a phone can and cannot show). On the
  hardware GPU it measures the CPU's frame; with `--gpu software` on two
  cores (`taskset -c 0,1`), the pixels'. Other work on the machine slows a
  run: use `--runs 3` and compare against a baseline taken the same hour.
- **A real phone has the last word.** The page reports to
  `logs/client.jsonl`: `start` has the `device` it saw (cores, memory, the
  GPU's name), `quality` the tier it began on and every step down with the
  frame time that asked for it, `perf` the tier, pixel ratio and frame time
  30 s and 120 s in (with `sound`: the device's audio buffers, and its
  count of drop-outs, each one a crackle). Read those before guessing.
  The public site keeps no log: there `?stats=1` shows the same figures
  over the game, for the tester to read out, and `?latency=<s>` and
  `?rate=<Hz>` ask the browser for a sound buffer that long and that
  sample rate (0: the browser's own).
- **The music is the sound thread's work, and a cheap phone has little to
  spare.** An Android phone picked below High gets a 0.1 s buffer and
  24 kHz (Low) or 32 kHz (Medium) sound unasked (`quality::sound`; the
  module's notes have the figures). The announcers crackled on a cheap
  one, and those defaults were set on 2026-12-26 from desktop measurements,
  with no phone at hand and no drop-out count from one. If a phone's
  `?stats=1` shows drop-outs at 0 while it still crackles, they are not
  the cure: look elsewhere (the speaker, the clips' level), and take them
  back out. High's sound, like its picture, is not to change.
- **A thing drawn as its own entity costs the CPU every frame**, in sight or
  not (Bevy's visibility, change checks, extraction): a course's 2300 trees
  were over half the frame on a phone's cores. Below High they are entities
  only near the camera and one mesh a stretch beyond (`world::Forest`). A
  new thing there is one per course or per stretch, never one per tree.
- **The far snow is the same snow**: a coarser level of detail takes every
  2nd or 4th of the course's own rows and columns (`world::SnowGrid::mesh`),
  never heights of its own, and hangs a skirt where levels meet.
- The lower tiers' pixel ratio is the page's own cap turned down
  (`__sb.setDpr`, `web::pixel_ratio`): winit reads `devicePixelRatio`, so
  the canvas, touches and clicks all follow. Not Bevy's scale factor
  override, which leaves winit's pointer positions at the old ratio.
  Where the page had left the browser's own ratio alone (a desktop under
  the cap), the menu's QUALITY row turns it down with the game running:
  the page then answers winit's device-pixel box itself (`hideRealDpr`'s
  `late`) rather than deleting it, which winit would crash on.

## The headset

`sb_quest` has not been worn by anyone yet (2026-12-25): before asking the
owner to try a change to it, ride it with `snowboarding-quest-play` and
look at it with `snowboarding-quest-shot`, and say what only the headset
can show (its README, "Not yet seen in a headset"). Every feel number is
in `sb_quest/src/tuning.rs` and can be set in the headset's `dev.txt`
without a rebuild: tune there first, then move the default.

## The owner's phone

The owner plays on an **iPhone** (Safari, WebKit), which none of the
headless Chrome checks are. Bugs that only happen there:
- **Read `logs/client.jsonl` first** (the page's reports: starts, crashes
  with the console's last lines, and tabs that vanished, i.e. were killed,
  with the screen and heap last seen). The server's access log is in tmux:
  `tmux capture-pane -p -J -t '=web-snowboarding:0.0' -S -`.
- Over plain http (`http://<machine>:<port>/`) Safari has no WebGPU and no
  AudioWorklet (the music falls back to the main thread). The registry's
  `web_url` is the tailnet https front, which has both.
- Silent mode mutes Web Audio unless `navigator.audioSession.type` is
  `'playback'` (`audio.rs` asks for it).
- Playwright's WebKit is cached in `~/.cache/ms-playwright/webkit-2336`
  (`webkit.launch({executablePath: '<that>/pw_run.sh'})`, with
  `~/Software/synthwave/node_modules/playwright-core`): headless only, on
  software GL at about one frame a second, but it is WebKit.

## Viewing output

Only through the registered server: `proj up snowboarding` (or
`./serve.sh`). It serves the repo root with `dist/web/` laid over it, so
`/` is the game and `/shots/` holds the pictures `tools/shot.mjs` takes.
**Never start another server, and never write a port number** into a
script, config, default or doc. Anything that needs the port takes
`--port`/`--url`, then `$PORT`, then `proj port`, then fails loudly.
Every URL the page uses is relative.
