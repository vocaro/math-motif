//! What a language supplies to read formulas aloud: its names for symbols and places, and the
//! order its phrases put them in.

use std::borrow::Cow;

use unicode_segmentation::UnicodeSegmentation;

use super::numbers::digit;
use crate::layout::{CarryLocation, LongDivision, StackAlignment};

/// A word or a phrase, built in or a host's.
pub type Word = Cow<'static, str>;

pub(super) const fn word(text: &'static str) -> Word {
    Cow::Borrowed(text)
}

pub(super) const fn after(name: &'static str) -> Accent {
    Accent::After(word(name))
}

pub(super) const fn before(name: &'static str) -> Accent {
    Accent::Before(word(name))
}

/// `words!(Type { field: "text", … })` and `words!["text", …]`, each text as a [`Word`].
macro_rules! words {
    ($type:ident { $($field:ident: $text:literal),+ $(,)? }) => { $type { $($field: $crate::speech::vocabulary::word($text)),+ } };
    ($($text:literal),+ $(,)?) => { [$($crate::speech::vocabulary::word($text)),+] };
}
pub(super) use words;

/// The four corners of an `mmultiscripts` base, whichever is read first.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ScriptPosition {
    RightSubscript,
    RightSuperscript,
    LeftSubscript,
    LeftSuperscript,
}

/// One language's way of reading a formula aloud. The reader walks the tree and hands each
/// construct's spoken parts to these functions, so every language puts its own words in its own
/// order: "x squared" is "x au carré", "x vector" is "vecteur x". A function with a default uses only
/// the vocabulary's own words, so no language borrows another's in the middle of a reading.
///
/// Parts have been read already. An empty one is content that the bounds left out, and should leave
/// no label dangling. What a function returns must stay in proportion to its parts.
pub trait Vocabulary: Send + Sync {
    /// BCP 47 tag of the language.
    fn language(&self) -> &str;
    fn symbols(&self) -> &Symbols;
    fn accents(&self) -> &Accents;
    fn spatial(&self) -> &SpatialWords;
    /// The ordinal for a root of `index` ("4", "n"), `None` to read it by [`Vocabulary::root`].
    fn ordinal(&self, index: &str) -> Option<&str>;

    /// The parts that say something, a space apart.
    fn phrase(&self, parts: &[&str]) -> String {
        let mut result = String::new();
        for part in parts.iter().filter(|part| !part.is_empty()) {
            if !result.is_empty() {
                result.push(' ');
            }
            result.push_str(part);
        }
        result
    }
    fn accent(&self, accent: &Accent, base: &str) -> String {
        accent.reading(base)
    }
    fn column(&self, number: i64) -> String {
        let sign = if number < 0 { self.symbols().minus.as_ref() } else { "" };
        self.phrase(&[&self.spatial().column, sign, &number.unsigned_abs().to_string()]) + ":"
    }
    fn alignment(&self, alignment: StackAlignment) -> String {
        self.phrase(&[&self.spatial().alignment, &self.spatial().alignments[alignment as usize]])
    }
    fn ordinal_root(&self, radicand: &str, ordinal: &str) -> String;

    /// `simple` when both parts are single tokens, which speech need not bracket.
    fn fraction(&self, numerator: &str, denominator: &str, simple: bool) -> String;
    fn squared(&self, base: &str) -> String;
    fn cubed(&self, base: &str) -> String;
    /// `count` primes, at least one and at most four for each character read for them.
    fn primed(&self, base: &str, count: usize) -> String {
        let mut parts = vec![base];
        parts.resize(count + 1, self.symbols().prime.as_ref());
        self.phrase(&parts)
    }
    /// `simple` when the exponent is a single token, so the listener hears where it ends.
    fn power(&self, base: &str, exponent: &str, simple: bool) -> String;
    fn subscripted(&self, base: &str, script: &str) -> String;
    /// `closed` marks the end of a radicand that is more than a single token.
    fn square_root(&self, radicand: &str, closed: bool) -> String;
    fn cube_root(&self, radicand: &str) -> String;
    fn root(&self, radicand: &str, index: &str) -> String;
    fn under(&self, base: &str, script: &str) -> String;
    fn over(&self, base: &str, script: &str) -> String;
    fn limits(&self, base: &str, lower: &str, upper: &str) -> String;
    /// One script at a corner. One that is not `simple` says where it ends.
    fn script(&self, script: &str, position: ScriptPosition, simple: bool) -> String;
    fn table(&self, rows: usize) -> String;
    /// Introduces row `number`, from 1, of a table or a stack.
    fn row(&self, number: usize) -> String;

