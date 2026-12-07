# vp_quest

The VR Interaction Playground in a Quest (see `../../README.md`): an
Android cdylib on `pk_xr` with its own GLES renderer, drawing both eyes at
once (multiview), with passthrough under the clear parts of the picture.

- `../../quest.sh [--install]` builds the APK (`pk_xr/apk.sh`).
- `playground-quest-shot <out.png> [station=1..5] [scene=hands|aim|pull|lens]
  [look=yaw,pitch] [secs=] [passthrough=0]` draws a frame headless on Linux
  (the same renderer and scene), with grey stripes where the real room
  would show.
