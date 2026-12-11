#!/usr/bin/env bash
# Holodeck in the headset: builds hd_quest into dist/quest/holodeck.apk,
# and installs it on the Quest adb sees with --install (README.md).
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
assets=()
[ -d "$here/audio" ] && assets=(--assets "$here/audio")
exec "$here/../../crates/engine/pk_xr/apk.sh" \
  --package hd_quest \
  --manifest "$here/crates/hd_quest/android/AndroidManifest.xml" \
  --out "$here/dist/quest/holodeck.apk" \
  "${assets[@]}" \
  --openxr-loader \
  "$@"