    /// Opens an `mstack` of `rows` digit rows. Its lines and carries are announced but not counted.
    fn stack(&self, rows: usize) -> String;
    fn end_stack(&self) -> &str;
    /// An `msline`.
    fn line(&self) -> &str;
    /// A group of carries or borrows above the next row, listed left to right.
    fn carries(&self, carries: &str) -> String {
        self.phrase(&[&self.spatial().carries_or_borrows, carries])
    }
    /// A column without a carry, or a row without digits.
    fn blank(&self) -> &str;
    /// A carry whose `crossout` strikes the annotated column's digit.
    fn crossed_out(&self, carry: &str) -> String;
    /// Opens an `mlongdiv` with `rows` digit rows of working under its dividend.
    fn long_division(&self, rows: usize) -> String;
    fn divisor(&self, divisor: &str) -> String;
    fn dividend(&self, dividend: &str) -> String;
    fn result(&self, result: &str) -> String;
    fn end_long_division(&self) -> &str;
}

/// A struct with a field for each name, and the texts that have it.
macro_rules! names {
    ($(#[$meta:meta])* $type:ident, $value:ty, $($field:ident: $($text:literal)|+,)+) => {
        $(#[$meta])*
        #[derive(Clone, Debug)]
        pub struct $type { $(pub $field: $value),+ }

        impl $type {
            /// The names of the fields, in order.
            pub const NAMES: &'static [&'static str] = &[$(stringify!($field)),+];

            /// Each field's value by its name, asked for in the order of [`Self::NAMES`].
            pub fn from_names(mut value: impl FnMut(&'static str) -> $value) -> Self {
                $type { $($field: value(stringify!($field))),+ }
            }

            /// What `text` is called, `None` for a text without a name here.
            pub fn get(&self, text: &str) -> Option<&$value> {
                Some(match text {
                    $($($text)|+ => &self.$field,)+
                    _ => return None,
                })
            }

            /// The fields' values, in the order of [`Self::NAMES`].
            pub fn all(&self) -> impl Iterator<Item = &$value> {
                [$(&self.$field),+].into_iter()
            }
        }
    };
}

// `≠`, `∉` and `·` also as their canonical equivalents.
names! {
    /// The names of operators, relations and fences in one language. Characters that read alike
    /// share one, so a language cannot name the minus sign and forget the hyphen.
    Symbols, Word,
    plus: "+", minus: "\u{2212}" | "-", plus_or_minus: "±", minus_or_plus: "∓",
    times: "×" | "·" | "\u{387}" | "⋅" | "∗" | "*", divided_by: "÷", slash: "/", equals: "=",
    not_equal: "≠" | "=\u{338}", less: "<", greater: ">", less_or_equal: "≤", greater_or_equal: "≥",
    approximately: "≈", equivalent: "≡", similar: "∼", proportional: "∝", right_arrow: "→", left_arrow: "←",
    implies: "⇒", if_and_only_if: "⇔", element: "∈", not_element: "∉" | "∈\u{338}", subset: "⊂",
    subset_or_equal: "⊆", union: "∪", intersection: "∩", sum: "∑", product: "∏", integral: "∫",
    contour_integral: "∮", partial: "∂", nabla: "∇", square_root: "√", prime: "′", double_prime: "″",
    factorial: "!", percent: "%", degrees: "°", infinity: "∞", open_paren: "(", close_paren: ")",
    open_bracket: "[", close_bracket: "]", open_brace: "{", close_brace: "}", vertical_bar: "|",
    double_vertical_bar: "‖", open_angle: "⟨", close_angle: "⟩", ellipsis: "…" | "⋯", for_all: "∀",
    exists: "∃", not: "¬", and: "∧", or: "∨",
}

names! {
    /// The recognized over- and under-accents in one language, by the script of an `mover`.
    Accents, Accent,
    hat: "^" | "ˆ" | "\u{302}", tilde: "~" | "˜" | "\u{303}", bar: "¯" | "‾" | "\u{305}",
    underbar: "_" | "\u{332}", dot: "˙" | "\u{307}", double_dot: "¨" | "\u{308}",
    vector: "→" | "\u{20D7}", check: "ˇ", breve: "˘", overbrace: "⏞", underbrace: "⏟",
}

impl Symbols {
    pub(super) fn is_complete(&self) -> bool {
        self.all().all(|name| !name.is_empty())
    }
}

impl Accents {
    pub(super) fn is_complete(&self) -> bool {
        self.all().all(|accent| !accent.reading("").is_empty())
    }
}

/// An accent's name and the side of its base it is said on: "x hat", but "vecteur x".
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Accent {
    After(Word),
    Before(Word),
}

impl Accent {
    pub fn reading(&self, base: &str) -> String {
        match self {
            Accent::After(name) | Accent::Before(name) if base.is_empty() => name.to_string(),
            Accent::After(name) => format!("{base} {name}"),
            Accent::Before(name) => format!("{name} {base}"),
        }
    }
}

/// The names of digits, punctuation and places, for elementary math.
#[derive(Clone, Debug)]
pub struct SpatialWords {
    /// Zero to nine.
    pub digits: [Word; 10],
    pub point: Word,
    pub comma: Word,
    pub space: Word,
    pub colon: Word,
    pub semicolon: Word,
    pub column: Word,
    pub alignment: Word,
    /// Follows an `msline` as wide as its stack.
    pub full_width: Word,
    /// Introduces a row of carries.
    pub carries_or_borrows: Word,
    /// In the order of [`StackAlignment`].
    pub alignments: [Word; 4],
    /// In the order of [`CarryLocation`].
    pub locations: [Word; 8],
    /// Upward diagonal, downward diagonal, vertical and horizontal.
    pub strikes: [Word; 4],
    /// In the order of [`LongDivision`].
    pub frames: [Word; 10],
}

impl SpatialWords {
    pub(super) fn is_complete(&self) -> bool {
        let single = [&self.point, &self.comma, &self.space, &self.colon, &self.semicolon, &self.column, &self.alignment, &self.full_width, &self.carries_or_borrows];
        single.into_iter().chain(&self.digits).chain(&self.alignments).chain(&self.locations).chain(&self.strikes).chain(&self.frames).all(|name| !name.is_empty())
    }

    pub fn location(&self, location: CarryLocation) -> &str {
        &self.locations[location as usize]
    }

    pub fn frame(&self, frame: LongDivision) -> &str {
        &self.frames[frame as usize]
    }

    /// The name of one grapheme cluster of a number: a digit of any script, or punctuation.
    /// Anything else is read as written.
    pub fn character<'a>(&'a self, character: &'a str) -> &'a str {
        match character {
            "." => &self.point,
            "," => &self.comma,
            " " => &self.space,
            ":" => &self.colon,
            ";" => &self.semicolon,
            _ => digit(character).map_or(character, |digit| &self.digits[digit]),
        }
    }

    /// `text` spelled character by character.
    pub(super) fn spelled<'a>(&'a self, text: &'a str) -> Vec<&'a str> {
        text.graphemes(true).map(|character| self.character(character)).collect()
    }
}
