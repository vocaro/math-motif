//! Bidirectional paragraph analysis shared by ordinary and wrapped text.

use std::ops::Range;

mod mirrored;

/// Whether Unicode has `character` mirrored in right-to-left text (Bidi_Mirrored, UAX #9).
pub(crate) fn is_mirrored(character: char) -> bool {
    let after = mirrored::RANGES.partition_point(|&(first, _)| first <= character);
    after > 0 && character <= mirrored::RANGES[after - 1].1
}

#[cfg(all(
    feature = "native-bidi",
    any(target_os = "android", target_os = "windows")
))]
mod icu;
#[cfg(all(
    feature = "native-bidi",
    any(target_os = "android", target_os = "windows")
))]
pub(crate) use icu::{Level, is_reset_at_line_end, paragraph, reorder_visual};

#[cfg(not(all(
    feature = "native-bidi",
    any(target_os = "android", target_os = "windows")
)))]
#[cfg(feature = "rust-bidi")]
mod rust {
    use super::Analysis;
    pub(crate) use unicode_bidi::Level;
    use unicode_bidi::ParagraphBidiInfo;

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
}

#[cfg(not(all(
    feature = "native-bidi",
    any(target_os = "android", target_os = "windows")
)))]
#[cfg(feature = "rust-bidi")]
pub(crate) use rust::{Level, is_reset_at_line_end, paragraph, reorder_visual};

#[cfg(not(any(
    feature = "rust-bidi",
    all(
        feature = "native-bidi",
        any(target_os = "android", target_os = "windows")
    )
)))]
compile_error!("select rust-bidi or native-bidi on Android or Windows");

pub(crate) struct Analysis {
    pub(crate) levels: Vec<Level>,
    pub(crate) runs: Vec<Range<usize>>,
    pub(crate) base: Level,
}

#[cfg(test)]
mod tests {
    use super::*;
    use unicode_bidi::{Level as RustLevel, ParagraphBidiInfo};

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

    #[test]
    fn compare_visual_order() {
        use std::collections::BTreeSet;
        let characters = [
            'a', 'א', 'ب', '1', '١', '(', ')', ' ', '\n', '\t', '\u{202e}', '\u{202c}', '\u{2067}',
            '\u{2069}', '\u{0301}', '🧮',
        ];
        let mut total = 0;
        let mut differences = 0;
        let mut examples = Vec::new();
        let mut visible_differences = 0;
        let mut visible_examples = Vec::new();
        for first in characters {
            for second in characters {
                for third in characters {
                    let text: String = [first, second, third].into_iter().collect();
                    for (base, rust_base) in [
                        (None, None),
                        (Some(Level::ltr()), Some(RustLevel::ltr())),
                        (Some(Level::rtl()), Some(RustLevel::rtl())),
                    ] {
                        let actual = paragraph(&text, base);
                        let expected = ParagraphBidiInfo::new(&text, rust_base);
                        let expected_levels = expected.reordered_levels(0..text.len());
                        let offsets = text
                            .char_indices()
                            .map(|(offset, _)| offset)
                            .collect::<Vec<_>>();
                        let actual_levels = offsets
                            .iter()
                            .map(|&offset| actual.levels[offset])
                            .collect::<Vec<_>>();
                        let expected_levels = offsets
                            .iter()
                            .map(|&offset| expected_levels[offset])
                            .collect::<Vec<_>>();
                        let order = reorder_visual(&actual_levels);
                        assert_eq!(
                            order.iter().copied().collect::<BTreeSet<_>>(),
                            (0..offsets.len()).collect()
                        );
                        let expected_order = ParagraphBidiInfo::reorder_visual(&expected_levels);
                        let visible = [first, second, third].map(|character| {
                            !matches!(character, '\u{202e}' | '\u{202c}' | '\u{2067}' | '\u{2069}')
                        });
                        let visible_order = order
                            .iter()
                            .copied()
                            .filter(|&index| visible[index])
                            .collect::<Vec<_>>();
                        let expected_visible_order = expected_order
                            .iter()
                            .copied()
                            .filter(|&index| visible[index])
                            .collect::<Vec<_>>();
                        if visible_order != expected_visible_order
                            || actual_levels
                                .iter()
                                .zip(&expected_levels)
                                .enumerate()
                                .any(|(index, (a, b))| visible[index] && a.is_rtl() != b.is_rtl())
                        {
                            visible_differences += 1;
                            if visible_examples.len() < 8 {
                                visible_examples.push(format!("{text:?} excluding formatting controls: native {visible_order:?}, Rust {expected_visible_order:?}"));
                            }
                        }
                        total += 1;
                        if actual.base.is_rtl() != expected.paragraph_level.is_rtl()
                            || order != expected_order
                            || actual_levels
                                .iter()
                                .zip(&expected_levels)
                                .any(|(a, b)| a.is_rtl() != b.is_rtl())
                        {
                            differences += 1;
                            if examples.len() < 8 {
                                examples.push(format!("{text:?}: native {actual_levels:?} {order:?}, Rust {expected_levels:?} {expected_order:?}"));
                            }
                        }
                    }
                }
            }
        }
        println!(
            "Bidi visual order: {}/{total} match the pinned Rust implementation",
            total - differences
        );
        println!(
            "Visible bidi order and parity: {}/{total} match excluding formatting controls",
            total - visible_differences
        );
        for example in visible_examples {
            println!("{example}");
        }
        for example in examples {
            println!("{example}");
        }
        if !cfg!(all(
            feature = "native-bidi",
            any(target_os = "android", target_os = "windows")
        )) {
            assert_eq!(differences, 0);
            assert_eq!(visible_differences, 0);
        }
    }
}
