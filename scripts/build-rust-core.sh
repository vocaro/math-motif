#!/usr/bin/env bash
# Builds the Rust core that the Swift package links: src/bindings/apple/generated/CMathMotif.xcframework, for this Mac,
# the iOS simulator and iOS devices, or for the platforms named alone: macos, ios-simulator, ios. Git
# does not have the result. A core that is already built from the same sources is kept.
#
#   PLATFORM... -- COMMAND...   runs a command once the core is built
#   --check   builds nothing, and fails if there is no core or the sources have changed since
#   --record KEY   prints what the record of the last build has for KEY: sources, platforms, or an option
#   --test    runs the core's own tests with the same Rust
#   --test-ios-limits UDID   runs the core stack-limit tests on a booted iOS simulator
#   --test-native-graphemes    audits the platform grapheme backend with the same Rust
#   --test-package   packages the math-motif crate, verifies that it builds, and runs its tests from the package
#   --test-mathml-only, --test-latex-only   test the C interface built with one input format
#   --setup   installs that Rust and its Apple targets if they are missing, and fetches the crates;
#             nothing else here downloads when CARGO_NET_OFFLINE=true is set
#   MATH_MOTIF_ENCODINGS=auto|native|rust selects the legacy XML encoding decoder.
#   MATH_MOTIF_GRAPHEMES=auto|native|rust selects the extended grapheme cluster implementation.
#   MATH_MOTIF_BIDI=auto|native|rust selects bidirectional analysis (Rust on Apple).
#   MATH_MOTIF_XML=auto|native|rust selects the XML parser.
# MATH_MOTIF_INPUT_FORMATS=mathml|latex|both selects input parsers.
#   MATH_MOTIF_INK=auto|native|rust selects glyph ink measurement.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
source "$root/scripts/backend-options.sh" apple
[[ $mathml_bidi_backend == rust ]] || { echo "Apple has no public bidi embedding-level API; select MATH_MOTIF_BIDI=rust" >&2; exit 2; }
output="$root/src/bindings/apple/generated/CMathMotif.xcframework"
# What the core was built from, for which platforms and with which options: a KEY=VALUE line for each.
record="$root/src/bindings/apple/generated/built-from"
work="$root/src/target/apple"
toolchain=1.95.0
# Only --setup installs a missing one: rustup otherwise would, at any use.
export RUSTUP_AUTO_INSTALL=0

sources() {
    (cd "$root" && find src/core/src src/core/Cargo.toml src/capi src/Cargo.toml src/Cargo.lock scripts/build-rust-core.sh scripts/backend-options.sh -type f \
        ! -name '*.md' ! -name .DS_Store -print0 | LC_ALL=C sort -z | xargs -0 shasum -a 256 | shasum -a 256 | cut -d' ' -f1)
}
# The record's value for a key; fails if there is no record or it lacks the key.
recorded() {
    [[ -f $record ]] && grep -q "^$1=" "$record" && sed -n "s/^$1=//p" "$record"
}
# The options that select what is built, as the record has them.
options() {
    printf '%s=%s\n' encodings "$mathml_encoding_backend" graphemes "$mathml_grapheme_backend" \
        xml "$mathml_xml_backend" ink "$mathml_ink_backend" input_formats "$mathml_input_formats"
}
is_built_for() {
    [[ -d $output && $(recorded sources) == "$(sources)" ]] || return 1
    local line platform
    while read -r line; do [[ $(recorded "${line%%=*}") == "${line#*=}" ]] || return 1; done <<< "$(options)"
    for platform in "$@"; do [[ " $(recorded platforms) " == *" $platform "* ]] || return 1; done
}

