#!/usr/bin/env bash
# The VR Interaction Playground in the headset: builds vp_quest into
# dist/quest/vr-playground.apk, and installs it on the Quest adb sees with
# --install (crates/vp_quest/README.md).
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
exec "$here/../../crates/engine/pk_xr/apk.sh" \
  --package vp_quest \
  --manifest "$here/crates/vp_quest/android/AndroidManifest.xml" \
  --out "$here/dist/quest/vr-playground.apk" \
  "$@"
