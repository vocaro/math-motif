#!/usr/bin/env bash
# Build the native Windows library from the pinned toolchain. Extra arguments go to Cargo.
# MATHML_MOTIF_ENCODINGS=auto|native|rust selects the legacy XML encoding decoder.
# MATHML_MOTIF_GRAPHEMES=auto|native|rust selects the extended grapheme cluster implementation.
# MATHML_MOTIF_BIDI=auto|native|rust selects bidirectional analysis.
# MATHML_MOTIF_XML=auto|native|rust selects the XML parser.
# MATHML_MOTIF_INPUT_FORMATS=mathml|latex|both selects input parsers.
# MATHML_MOTIF_INK=auto|native|rust selects glyph ink measurement.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
source "$root/scripts/backend-options.sh" windows
features=(--features "$mathml_grapheme_backend-graphemes,$mathml_bidi_backend-bidi")
if [[ $mathml_xml_backend != none ]]; then features+=(--features "$mathml_xml_backend-xml"); fi
if [[ $mathml_input_formats != mathml ]]; then features+=(--features latex); fi
if [[ $mathml_ink_backend == native ]]; then features+=(--features native-ink); fi
if [[ $mathml_encoding_backend == rust ]]; then features+=(--features rust-encodings); fi
rustup run 1.95.0 cargo build --manifest-path "$root/src/Cargo.toml" --locked --release \
    --package mathml-motif-windows --no-default-features ${features[@]+"${features[@]}"} "$@"
