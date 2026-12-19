//! Extended grapheme clusters, in the UTF-8 byte offsets used by the core's strings.

#[cfg(all(
    feature = "native-graphemes",
    any(target_vendor = "apple", target_os = "android", target_os = "windows")
))]
mod native;

#[cfg(all(
    feature = "native-graphemes",
    any(target_vendor = "apple", target_os = "android", target_os = "windows")
))]
pub(crate) use native::graphemes;

#[cfg(not(all(
    feature = "native-graphemes",
    any(target_vendor = "apple", target_os = "android", target_os = "windows")
)))]
#[cfg(feature = "rust-graphemes")]
pub(crate) fn graphemes(text: &str) -> impl Iterator<Item = &str> {
    use unicode_segmentation::UnicodeSegmentation;
    text.graphemes(true)
}

#[cfg(not(any(
    feature = "rust-graphemes",
    all(
        feature = "native-graphemes",
        any(target_vendor = "apple", target_os = "android", target_os = "windows")
    )
)))]
compile_error!("select rust-graphemes or native-graphemes on a supported platform");

#[cfg(test)]
mod tests {
    use super::graphemes;
    use unicode_segmentation::UnicodeSegmentation;

    #[test]
    fn common_clusters() {
        for (text, expected) in [
            ("", &[][..]),
            ("a\r\nb", &["a", "\r\n", "b"][..]),
            ("e\u{301}x", &["e\u{301}", "x"][..]),
            ("🇨🇦🇫🇷", &["🇨🇦", "🇫🇷"][..]),
            ("👩🏽‍🔬x", &["👩🏽‍🔬", "x"][..]),
            ("각", &["각"][..]),
            ("𝑥\u{20d7}1", &["𝑥\u{20d7}", "1"][..]),
            ("1\u{fe0f}\u{20e3}2", &["1\u{fe0f}\u{20e3}", "2"][..]),
        ] {
            assert_eq!(graphemes(text).collect::<Vec<_>>(), expected, "{text:?}");
        }
    }

    /// Compare the OS's Unicode version against the pinned Rust oracle, including the grapheme
    /// break classes used in its rules and longer sequences with joiners. Native Unicode data can
    /// differ, so report the differences for the backend decision rather than hiding them.
    #[test]
    fn compare_unicode_boundaries() {
        let letters = [
            'a',
            '\r',
            '\n',
            '\0',
            '\u{0301}',
            '\u{200c}',
            '\u{200d}',
            '🇦',
            '🇧',
            '\u{600}',
            '\u{903}',
            '\u{1100}',
            '\u{1160}',
            '\u{11a8}',
            '\u{915}',
            '\u{94d}',
            '\u{93c}',
            '👩',
            '🔬',
            '\u{1f3fd}',
            '\u{fe0f}',
        ];
        let mut total = 0;
        let mut differences = 0;
        let mut examples = Vec::new();
        for first in letters {
            for second in letters {
                for third in letters {
                    let text: String = [first, second, third].into_iter().collect();
                    let actual = std::panic::catch_unwind(|| graphemes(&text).collect::<Vec<_>>())
                        .unwrap_or_else(|_| panic!("grapheme iteration failed for {text:?}"));
                    assert!(actual.iter().all(|part| !part.is_empty()));
                    assert_eq!(actual.concat(), text);
                    let expected = text.graphemes(true).collect::<Vec<_>>();
                    total += 1;
                    if actual != expected {
                        differences += 1;
                        if examples.len() < 8 {
                            examples
                                .push(format!("{text:?}: native {actual:?}, Rust {expected:?}"));
                        }
                    }
                }
            }
        }
        println!(
            "Grapheme boundaries: {}/{total} match the pinned Rust implementation",
            total - differences
        );
        for example in examples {
            println!("{example}");
        }
        if !cfg!(all(
            feature = "native-graphemes",
            any(
                target_vendor = "apple",
                target_os = "android",
                target_os = "windows"
            )
        )) {
            assert_eq!(differences, 0);
        }
    }
}
