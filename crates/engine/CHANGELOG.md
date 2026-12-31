# Changelog: Playground Kit (crates/engine)

The `pk_*` crates are used by the games in this repo and by games outside
it (by path or git URL). Every breaking change goes here, with how to
migrate; notable additions too. Newest first.

## Unreleased

### pk_shell: on the web, the frame's time is the display's (2026-12-30)

A change in behaviour for every web client on `ClientPlugins`; no API
changes, and natively nothing changes.

- **`clock::DisplayClockPlugin`** (new, added by `ClientPlugins` on
  wasm): steps Bevy's `Time`, `Time<Real>` and `Time<Virtual>` by the
  advance of `document.timeline.currentTime`, the time of the frame the
  browser is producing, in place of Bevy's own stamp. That stamp is
  taken when the frame's drawing ends on the CPU, so on the web it
  wanders with each frame's work: in Rover, at a display steady to
  0.1 ms, the game's `dt` ran from 10.5 to 24.6 ms, and whatever moved
  by `dt` moved unevenly on evenly shown frames (D17). The clock is kept
  locked to the display's time, so the total is the same as before and
  only each frame's share of it is steadier. An update outside a frame,
  and a browser without a document timeline, keep Bevy's stamp.
- **`clock::DisplayClock`** (new, a resource): how many updates were
  timed by the display and how many fell back.
- **To leave it out:**
  `ClientPlugins.build().disable::<pk_shell::clock::DisplayClockPlugin>()`.
  A client that sets `TimeUpdateStrategy` itself on the web must: the
  plugin writes it every frame.

### pk_lockstep: the frame loop keeps its own two states (2026-12-30)

Additions only; nothing that existed changes.

- **`pacing::Tween<P>`** (new): a frame loop whole. It holds the
  accumulator and the two states a frame is drawn between, which are
  always one tick apart: `tween.frame(dt, &mut sim, step, snap)` runs the
  ticks that came due and takes `snap` at most twice; `prev()`, `curr()`
  and `alpha()` are what to draw; `cut(at)` is a reset or a teleport.
  A game that keeps the pair itself can keep the wrong one: Rover kept
  the state from before the frame's *first* tick (four ticks a frame at
  its 240 Hz) and blended by the fraction of one tick, so what it drew
  stood still on some frames and moved double on others (D16).
- **`pacing::Evenness`, `pacing::frames(hz, jitter, seed)`,
  `pacing::DISPLAYS`** (new): the test of it. Run a game's own loop over
  ragged frame times at the displays' rates, tell `Evenness` each frame's
  time and how far the drawn thing moved, and assert `worst()` is small.
  A game with a hand-written loop should have this test whether or not
  it moves to `Tween`.

### pk_xr: the hands on SteamVR (2026-12-27)

The first worn tries of a native client on SteamVR (a Quest 1 running
SteamOS) had no hands: nothing drawn, no teleport (its arc starts at a
hand), though the sticks and buttons answered.

- **A hand has a pose when the runtime gives its orientation and writes
  a position, vouched for or not** (`Headset::touch`). SteamVR answers
  `xrLocateSpace` with flags 5 of 15 (orientation valid and tracked, the
  position not valid) for every controller whose driver says it drifts
  in yaw, with the driver's own position in the answer all the same;
  that system's driver said so of every Touch controller (its own notes
  of the same day name it, and fix it in a later version). The binding's
  `locate` blanks whatever a flag does not vouch for, so pk_xr reads the
  location raw. A position that was not written (zeros, or not finite)
  is still no hand. A client's code does not change; one that wanted
  `None` for a hand the runtime only guesses at no longer gets it.
- **`Headset::input_report(time, space)`** (new): the controllers as the
  runtime has them, in a line (input focus; each hand's interaction
  profile, whether its pose is bound, and whether it is *located*,
  *located (the position not vouched for)*, *turned but not placed* or
  *not located*). Log it when it changes: it is the first thing to read
  when hands do nothing.
- **`Headset::hands_raw(time)`** (new): each hand's flags and the
  position the runtime wrote, in the play area's space and the seated
  one, for finding out why hands are not where they should be.
- **`quest1-bench.sh`** (new, beside `linux.sh`): a bench for a client
  on that system with nobody in the headset. It copies a build over,
  starts it with SteamVR's input focus, plays controllers that the
  system's driver simulates (held or moving in front of the head; any
  trigger, grip, stick or button, timed), and brings back the client's
  log and SteamVR's count of presented and reprojected frames; `apk`
  does the same for an APK in Encore, and `worn on` holds the panels and
  cameras on for it. `README.md`, "On a Quest 1 running SteamOS".
