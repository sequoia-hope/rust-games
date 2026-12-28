#!/usr/bin/env bash
# Snowboarding in the headset: builds sb_quest into
# dist/quest/snowboarding-quest.apk, and installs it on the Quest adb sees
# with --install (crates/sb_quest/README.md).
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
exec "$here/../../crates/engine/pk_xr/apk.sh" \
  --package sb_quest \
  --manifest "$here/crates/sb_quest/android/AndroidManifest.xml" \
  --out "$here/dist/quest/snowboarding-quest.apk" \
  "$@"