if [[ ${1:-} == --record ]]; then
    [[ $# -eq 2 && $2 =~ ^[a-z_]+$ ]] || { echo "usage: $0 --record KEY" >&2; exit 2; }
    recorded "$2" || { echo "no $2 in ${record#"$root"/}; run scripts/build-rust-core.sh" >&2; exit 1; }
    exit 0
fi

mode=build
case ${1:-} in --check | --test | --test-native-graphemes | --test-package | --test-mathml-only | --test-latex-only | --test-ios-limits | --setup) mode=${1#--}; shift ;; esac
if [[ $mode == test-ios-limits ]]; then
    [[ $# -eq 1 && -n $1 ]] || { echo "usage: $0 --test-ios-limits UDID" >&2; exit 2; }
    simulator=$1
    shift
fi
wanted=()
while [[ $# -gt 0 && $1 != -- ]]; do
    case $1 in macos | ios-simulator | ios) wanted+=("$1") ;; *) echo "unknown platform: $1" >&2; exit 2 ;; esac
    shift
done
[[ ${1:-} == -- ]] && shift
[[ ${#wanted[@]} -gt 0 ]] || wanted=(macos ios-simulator ios)

if [[ $mode == check ]]; then
    is_built_for && exit 0
    echo "MathMotif: the Rust core is $([[ -d $output ]] && echo "older than its sources" || echo "not built"); run scripts/build-rust-core.sh" >&2
    exit 1
fi
# The build lanes of one checkout share its core: the first builds it, and the others wait.
if [[ $mode == build && -z ${MATHML_CORE_LOCKED:-} ]]; then
    mkdir -p "$work"
    MATHML_CORE_LOCKED=1 /usr/bin/lockf -k "$work/lock" "$0" "${wanted[@]}"
    [[ $# -eq 0 ]] || exec "$@"
    exit 0
fi
if [[ $mode == build ]] && is_built_for "${wanted[@]}"; then
    echo "The Rust core is up to date."
    exit 0
fi

if [[ $mode == setup ]]; then
    rustup which --toolchain "$toolchain" cargo > /dev/null 2>&1 || rustup toolchain install "$toolchain" --profile minimal
    installed=$(rustup target list --toolchain "$toolchain" --installed)
    for target in aarch64-apple-ios aarch64-apple-ios-sim; do
        grep -qx "$target" <<< "$installed" || rustup target add --toolchain "$toolchain" "$target"
    done
fi
# By path: another Rust may come first in PATH.
cargo=$(rustup which --toolchain "$toolchain" cargo)
RUSTC=$(rustup which --toolchain "$toolchain" rustc)
RUSTDOC=$(dirname "$RUSTC")/rustdoc
export RUSTC RUSTDOC
case $mode in
    setup) exec "$cargo" fetch --manifest-path "$root/src/Cargo.toml" --locked ;;
    test) exec "$cargo" test --manifest-path "$root/src/Cargo.toml" --locked ;;
    test-ios-limits)
        export IPHONEOS_DEPLOYMENT_TARGET=17.0
        export CARGO_TARGET_AARCH64_APPLE_IOS_SIM_RUNNER="xcrun simctl spawn $simulator"
        exec "$cargo" test --manifest-path "$root/src/Cargo.toml" --locked \
            -p math-motif --target aarch64-apple-ios-sim --lib limits:: -- --test-threads=1 ;;
    test-native-graphemes) exec "$cargo" test --manifest-path "$root/src/Cargo.toml" --locked \
        -p math-motif --no-default-features --features native-graphemes,rust-bidi,rust-xml --lib grapheme -- --nocapture ;;
    test-package)
        # Outside src: below the workspace's folder, Cargo refuses a package that is not a member. The files
        # are those of the checkout, committed or not, as for every other test here.
        packaged="$root/.build/crate"
        rm -rf "$packaged/package"
        "$cargo" package --manifest-path "$root/src/core/Cargo.toml" --locked --allow-dirty --target-dir "$packaged"
        exec "$cargo" test --manifest-path "$packaged"/package/math-motif-*/Cargo.toml --locked --target-dir "$packaged" ;;
    test-mathml-only | test-latex-only)
        parser=latex
        if [[ $mode == test-mathml-only ]]; then parser=rust-xml; fi
        exec "$cargo" test --manifest-path "$root/src/Cargo.toml" --locked \
            -p math-motif-c --no-default-features --features "$parser,rust-graphemes,rust-bidi" --test formats ;;
esac
installed=$(ls "$("$RUSTC" --print sysroot)/lib/rustlib")
# The Mac's is left to the link below: in the environment it would also apply to Cargo's own build
# tools, which then do not load.
export IPHONEOS_DEPLOYMENT_TARGET=17.0
# Without it, `cc` builds the Mac's C and assembly (psm's, through stacker) for the SDK's version, which
# the link warns is newer than 14.0. Only `cc` reads this, and it puts it after its own `--target`,
# which it overrides: `-mmacosx-version-min` would not.
export CFLAGS_aarch64_apple_darwin=--target=arm64-apple-macosx14.0

# A platform built before is built again, so that asking for one never takes away another.
if before=$(recorded platforms); then read -ra before <<< "$before"; wanted+=(${before[@]+"${before[@]}"}); fi
built_from=$(sources)
rm -rf "$work/staging"
# In a folder of their own: Xcode puts the headers of every such library in an app into one folder, and
# two files named module.modulemap there end the build.
headers="$work/staging/headers/CMathMotif"
mkdir -p "$headers" "$(dirname "$output")"
cp "$root/src/capi/include/math_motif.h" "$headers/"
{
    printf 'module CMathMotif {\n    header "math_motif.h"\n    export *\n'
    if [[ $mathml_xml_backend == native ]]; then printf '    link "xml2"\n'; fi
    printf '}\n'
} > "$headers/module.modulemap"
echo '_mml_*' > "$work/staging/exported"

libraries=() platforms=()
for pair in aarch64-apple-darwin:macos aarch64-apple-ios-sim:ios-simulator aarch64-apple-ios:ios; do
    target=${pair%%:*} platform=${pair##*:}
    [[ " ${wanted[*]} " == *" $platform "* ]] || continue
    if ! grep -qx "$target" <<< "$installed"; then
        echo "Rust's target $target is not installed; run scripts/build-rust-core.sh --setup" >&2
        exit 1
    fi
    # CoreText finds the fonts, so the core's own search of the system's is left out.
    "$cargo" rustc --manifest-path "$root/src/Cargo.toml" --package math-motif-c --lib --crate-type staticlib \
        --release --locked --no-default-features ${mathml_cargo_backend_features[@]+"${mathml_cargo_backend_features[@]}"} --target "$target" --target-dir "$work/target"
    mkdir -p "$work/staging/$target"
    # One object with only the interface visible, so that an app may link another Rust library too.
    sdk=macosx; minimum=14.0
    if [[ $platform == ios ]]; then sdk=iphoneos; minimum=17.0; fi
    if [[ $platform == ios-simulator ]]; then sdk=iphonesimulator; minimum=17.0; fi
    xcrun --sdk "$sdk" ld -r -arch arm64 -platform_version "$platform" "$minimum" "$(xcrun --sdk "$sdk" --show-sdk-version)" \
        -exported_symbols_list "$work/staging/exported" -force_load "$work/target/$target/release/libmath_motif_c.a" \
        -o "$work/staging/$target/math_motif_c.o"
    xcrun libtool -static -o "$work/staging/$target/libmath_motif.a" "$work/staging/$target/math_motif_c.o"
    libraries+=(-library "$work/staging/$target/libmath_motif.a" -headers "$work/staging/headers")
    platforms+=("$platform")
done
xcodebuild -create-xcframework "${libraries[@]}" -output "$work/staging/CMathMotif.xcframework"
rm -rf "$output" "$record"
mv "$work/staging/CMathMotif.xcframework" "$output"
{ printf '%s=%s\n' sources "$built_from" platforms "${platforms[*]}"; options; } > "$record"
