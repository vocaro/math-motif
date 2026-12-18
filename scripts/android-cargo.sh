#!/usr/bin/env bash
# Runs cargo with the Android NDK's compilers and linkers for the four Android targets, at API level
# ANDROID_API (24 if unset), and runs what it builds for them, such as tests, on the device or
# emulator that adb reaches, through scripts/android-run.sh.
#
#   ANDROID_NDK_HOME=... scripts/android-cargo.sh test --manifest-path rust/Cargo.toml --target x86_64-linux-android
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
ndk=${ANDROID_NDK_HOME:?name the Android NDK in ANDROID_NDK_HOME}
api=${ANDROID_API:-24}
tools=$(echo "$ndk"/toolchains/llvm/prebuilt/*/bin)
[[ -d $tools ]] || { echo "no NDK compilers in $ndk" >&2; exit 1; }

# Each Rust target and the NDK's name for its compiler.
for pair in aarch64-linux-android:aarch64-linux-android armv7-linux-androideabi:armv7a-linux-androideabi \
    x86_64-linux-android:x86_64-linux-android i686-linux-android:i686-linux-android; do
    target=${pair%%:*}
    compiler=$tools/${pair#*:}$api-clang
    cargo_target=$(echo "$target" | tr 'a-z-' 'A-Z_')
    export "CARGO_TARGET_${cargo_target}_LINKER=$compiler" "CARGO_TARGET_${cargo_target}_RUNNER=$root/scripts/android-run.sh"
    export "CC_${target//-/_}=$compiler" "AR_${target//-/_}=$tools/llvm-ar"
done
exec "${CARGO:-cargo}" "$@"
