# Sourced by the application-library builds. Keep the selected implementation independent
# of the standalone Rust crate's Cargo defaults.
case ${MATHML_MOTIF_ENCODINGS:-auto} in
    auto | native) mathml_encoding_backend=native ;;
    rust) mathml_encoding_backend=rust ;;
    *) echo "MATHML_MOTIF_ENCODINGS must be auto, native or rust" >&2; exit 2 ;;
esac

case ${MATHML_MOTIF_GRAPHEMES:-auto} in
    auto | rust) mathml_grapheme_backend=rust ;;
    native) mathml_grapheme_backend=native ;;
    *) echo "MATHML_MOTIF_GRAPHEMES must be auto, native or rust" >&2; exit 2 ;;
esac

case ${MATHML_MOTIF_BIDI:-auto} in
    auto)
        if [[ ${1:-} == android ]]; then mathml_bidi_backend=native; else mathml_bidi_backend=rust; fi ;;
    rust) mathml_bidi_backend=rust ;;
    native) mathml_bidi_backend=native ;;
    *) echo "MATHML_MOTIF_BIDI must be auto, native or rust" >&2; exit 2 ;;
esac

case ${MATHML_MOTIF_XML:-auto} in
    auto)
        case ${1:-} in apple | windows) mathml_xml_backend=native ;; *) mathml_xml_backend=rust ;; esac ;;
    rust) mathml_xml_backend=rust ;;
    native) mathml_xml_backend=native ;;
    *) echo "MATHML_MOTIF_XML must be auto, native or rust" >&2; exit 2 ;;
esac

case ${MATHML_MOTIF_INK:-auto} in
    auto)
        case ${1:-} in apple | windows) mathml_ink_backend=native ;; *) mathml_ink_backend=rust ;; esac ;;
    rust) mathml_ink_backend=rust ;;
    native) mathml_ink_backend=native ;;
    *) echo "MATHML_MOTIF_INK must be auto, native or rust" >&2; exit 2 ;;
esac

mathml_cargo_backend_features=(--features "$mathml_grapheme_backend-graphemes,$mathml_bidi_backend-bidi,$mathml_xml_backend-xml")
if [[ $mathml_ink_backend == native ]]; then
    mathml_cargo_backend_features+=(--features native-ink)
fi
if [[ $mathml_encoding_backend == rust ]]; then
    mathml_cargo_backend_features+=(--features encodings)
fi
