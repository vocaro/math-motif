//! `mathvariant`: a style drawn with the Mathematical Alphanumeric Symbols (U+1D400–U+1D7FF), the
//! Letterlike Symbols that fill that block's holes, and the Arabic Mathematical Alphabetic Symbols
//! (U+1EE00–U+1EEFF). The mappings are MathML Core's, generated into `core.rs` by
//! `tools/rust/math_variants.py`.
//!
//! Few fonts have the Arabic symbols, so layout draws a letter as it is written where no font has
//! the one a variant maps it to.

mod core;

/// A `mathvariant` value.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Variant {
    /// `normal`: each character as it is written.
    Normal,
    /// `bold`.
    Bold,
    /// `italic`.
    Italic,
    /// `bold-italic`.
    BoldItalic,
    /// `script`.
    Script,
    /// `bold-script`.
    BoldScript,
    /// `fraktur`.
    Fraktur,
    /// `double-struck`.
    DoubleStruck,
    /// `bold-fraktur`.
    BoldFraktur,
    /// `sans-serif`.
    SansSerif,
    /// `bold-sans-serif`.
    BoldSansSerif,
    /// `sans-serif-italic`.
    SansSerifItalic,
    /// `sans-serif-bold-italic`.
    SansSerifBoldItalic,
    /// `monospace`.
    Monospace,
    /// `initial`, a form of the Arabic letters.
    Initial,
    /// `tailed`, a form of the Arabic letters.
    Tailed,
    /// `looped`, a form of the Arabic letters.
    Looped,
    /// `stretched`, a form of the Arabic letters.
    Stretched,
}

impl Variant {
    const NAMES: [(&'static str, Variant); 18] = [
        ("normal", Variant::Normal),
        ("bold", Variant::Bold),
        ("italic", Variant::Italic),
        ("bold-italic", Variant::BoldItalic),
        ("script", Variant::Script),
        ("bold-script", Variant::BoldScript),
        ("fraktur", Variant::Fraktur),
        ("double-struck", Variant::DoubleStruck),
        ("bold-fraktur", Variant::BoldFraktur),
        ("sans-serif", Variant::SansSerif),
        ("bold-sans-serif", Variant::BoldSansSerif),
        ("sans-serif-italic", Variant::SansSerifItalic),
        ("sans-serif-bold-italic", Variant::SansSerifBoldItalic),
        ("monospace", Variant::Monospace),
        ("initial", Variant::Initial),
        ("tailed", Variant::Tailed),
        ("looped", Variant::Looped),
        ("stretched", Variant::Stretched),
    ];

    /// The variant an attribute names, ignoring case and surrounding white space.
    pub fn from_attribute(value: &str) -> Option<Variant> {
        let value = value.trim().to_ascii_lowercase();
        Variant::NAMES.iter().find(|&&(name, _)| name == value).map(|&(_, variant)| variant)
    }

    /// The character in this style, or the character itself when the style has none for it.
    pub fn apply_char(self, character: char) -> char {
        let index = self as usize;
        if index == 0 {
            return character;
        }
        let mapping = core::MAPPINGS[index - 1];
        mapping.binary_search_by_key(&character, |&(original, _)| original).map_or(character, |found| mapping[found].1)
    }

    /// Whether this style is an italic one.
    pub(crate) fn is_italic(self) -> bool {
        !self.nearest().is_empty() || self == Variant::Italic
    }

    /// The styles to look in, in order, for a character that has no form in this italic one: its
    /// upright counterpart, then an italic one of the same weight.
    fn nearest(self) -> &'static [Variant] {
        match self {
            Variant::BoldItalic => &[Variant::Bold, Variant::Italic],
            Variant::SansSerifItalic => &[Variant::SansSerif, Variant::Italic],
            Variant::SansSerifBoldItalic => &[Variant::BoldSansSerif, Variant::BoldItalic],
            _ => &[],
        }
    }

    /// Whether an italic style is drawn by slanting this character of its text, which
    /// [`apply_drawable`](Variant::apply_drawable) has styled: a digit or a digamma, or a letter of the
    /// Latin, Greek or Cyrillic alphabet that has no italic form, such as é.
    pub(crate) fn is_slanted(character: char) -> bool {
        match character {
            '0'..='9' | '\u{1D7CA}'..='\u{1D7D7}' | '\u{1D7E2}'..='\u{1D7F5}' => true,
            '\u{AA}'..='\u{2AF}' | '\u{370}'..='\u{52F}' | '\u{1E00}'..='\u{1FFF}' => character.is_alphabetic(),
            _ => false,
        }
    }

    /// The text in this style.
    #[cfg(feature = "internals")]
    pub fn apply(self, text: &str) -> String {
        if self == Variant::Normal {
            return text.to_string();
        }
        text.chars().map(|character| self.apply_char(character)).collect()
    }

    /// The text in this style, but for each Arabic letter whose mathematical form `has` rejects,
    /// which stays as it is. A character without a form in an italic style takes the nearest one it
    /// has, so that a bold-italic digit is at least bold.
    pub(crate) fn apply_drawable(self, text: &str, has: impl Fn(char) -> bool) -> String {
        let styled = |character| {
            let mut styled = self.apply_char(character);
            if styled == character {
                styled = self.nearest().iter().map(|near| near.apply_char(character)).find(|&near| near != character).unwrap_or(character);
            }
            if matches!(styled, '\u{1EE00}'..='\u{1EEFF}') && !has(styled) { character } else { styled }
        };
        text.chars().map(styled).collect()
    }
}
