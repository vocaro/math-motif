#!/usr/bin/env bash
# Builds the native library that the Android package loads, src/target/android/jni/ABI/libmath_motif.so:
# the Rust core and the JNI layer in src/bindings/android/src/main/jni, for all three ABIs or for those named alone
# (arm64-v8a, armeabi-v7a, x86_64). Git does not have the result, and Gradle packs what is there.
# Name the NDK in ANDROID_NDK_HOME.
# MATH_MOTIF_ENCODINGS=auto|native|rust selects the legacy XML encoding decoder.
# MATH_MOTIF_GRAPHEMES=auto|native|rust selects the extended grapheme cluster implementation.
# MATH_MOTIF_BIDI=auto|native|rust selects bidirectional analysis.
# MATH_MOTIF_XML=auto|native|rust selects the XML parser.
# MATH_MOTIF_INPUT_FORMATS=mathml|latex|both selects input parsers.
# MATH_MOTIF_INK=auto|native|rust selects glyph ink measurement.
#
#   ABI... -- COMMAND...   runs a command once the library is built, such as Gradle
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
source "$root/scripts/backend-options.sh" android
[[ $mathml_ink_backend == rust ]] || { echo "Android SDK glyph bounds do not meet the layout precision contract; select MATH_MOTIF_INK=rust" >&2; exit 2; }
ndk=${ANDROID_NDK_HOME:?name the Android NDK in ANDROID_NDK_HOME}
# The package's minSdk, in src/bindings/android/build.gradle.kts.
api=31
# The Rust that scripts/build-rust-core.sh builds the Apple core with.
toolchain=1.95.0
work="$root/src/target/android"
output="$work/jni"
tools=$(echo "$ndk"/toolchains/llvm/prebuilt/*/bin)
[[ -d $tools ]] || { echo "no NDK compilers in $ndk" >&2; exit 1; }

wanted=()
while [[ $# -gt 0 && $1 != -- ]]; do
    case $1 in arm64-v8a | armeabi-v7a | x86_64) wanted+=("$1") ;; *) echo "unknown ABI: $1" >&2; exit 2 ;; esac
    shift
done
[[ ${1:-} == -- ]] && shift
[[ ${#wanted[@]} -gt 0 ]] || wanted=(arm64-v8a armeabi-v7a x86_64)

# Every ABI Gradle packages must have the same backend. Keep unrequested libraries for the same
# configuration, and rebuild them if switching configurations. Stage the whole set before replacing it.
previous_formats=mathml
[[ ! -f $output/.input-formats ]] || previous_formats=$(cat "$output/.input-formats")
previous=native
[[ ! -f $output/.encoding-backend ]] || previous=$(cat "$output/.encoding-backend")
previous_bidi=rust
[[ ! -f $output/.bidi-backend ]] || previous_bidi=$(cat "$output/.bidi-backend")
previous_xml=rust
[[ ! -f $output/.xml-backend ]] || previous_xml=$(cat "$output/.xml-backend")
previous_graphemes=rust
[[ ! -f $output/.grapheme-backend ]] || previous_graphemes=$(cat "$output/.grapheme-backend")
mkdir -p "$work"
staging=$(mktemp -d "$work/jni.stage.XXXXXX")
trap 'rm -rf "$staging"' EXIT
if [[ $previous == "$mathml_encoding_backend" && $previous_graphemes == "$mathml_grapheme_backend" && $previous_bidi == "$mathml_bidi_backend" && $previous_xml == "$mathml_xml_backend" && $previous_formats == "$mathml_input_formats" ]]; then
    [[ ! -d $output ]] || cp -R "$output/." "$staging/"
else
    for abi in arm64-v8a armeabi-v7a x86_64; do
        [[ ! -f $output/$abi/libmath_motif.so ]] || wanted+=("$abi")
    done
fi


# A checkout that built MathML Motif before the rename may still have ABI libraries under the
# old filename. Rebuild those ABIs and exclude the old library from the staged Android package.
for abi in arm64-v8a armeabi-v7a x86_64; do
    if [[ -f $output/$abi/libmathml_motif.so ]]; then
        wanted+=("$abi")
        rm -f "$staging/$abi/libmathml_motif.so"
    fi
done
# Gradle would package a library for an ABI that this script does not build.
rm -rf "$staging/x86"

xml_flags=()
if [[ $mathml_xml_backend == native ]]; then xml_flags=(-DMML_BUILD_NATIVE_XML); fi
icu_libs=()
if [[ $mathml_grapheme_backend == native || $mathml_bidi_backend == native ]]; then
    icu_libs=(-licu)
fi

# By path: another Rust may come first in PATH.
export RUSTUP_AUTO_INSTALL=0
CARGO=$(rustup which --toolchain "$toolchain" cargo)
RUSTC=$(rustup which --toolchain "$toolchain" rustc)
RUSTDOC=$(dirname "$RUSTC")/rustdoc
export CARGO RUSTC RUSTDOC
installed=$(ls "$("$RUSTC" --print sysroot)/lib/rustlib")

# Each ABI, Rust's target for it, and the NDK's name for that target's compiler.
for triple in arm64-v8a:aarch64-linux-android:aarch64-linux-android armeabi-v7a:armv7-linux-androideabi:armv7a-linux-androideabi \
    x86_64:x86_64-linux-android:x86_64-linux-android; do
    IFS=: read -r abi target compiler <<< "$triple"
    [[ " ${wanted[*]} " == *" $abi "* ]] || continue
    if ! grep -qx "$target" <<< "$installed"; then
        echo "Rust's target $target is not installed; run rustup target add --toolchain $toolchain $target" >&2
        exit 1
    fi
    # Android finds the fonts and decodes the encodings, so the core's own search of the system's fonts and
    # its encoding tables are left out, as they are on Apple platforms.
    ANDROID_API=$api "$root/scripts/android-cargo.sh" rustc --manifest-path "$root/src/Cargo.toml" --package math-motif-c --lib \
        --crate-type staticlib --release --locked --no-default-features ${mathml_cargo_backend_features[@]+"${mathml_cargo_backend_features[@]}"} --target "$target" --target-dir "$work/target"
    mkdir -p "$staging/$abi"
    # Only what Java calls is visible. The pages are 16 KB, which devices since Android 15 may have.
    "$tools/$compiler$api-clang" -std=c11 -O2 -fPIC -fvisibility=hidden -Wall -Wextra -Werror -I "$root/src/capi/include" \
        ${xml_flags[@]+"${xml_flags[@]}"} -shared "$root/src/bindings/android/src/main/jni/math_motif_jni.c" "$work/target/$target/release/libmath_motif_c.a" \
        -Wl,--exclude-libs,ALL -Wl,--gc-sections -Wl,--no-undefined -Wl,-z,max-page-size=16384 -Wl,-soname,libmath_motif.so \
        -s -ldl -llog -lm ${icu_libs[@]+"${icu_libs[@]}"} -o "$staging/$abi/libmath_motif.so"
done
printf '%s\n' "$mathml_encoding_backend" > "$staging/.encoding-backend"
printf '%s\n' "$mathml_grapheme_backend" > "$staging/.grapheme-backend"
printf '%s\n' "$mathml_bidi_backend" > "$staging/.bidi-backend"
printf '%s\n' "$mathml_xml_backend" > "$staging/.xml-backend"
printf '%s\n' "$mathml_input_formats" > "$staging/.input-formats"
old="$work/jni.old.$$"
[[ ! -d $output ]] || mv "$output" "$old"
if ! mv "$staging" "$output"; then
    [[ ! -d $old ]] || mv "$old" "$output"
    exit 1
fi
rm -rf "$old"
[[ $# -eq 0 ]] || exec "$@"
