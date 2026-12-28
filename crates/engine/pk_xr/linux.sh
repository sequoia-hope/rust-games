#!/usr/bin/env bash
# Builds a game's headset client for Linux (a binary on pk_xr's Linux
# headset) into a folder to copy to the machine it runs on.
#
#   linux.sh --package <cargo package> --bin <name> --out <dir> \
#            [--arch aarch64|x86_64] [--assets <dir>] [--probe]
#            [--quest1-steamos "<options>"]
#
# Run it from anywhere in the workspace. --arch is aarch64 unless said:
# the headsets' (SteamOS on a Quest 1, a Steam Frame); x86_64 is a
# desktop's. The folder gets the program, with --assets a copy of that
# folder under its own name beside it, and with --probe pk_xr's `probe`
# example as `xr-probe`: what to run first on a machine this has not met
# (it says what the OpenXR runtime there is and offers). With
# --quest1-steamos, `<name>-quest1-steamos.sh` too: what starts the program
# on a Quest 1 running SteamOS (Quest1-SteamOS), with the environment a
# SteamVR client needs there and the options given before any of its own
# (README, "On a Quest 1 running SteamOS").
#
# Needs: the Rust target (`rustup target add aarch64-unknown-linux-gnu`),
# cargo-zigbuild (`cargo install cargo-zigbuild --locked`) and pkg-config.
# Fetched once into ~/.cache/pk_xr, each checked against its hash: Zig, the
# linker, which brings the C library of the version asked for (glibc 2.36,
# Debian 12's: the program runs on that and anything newer); and for
# aarch64, ALSA's library and headers (Debian 12's), which the games' sound
# links.
set -euo pipefail
package= bin= out= assets= arch=aarch64 probe=0 quest1=no
while [ $# -gt 0 ]; do
  case "$1" in
    --package) package=$2; shift 2 ;;
    --bin) bin=$2; shift 2 ;;
    --out) out=$(realpath -m "$2"); shift 2 ;;
    --assets) assets=$(realpath "$2"); shift 2 ;;
    --arch) arch=$2; shift 2 ;;
    --quest1-steamos) quest1=$2; shift 2 ;;
    --probe) probe=1; shift ;;
    *) echo "usage: $0 --package <p> --bin <name> --out <dir> [--arch aarch64|x86_64] [--assets <dir>] [--probe] [--quest1-steamos \"<options>\"]" >&2; exit 2 ;;
  esac
done
[ -n "$package" ] && [ -n "$bin" ] && [ -n "$out" ] || {
  echo "linux.sh: --package, --bin and --out are needed" >&2; exit 2; }
case "$arch" in aarch64|x86_64) ;; *) echo "linux.sh: --arch is aarch64 or x86_64" >&2; exit 2 ;; esac
triple=$arch-unknown-linux-gnu
glibc=2.36
cache=$HOME/.cache/pk_xr
# Cargo finds its subcommands where the shell may not look (~/.cargo/bin).
cargo zigbuild --help >/dev/null 2>&1 || {
  echo "linux.sh: cargo-zigbuild is needed: cargo install cargo-zigbuild --locked" >&2; exit 1; }
command -v pkg-config >/dev/null || { echo "linux.sh: pkg-config is needed" >&2; exit 1; }
rustup target list --installed 2>/dev/null | grep -qx "$triple" || {
  echo "linux.sh: the Rust target is missing: rustup target add $triple" >&2; exit 1; }

# A file fetched once and checked: fetch <url> <sha256> <file in the cache>.
fetch() {
  local url=$1 sum=$2 file=$cache/$3
  if [ ! -f "$file" ]; then
    mkdir -p "$cache"
    curl -sfL -o "$file.part" "$url"
    mv "$file.part" "$file"
  fi
  echo "$sum  $file" | sha256sum -c --quiet || {
    echo "linux.sh: $file is not the file expected" >&2; rm -f "$file"; exit 1; }
}

# Zig, pinned: the linker cargo-zigbuild drives.
zig=0.17.1
if [ ! -x "$cache/zig-x86_64-linux-$zig/zig" ]; then
  [ "$(uname -m)" = x86_64 ] || { echo "linux.sh: Zig is fetched for an x86_64 Linux machine only" >&2; exit 1; }
  fetch "https://ziglang.org/download/$zig/zig-x86_64-linux-$zig.tar.xz" \
    3581863e3cbcfd0fce0efc682ce7e9e93da96668a977791d356a26d2a7e9b17a "zig-$zig.tar.xz"
  tar -xf "$cache/zig-$zig.tar.xz" -C "$cache"
  rm -f "$cache/zig-$zig.tar.xz"