- The hands' pose actions are kept for as long as the session (they
  were let go once their spaces were made). That was the first guess at
  the cause and was not it; it stays, as what OpenXR's wording is
  surest about.

### pk_xr: the eyes on Vulkan, on Linux (additive, 2026-12-27)

What a native program needs on a Quest 1 running SteamOS, where SteamVR
cannot give Qualcomm's GL driver its images (D14), and what every APK
reported working on a Steam Frame draws with. Android is as it was.

- **`Headset` has a graphics parameter, OpenGL ES by default:**
  `Headset<G: xr::Graphics = xr::OpenGlEs>`. `Headset` alone still names
  the one there was, and `Headset::new`, `open`, `proc` and
  `end_frame(time, space, Option<(&Eyes, &[xr::View])>)` are its own, so
  a client's code does not change. Everything else (`poll`,
  `begin_frame`, `locate`, `touch`, `rumble`, passthrough) is on every
  `Headset<G>`. New on all of them: `skip_frame(time, space)`, a frame
  ended with nothing drawn (`end_frame(.., None)` without naming an
  `Eyes` type).
- **`pk_xr::vulkan`** (Linux): `Headset::vulkan(app)` gives a
  `Headset<xr::Vulkan>` and its `Arc<Gpu>` (the instance and device the
  runtime asked for, through `XR_KHR_vulkan_enable2`; Vulkan 1.1 with
  multiview is the least it takes). `Eyes::new(&hs, &gpu, &EyesInfo)` is
  the eyes' swapchain and its render pass: both eyes in one pass
  (multiview), multisampled into the swapchain's image, foveated where
  the device has `VK_EXT_fragment_density_map`. `acquire()` gives the
  frame's command buffer inside the pass, `submit()` and `release()` end
  it, `read(eye)` gives a test run its picture, and
  `hs.end_frame(time, space, Some((&eyes, &views)))` shows it.
- **`pk_xr::vulkan::shader`**: one GLSL source for both graphics.
  `header(vertex)` is what goes before a stage's text for Vulkan
  (`VULKAN` defined, `VIEW` for the eye, `VARYING(n)` for a location),
  `spirv(name, vertex, source)` compiles it at program start (naga), and
  `clip()` is the matrix that makes a GL projection Vulkan's.
- **`pk_xr::ash`** is the Vulkan binding the module speaks, for a
  renderer's pipelines.
- **`linux.sh --quest1-steamos "<options>"`** also writes
  `<name>-quest1-steamos.sh` into an arm64 folder: the program started
  with the environment a SteamVR client needs on that system.
- New dependencies on Linux only: `ash` 0.38 and `naga` 29 (GLSL in,
  SPIR-V out), both already in the workspace's lock for wgpu.

### pk_xr: an EGL that is not the whole of EGL (2026-12-27)

Found on a Quest 1 running SteamOS (Quest1-SteamOS), the first headset
the Linux work met. Nothing changes for a client's code.

- **Android: the headset's context needs eight EGL functions, not all
  of EGL 1.4.** It was made through a binding that refuses a `libEGL.so`
  missing any function of the version; a compatibility layer that runs
  an APK on Linux (that project's Encore) has no `eglCopyBuffers`, and
  the game stopped there. `egl_android.rs` now finds by name the ones
  it calls. With that, Holodeck's APK runs in Encore on that headset
  (2026-12-27: a session on SteamVR 2.19.3, the eyes drawn
  `MultiviewMsaa`, the first beats of the story). Not run on Horizon OS
  since: the headset at hand no longer has it.
- **Linux: an EGL 1.4 library will do.** The context was made on EGL
  1.5 only (a platform display); libhybris's EGL, in front of an
  Android driver, is 1.4. Its default display is used then, a GLES 3
  context asked for without a minor version, and a pbuffer made current
  where the driver wants a surface. NVIDIA's and Mesa's go the way they
  did.
- **`probe` says whether the GL driver can be given a Vulkan
  compositor's images** (`GL sharing:` lines: `GL_EXT_memory_object`,
  `_fd`, `GL_EXT_semaphore`, `_fd`, each listed or not and its first
  function found or not). SteamVR on Linux needs all four for a GL
  client: see D14.

### pk_xr: the headset on Linux (additive, 2026-12-27)

