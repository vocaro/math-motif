#!/usr/bin/env bash
# Builds the native library that the Android package loads, rust/target/android/jni/ABI/libmathml_motif.so:
# the Rust core and the JNI layer in android/src/main/jni, for all four ABIs or for those named alone
# (arm64-v8a, armeabi-v7a, x86_64, x86). Git does not have the result, and Gradle packs what is there.
# Name the NDK in ANDROID_NDK_HOME.
#
#   ABI... -- COMMAND...   runs a command once the library is built, such as Gradle
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
ndk=${ANDROID_NDK_HOME:?name the Android NDK in ANDROID_NDK_HOME}
# The package's minSdk, in android/build.gradle.kts.
api=31
# The Rust that scripts/build-rust-core.sh builds the Apple core with.
toolchain=1.95.0
work="$root/rust/target/android"
output="$work/jni"
tools=$(echo "$ndk"/toolchains/llvm/prebuilt/*/bin)
[[ -d $tools ]] || { echo "no NDK compilers in $ndk" >&2; exit 1; }

wanted=()
while [[ $# -gt 0 && $1 != -- ]]; do
    case $1 in arm64-v8a | armeabi-v7a | x86_64 | x86) wanted+=("$1") ;; *) echo "unknown ABI: $1" >&2; exit 2 ;; esac
    shift
done
[[ ${1:-} == -- ]] && shift
[[ ${#wanted[@]} -gt 0 ]] || wanted=(arm64-v8a armeabi-v7a x86_64 x86)

# By path: another Rust may come first in PATH.
export RUSTUP_AUTO_INSTALL=0
CARGO=$(rustup which --toolchain "$toolchain" cargo)
RUSTC=$(rustup which --toolchain "$toolchain" rustc)
RUSTDOC=$(dirname "$RUSTC")/rustdoc
export CARGO RUSTC RUSTDOC
installed=$(ls "$("$RUSTC" --print sysroot)/lib/rustlib")

# Each ABI, Rust's target for it, and the NDK's name for that target's compiler.
for triple in arm64-v8a:aarch64-linux-android:aarch64-linux-android armeabi-v7a:armv7-linux-androideabi:armv7a-linux-androideabi \
    x86_64:x86_64-linux-android:x86_64-linux-android x86:i686-linux-android:i686-linux-android; do
    IFS=: read -r abi target compiler <<< "$triple"
    [[ " ${wanted[*]} " == *" $abi "* ]] || continue
    if ! grep -qx "$target" <<< "$installed"; then
        echo "Rust's target $target is not installed; run rustup target add --toolchain $toolchain $target" >&2
        exit 1
    fi
    # Android finds the fonts and decodes the encodings, so the core's own search of the system's fonts and
    # its encoding tables are left out, as they are on Apple platforms.
    ANDROID_API=$api "$root/scripts/android-cargo.sh" rustc --manifest-path "$root/rust/Cargo.toml" --package mathml-motif-c --lib \
        --crate-type staticlib --release --locked --no-default-features --target "$target" --target-dir "$work/target"
    mkdir -p "$output/$abi"
    # Only what Java calls is visible. The pages are 16 KB, which devices since Android 15 may have.
    "$tools/$compiler$api-clang" -std=c11 -O2 -fPIC -fvisibility=hidden -Wall -Wextra -Werror -I "$root/rust/capi/include" \
        -shared "$root/android/src/main/jni/mathml_motif_jni.c" "$work/target/$target/release/libmathml_motif_c.a" \
        -Wl,--exclude-libs,ALL -Wl,--gc-sections -Wl,--no-undefined -Wl,-z,max-page-size=16384 -Wl,-soname,libmathml_motif.so \
        -s -ldl -llog -lm -o "$output/$abi/libmathml_motif.so"
done
[[ $# -eq 0 ]] || exec "$@"