fi
export CARGO_ZIGBUILD_ZIG_PATH=$cache/zig-x86_64-linux-$zig/zig

if [ "$arch" = aarch64 ]; then
  # ALSA for arm64, pinned: Debian 12's packages, from Debian's snapshot
  # archive, where a file's address does not change.
  alsa=$cache/alsa-arm64-1.2.8
  if [ ! -f "$alsa/usr/lib/aarch64-linux-gnu/pkgconfig/alsa.pc" ]; then
    at=https://snapshot.debian.org/archive/debian/20230104T090216Z/pool/main/a/alsa-lib
    fetch "$at/libasound2_1.2.8-1+b1_arm64.deb" \
      9fa889400fcee4b92c8f4a2fafbb7f2cd33444d9ec1665a71002ab67c06114bb libasound2-arm64.deb
    fetch "$at/libasound2-dev_1.2.8-1+b1_arm64.deb" \
      263668e5ce831d3a8426bd342beba7e94925e893a4a5a285252b8f3ed6b3f5ee libasound2-dev-arm64.deb
    rm -rf "$alsa.part"
    for deb in libasound2-arm64.deb libasound2-dev-arm64.deb; do
      # A .deb is an ar archive holding data.tar.xz: no dpkg is needed.
      (mkdir -p "$alsa.part" && cd "$alsa.part" && ar x "$cache/$deb" data.tar.xz && tar -xf data.tar.xz && rm data.tar.xz)
    done
    mv "$alsa.part" "$alsa"
    rm -f "$cache"/libasound2-arm64.deb "$cache"/libasound2-dev-arm64.deb
  fi
  export PKG_CONFIG_ALLOW_CROSS=1
  export PKG_CONFIG_SYSROOT_DIR=$alsa
  export PKG_CONFIG_LIBDIR=$alsa/usr/lib/aarch64-linux-gnu/pkgconfig
fi

# The build books cores where the machine has a queue for them.
book() {
  if [ -x "$HOME/.claude/bin/reserve" ] && [ -z "${RESERVED_CORES:-}" ]; then
    "$HOME/.claude/bin/reserve" -c "${LINUX_CORES:-8}" -l "headset linux ($package, $arch)" -- "$@"
  else
    "$@"
  fi
}
export CARGO_PROFILE_RELEASE_STRIP=symbols
what=(-p "$package" --bin "$bin")
book cargo zigbuild --release --target "$triple.$glibc" "${what[@]}"
[ "$probe" = 0 ] || book cargo zigbuild --release --target "$triple.$glibc" -p pk_xr --example probe

target=$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')
mkdir -p "$out"
cp "$target/$triple/release/$bin" "$out/"
[ "$probe" = 0 ] || cp "$target/$triple/release/examples/probe" "$out/xr-probe"
if [ -n "$assets" ]; then
  rm -rf "${out:?}/$(basename "$assets")"
  cp -r "$assets" "$out/"
fi
if [ "$quest1" != no ]; then
  [ "$arch" = aarch64 ] || { echo "--quest1-steamos is for --arch aarch64" >&2; exit 2; }
  # The environment is what that system's own launchers give a SteamVR
  # client: its bionic thread-local shim, its Vulkan in front of the
  # Android driver's, SteamVR as the OpenXR runtime.
  cat > "$out/$bin-quest1-steamos.sh" <<LAUNCHER
#!/bin/sh
# Starts $bin on a Quest 1 running SteamOS (Quest1-SteamOS), as a native
# SteamVR program. Options after the name are the program's own, after
# the ones it is built to start with here. What it says is in $bin.log
# beside this file (the last start's).
here=\$(cd "\$(dirname "\$0")" && pwd)
if [ "\$(id -u)" = 0 ]; then
  exec runuser -u steamos -- "\$0" "\$@"
fi
export XDG_RUNTIME_DIR=\${XDG_RUNTIME_DIR:-/run/user/\$(id -u)}
export DISPLAY=\${DISPLAY:-:1}
export LD_PRELOAD=/opt/hybris/lib/libbionictls.so
export LD_LIBRARY_PATH=/usr/local/lib/quest1-vk-steam:/opt/hybris/lib:/opt/steamvr/bin/linuxarm64
export QUEST1_STEAMVR_COMPAT=1 QUEST1_VKSHIM_EMULATE=1
export XR_RUNTIME_JSON=/opt/steamvr/steamxr_linuxarm64.json
cd "\$here" && exec ./$bin $quest1 "\$@" > "\$here/$bin.log" 2>&1
LAUNCHER
  chmod +x "$out/$bin-quest1-steamos.sh"
fi
ls -lh "$out"