- **`pk_xr::headset` builds for Linux as well as Android**, so a game's
  headset client can be a plain Linux program: on a desktop's OpenXR
  runtime, or on SteamOS in a headset. `Headset::new(app)` there takes
  no activity: the runtime is the one the system's OpenXR loader
  (`libopenxr_loader.so.1`, loaded at run time) finds, by
  `XR_RUNTIME_JSON` or the active runtime's manifest; the GLES context
  has no surface and no window system (as `headless` makes it); the
  session is made on it through `XR_MNDX_egl_enable`. A runtime that
  does not offer that with `XR_KHR_opengl_es_enable` is refused with
  the graphics it does offer (`headset::graphics_offered`). `Activity`,
  `Loader`, `prefer_loader` and `runtime_found` stay Android's.
  Nothing changes on Android.
- **`Headset::runtime`**: the runtime's own name and version, on both.
- **`Eyes::read(gl, eye)`**: the acquired image as the compositor will
  get it (RGBA, top row first), for a test run's picture.
  **`Eyes::delete(gl)`**: deletes the eyes' framebuffers before a
  program ends by itself; NVIDIA's EGL (580) crashes in
  `eglDestroyContext` with multisampled multiview framebuffers still on
  a runtime's images.
- **`cargo run -p pk_xr --example probe`**: the runtime's name, every
  extension, the graphics it offers, and, where a session comes up, the
  eyes' sizes, the swapchain's formats and the GL driver.
- **`pk_xr/linux.sh`**, beside `apk.sh`: builds a client's Linux binary
  for a headset's processor (`--arch aarch64`, the default) or a
  desktop's into a folder to copy over, with its assets and, with
  `--probe`, the probe as `xr-probe`. It cross-links with Zig
  (cargo-zigbuild) against glibc 2.36, with Zig and ALSA's arm64
  library fetched once into `~/.cache/pk_xr` and hash-checked; no
  cross compiler or root is needed. The arm64 programs run on a Quest 1
  with SteamOS (the probe to the end; a game as far as its swapchain:
  D14).
- Tried on Monado 25.0's simulated headset with NVIDIA's GLES
  (2026-12-27): Holodeck's frames arrive in the runtime's images, drawn
  each of the three ways. Not yet on a headset: no controller that takes
  Touch bindings was there to try, and SteamVR (the Steam Frame's
  runtime, natively) has not been asked what it offers.

### pk_xr: the Khronos loader, and eyes without multisampled multiview (additive, 2026-12-10)

- **A third way to the runtime:** the Khronos OpenXR loader for Android,
  carried in the APK (`apk.sh --openxr-loader` fetches 1.1.65 from Maven
  Central once, checks its hash, and puts `libopenxr_loader.so` in the
  APK), asked through the system's runtime broker as any standard
  Android OpenXR app does. The order is Meta's forward loader, the
  Khronos loader, then a system `active_runtime.json`'s runtime;
  `headset::prefer_loader(Loader)` puts one first for a test run, and
  `headset::runtime_found()` says which was used (also logged, `pk_xr`).
  An app using the Khronos loader adds its permissions and queries to
  the manifest (Holodeck's has them).
- **`Eyes::drawn(…, ways: &[Draw])`:** the eyes drawn the first way the
  driver can, from `Draw::MultiviewMsaa` (as before) to
  `Draw::Multiview` (`GL_OVR_multiview`, no MSAA) and `Draw::EachEye`
  (each eye into its layer with a one-view shader, `Eyes::eye(i)`, for a
  driver with no multiview). `Eyes::new` is unchanged in what it does,
  but now falls back to plain multiview where multisampled multiview is
  missing. `Eyes` gained a public `draw` field.
- All five ways tried on a Quest 1 (2026-12-10): each comes up at 72 fps,
  and the each-eye picture matches the multiview one.

### pk_xr: headsets other than Meta's (additive, 2026-12-08)

- Where Meta's forward loader is absent, the OpenXR runtime named by the
  system's `active_runtime.json` (`/product`, `/odm`, `/oem`, `/vendor`,
  `/system` under `etc/openxr/1/`, as the Khronos loader searches) is
  loaded and negotiated with instead: what a Steam Frame's Android
  container offers. A foveation profile the runtime refuses is logged
  (`pk_xr` tag) and the session goes on without it. Nothing changes on a
  Quest but one more line in the log: the runtime's swapchain formats.
  Not yet tried on a Frame (`docs/steam-frame.md` at the repo root).

### pk_xr: passthrough (additive, 2026-12-06)

