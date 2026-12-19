# Sourced by the application-library builds. Keep the selected implementation independent
# of the standalone Rust crate's Cargo defaults.
case ${MATHML_MOTIF_ENCODINGS:-auto} in
    auto | native) mathml_encoding_backend=native ;;
    rust) mathml_encoding_backend=rust ;;
    *) echo "MATHML_MOTIF_ENCODINGS must be auto, native or rust" >&2; exit 2 ;;
esac

mathml_cargo_backend_features=()
if [[ $mathml_encoding_backend == rust ]]; then
    mathml_cargo_backend_features=(--features encodings)
fi
