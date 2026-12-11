# pk_xr: the headset shell

For a game that draws itself in a standalone Android headset (an
Oculus/Meta Quest) with a small GLES renderer of its own, and wants to look
at the same frames on a desktop without one. No Bevy: a Quest 1 has about a
hundredth of a desktop's GPU (Midnight Playground's D1258; the kit's D11).

| Module | Where | What |
|---|---|---|
| `view` | all | `Pose`, `Fov`, `Eye`, `projection`: the lens's asymmetric frustum, out to infinity, GL clip space |
| `touch` | all | `Touch` and `Hand`: both controllers in a frame as plain data; `button` bits; `pressed` and `flick` edges |
| `dev` | all | `Settings`: `key=value` lines, the options of a test run on a headset nobody is wearing |
| `gl` | not wasm | `header(views, vertex)`: one GLSL source for one view or both eyes (`VIEW`, `VIEWS`); `program` |
| `headless` | Linux | `Headless` (a surfaceless GLES 3.2 context: NVIDIA's EGL devices or Mesa's surfaceless platform), `Picture` (an offscreen sRGB target at 4× MSAA, read back top row first), `save_png` |
| `headset` | Android | `Headset`: the OpenXR runtime (Meta's forward loader, else the Khronos loader the APK may carry, else a system manifest's runtime: `Loader`, `prefer_loader`, `runtime_found`), the EGL context, the session; `Space::{Local, Stage}`; `begin_frame`, `locate`, `touch`, `rumble`, `end_frame`, `clocks`. `Eyes`: the two-layer sRGB swapchain with 4× MSAA multiview framebuffers and foveation, or (`Eyes::drawn`, `Draw`) plain multiview or each eye on its own where the driver lacks those |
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

## Not covered

PC headsets through a desktop OpenXR loader; hand tracking; the Steam Frame controller's own interaction profile (its runtime maps Touch bindings onto it).

## Passthrough

`Headset::passthrough_offered`, `start_passthrough` (once, after
`Headset::new`) and `set_passthrough(on)` put the headset's cameras under
the eyes' layer, which then blends by its alpha: draw premultiplied colour,
and alpha 0 wherever the real room should show. `Headset::extensions` lists
what the runtime offers. A Quest's runtime offers `XR_FB_passthrough` only
to an app whose manifest has
`<uses-feature android:name="com.oculus.feature.PASSTHROUGH" android:required="false" />`.
