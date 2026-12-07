#!/usr/bin/env bash
# Rover in the headset: builds rv_quest into dist/quest/rover-quest.apk, and
# installs it on the Quest adb sees with --install (crates/rv_quest/README.md).
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
exec "$here/../../crates/engine/pk_xr/apk.sh" \
  --package rv_quest \
  --manifest "$here/crates/rv_quest/android/AndroidManifest.xml" \
  --out "$here/dist/quest/rover-quest.apk" \
  "$@"
