//! Bytes read as LaTeX.
#![no_main]

use libfuzzer_sys::fuzz_target;
use math_motif::latex::parse_with_source;
use math_motif_fuzz::{prepare, use_formula, within_budget};

fuzz_target!(init: prepare(), |data: &[u8]| {
    within_budget(|| {
        if let Ok((root, map)) = parse_with_source(data) {
            use_formula(&root, &map, std::str::from_utf8(data).ok());
        }
    });
});
