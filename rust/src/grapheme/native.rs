//! Platform grapheme boundaries. The ASCII fast path avoids creating an OS string or a break
//! iterator for ordinary mathematical digits, operators, and locale subtags.

#[cfg(target_vendor = "apple")]
mod apple;
#[cfg(any(target_os = "android", target_os = "windows"))]
mod icu;

#[cfg(target_vendor = "apple")]
use apple::Breaks;
#[cfg(any(target_os = "android", target_os = "windows"))]
use icu::Breaks;

pub(crate) fn graphemes(text: &str) -> impl Iterator<Item = &str> {
    let mut native = (!text.is_ascii()).then(|| Breaks::new(text));
    let mut offset = 0;
    std::iter::from_fn(move || {
        if offset == text.len() {
            return None;
        }
        let start = offset;
        offset = match &mut native {
            Some(breaks) => breaks.next(text, start),
            None if text.as_bytes()[start..].starts_with(b"\r\n") => start + 2,
            None => start + 1,
        };
        assert!(
            offset > start && text.is_char_boundary(offset),
            "the platform returned an invalid grapheme boundary"
        );
        Some(&text[start..offset])
    })
}
