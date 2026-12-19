#!/usr/bin/env bash
# Build the native Windows library from the pinned toolchain. Extra arguments go to Cargo.
# MATHML_MOTIF_ENCODINGS=auto|native|rust selects the legacy XML encoding decoder.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
source "$root/scripts/backend-options.sh"
features=()
if [[ $mathml_encoding_backend == rust ]]; then
    features=(--features rust-encodings)
fi
rustup run 1.95.0 cargo build --manifest-path "$root/rust/Cargo.toml" --locked --release \
    --package mathml-motif-windows ${features[@]+"${features[@]}"} "$@"
