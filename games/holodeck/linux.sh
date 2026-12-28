#!/usr/bin/env bash
# Holodeck as a Linux program for a headset's processor (arm64: SteamOS on
# a Quest 1, a Steam Frame): builds hd_quest's `holodeck` into
# dist/linux/holodeck-<arch>/ with its sounds and the kit's `xr-probe`,
# a folder to copy to the headset (README.md, *On Linux*).
# `--arch x86_64` is the same for a desktop.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
arch=aarch64
args=("$@")
for ((i = 0; i < ${#args[@]}; i++)); do
  [ "${args[i]}" = --arch ] && arch=${args[i + 1]:-}
done
exec "$here/../../crates/engine/pk_xr/linux.sh" \
  --package hd_quest --bin holodeck \
  --out "$here/dist/linux/holodeck-$arch" \
  --assets "$here/audio" \
  --probe \
  --quest1-steamos "scale=0.7" \
  "$@"
