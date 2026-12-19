#!/usr/bin/env bash
# Build the native Windows library from the pinned toolchain. Extra arguments go to Cargo.
# MATHML_MOTIF_ENCODINGS=auto|native|rust selects the legacy XML encoding decoder.
# MATHML_MOTIF_GRAPHEMES=auto|native|rust selects the extended grapheme cluster implementation.
# MATHML_MOTIF_BIDI=auto|native|rust selects bidirectional analysis.
# MATHML_MOTIF_XML=auto|native|rust selects the XML parser.
# MATHML_MOTIF_INK=auto|native|rust selects glyph ink measurement.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
source "$root/scripts/backend-options.sh" windows
features=(--features "$mathml_grapheme_backend-graphemes,$mathml_bidi_backend-bidi,$mathml_xml_backend-xml")
if [[ $mathml_ink_backend == native ]]; then
    features+=(--features native-ink)
fi
if [[ $mathml_encoding_backend == rust ]]; then
    features+=(--features rust-encodings)
fi
rustup run 1.95.0 cargo build --manifest-path "$root/rust/Cargo.toml" --locked --release \
    --package mathml-motif-windows --no-default-features ${features[@]+"${features[@]}"} "$@"
