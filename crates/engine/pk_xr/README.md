# pk_xr: the headset shell

For a game that draws itself in a headset with a small GLES renderer of its
own: a standalone Android one (an Oculus/Meta Quest), or, as a plain Linux
program, the headset of a desktop's OpenXR runtime or of SteamOS; and that
wants to look at the same frames on a desktop without one. No Bevy: a Quest 1 has about a
hundredth of a desktop's GPU (Midnight Playground's D1258; the kit's D11).

| Module | Where | What |
|---|---|---|
| `view` | all | `Pose`, `Fov`, `Eye`, `projection`: the lens's asymmetric frustum, out to infinity, GL clip space |
| `touch` | all | `Touch` and `Hand`: both controllers in a frame as plain data; `button` bits; `pressed` and `flick` edges |
| `dev` | all | `Settings`: `key=value` lines, the options of a test run on a headset nobody is wearing |
| `gl` | not wasm | `header(views, vertex)`: one GLSL source for one view or both eyes (`VIEW`, `VIEWS`); `program` |
| `headless` | Linux | `Headless` (a surfaceless GLES 3.2 context: NVIDIA's EGL devices or Mesa's surfaceless platform), `Picture` (an offscreen sRGB target at 4× MSAA, read back top row first), `save_png` |
| `headset` | Android, Linux | `Headset`: the OpenXR runtime (on Android Meta's forward loader, else the Khronos loader the APK may carry, else a system manifest's runtime: `Loader`, `prefer_loader`, `runtime_found`; on Linux the system's OpenXR loader: *On Linux*, below), the EGL context, the session; `Space::{Local, Stage}`; `begin_frame`, `locate`, `touch`, `rumble`, `end_frame`, `clocks`. `Eyes`: the two-layer sRGB swapchain with 4× MSAA multiview framebuffers and foveation, or (`Eyes::drawn`, `Draw`) plain multiview or each eye on its own where the driver lacks those |
| `android` | Android | `log`: a line for logcat |

The frame loop is in `headset`'s module doc. Rover's `rv_quest`
(`games/rover/crates/rv_quest/src/app.rs`) is a whole client on it, in
about 250 lines.

## Building an APK

```sh
crates/engine/pk_xr/apk.sh --package <cargo package> \
    --manifest <AndroidManifest.xml> --out <file.apk> [--assets <dir>] \
    [--openxr-loader] [--install]
```

The package is a `cdylib` with an `android_main` (`android-activity`'s
`native-activity`); the manifest's `android.app.lib_name` is its library
name. It needs the `aarch64-linux-android` Rust target, `cargo-ndk`, and an
Android SDK (`ANDROID_HOME`, default `~/Android/Sdk`) with an NDK,
build-tools and a platform. No vendor SDK: the app asks the headset's own
runtime, which Android's public libraries include. It signs with Android's
debug key, which sideloading accepts. The headset must be in developer
mode; installed apps are in the library under *Unknown Sources*.

`--openxr-loader` adds the Khronos OpenXR loader for Android (fetched
once from Maven Central into `~/.cache/pk_xr`, its hash checked): how a
headset other than a Quest, such as Valve's Steam Frame, offers its
runtime. Its manifest then needs the loader's permissions and queries
(`games/holodeck/crates/hd_quest/android/AndroidManifest.xml` has them).

## On Linux

`Headset::new(app)` takes no activity there. The runtime is the one the
system's OpenXR loader (`libopenxr_loader.so.1`) finds: `XR_RUNTIME_JSON`,
else the active runtime's manifest. The GLES context has no surface and
asks no window system for one; the session is made on it through
`XR_MNDX_egl_enable`, the one way to an OpenGL ES session off Android
(Monado has it). A runtime without it is refused, and the error names the
graphics it offers instead (`headset::graphics_offered`). The app has no
window, so no events of its own: `Headset::poll` says when it ends. Call
`Eyes::delete` before the program ends by itself (the kit's DECISIONS, D13).

```sh
cargo run -p pk_xr --example probe      # the runtime, its extensions, the eyes, the GL driver
```

A headset is not needed to try a client: Monado's service runs a simulated
one with no window (`XRT_COMPOSITOR_NULL=1 SIMULATED_ENABLE=1
monado-service`, its standard input left open), and `Eyes::read` gives a
frame back as the runtime got it. Holodeck's `holodeck` binary is a whole
client (`games/holodeck/crates/hd_quest/src/app.rs`: one loop, and what
Android and Linux each bring to it).

### On Vulkan

Where the runtime gives a GLES client nothing to draw into (below), or
simply by choice: `pk_xr::vulkan`. `Headset::vulkan(app)` makes the
session on a Vulkan device the runtime had its say in
(`XR_KHR_vulkan_enable2`), and `vulkan::Eyes` is the eyes' swapchain
with a render pass over both eyes (multiview), multisampled, foveated
where the device can.

```rust
let (mut hs, gpu) = Headset::vulkan("my game")?;       // Headset<xr::Vulkan>
let mut eyes = vulkan::Eyes::new(&hs, &gpu, &vulkan::EyesInfo::default())?;
// ... pipelines for eyes.pass, eyes.samples ...
let cmd = eyes.acquire()?;      // inside the pass, viewport and scissor set
// ... gpu.device.cmd_draw(cmd, ...) ...
eyes.submit()?;
eyes.release()?;
hs.end_frame(t, Space::Stage, Some((&eyes, &views)))?;
```

The rest of the loop is the one above. A renderer keeps one GLSL source
for both graphics: `vulkan::shader::header` goes before a stage's text,
`spirv` compiles it when the program starts, and each eye's matrix is
multiplied by `clip()` (y down, depth 0 to 1; the winding stays). The
playground's `vp_quest::render_vk` is a whole renderer on it. Linux
only for now (the kit's DECISIONS, D15).

### A folder for the headset

```sh
crates/engine/pk_xr/linux.sh --package <cargo package> --bin <name> \
    --out <dir> [--arch aarch64|x86_64] [--assets <dir>] [--probe] \
    [--quest1-steamos "<options>"]
```

The program built for a headset's processor (arm64 unless said), with a
copy of `--assets` beside it and, with `--probe`, the probe as
`xr-probe`. It needs the Rust target (`rustup target add
aarch64-unknown-linux-gnu`, in this repo's folder, for its toolchain),
`cargo install cargo-zigbuild --locked` and pkg-config; Zig, which links
it against glibc 2.36 (it runs on that or newer), and ALSA's arm64
library are fetched once into `~/.cache/pk_xr` and checked. On the
headset the program wants `libasound.so.2`, and at run time finds
`libopenxr_loader.so.1` and `libEGL.so.1` by name (EGL 1.4 will do).

Run `xr-probe` first on a headset. Beyond a session, a GLES client needs
the runtime to be able to hand the GL driver its images: where the
compositor is Vulkan's (SteamVR), the probe's four `GL sharing:` lines
must all say *listed*. On a Quest 1 with SteamOS two do not, and a
native GLES client stops at its swapchain (`docs/DECISIONS.md`, D14): a
client draws there on Vulkan.

### On a Quest 1 running SteamOS

A SteamVR client there needs that system's environment (its shim for
Android's thread-local storage, its Vulkan in front of the Android
driver's, SteamVR's manifest as the runtime). `--quest1-steamos
"<options>"` writes `<name>-quest1-steamos.sh` into the folder: it sets
that, starts the program with the options given (a smaller `scale=`,
say) and then its own arguments, and keeps what the program says in
`<name>.log` beside it. Start it over ssh, or add it to Steam's library
as a non-Steam game.

`quest1-bench.sh` is the bench for it, with nobody in the headset (its
head has the commands and the press lines):

```sh
quest1-bench.sh put <the folder linux.sh made>
quest1-bench.sh worn on                 # panels and cameras on, hand tracking off; `worn off` undoes it
quest1-bench.sh run <folder> <bin> --seconds 24 \
    --press "left connected 30" --press "right moving 30" \
    --press "right stick-y 1 3 5" --press "right trigger 1 1 12" -- <the program's options>
quest1-bench.sh apk <package> --tags "<the app's log tags>"   # the same game as an APK in Encore, to compare
```

`run` starts the program, hides SteamVR's dashboard (a session has the
controllers only then, and the dashboard takes GPU time a frame rate
must not be measured with), plays the controllers that system's driver
simulates, and prints the program's log and SteamVR's count of presented
and reprojected frames. It reaches the headset with `$PK_XR_QUEST1_SSH`,
a command that runs its arguments there as root.

Three things about that system that a client meets:

- With nobody wearing the headset SteamVR shows 9 frames a second and no
  controller has a place: a frame rate read then says nothing. `worn on`
  holds the panels on.
- Its driver (to 2026-12-27 at least) tells SteamVR that the Touch
  controllers drift in yaw, and SteamVR then gives a hand's position
  without vouching for it. `Headset::touch` takes it all the same;
  `Headset::input_report` in a client's log says what the runtime makes
  of each hand, and `Headset::hands_raw` the flags and the numbers.
- `docs/DECISIONS.md`, D15, has what was measured there.

## Not covered

Vulkan on Android; a runtime that takes desktop OpenGL only; Windows; hand tracking; the Steam Frame controller's own interaction profile (its runtime maps Touch bindings onto it).

## Passthrough

`Headset::passthrough_offered`, `start_passthrough` (once, after
`Headset::new`) and `set_passthrough(on)` put the headset's cameras under
the eyes' layer, which then blends by its alpha: draw premultiplied colour,
and alpha 0 wherever the real room should show. `Headset::extensions` lists
what the runtime offers. A Quest's runtime offers `XR_FB_passthrough` only
to an app whose manifest has
`<uses-feature android:name="com.oculus.feature.PASSTHROUGH" android:required="false" />`.
