//! Extended grapheme clusters, in the UTF-8 byte offsets used by the core's strings.

use unicode_segmentation::UnicodeSegmentation;

pub(crate) fn graphemes(text: &str) -> impl Iterator<Item = &str> {
    text.graphemes(true)
}

#[cfg(test)]
mod tests {
    use super::graphemes;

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
}
