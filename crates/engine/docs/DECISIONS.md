# Decisions

Choices the plan (`PLAN.md`) did not cover, numbered, newest at the end.
Each says what was chosen, why, and what it changes.

## D1 (2026-10-16). Name, layout, licence, policy, pacing

The owner's answers to PLAN.md section 9:

- **Playground Kit**, crates `pk_*`; the GitHub repository is
  `sequoia-hope/playground-kit`. The local directory and the `proj`
  registry name stay `game-engine` (port 8046), as registered.
- The games depend on the kit by **sibling path**
  (`../game-engine/crates/pk_*`), and point their `[patch.crates-io]` at
  `../game-engine/patches/*`. Their CI clones the kit beside the game
  (`git clone ... ../game-engine`) before building.
- **MIT OR Apache-2.0** for the kit and for Midnight Playground, which had
  no LICENSE file.
- **Own code over third-party Bevy plugins** for input, widgets and
  persistence stands (Midnight's SPEC 2 policy); each kit crate's README
  names the crate it chose not to use and why (`docs/ECOSYSTEM.md`).
- Phases 2 to 5 run **autonomously**, pausing at each seam's design note
  in `docs/design/` for the owner's yes.

## D2 (2026-10-16). The patches live here

`patches/wgpu`, `patches/wgpu-hal` and `patches/bevy_ui_render` moved from
the games (they were byte-identical in both). The kit's own workspace
patches them too, so its Bevy crates build against the same wgpu. Each
`PATCHED.md` keeps the change list; `docs/ECOSYSTEM.md` section 3 names
the upstream issue or PR each one waits on. The games delete their copies
once their `[patch.crates-io]` points here.

## D3 (2026-10-16). pk_math

Midnight Playground's `mp_math` moved here whole (PLAN.md section 4,
layer 0), API unchanged but for the crate name: `kernel` (libm with
ECMAScript's `pow` and `hypot` edges), `Rng`/`Mulberry32`, `hash2`,
`Noise2D`/`fbm`/`ridged`, the small helpers, and its four test files. The
game's D1231 is the other side.

- **`js` is a cargo feature**, on by default for now because the game
  needs it everywhere. It is for ports of JavaScript code: `Math.round`,
  `Math.sign`'s zero, `max`/`min` with NaN and signed-zero ordering, `||`,
  ToInt32, `imul`, `fround`. The crate uses a few of them internally, so
  the module is always compiled; the feature decides only whether it is
  public. The two tests that exercise it carry `required-features`.
- **`vec` is `mp_vdyn::math`** (`Vec3`, `Quat`, `Iso3`, `Aabb` in `f64`),
  moved because it met the test: exact operations only, the one inexact
  step (a half-angle) through the kernel. The names stay `Vec3`/`Quat`
  rather than the plan's `DVec3`/`DQuat`: there is no `f32` sibling to
  tell them from, and the game's vehicle dynamics keep compiling unchanged.
  No glam: it does not promise bit-identical results across platforms
  (ECOSYSTEM.md row 13), and these are a few hundred lines.
- **`libm` is pinned exactly** (`=0.2.16`), as the game pinned it: a new
  libm may round differently from the goldens the games have recorded.
- **The golden is a copy.** `tests/golden/math.json` is the game's
  `parity/golden/math/math.json`, written by its JS oracle with the kernel
  on; the test compiles it in, so it runs in wasm too. The game's tool
  refreshes the copy when it is rerun.
- **Not moved**: the kernel bit check (`cargo xtask kernel --check`) and
  `mr_kernel`, the wasm the JS oracle loads. They are the game's parity
  tooling; `mr_kernel` now depends on `pk_math`. PLAN.md said the bit test
  moves to `pk_xtask`; that waits until a second game has a JS oracle.
- **Gates**: `cargo test -p pk_math` natively and under Node for
  `wasm32-unknown-unknown`, clippy with and without the `js` feature, all
  in this workspace once `pk_xtask` landed beside it the same afternoon.

## D4 (2026-10-16). pk_canvas

Midnight Playground's `mp_canvas` moved here as `pk_canvas`, its code
unchanged except for where fonts come from: the crate's `build.rs` baked
the game's `assets/fonts/fonts.json` (1.3 MB of font files) into the
library, and a library cannot carry one game's fonts.

- **Fonts at run time, no bundled set.** `FontBook` (which already
  existed: `add`, `set_generic`, `add_fallback`, `select`) is the only way
  faces reach a canvas; `FontBook::bundled()` is gone. `Canvas::new(w, h)`
  has an empty book (text draws nothing, measures zero) and
  `Canvas::with_fonts(w, h, Arc<FontBook>)` draws text. There is no
  `bundled-fonts` cargo feature: a game bakes its own manifest with
  `include_bytes!` and builds one `Arc<FontBook>` (Midnight does it in
  `mp_worldgen::fonts`, moving the old `build.rs` there whole, so its
  manifest stays the one copy of the mapping, its D373). An env-var-driven
  bake in the kit would have been a second mechanism for the same bytes
  and a build script in a library.
- **`add` keeps the weight range.** `add(family, data, (min, max),
  italic, file)` rather than a single weight: a variable font's `wght` axis
  follows the request within the range, and a single-weight face given the
  whole range is used for every weight, which is how Midnight pins "Arial
  Black" to Roboto at 900 without synthetic bold.
- **The Chrome-parity tests went with the fonts.** `measureText` and
  baseline numbers, the probes sheet and the font gallery need the game's
  faces and goldens, so they are `mp_worldgen/tests/canvas_text.rs`,
  `tests/canvas_probes.rs` and `examples/font_gallery.rs` in Midnight. The
  kit keeps `tests/pixels.rs` (the semantics that need no reference image)
  with one OFL face under `tests/fonts/` for the text cases.
- **Nothing in the shaping or rasterising path changed**: Midnight's
  texture goldens and probes pass bit for bit against the kit crate.

## D6 (2026-10-16). pk_lockstep: the Simulation seam, designed and written, not yet wired

The first seam of PLAN.md section 5, as `crates/pk_lockstep` and the design
note `docs/design/simulation.md`. Written from Midnight Playground's
`mp_sim`, `mp_net::{client, host, proto}` and `mp_game::play::session`, and
snowboarding's `sb_sim`, without touching either game: the owner reads the
note before phase 2 wires Midnight onto it (D1's pause).

- **Static methods on a marker type**, not `&self`: `Simulation::step(ctx,
  &mut state, inputs, events)`. Both games already pass the immutable part
  explicitly (`&LevelRuntime`) or will (snowboarding's `Course` out of its
  `Session`), the netcode holds the context in an `Arc` and the state in a
  ring, and nothing has to be constructed to use the trait.
- **`tick(&State)` is on the trait; `players` is not.** The rollback ring,
  the host's log and the recorder all read the tick off the state. The
  number of inputs per tick comes from the lobby (the netcode) or the file
  (the recording), as it does today, so the trait does not ask the state.
- **`NetSim` is exactly the host's and client's three guesses**: `predict`
  (a missing input is the last one without its edges), `absent` (a
  dropped player, given their last input), `accept` (what the host takes
  from a client; strips flags only the host may set). Plus a fixed
  `INPUT_BYTES` codec so a message's frame count is checked against its
  length before anything is allocated, as `mp_net::proto` does.
- **`SnapshotSim` is dependency-free**: the game writes the bytes (the
  `Bytes` writer helps) or uses serde behind its own feature. A `serde`
  feature in the kit that derives it is the next step, not this one
  (RECOMMENDATIONS.md item 2, phase 3).
- **`Recording` is a new binary format** (`PKREC`, run-length by whole
  ticks, hash checkpoints, an opaque setup blob). Midnight's JSON-lines
  recording and `mp-sim replay` are untouched and stay byte-identical; a
  converter from `mp_sim::replay::Recorded` lands with the wiring.
- **`fnv1a64` and the stream seeding rule moved as they are**, with the
  published FNV test vectors and Midnight's seeds pinned by tests, so every
  hash and every race the game has recorded still matches.
- **The frame arithmetic is a free function**, `advance(acc, frame_dt, dt,
  max_ticks, max_frame)`, so `pk_play::Session` and a headless runner share
  one definition; it adds the NaN-frame guard `session.rs` lacks.
- **Still game-side**: the per-tick sampler (assists and autopilot between
  `ActionState` and `quantise`), the trace record format and its `Writer`,
  `Input` versus `InputFrame`.

## D5 (2026-10-16). pk_xtask, the template and the js tools

Phase 1's tooling layer (PLAN.md section 4, layer 2), lifted from
Midnight Playground's `xtask/`, `crates/mp_game/web/`, `tools/serve.py`
and `tools/parity/`, with snowboarding's page and server improvements
read in.

- **`pk_xtask`** is a library: `main_with(args, &[Command])` runs the
  built-in `check-deps` and `imgdiff` plus the commands given;
  `web::commands(&'static WebBuild)` gives `web`, `prof` and `size`. A
  game's `xtask/src/main.rs` is a `WebBuild` and these calls
  (`template/xtask`). `WebBuild { crate_name, backends: &[Backend { name,
  out_name, target_dir, cfg }], page_dir, dist_dir, runtime_files {
  required, optional }, side_wasm: &[SideWasm { krate, features,
  opt_level, shim_js, what }], build_json_extra, wasm_opt, size_budget_gzip
  }`. The workspace root comes from `cargo locate-project --workspace`, so
  the library needs no `CARGO_MANIFEST_DIR` of its own. Pinned versions
  are checked in one way: wasm-bindgen's against `Cargo.lock`, binaryen's
  against `WebBuild::wasm_opt` (new; the games' CI installs 116);
  `build.json` records it. The WebGL2 cfg is the game's (`mp_webgl2` in
  Midnight); the template uses `pk_webgl2`, which the kit's own Bevy
  crates will read.
- **`deps.toml`** replaces the rules table in code: named `[banned]` sets,
  one `[crates.<name>]` entry per workspace member (`allowed`, `banned` as
  a set name or list, `pure`, `exact_math`). The engine is the one
  Midnight had (cargo tree over all targets, the source scans for
  `forbid(unsafe_code)`, clock, threads, hash maps and the 27 inexact
  float methods). The kit's own `deps.toml` rules pk_math, pk_lockstep,
  pk_canvas, pk_xtask and pk_shell; `cargo xtask check-deps` runs in CI.
- **`imgdiff`** is the screenshot metric alone (CIEDE2000 at quarter
  resolution in linear light, mean and 95th-percentile 16-px block, the
  HTML report and `summary.json`); the station and material orchestration
  stayed in Midnight.
- **The `__game` status contract** (PLAN.md section 5, item 7) is written
  down in `template/web/index.html`: `state` ('boot' | 'loading' |
  'building' | 'warming' | 'running' | 'failed' | 'crashed' | 'nogpu'),
  `progress`, `frames`, `ready`, `backend`, `error`, `shot`,
  `wasmMemoryBytes()`, `stage(cmd)`, `screen`; the page adds `startMs`,
  `adapter`, `webgpu`, `secure`, `fallback`, `touch`, `insets`, `wasmMB`,
  `footer`, `stats`, `screenshot`, `cover`, `reload`. The global's name is
  spelled once in the page (`GLOBAL`) and every tool takes `--global`
  (default `__game`). Midnight still publishes `__mp` (its page sets
  `GLOBAL = '__mp'`) until the shell carve renames it with an `__mp`
  alias.
- **The template page** merges snowboarding's crash screen, its respect of
  `build.json`'s `backends`, and its tolerance of winit's control-flow
  throw, into Midnight's loader (adapter retried four times, the
  `?backend=` forcing, the WebGL2 reload on a WebGPU failure before the
  first frame, the no-GPU screen naming a non-secure context, streaming
  download progress that knows a precompressed Content-Length is not the
  file's size, the gesture bridge, the inset probe, touch detection, the
  stats panel). A game fills three marked branding blocks and one hooks
  object (`buildLine`, `glue`, `load`, `showBuild`, `statsLine`); Midnight
  generates its page from the template with a script rather than editing
  the copy.
- **`js/`**: `server.mjs` (address, flags, `CHROME_PATH`, puppeteer-core
  resolved from the game's `node_modules` since the kit has none),
  `harness.mjs` (interception, devices, `Game`; the game subclasses it for
  its selectors), `perf.mjs`, `prof.mjs`, `gl-calls.mjs`, `build-diff.mjs`
  with `png.mjs`, `console.mjs`, `shot.mjs` and the runner half of
  `stress.mjs` (from snowboarding; the step catalogue is a parameter).
  Each exports `run({ args, defaults, root })` and runs as a CLI; a game
  keeps thin wrappers with its defaults. The JS-game comparison modes
  were dropped. A game needs only `puppeteer-core` in its `package.json`.
- **`template/`** also carries the dev server (the "not built yet" page
  from snowboarding), `serve.sh` (port from `$PORT` then `proj port`, the
  tailscale path from the directory name), CI with the lavapipe smoke
  test and the clone-the-kit step, Pages, the toolchain, the cargo
  config, the workspace with the `[patch.crates-io]` block, `deps.toml`,
  `CLAUDE.md` and `DECISIONS.md` stubs. The client crate itself is not in
  the template yet: it waits for `pk_shell` (the README says what the
  crate must export for the page).

## D7 (2026-10-16). The Simulation seam's defaults stand

The owner read `docs/design/simulation.md` and accepted its six defaults
(Q1 to Q6): the netcode carries an opaque lobby payload and a game-supplied
`start`, added to `NetSim` in phase 3; one `NetSim` trait with `accept`
defaulting to the identity; `predict` strips every edge flag, including
the gear shifts (a behaviour change for sim cars online, to be recorded in
Midnight's DECISIONS when wired); recordings are `.pkrec` beside the
JSON-lines log, one per race, a second download on the web; snapshots are
hand-written bytes now and serde behind a feature in phase 3; snowboarding
quantises its input (`i8` axes, a flag byte) when it adopts the seam.
Phase 2 wires Midnight's `mp_sim` and `play/session.rs` onto the trait.

## D8 (2026-10-16). pk_shell

The Bevy client shell (PLAN.md section 4, layer 1), carved from Midnight
Playground's `mp_game` module by module (its D1234 is the other side):
`plugins`, `bridge`, `options` → `params`, `status`, `ui/store` → `store`,
`native` + `native/window_state`, `web` + the generic halves of `ui/web`
and `play/web`, `warmup`, `debug_overlay` → `debug`, `recording` →
`recorder`, `worker`, `stations`, and `Inbox`/`AppInfo` from `lib.rs`.
Each module's doc names the game decision it came from and keeps the
comments with the measured numbers. No game names in the crate: a
`grep -i` for car, level, race, Midnight and `mr.` finds only the
attributions to Midnight Playground's decisions.

- **Seams are configuration or small hooks, not traits**, because every
  game-specific thing here was data: the global's name and aliases
  (`WebPlugin { global, aliases }`), the flag table (`params::Aliases`),
  the store's prefix, folder, env var and legacy folders (`StoreConfig`),
  the window's name, id, icon, sizes and state file (`WindowConfig`), the
  warm-up's material key type (`Combos<M, K>`) with an `extra` closure
  per stand-in, the overlay's toggle key and font and the game's lines
  (`DebugLines`), the recorder's start fields and lines (`RecordLine`,
  `RecorderMode`, `InputLog<I>` over the game's encoder), the readiness
  blockers (`ReadyBlockers`, `late_is_expected_while`), the tap-sensitive
  controls (`FullscreenOnTap`, `PermissionOnTap`, `TapPolicy`, the
  permission hook), the stage commands (`register_stage`), the stations'
  pose and settled callbacks, the worker's script.
- **The status global is `__game` with aliases that are the same
  object.** `bridge::install` finds the first name the page made, sets the
  others to it, and every tool reads one object under any name. Midnight
  aliases `__mp` for its suites. The contract's fields (`state`,
  `frames`, `ready`, `backend`, `error`, `shot`; `wasmMemoryBytes` and
  `stage` are the page's) are in `bridge`'s doc; `web::publish_status`
  writes them each frame.
- **`LoadState` is an enum**, not the contract's string; `name()` gives
  the string. `ready` is decided as Midnight's D390 decided it: ten scene
  frames, no render pipeline waiting, no blocker busy, a GPU fence.
- **The backend is a cargo feature** (`webgpu`, `webgl2`), neither on by
  default: a game's wasm target tables turn one on beside Bevy's own, so a
  game's cfg (`mp_webgl2`, `pk_webgl2` in the template) stays the game's
  and the kit never reads a cfg. `backend()` and `platform()` answer from
  the feature.
- **`FocusLost`/`FocusGained`** are one message type for both platforms
  (`FocusPlugin`): the window's focus natively, `visibilitychange` on the
  web, written in `PreUpdate` so a game pauses before its ticks.
- **The pixel ratio** is `RenderScale { hq, hq_cap: 1.5, scale,
  screen_min: 2 }` (D437, D1194, D575) applied by `set_pixel_ratio`
  (D1195); `PixelRatioPolicy { on, screen_up }` drives the split-screen
  camera (D1199) only for a game that turns it on, so a game with no
  screens over its scene (or Midnight's fly-camera pages) draws exactly
  as before.
- **`InputLog<I>` takes the game's encoder** rather than requiring
  `Serialize`: Midnight's `ticks` lines must stay byte-identical for
  `mp-sim replay`, and its encoding is its own. The `.pkrec` converter of
  D6 is still a later step.
- **`serde_json` with `preserve_order`**, as the games have it: the
  window-state file and the recorder's lines keep their field order.
- **The debug overlay's font** is a parameter, Bevy's bundled Fira Mono
  (OFL, the `default_font` feature) when none is given; no font is
  bundled by the kit.
- **The smoke test's extra line and the title line are closures** over
  the world (`SmokeTest::extra`, `StatusTitle`), because what they print
  (a scene's counts, a route position) is the game's.
- **Not generic, left in Midnight**: its `Options` struct and `usage`; the
  scene thread and Seaside's survey; the `__mp` publishing of `level`,
  `hq`, `scale`, `s`, the route and the counts; the stage handlers'
  bodies (they need `pk_ui`, phase 2); `ui/mod.rs`'s hit test (it now
  calls `pk_shell::ui::css_rect`/`css_shown`); the recorder's race lines.
- **Gates**: `cargo fmt --all --check`, `cargo clippy -p pk_shell
  --all-targets -- -D warnings`, the same for `wasm32-unknown-unknown`
  with `--features webgpu` and `--features webgl2`, `cargo test -p
  pk_shell` (25 tests), `cargo xtask check-deps`; and Midnight green on
  its own gates with the carve (its D1234).

## D9 (2026-10-18). wgpu destroys what is dropped; the kit carries wgpu 30 too

Snowboarding's investigation of an iPhone tab kill (its own falling snow,
a mesh rebuilt every frame) found that on WebGPU wgpu never destroys a
dropped buffer or texture: `Drop for WebBuffer` and `Drop for WebTexture`
are no-ops upstream (gfx-rs/wgpu#4092, closed 2024), so their GPU memory
waits for the JS garbage collector, and Bevy re-makes buffers every frame.

- **`patches/wgpu` gains change 2, destroy on drop** (its PATCHED.md):
  a shared `Life` per buffer or texture destroys it when the last holder
  goes, and views, bind groups, encoders, passes, bundles and unsubmitted
  command buffers hold the `Life` of what they use, as wgpu-core does
  natively. Canvas textures are never destroyed. Measured: no cost on
  Midnight's Sierra race (mean CPU 2.74 to 2.58 ms a frame, 5th-percentile
  fps about 200 to about 300), no validation errors in Snowboarding's
  and Midnight's browser runs, Snowboarding's 8,076 undestroyed buffers a
  minute now all destroyed but 69.
- **`patches/wgpu-30`**: the same change on wgpu 30.0.1 for Bevy 0.20
  projects (`render`). A `[patch.crates-io]` must stay in the crate's
  semver range, so one wgpu for every game means one Bevy; until then the
  kit carries both.
- **Snowboarding points at the kit's patches** and deleted its copies, as
  D2 asked; its wgpu-hal was the copy without the 2026-10-16 bind-cache
  fixes.
- Upstream: `docs/upstream/wgpu-webgpu-destroy-on-drop.md`, not posted.

## D10 (2026-10-22). The kit's page is its docs, rendered from the markdown

`proj up game-engine` (port 8046) opened onto the status page `proj add`
scaffolds — a card saying the project exists and nothing else. A game's
registration earns its port by serving the game; a library has no web build
to serve, so the kit's port was showing a placeholder months after there was
plenty worth reading.

- **`tools/docs.py <dir>`** renders every tracked `.md` under
  `crates/engine/` into a browsable site: the overview, `CHANGELOG.md`,
  `docs/` (plan, decisions, inventory, ecosystem, the design notes, the
  upstream drafts), each `pk_*` crate's README, each patch's `PATCHED.md`,
  the skills and the template — 44 documents today. Relative `*.md` links
  between them are rewritten to the rendered pages, so the cross-references
  the docs already carry work in the browser.
- **The file list is `git ls-files`, not a list in the script.** A doc added
  here appears on the next start; nothing generated, vendored or ignored gets
  in. Sections come from the folder, with `pk_*` grouped as "Crates", so a new
  crate needs no change either.
- **`./serve.sh` builds then serves `dist/docs/`.** A few dozen markdown
  files is cheap enough to render on every start, which is what keeps the page
  from falling behind the docs. `index.html`, the scaffold, is gone.
- **Python `markdown` (with Pygments) does the rendering**, rather than a
  vendored JS renderer: it is already on the machine, it keeps the output
  static, and the page needs no network. The script says so when it is
  missing instead of failing with a traceback.
- The kit is *not* on the public site (`site/games.toml` lists what is, and
  deliberately leaves the libraries off). This page is local only, which is
  also why it may render docs that cite private paths — `dist/` is ignored
  and nothing here is published.

## D11 (2026-12-06). pk_xr: the headset shell, for a game's own renderer

Rover's milestone 1 asks for a VR mode, and the owner's headset is a Quest 1.
Midnight Playground had already found (its D1258) that Bevy's renderer wants
about a hundred times that GPU, and wrote `mp_quest`: a GLES 3 renderer of
its own and an OpenXR shell round its simulation. Rover's scene is small,
but the same budget holds, so it takes the same road; the shell is the part
two games would otherwise copy, so it is here.

- **What is in it is what is not a game's**: the runtime found with no
  loader library (the Quest publishes its runtime as a system library; the
  negotiation is every runtime's), the EGL context, the session's events and
  frame calls, the multiview swapchain, the Touch controllers as plain data
  (`Touch`, so a game's control mapping is unit-tested on a desktop), the
  frustum maths, a GLSL header that makes one source draw one view or two,
  and a headless context for pictures. The renderer, the `android_main`, the
  manifest and the game loop stay the game's: each game's scene is its own,
  and a loop is short once the shell's calls exist.
- **No Bevy** (`deps.toml`: `no_bevy`). A Bevy game that wants a headset
  wants `bevy_mod_openxr` and a different budget; that is a separate
  decision, not this crate.
- **Spaces by name** (`Space::Local`, `Space::Stage`, the stage falling back
  to local): the frame's calls borrow the session mutably, and naming the
  space instead of passing a borrowed `xr::Space` keeps a game's loop free of
  borrow juggling.
- **Lifted, not shared yet**: `mp_quest` is on an unlanded branch and keeps
  its own `xr.rs`; when it lands it can move onto `pk_xr` (its renderer
  needs `Headset::proc` for the multiview attachment, which is here).
- **Costs**: only the Quest's runtime is known to work (the library name is
  Meta's); a PC headset through a desktop OpenXR loader is not covered.

## D12 (2026-12-10). pk_xr: three ways to the runtime, three ways to draw the eyes

The owner wants the Quest games on Valve's Steam Frame, which runs
Android APKs in a container (Lepton) with its own OpenXR runtime and GL
through Zink. Nobody here has one, so the APK must find its way there
blind.

- **Runtime:** Meta's forward loader first (no change on a Quest), then
  the Khronos loader for Android carried in the APK (the standard way,
  through the system's runtime broker), then a system
  `active_runtime.json`. The loader is fetched pinned and hash-checked
  from Maven Central at packaging, not committed: 1.6 MB of binary per
  game in git, for a file anyone can fetch.
- **Eyes:** multisampled multiview, else plain multiview, else each eye
  drawn on its own. The shaders already took one view or two
  (`gl::header`), so the last costs a client one loop.
- Each way can be forced on a Quest (`prefer_loader`, `Eyes::drawn`), so
  every path the Frame might take has run on real hardware here.

## D13 (2026-12-27). pk_xr: the headset is a Linux program too

The owner is putting SteamOS on a Quest 1 (the Steam Frame's own image,
ported by a community project) and wants the games on a Frame in the
long run. Both are Linux with an OpenXR runtime, and a desktop with
Monado is a third: so `headset` is no longer Android's alone.

- **One module, two systems.** What differs is small and stays in three
  functions with a `cfg` each: where the runtime comes from (Android: the
  three ways of D12; Linux: the system's OpenXR loader, which is how any
  Linux program finds its runtime), the GLES context (Android's pbuffer;
  on Linux the surfaceless one `headless` already made for pictures, so no
  X11 or Wayland is asked for anything), and the session's graphics
  binding. Everything after the session (spaces, controllers, the eyes'
  swapchain and framebuffers, passthrough) is the same code.
- **OpenGL ES through `XR_MNDX_egl_enable`.** It is the only way OpenXR
  has to a GLES session off Android, and it is Monado's extension. The
  `openxr` crate (0.22) has no session type for it, so `xrCreateSession`
  is called by hand and wrapped with `Session::from_raw`. Whether SteamVR
  on Linux offers it is not known: where it does not, `Headset::new`
  says what the runtime offers instead, and the `probe` example lists
  everything. If the answer is Vulkan only, the eyes need a second way to
  be drawn; that is a later decision, with the headset's answer in hand.
- **No window.** The app has no events of its own on Linux: the runtime's
  session states say when to draw and when to stop.
- **A driver's crash, worked round in the open.** NVIDIA's EGL (580)
  crashes destroying a context whose multisampled multiview framebuffers
  are still attached to a runtime's images. `Eyes::delete` is the client's
  to call before it ends; the context itself is unbound and destroyed
  when the headset is dropped, after the session.
- **Tested without a headset:** Monado's service with its simulated
  headset and no compositor window (`XRT_COMPOSITOR_NULL=1`,
  `SIMULATED_ENABLE=1`), from Ubuntu's packages unpacked into a folder
  and named by `XR_RUNTIME_JSON`, nothing installed. A client's
  `frames=<n> shot=<file>` reads the last frame back out of the runtime's
  own image (`Eyes::read`).

## D14 (2026-12-27). pk_xr: what SteamVR on a Quest 1 answered, and the APK there

D13 left one question for the first headset: does SteamVR on Linux give a
native program an OpenGL ES session. Asked the same day, on a Quest 1
running SteamOS (Quest1-SteamOS: the Steam Frame's image and SteamVR
2.19.3, Qualcomm's Android drivers through libhybris), with
`linux.sh`'s arm64 folder and that project's environment for a SteamVR
client.

- **It offers it, and the session comes up.** SteamVR lists
  `XR_KHR_opengl_es_enable` and `XR_MNDX_egl_enable` (and desktop OpenGL
  and both Vulkans). The context is libhybris's EGL 1.4 on the Adreno 540
  (GLES 3.2, all three multiview extensions), which is why `headless`
  now loads a 1.4 library; the eyes are 1496 × 1664.
- **It cannot give that driver its images.** SteamVR's compositor draws
  with Vulkan and hands a GL client each swapchain image as shared
  memory with a shared semaphore, through `GL_EXT_memory_object_fd` and
  `GL_EXT_semaphore_fd`. This driver lists the first pair and not the
  second, and its Vulkan has no `VK_KHR_timeline_semaphore`: SteamVR's
  log has `vkImportSemaphoreFdKHR` failing for every image, and
  `xrCreateSwapchain` then fails (with a foveated swapchain) or gives
  null images (without). So a native GLES client does not draw on this
  headset, and nothing in `pk_xr` can change that: the way there is a
  Vulkan session, as that project's own programs use.
- **This says little about a Frame.** There the GL is Mesa's (Zink on
  Turnip), which has both extension pairs on a desktop. The `probe`
  example now prints the four, so a Frame's answer is one run.
- **The APK is this headset's way meanwhile.** That project's Encore
  runs a Quest APK's arm64 code on SteamVR, with ANGLE under its GLES:
  the client's renderer is untouched. It stopped in our EGL loader (no
  `eglCopyBuffers` in Encore's `libEGL.so`), which is why Android's
  context is now made with the eight functions it calls, found by name,
  and not through a binding of the whole version. A client has no
  business needing what it does not call, on any Android.
- **Not decided: a Vulkan way to draw the eyes.** It is the one way to a
  native program on this headset, and what every APK reported working
  on a Frame uses. It waits for a Frame's own answer to the probe: if
  GLES draws there, Vulkan buys only the Quest 1, which the APK serves.

## D15 (2026-12-27). pk_xr: a Vulkan way to draw the eyes, on Linux

D14 left it undecided until a Frame answered. The owner asked for the
native program on the Quest 1 now, and that is the one way there; it is
also what removes the main risk `docs/steam-frame.md` names (no GLES
client is known to draw on a Frame). So it is built, beside OpenGL ES
and not in its place.

- **`Headset<G>`, OpenGL ES by default.** The session, the frame stream
  and a swapchain carry their graphics in the type; everything else in
  the module does not care. A default parameter keeps every client's
  `Headset` meaning what it meant. The graphics-specific half is small:
  how the session is made and which `Eyes` `end_frame` takes.
- **The runtime makes the device.** `XR_KHR_vulkan_enable2`: the runtime
  is handed our create-infos and adds what it needs, so nothing here
  lists SteamVR's extensions. Refused below Vulkan 1.1 or without
  multiview: one pass for both eyes is the only way written.
- **`ash` and `naga`, not wgpu.** wgpu cannot be given a runtime's
  instance and device together with multiview and a multisampled
  resolve into somebody else's image without its unstable half. The raw
  binding is some 1000 lines for the session and the eyes. Both crates
  were already built for every game (wgpu's own dependencies), so the
  lock did not grow.
- **One shader source.** A renderer's GLSL stays one text: a header per
  graphics turns the few differences into macros (`VARYING`, the eye's
  index, the loose uniforms of a draw becoming a push-constant block).
  naga compiles it when the program starts, 4 stages in well under a
  frame's time, which keeps a shader compiler out of the build. naga's
  GLSL has no `gl_ViewIndex`: the header declares a stand-in vertex
  input and `spirv()` rebinds it to the built-in.
- **Clip space is fixed on the CPU.** `clip()` flips y and halves depth
  into 0..1, multiplied into each eye's matrix. The picture is then the
  right way up with the winding it had: front faces stay
  counter-clockwise (the first try reversed them and drew rooms
  inside out).
- **A game's renderer is its own.** The playground's is
  `vp_quest::render_vk` (four pipelines, the same draw order and the
  portal's scissor and depth clear), behind a `MeshStore` trait the
  scene code uploads through, so `draw.rs` and Holodeck's stage do not
  know which one they fill. Holodeck's loop takes a `Screen`; on Linux
  it tries Vulkan first and falls back to OpenGL ES (`gfx=` says which).

**On the Quest 1 with SteamOS** (2026-12-27, SteamVR 2.19.3, Adreno 540,
Vulkan 1.1.128):

- It draws: a session, 1496 × 1664 an eye recommended, format
  `R8G8B8A8_SRGB`, depth `X8_D24`, 4 samples, both eyes read back from
  SteamVR's own image and right. Started from Steam's library as a
  non-Steam shortcut on the launcher `linux.sh` writes.
- `VK_EXT_fragment_density_map` is there, on images that are not
  subsampled, and the picture shows it (coarse toward the edges); it
  buys 3 to 5 ms of some 25.
- **Speed, with the panels on and the dashboard hidden** (nobody
  wearing it: `quest1-bench.sh worn on`, which sets
  `QUEST1_IGNORE_PROX=1` for Monado; without it SteamVR shows 9 frames a
  second and every number is meaningless). Holodeck's first scene, the
  shuttle's descent, 4 samples, for some 45 s from the start; the frame
  rate is the client's own once loaded, the reprojected share SteamVR's
  count over the whole run, loading included:

  | Eyes | Foveation | Frames a second | Reprojected |
  |---|---|---|---|
  | 0.7 of the recommended size, 1048 × 1164 | 2 | 71.8 | 22 % |
  | 0.7 | 3 | 71.8 | 18 % |
  | 0.76, 1136 × 1264 | 2 | 68 | 44 % |
  | 0.76 | 3 | 71.8 | 21 % |
  | 0.82, 1228 × 1364 | 0 | 37 | 60 % |
  | 0.82 | 2 | 47 | 66 % |
  | 0.82 | 3 | 66 | 55 % |
  | 0.82, 2 samples | 2 | 49 | 64 % |
  | 1.0, 1496 × 1664 | 2 | 36 | not kept |
  | the APK in Encore, 1216 × 1344 | its own | not said | 54 to 55 % |

  So at the APK's size the Vulkan client with foveation 3 is as smooth
  as the APK, and at 0.7, where Holodeck's launcher starts it, it holds
  the panels' 72 where the APK does not: from the beats `descent`,
  `arrive`, `finddeck`, `ledge` and `birds`, 0 to 3 late frames in 360
  once loaded. From `arrive` it holds 72 at 0.82 too.
- **The first measurements were wrong by half**, and this entry said for
  some hours that half rate was this system's speed: they were taken
  with SteamVR's dashboard up, which is drawn over the scene with GPU
  time the game needs. A player does not have it up while playing. The
  bench hides it before it measures.
- **The first worn try** (the owner, the same evening): no
  controllers, and choppy sound.
  - The sound was measured from a recording of the headset's output:
    8 ms of silence in every 40. It is the output's buffer, left to
    ALSA's default through PipeWire; 1024 frames has no gaps (512 has
    them all), so `vp_audio` asks for that on Linux.
  - The controllers: SteamVR had the right profile and bindings and gave
    the session the input focus. The first guess was the hands' pose
    actions, destroyed once their spaces were made (allowed, but the
    spaces then depend on the runtime honouring it). They are kept now;
    it was not that.
  - A session has the input focus only while SteamVR's dashboard is
    hidden: a script gets there through Steam's own interface,
    `SteamClient.OpenVR.VROverlay.HideDashboard()`.
- **The second worn try**: "no hands or tracking and no ability to use
  the stick to walk, though I can snap turn". The log's
  `Headset::input_report` line read *turned but not placed* for both
  hands with the controllers held: SteamVR gave each hand's orientation
  as valid and tracked and its position as not valid (flags 5). That
  system's driver told SteamVR that every Touch controller drifts in
  yaw, and SteamVR's OpenXR then withholds the position's flag while
  still writing the driver's position (the project's own notes of that
  day say so, for the games it runs in Encore, and its next version
  stops saying it). The `openxr` crate's `locate` blanks a position
  without its flag, so the game had none, and without a hand there is
  no teleport arc: the stick "did not walk". `Headset::touch` reads the
  location raw now and takes a written position with a valid
  orientation as the hand's. A runtime's best guess at a hand is worth
  more to a player than no hand, so this is not only for that driver.
- **Proved with nobody in the headset** (`quest1-bench.sh`, with the
  driver's simulated controllers; Holodeck's `hands=1` logs what it
  gets): both hands *located (the position not vouched for)*; the
  game's right hand follows the simulated one's swing (x from -0.10 to
  +0.02 m, y from 0.46 to 0.55); a stick pushed forward on either hand
  aims *at a good spot* and letting go moves the rig (z 1002.0, 1001.3,
  1000.5); trigger, grip, A and a snap turn (the rig's facing -145 to
  -115 degrees) arrive; the picture of the last frame has both hands
  and the arc in it. The owner's real controllers, lying in the
  cameras' sight, read at the table's height (0.69 m) the same way.
  - The APK has the same code and had the same fault in Encore, which
    passes SteamVR's answer on: rebuilt, its log reads *located (the
    position not vouched for)* for both simulated hands too.
  - What the bench needs of that system: the panels held on (unworn, no
    controller has a place), and its hand tracking off (with it on,
    controllers that lie still are given up for hands nobody shows, and
    a simulated controller gets no pose either). `worn on` does both
    and `worn off` undoes both; each restarts SteamVR.
- Not known: how it all feels in real hands and through the lenses.

**Not done.** Vulkan on Android (the module is Linux's; an APK that
draws with Vulkan is the next step if a Frame wants one); a scale that
follows the measured frame time; the other games' renderers.

## D16 (2026-12-30). pk_lockstep: the frame loop keeps the two states, and a test of even motion

The owner found Rover's camera and motion jumpy, and asked why each new
game has had glitchy camera views: what about the kit makes it an easy
mistake.

**What was wrong in Rover.** Its loop kept the pose from before the
frame's first step and the pose after its last, and blended them by the
accumulator's fraction of *one* step. Rover steps at 240 Hz, four steps a
60 Hz frame, so the blend ran across four steps on a fraction that is in
effect random from frame to frame: Rover was drawn anywhere between a
frame ago and now. In a replay of the loop's arithmetic at a steady
speed, with frame times a millisecond ragged, one frame in six moved
less than half or more than one and a half times what it should (some
not at all, some double); at 90 and 144 Hz one in three, with no
raggedness at all. At an exact 60 Hz it is even, only late, which is how
it passed for three milestones.

**Why it is easy here.**

- The kit has no frame loop. PLAN.md's `pk_play::Session` (accumulator,
  previous and current state, alpha) and `ChaseRig` were never built, so
  every game wrote its own: seven loops in five games (Midnight's
  session, Snowboarding's and its headset's, Mech Works', the VR
  playground's, Rover's and its headset's), each a different shape.
- The one shared piece, `pacing::advance` and `alpha`, hands back a tick
  count and a fraction and leaves "which two states" to the caller. No
  game called it.
- Nothing that is run sees it. The simulations are tested headless and
  the clients by still pictures; neither looks at how far a drawn thing
  moves from one frame to the next. Midnight has such checks (its
  `PositionTracker` and stutter suite, D1236 and D1238 there), added
  after the owner reported jumps, but they live in that game.

**Chosen.**

- `pacing::Tween<P>` holds the accumulator and the pair, so the pair
  cannot be the wrong one: the previous state is taken just before the
  frame's last tick (or is the state already held, when the frame has
  one tick). `P` is whatever the drawing needs, taken by a `snap`
  closure at most twice a frame; a simulation need not be a
  `Simulation` (Rover's is a Rapier world, not a plain state).
- `pacing::Evenness` with `pacing::frames` is the test: a game's own
  loop over ragged frame times at 60, 90, 120 and 144 Hz, each frame's
  drawn motion against steady motion. `Tween`'s own test holds it to a
  millionth at tick rates from 60 to 1000 Hz, and a second test runs
  the loop Rover had and requires the check to see it.
- Rover's two clients moved onto `Tween` and have the test (its R8).

**Not done.** The other games' loops are left as they are: each keeps
its previous state per tick (read, not measured), and moving them is a
change to working games for no seen fault. They should gain the
`Evenness` test when next touched. `pk_play` (the session over a
`Simulation`, the chase camera) is still the plan's; a shared camera
would be the next thing worth taking out of the games, since each has
its own smoothing and its own way of staying out of walls.

## D17 (2026-12-30). pk_shell: the web's frame time is the display's; js/motion.mjs

With Rover's loop mended (D16) the owner's other remark stood: a slight
jumpiness even driving straight. `js/motion.mjs` (new) found it. It
records, in headless Chrome on the GPU, each frame's time from
`requestAnimationFrame` beside what the client says it drew that frame
(the status global's `drawn`) and the frame time the game used.

**Found.** At 60 Hz the display's intervals were within 0.1 ms of each
other (16.6 to 16.8 ms, no late frame), and the game's `dt` ran from
10.5 to 24.6 ms: more than 1 ms off on 28 % of frames, more than 3 ms on
4 %. Bevy takes a frame's time from an `Instant` its render side stamps
when it has finished drawing (`bevy_render`'s `send_time`). Natively,
presenting waits for the display and the stamp keeps its pace; in a
browser nothing waits, and the stamp lands wherever the frame's CPU work
ends. So a thing moving steadily was drawn 5 % off steady on the average
frame and half again too far, or too short, on the worst, on frames
that were shown evenly. No frame-time measure sees it, since no frame is
late. Every web client on Bevy has it, whatever its own loop does.

**Chosen.** `pk_shell::clock::DisplayClockPlugin`, added by
`ClientPlugins` on wasm: before Bevy's time system each frame it sets
`TimeUpdateStrategy::ManualDuration` to the advance of
`document.timeline.currentTime`, which is the time of the frame being
produced (the number `requestAnimationFrame` hands its callbacks). The
clock is locked to that time, not fed differences: each frame it is
advanced to where the display's time says it should be, so an update
that fell back to Bevy's stamp (the same display time twice, no
timeline) is made up by the next and the total never drifts.

**Measured** (Rover's web build, WebGPU, 8 s a run, by the display's
clock; the mean frame's distance from steady motion, then the worst):

| | Rover driving | the eye, driving | the eye, view panned at rest |
|---|---|---|---|
| as it was | 20.9 %, 99 % | 5.5 %, 70 % | 3.7 %, 58 % |
| the loop mended (D16) | 5.2 %, 47 % | 5.7 %, 53 % | 5.0 %, 38 % |
| and the display's clock | 0.3 %, 1 % | 0.2 %, 1 % | 0.1 %, 0 % |

The two clocks then agree to the recording's precision (0.00 ms), with
every frame but the first timed by the display. A real mouse drag turned
the view by the same angle for each of 346 moves.

**It is on by default for every web game**, which changes their feel
without their being tried one by one: the total time is the same and
each frame's share steadier, and a game can leave the plugin out.
Snowboarding's web build was run with it as a smoke test. Midnight
Playground and Mech Works were not run in a browser for this (the
workspace's tests and wasm builds were).

**Not known.** Other browsers and real devices: only headless Chrome at
60 Hz on one machine was measured, and Safari's and Firefox's timelines
are taken on the specification's word. Natively nothing was changed or
measured.

**For a new game:** publish `drawn` (the contract is at the top of
`js/motion.mjs`) and keep a wrapper like Rover's `tools/motion.mjs`.