- `Headset::passthrough_offered()`, `start_passthrough()`,
  `set_passthrough(on)`, `passthrough_on()`: `XR_FB_passthrough`'s
  reconstruction layer under the eyes, which blend by their alpha while it
  is on (`README.md`, *Passthrough*). `Headset::extensions`: the runtime's
  extension names. Nothing existing changed; an app that never starts
  passthrough submits the same layers as before. First user: the VR
  Interaction Playground (`vp_quest`).

### pk_xr: the headset shell (new crate, 2026-12-06)

- **`pk_xr`**, for a game that draws itself in a standalone Android headset
  with a small GLES renderer of its own (no Bevy: a Quest's GPU). Lifted
  from Midnight Playground's Quest client (`mp_quest/src/xr.rs`, `apk.sh`,
  its headless context) and made game-free; Rover's `rv_quest` is the first
  user. On every target: `view` (`Pose`, `Fov`, `Eye`, `projection`: the
  lens's asymmetric frustum out to infinity), `touch` (`Touch`, `Hand`,
  `button`: the controllers as plain data, with `pressed` and `flick`
  edges), `dev` (`Settings`: `key=value` files). Not on wasm: `gl`
  (`header(views, vertex)`, one GLSL source for one view or multiview;
  `program`). Linux: `headless` (`Headless`, `Picture`, `save_png`).
  Android: `headset` (`Headset::new(Activity, AppInfo)` with no OpenXR
  loader, `Space::{Local, Stage}`, `begin_frame`, `locate`, `touch`,
  `rumble`, `end_frame`, `clocks`; `Eyes`: the two-layer sRGB swapchain with
  4× MSAA multiview framebuffers and foveation), `android::log`.
- **`pk_xr/apk.sh --package <p> --manifest <xml> --out <apk> [--assets
  <dir>] [--install]`** builds the package's cdylib with cargo-ndk and
  packages, signs (Android's debug key) and installs it.
- `mp_quest` (branch `mp/quest`) still carries its own copy; it can move
  onto this when it lands. Nothing existing changed.

### pk_shell: gamepads (additive, 2026-12-05)

- `pk_shell::gamepad`: [`GamepadPlugin`] reads every connected pad once a
  frame into one `PadFrame` resource (sticks past a radial dead zone, both
  triggers' values, the `standard` layout's buttons as bits, the frame
  before's for `just_pressed`): gilrs natively, `navigator.getGamepads()`
  on the web. Lifted from Mech Works' `mw_demo::gamepad` for Rover; the
  one difference is the left trigger, read as `brake` (0..1) as well as
  the `LT` bit.

### Moved into the rust-games monorepo (2026-10-18)

- **Where:** the kit now lives at `rust-games/crates/engine/` (it was the
  standalone repo `sequoia-hope/playground-kit`, checked out as
  `~/Software/game-engine`). Its crates sit directly under it
  (`crates/engine/pk_math`, not `crates/engine/crates/pk_math`); `patches/`,
  `js/`, `template/`, `skills/` and `docs/` are where they were relative to
  the kit. Its history came with it, commit hashes unchanged.
- **Migrating an outside consumer:** repoint path dependencies from
  `../game-engine/crates/pk_*` to `<rust-games>/crates/engine/pk_*`, and
  `[patch.crates-io]` entries from `../game-engine/patches/*` to
  `<rust-games>/crates/engine/patches/*`. A git dependency on
  `playground-kit` keeps working until that repo stops being updated; the
  new git source is not decided yet.
- **Not a workspace of its own any more:** the kit's `Cargo.toml`,
  `Cargo.lock`, `rust-toolchain.toml` and `deps.toml` were merged into the
  rust-games root. Its `xtask` package is now `engine_xtask` (`cargo xtask`
  in `crates/engine/` still runs it).
- **Known stale:** `template/` still assumes a sibling `../game-engine` and
  clones `playground-kit` in CI. It is excluded from the workspace build;
  bringing it up to date is follow-up work.

### pk_xtask: a game's root apart from the workspace root (additive)

- `pk_xtask::set_root(dir)`: a game in a workspace of several games names
  its own folder, and `root()` (its page, `dist/`, tools) is relative to
  that. Without the call, `root()` is the workspace root as before.
- `pk_xtask::workspace_root()`: where `deps.toml` and `Cargo.lock` are
  read from (`check-deps`, the wasm-bindgen version check).
- `pk_xtask::target_dir()`: Cargo's build directory from `cargo metadata`
  (honours `CARGO_TARGET_DIR`); the web build reads its wasm from there
  instead of `root()/target`.
- Not breaking: a game that is its own workspace and does not call
  `set_root` sees the same paths as before.
