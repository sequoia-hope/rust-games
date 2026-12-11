#!/usr/bin/env bash
# Builds a game's headset client (a cdylib on pk_xr with an `android_main`)
# into a signed APK, and installs it if asked.
#
#   apk.sh --package <cargo package> --manifest <AndroidManifest.xml> \
#          --out <file.apk> [--assets <dir>] [--openxr-loader] [--install]
#
# Run it from anywhere in the workspace. The manifest's
# `android.app.lib_name` must be the package's library name (its name with
# `-` as `_`). Everything in --assets goes into the APK's assets/.
# --openxr-loader puts the Khronos OpenXR loader for Android in the APK
# (fetched once from Maven Central, checked, kept in ~/.cache/pk_xr): how
# a headset other than a Quest (Valve's Steam Frame) is found by pk_xr.
#
# Needs: the aarch64-linux-android Rust target, cargo-ndk, and an Android SDK
# (ANDROID_HOME, default ~/Android/Sdk) with an NDK, build-tools and any
# platform from android-25 on. No vendor SDK: pk_xr speaks OpenXR to the
# runtime on the headset. QUEST_SERIAL picks a headset if adb sees several;
# without it, the one whose model starts with "Quest".
set -euo pipefail
package= manifest= out= assets= install=0 loader=0
while [ $# -gt 0 ]; do
  case "$1" in
    --package) package=$2; shift 2 ;;
    --manifest) manifest=$(realpath "$2"); shift 2 ;;
    --out) out=$(realpath -m "$2"); shift 2 ;;
    --assets) assets=$(realpath "$2"); shift 2 ;;
    --install) install=1; shift ;;
    --openxr-loader) loader=1; shift ;;
    *) echo "usage: $0 --package <p> --manifest <xml> --out <apk> [--assets <dir>] [--openxr-loader] [--install]" >&2; exit 2 ;;
  esac
done
[ -n "$package" ] && [ -n "$manifest" ] && [ -n "$out" ] || {
  echo "apk.sh: --package, --manifest and --out are needed" >&2; exit 2; }
lib=lib${package//-/_}.so

export ANDROID_HOME=${ANDROID_HOME:-$HOME/Android/Sdk}
latest() { ls -d "$@" 2>/dev/null | sort -V | tail -1; }
export ANDROID_NDK_HOME=${ANDROID_NDK_HOME:-$(latest "$ANDROID_HOME"/ndk/*)}
bt=$(latest "$ANDROID_HOME"/build-tools/*)
# The manifest only needs a platform's attribute names.
platform=${ANDROID_PLATFORM_JAR:-$(latest "$ANDROID_HOME"/platforms/*/android.jar /usr/lib/android-sdk/platforms/*/android.jar)}
for f in "$ANDROID_NDK_HOME" "$platform" "$bt/aapt2" "$bt/apksigner" "$bt/zipalign"; do
  [ -e "$f" ] || { echo "apk.sh: missing ${f:-a part of the Android SDK} (ANDROID_HOME=$ANDROID_HOME)" >&2; exit 1; }
done

# The build books cores where the machine has a queue for them.
book() {
  if [ -x "$HOME/.claude/bin/reserve" ] && [ -z "${RESERVED_CORES:-}" ]; then
    "$HOME/.claude/bin/reserve" -c "${APK_CORES:-8}" -l "headset apk ($package)" -- "$@"
  else
    "$@"
  fi
}
# API 29: the Quest 1's last system (v50) is Android 10.
book cargo ndk -t arm64-v8a -P 29 build --release -p "$package" --lib

target=$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/stage/lib/arm64-v8a" "$work/stage/assets" "$(dirname "$out")"
cp "$target/aarch64-linux-android/release/$lib" "$work/stage/lib/arm64-v8a/"
"$(latest "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin/llvm-strip)" "$work/stage/lib/arm64-v8a/$lib"
[ -z "$assets" ] || cp -r "$assets"/. "$work/stage/assets/"
if [ "$loader" = 1 ]; then
  # The Khronos loader for Android, pinned: its version and the AAR's hash.
  ver=1.1.65
  sum=a298c326085b09181c85235fb04d37510939bd30938ed4322c093c09780e8643
  cache=$HOME/.cache/pk_xr/openxr_loader_for_android-$ver.aar
  if [ ! -f "$cache" ]; then
    mkdir -p "$(dirname "$cache")"
    curl -sfL -o "$cache.part" \
      "https://repo1.maven.org/maven2/org/khronos/openxr/openxr_loader_for_android/$ver/openxr_loader_for_android-$ver.aar"
    mv "$cache.part" "$cache"
  fi
  echo "$sum  $cache" | sha256sum -c --quiet || { echo "apk.sh: $cache is not the loader expected" >&2; rm -f "$cache"; exit 1; }
  unzip -q -j -o "$cache" jni/arm64-v8a/libopenxr_loader.so -d "$work/stage/lib/arm64-v8a/"
fi

rm -f "$out" "$out.idsig"
"$bt/aapt2" link --manifest "$manifest" -I "$platform" -o "$work/raw.apk"
(cd "$work/stage" && zip -qr -6 "$work/raw.apk" lib assets)
"$bt/zipalign" -f 4 "$work/raw.apk" "$work/aligned.apk"

# Android's standard debug key, which every sideloading tool accepts.
ks=$HOME/.android/debug.keystore
if [ ! -f "$ks" ]; then
  mkdir -p "$(dirname "$ks")"
  keytool -genkeypair -keystore "$ks" -storepass android -keypass android -alias androiddebugkey \
    -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Android Debug,O=Android,C=US"
fi
"$bt/apksigner" sign --ks "$ks" --ks-pass pass:android --key-pass pass:android --out "$out" "$work/aligned.apk"
"$bt/apksigner" verify "$out"
rm -f "$out.idsig"
ls -lh "$out"

if [ "$install" = 1 ]; then
  serial=${QUEST_SERIAL:-$(adb devices -l | awk '/model:Quest/ { print $1; exit }')}
  [ -n "$serial" ] || { echo "apk.sh: adb sees no Quest (QUEST_SERIAL names one)" >&2; exit 1; }
  adb -s "$serial" install -r "$out"
fi
