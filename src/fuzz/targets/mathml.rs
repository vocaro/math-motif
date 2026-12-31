//! Bytes read as a MathML document, in whatever encoding it names.
#![no_main]

use libfuzzer_sys::fuzz_target;
use math_motif::mathml::parse_with_source;
use math_motif_fuzz::{prepare, use_formula, within_budget};

/// The document where the parser takes it as it is: UTF-8, with no declaration that may name another encoding,
/// no byte order mark, which places do not count, and no zero, which UTF-16 has.
fn plain(data: &[u8]) -> Option<&str> {
    std::str::from_utf8(data).ok().filter(|text| !text.starts_with("<?xml") && !text.starts_with('\u{FEFF}') && !text.contains('\0'))
}

fuzz_target!(init: prepare(), |data: &[u8]| {
    within_budget(|| {
        if let Ok((root, map)) = parse_with_source(data, &mut |_, _| None) {
            use_formula(&root, &map, plain(data));
        }
    });
});
