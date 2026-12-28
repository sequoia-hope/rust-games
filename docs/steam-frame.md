# Running the Quest games on a Steam Frame

Research, 2026-12-08: what it would take to run the two Quest 1 games here
(the VR Interaction Playground and Holodeck, both on `crates/engine/pk_xr`:
OpenXR + OpenGL ES 3 multiview, no engine) on Valve's Steam Frame. Nothing
here has been tried on a Frame: there is none to hand. Facts about the
headset come from Valve's partner documentation [S] and from two community
surveys of retail units [C]; where only the community says so, it is marked.

## Verdict

- **Cheapest: sideload the same APK.** The Frame runs Android APKs in a
  container (Lepton) and its OpenXR runtime (SteamVR) lists
  `XR_KHR_opengl_es_enable` and `XR_KHR_android_create_instance`. One code
  change is certainly needed (how `pk_xr` finds the runtime, below); the
  rest can only be found out with the headset and `adb logcat`. Half a day
  of work plus a session on the hardware, or two to three days if OpenGL ES
  misbehaves there.
- **The main risk:** every APK reported working on a Frame so far renders
  with Vulkan. The Frame has no native GLES driver: GL is Zink on Turnip,
  inside the Android container too [C]. No report was found of a GLES
  OpenXR app on one, working or failing.
- **Cleanest in the long run:** make `pk_xr::headset` build for Linux as
  well as Android (EGL + GLES on both). One module then gives the APK
  (Quest and Frame), a desktop OpenXR build that can be tested on a PC and
  streamed to a Frame from SteamVR, and a native Linux ARM64 build.

## 2026-12-27, later: the native program draws with Vulkan

The main risk above no longer decides anything for the native route:
`pk_xr::vulkan` draws the eyes with Vulkan 1.1 and multiview, and
Holodeck's Linux program uses it first and OpenGL ES second
(`crates/engine/docs/DECISIONS.md`, D15). On the Quest 1 with SteamOS it
runs under SteamVR 2.19.3 from Steam's library, at the panels' 72 frames
a second at 0.7 of the recommended eye size (measured with the dashboard
hidden; the first figure, half that, was not), and with hands since
`pk_xr` takes a position SteamVR writes without vouching for it (D15).
That speed says nothing about a Frame's. For a Frame it leaves: run the arm64 folder there (`./holodeck`
needs none of the Quest 1's launcher), read which graphics its first
lines name and what `stats=1` says, and decide then whether the APK
needs Vulkan too.

## 2026-12-27: the headset module builds for Linux (route B, begun)

The owner is putting SteamOS on a Quest 1 with
[Quest1-SteamOS](https://github.com/nicolas-riera/Quest1-SteamOS), which
is built from the Frame's own SteamOS image and runs the Frame's SteamVR
(2.19.3). So a Quest 1 can stand in for part of a Frame: the same runtime
and the same Linux, but Qualcomm's Android drivers (Vulkan 1.1, GLES 3.2
through libhybris) in place of Mesa's.

