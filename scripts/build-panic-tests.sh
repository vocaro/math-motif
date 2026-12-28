#!/usr/bin/env bash
# Builds what the panic tests of one binding run on: the library with the hook that makes it panic on request
# (src/capi/src/hooks.rs), which no shipped library has. It is a debug build in a folder of its own,
# src/target/panics, so what is shipped is neither built nor replaced here.
#
#   scripts/build-panic-tests.sh swift     src/target/panics/swift/panic-tests, a program that runs the tests
#   scripts/build-panic-tests.sh kotlin    src/target/panics/jni/libmath_motif.dylib, the Android package's library
#                                          for this Mac's JVM; `java` in PATH names the JDK
#   scripts/build-panic-tests.sh windows [TARGET]
#                                          math_motif_windows in src/target/panics/debug, or in
#                                          src/target/panics/TARGET/debug, for the C++ and the C# tests
#
# doc/developer-guide.md#panic-tests says how to run them.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
work="$root/src/target/panics"
usage="usage: $0 swift | kotlin | windows [TARGET]"
binding=${1:?$usage}
target=${2:-}

# By path: another Rust may come first in PATH.
export RUSTUP_AUTO_INSTALL=0
cargo=$(rustup which --toolchain 1.95.0 cargo)
RUSTC=$(rustup which --toolchain 1.95.0 rustc)
export RUSTC

# The C interface alone, as the Swift and the Android package link it.
core() {
    "$cargo" rustc --manifest-path "$root/src/Cargo.toml" --locked --package math-motif-c --lib --crate-type staticlib \
        --no-default-features --features "latex,mathml,test-hooks$1" --target-dir "$work"
}

# The hook has to be where scripts/check_test_hooks.py looks for it, or that check proves nothing of what is shipped.
has_hook() {
    local python=python3
    [[ ${OS:-} != Windows_NT ]] || python=python
    "$python" "$root/scripts/check_test_hooks.py" --present "$1"
}

case $binding in
    swift)
        export CFLAGS_aarch64_apple_darwin=--target=arm64-apple-macosx14.0
        core ""
        has_hook "$work/debug/libmath_motif_c.a"
        mkdir -p "$work/swift/headers"
        cp "$root/src/capi/include/math_motif.h" "$work/swift/headers/"
        printf 'module CMathMotif {\n    header "math_motif.h"\n    export *\n}\n' > "$work/swift/headers/module.modulemap"
        # The package's own sources and the tests as one program: SwiftPM would link them with the core that is shipped.
        sources=()
        while IFS= read -r source; do sources+=("$source"); done < <(find "$root/src/bindings/apple/Sources/MathMotif" -name '*.swift' | LC_ALL=C sort)
        xcrun --sdk macosx swiftc -swift-version 6 -target arm64-apple-macosx14.0 -Onone -module-name PanicTests \
            -I "$work/swift/headers" "${sources[@]}" "$root/src/bindings/apple/tests/panics/main.swift" \
            "$work/debug/libmath_motif_c.a" -o "$work/swift/panic-tests" ;;
    kotlin)
        core ,outline-ink
        java=$(java -XshowSettings:properties -version 2>&1 | sed -n 's/^ *java\.home = //p')
        [[ -f $java/include/jni.h ]] || { echo "no JDK with include/jni.h at '$java', which \`java\` in PATH names" >&2; exit 1; }
        mkdir -p "$work/jni"
        # The package's JNI layer as it is. Android's jni.h and the JDK's differ in the type of one argument, and
        # android_on_macos.h has the one function that macOS lacks.
        xcrun --sdk macosx clang -std=c11 -O1 -fvisibility=hidden -Wall -Wextra -Werror -Wno-incompatible-pointer-types \
            -I "$root/src/capi/include" -I "$java/include" -I "$java/include/darwin" \
            -include "$root/src/bindings/android/src/test/jni/android_on_macos.h" -dynamiclib \
            "$root/src/bindings/android/src/main/jni/math_motif_jni.c" "$root/src/bindings/android/src/test/jni/panics.c" \
            "$work/debug/libmath_motif_c.a" -o "$work/jni/libmath_motif.dylib"
        has_hook "$work/jni/libmath_motif.dylib" ;;
    windows)
        "$cargo" build --manifest-path "$root/src/Cargo.toml" --locked --package math-motif-windows \
            --no-default-features --features latex,mathml,outline-ink,rust-encodings,test-hooks \
            ${target:+--target "$target"} --target-dir "$work"
        for library in "$work${target:+/$target}/debug"/{,lib}math_motif_windows.{dll,dylib,so}; do
            [[ ! -f $library ]] || has_hook "$library"
        done ;;
    *) echo "$usage" >&2; exit 2 ;;
esac
