//! Bytes read as a font, whose outlines are measured and copied: at the font's defaults, and at a weight
//! where it has such an axis.
#![no_main]

use std::sync::Arc;

use libfuzzer_sys::fuzz_target;
use math_motif::font::{Face, Tag};
use math_motif_fuzz::within_budget;

/// The most glyphs drawn from one font, so that the time goes into other fonts.
const GLYPHS: u32 = 64;

fuzz_target!(|data: &[u8]| {
    let data: Arc<[u8]> = data.into();
    within_budget(|| {
        for variations in [&[][..], &[(Tag::new(b"wght"), 700.0)]] {
            let Ok(face) = Face::new(data.clone(), 0, variations) else { return };
            // One past the last glyph too.
            for glyph in 0..=face.glyph_count().min(GLYPHS) {
                let glyph = glyph as u16;
                if let Some(ink) = face.ink(glyph) {
                    assert!([ink.x, ink.y, ink.width, ink.height].iter().all(|extent| extent.is_finite()), "{ink:?}");
                }
                face.outline(glyph);
                face.advance(glyph);
            }
        }
    });
});
