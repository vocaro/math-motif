//! Bytes loaded as a font: its names, its metrics, its MATH table, and a formula laid out in it.
#![no_main]

use std::sync::{Arc, LazyLock};

use libfuzzer_sys::fuzz_target;
use math_motif::font::{Face, FontStack, Tag};
use math_motif::internals::font::MathKernCorner;
use math_motif::mathml::{Node, parse};
use math_motif_fuzz::{lay_out, within_budget};

/// The most glyphs looked up in the MATH table.
const GLYPHS: u32 = 64;
/// Scripts, a radical, a fraction, an accent, and a fence and an operator that stretch.
static FORMULA: LazyLock<Node> = LazyLock::new(|| {
    let markup = "<math display='block'><mrow><mo>(</mo><mfrac><msqrt><msup><mi>x</mi><mn>2</mn></msup></msqrt>\
        <mfrac><mi>A</mi><mover accent='true'><mi>y</mi><mo>^</mo></mover></mfrac></mfrac><mo>)</mo></mrow>\
        <munderover><mo>&#x2211;</mo><mi>i</mi><mi>n</mi></munderover><mtext>ab \u{0627}\u{0628}</mtext></math>";
    parse(markup.as_bytes()).unwrap()
});

fuzz_target!(init: { LazyLock::force(&FORMULA); }, |data: &[u8]| {
    let data: Arc<[u8]> = data.into();
    within_budget(|| {
        Face::index_named(&data, "Ahem");
        let Ok(face) = Face::new(data, 0, &[(Tag::new(b"wght"), 700.0)]) else { return };
        face.postscript_name();
        face.is_named("Ahem");
        face.vertical_metrics();
        face.x_height();
        if let Some(table) = face.math_table(Some(2.0)) {
            table.constants_at(20.0);
            for glyph in 0..=face.glyph_count().min(GLYPHS) {
                let glyph = glyph as u16;
                table.italics_correction(glyph, Some(20.0));
                table.top_accent_attachment(glyph, Some(20.0));
                table.is_extended_shape(glyph);
                table.construction(glyph, true, Some(20.0));
                table.construction(glyph, false, Some(20.0));
                for corner in MathKernCorner::ALL {
                    table.kern(glyph, corner, 100.0, Some(20.0));
                }
            }
        }
        lay_out(&FORMULA, &FontStack::new(Arc::new(face)));
    });
});