- **Done:** `pk_xr::headset` builds for Linux (the system's OpenXR
  loader, a surfaceless EGL context, the session through
  `XR_MNDX_egl_enable`), and Holodeck has a Linux binary on it
  (`games/holodeck/README.md`, *On Linux*; the kit's DECISIONS, D13).
  Tried on Monado's simulated headset on a desktop: the frames arrive
  in the runtime's images. Route C's Linux half is the same code.
- **Asked on the headset the same day** (the kit's DECISIONS, D14).
  Natively, a program's default runtime there is Monado, which has no
  panels of its own; SteamVR has them, and is named by
  `XR_RUNTIME_JSON=/opt/steamvr/steamxr_linuxarm64.json`. SteamVR
  offers a native program `XR_KHR_opengl_es_enable` with
  `XR_MNDX_egl_enable` (and desktop OpenGL, and both Vulkans), and the
  session comes up on the Adreno's GLES 3.2 with multiview. It then
  cannot give the GL driver its images: it shares them from Vulkan with
  `GL_EXT_memory_object_fd` and `GL_EXT_semaphore_fd`, and Qualcomm's
  driver has no `GL_EXT_semaphore`. `xrCreateSwapchain` fails. So on a
  Quest 1 the native program does not draw, and only a Vulkan session
  would.
- **What that leaves open for a Frame.** The runtime's side of route B
  is confirmed: the extension is there. The driver's side is not: Mesa
  has both extension pairs on a desktop, but a Frame has not said so.
  `xr-probe` prints the four `GL sharing:` lines; that run is the
  first thing to do with a Frame in hand.
- **Running the native folder there.** `games/holodeck/linux.sh` builds
  it (arm64). The environment a SteamVR client needs on that headset is
  the one its Encore launcher sets, as the headset's user:
  `LD_PRELOAD=/opt/hybris/lib/libbionictls.so
  LD_LIBRARY_PATH=/usr/local/lib/quest1-vk-steam:/opt/hybris/lib:/opt/steamvr/bin/linuxarm64
  QUEST1_STEAMVR_COMPAT=1 QUEST1_VKSHIM_EMULATE=1
  XR_RUNTIME_JSON=/opt/steamvr/steamxr_linuxarm64.json ./xr-probe`.
  (`steamvr-q1`, its launcher for SteamVR's own tools, runs a program
  by its path under SteamVR's folder, so one elsewhere needs `../`s.)
  SteamVR's side of a failure is in `/tmp/steamvr/logs/xrclient_<program>.txt`.
- **The APK runs there** (2026-12-27), through that project's own
  engine, Encore: Holodeck's `quest.sh` APK copied to the headset's
  `~/Downloads`, added in Encore, started from Steam's library. A
  session on SteamVR, the eyes drawn with multisampled multiview at
  1216 × 1344 (Encore's size for a game it has no record of), the
  arrival played to the landing pad. Seen in its log, not yet through
  the lenses: frame rate, sound and the hands are unjudged. It needed
  one fix in `pk_xr` (Encore's EGL has no `eglCopyBuffers`).
  Encore is not Lepton: an APK working in one says nothing about the
  other.

## What the code leans on today

| Today | Where | On the Frame |
|---|---|---|
| The runtime is found by `dlopen("libopenxr_forwardloader.oculus.so")` and negotiated with directly; no loader is shipped | `pk_xr/src/runtime.rs` | SteamVR's `vrclient.so`, named by `/vendor/etc/openxr/1/active_runtime.json` inside Lepton [C]; or a bundled Khronos loader |
| EGL pbuffer GLES 3 context, session through `XR_KHR_opengl_es_enable` | `pk_xr/src/headset.rs` | Listed by the runtime; GLES is Zink on Turnip |
| Swapchain `GL_SRGB8_ALPHA8`, array of 2, formats not enumerated | `headset.rs` | Unknown: needs the hardware |
| `glFramebufferTextureMultisampleMultiviewOVR` required | `headset.rs`, `gl.rs` | Zink has the extension upstream (checked on a desktop, not on a Frame); fall back to multiview without MSAA if absent |
| `XR_FB_foveation` optional, but a failed profile call is fatal once enabled | `headset.rs` | Listed, documented for Vulkan only: make failure non-fatal, or `ffr=0` in `dev.txt` |
| `XR_FB_passthrough` optional | `headset.rs` | Not available to standalone apps (monochrome cameras; `OPAQUE` only). The playground already falls back; Holodeck never uses it |
| `XR_EXT_performance_settings` optional | `headset.rs` | Absent; already a no-op without it |
| Only `/interaction_profiles/oculus/touch_controller` bindings | `headset.rs` | SteamVR remaps Touch bindings to the Frame's controllers [S]; its own profile (`/interaction_profiles/valve/frame_controller_valve`) is optional |
| Manifests: `com.oculus.intent.category.VR` beside `LAUNCHER`, target SDK 29, arm64-v8a | each game's `android/AndroidManifest.xml` | Lepton wants MAIN + LAUNCHER (Android 11, API 30, arm64 [C]); the Oculus entries are expected to be ignored |
| `android-activity` NativeActivity, JNI, `cpal` audio | each game's `app.rs` | Unchanged in Lepton; audio fails soft to silence if it does not come up |

## Three routes

**A. The APK, sideloaded** (recommended first). Steps 1 to 3 and 5 are
done (2026-12-08 and 2026-12-10, `crates/engine/CHANGELOG.md`); none of it
has met a Frame.
1. *Done.* `runtime.rs`: after the Meta library, fall back to the
   `active_runtime.json` of the system (`/product`, `/odm`, `/oem`,
   `/vendor`, `/system` under `etc/openxr/1/`) and load its `library_path`
   with the same negotiation.
2. *Done.* A refused foveation profile is logged, not fatal.
3. *Done.* The log says what one `adb logcat` from the friend's headset
   needs to: the runtime's path, its swapchain formats (`pk_xr` tag), the
   GL driver and its multiview extensions (each game's own tag).
4. Install: Developer Mode on the Frame, start "Lepton Development",
   `adb connect <frame>`, then `QUEST_SERIAL=<the Frame's adb serial>
   games/holodeck/quest.sh --install` (without the variable the script
   looks for a model named Quest), and launch it from the Android window
   [S]. Then `adb logcat -s pk_xr Holodeck` and send back what it says.
   The first lines say how the runtime was found and how the eyes are
   drawn.
5. *Done (2026-12-10).* The APK also carries the Khronos loader for
   Android (the standard way an Android OpenXR app reaches its runtime,
   through the system's broker), tried after Meta's and before the
   system manifest. Where multisampled multiview is missing the eyes are
   drawn with plain multiview, and with no multiview at all, each eye on
   its own. Every combination was tried on a Quest 1, forced through
   `dev.txt` (`xr_loader=`, `eyes=`): all at 72 fps, the each-eye
   picture the same as the multiview one.
6. If the session comes up but the hands do nothing: bind the Frame's own
   controller profile beside Touch. 0.5 day.

**Putting it on Steam** (after a sideload works). A Steam app can carry
an Android depot: the APK at the depot's top level, the depot's OS set
to Android, a launch option naming the APK [S, `apk_upload`]. Valve
recommends Android 10 (API 29), which the games target. It needs a
Steamworks partner account and the $100 Steam Direct fee for the app
(returned once it earns $1,000); then keys for testers before any store
page is public. Uploads go through SteamPipe (`steamcmd`), which a script
can drive once the app and depot exist. Verified on Steam Frame asks for
72 fps at 1728×1728 an eye [S, `compatibility`].

**B. A native Linux ARM64 build on the headset.** `headset` un-gated for
Linux (EGL display as `headless.rs` makes it, `XR_MNDX_egl_enable`), runtime
discovery from `XR_RUNTIME_JSON`, a plain `main` per game in place of
`android_main`, an aarch64 Linux target with an ALSA sysroot. Three to five
days and a hardware session; whether a containerised app can see SteamVR's
runtime is not documented.

**C. A desktop build streamed from a PC through SteamVR.** The same Linux
`headset` module built for x86-64 (two to three days, shared with B). The
friend needs a PC running SteamVR; a Linux host works with caveats, a
Windows host would need a desktop-GL path as well (three to five more days,
unverified).

## What can be checked without a Frame

- The shot tools draw on Zink, the Frame's kind of GL driver, with Mesa's
  EGL forced:
  `__EGL_VENDOR_LIBRARY_FILENAMES=/usr/share/glvnd/egl_vendor.d/50_mesa.json MESA_LOADER_DRIVER_OVERRIDE=zink cargo run -p hd_quest --bin holodeck-quest-shot -- shots/zink.png beat=river gl=1`
  (`gl=1` prints the driver and its multiview extensions). Tried
  2026-12-08 on Zink over a desktop GPU's Vulkan (Mesa 26.0): the river in
  the storm (swaying leaves, rain, water) comes out identical to the
  native driver's picture, pixel for pixel, and Zink lists
  `GL_OVR_multiview`, `GL_OVR_multiview2` and
  `GL_OVR_multiview_multisampled_render_to_texture`. That is the shaders
  and one eye; Turnip under Zink, and two eyes into a runtime's swapchain,
  are still unknown.
- Once `headset` builds for Linux: SteamVR's null driver, or Monado's
  simulated headset and keyboard controllers.
- Not checkable here: the loader path inside Lepton, GLES swapchains and
  foveation in the Android runtime, audio, controller feel, frame rate.

## Sources

- [S] Valve, Steam Frame partner documentation:
  https://partner.steamgames.com/doc/steamhardware/steamframe/engines/custom ,
  `/input`, `/loadgames`, `/compatibility`, `/adb_lepton`, `/debugging`
  under the same path; `/apk_upload` on Android depots.
- Valve, Steam Direct fee:
  https://partner.steamgames.com/doc/gettingstarted/appfee
- Khronos, the OpenXR loader for Android: Maven Central,
  `org.khronos.openxr:openxr_loader_for_android`.
- [C] Community surveys of retail units:
  https://github.com/lostpanda85/frame-docs (`docs/openxr.md`,
  `docs/compatibility.md`, `docs/graphics.md`) and
  https://github.com/saphid/frame-control/blob/main/docs/vr-apks.md
- Valve documents no simulator, no manifest or loader rules for APKs, and
  says nothing on GLES sessions or standalone passthrough: everything about
  loader paths, extension lists and Zink is from [C]. Recheck before
  relying on it.
