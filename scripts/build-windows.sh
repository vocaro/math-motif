#!/usr/bin/env bash
# Build the native Windows library from the pinned toolchain. Extra arguments go to Cargo.
# MATH_MOTIF_ENCODINGS=auto|native|rust selects the legacy XML encoding decoder.
# MATH_MOTIF_INPUT_FORMATS=mathml|latex|both selects input parsers.
# MATH_MOTIF_INK=auto|native|rust selects glyph ink measurement.
# auto is native for a Windows target and rust for any other, such as a Mac that runs the portable tests.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
# What Cargo builds for: the target given to it, or this system.
target=${CARGO_BUILD_TARGET:-}
previous=
for argument in "$@"; do
    case $argument in --target=*) target=${argument#--target=} ;; esac
    if [[ $previous == --target ]]; then target=$argument; fi
    previous=$argument
done
case ${target:-$(uname -s)} in
    *windows* | MINGW* | MSYS* | CYGWIN*) platform=windows ;;
    *) platform=portable ;;
esac
if [[ $platform != windows && ${MATH_MOTIF_ENCODINGS:-auto} == auto ]]; then MATH_MOTIF_ENCODINGS=rust; fi
source "$root/scripts/backend-options.sh" "$platform"
# DirectWrite measures the native ink. Without it and without Rust's, the core refuses every font.
if [[ $platform != windows && $mathml_ink_backend == native ]]; then
    echo "MATH_MOTIF_INK=native needs a Windows target: a library for another system could open no font." \
        "Set MATH_MOTIF_INK=rust, or leave it unset." >&2
    exit 2
fi
features=()
if [[ $mathml_input_formats != latex ]]; then features+=(--features mathml); fi
if [[ $mathml_input_formats != mathml ]]; then features+=(--features latex); fi
if [[ $mathml_ink_backend == rust ]]; then features+=(--features outline-ink); fi
if [[ $mathml_encoding_backend == rust ]]; then features+=(--features rust-encodings); fi
rustup run 1.95.0 cargo build --manifest-path "$root/src/Cargo.toml" --locked --release \
    --package math-motif-windows --no-default-features ${features[@]+"${features[@]}"} "$@"
