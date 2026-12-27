//! Bidirectional paragraph analysis shared by ordinary and wrapped text.

use std::ops::Range;

pub(crate) use unicode_bidi::Level;
use unicode_bidi::ParagraphBidiInfo;

mod mirrored;

/// Whether Unicode has `character` mirrored in right-to-left text (Bidi_Mirrored, UAX #9).
pub(crate) fn is_mirrored(character: char) -> bool {
    let after = mirrored::RANGES.partition_point(|&(first, _)| first <= character);
    after > 0 && character <= mirrored::RANGES[after - 1].1
}

pub(crate) struct Analysis {
    pub(crate) levels: Vec<Level>,
    pub(crate) runs: Vec<Range<usize>>,
    pub(crate) base: Level,
}

pub(crate) fn paragraph(text: &str, base: Option<Level>) -> Analysis {
    let bidi = ParagraphBidiInfo::new(text, base);
    let (levels, runs) = bidi.visual_runs(0..text.len());
    Analysis {
        levels,
        runs,
        base: bidi.paragraph_level,
    }
}

pub(crate) fn reorder_visual(levels: &[Level]) -> Vec<usize> {
    ParagraphBidiInfo::reorder_visual(levels)
}

// UAX #9, L1: white space, separators and directional controls reset at line ends.
pub(crate) fn is_reset_at_line_end(character: char) -> bool {
    use unicode_bidi::BidiClass::*;
    matches!(
        unicode_bidi::bidi_class(character),
        B | S | WS | FSI | LRI | RLI | PDI | RLE | LRE | RLO | LRO | PDF | BN
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_paragraphs() {
        for (text, expected) in [
            ("abc", false),
            ("123", false),
            ("אבג", true),
            ("العربية", true),
            ("abc אבג", false),
        ] {
            let analysis = paragraph(text, None);
            assert_eq!(analysis.base.is_rtl(), expected, "{text:?}");
            assert_eq!(analysis.levels.len(), text.len());
            for (offset, character) in text.char_indices() {
                assert!(
                    analysis.levels[offset..offset + character.len_utf8()]
                        .iter()
                        .all(|level| *level == analysis.levels[offset])
                );
            }
        }
    }
}
