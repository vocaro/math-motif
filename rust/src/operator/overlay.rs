//! What the dictionary keeps beyond MathML Core, kept by hand. See the module documentation.

use super::{BreakClass, Flags, Form};

/// Infix operators whose break class is not the one their spacing implies: the Swift engine's.
/// A division or an intersection breaks as a product, though Core spaces it as a sum; `∶`
/// breaks as a relation; and the invisible operators keep their own rules.
pub(super) const BREAK_CLASSES: [(&str, BreakClass); 16] = [
    ("\u{2236}", BreakClass::Relation),
    ("\u{F7}", BreakClass::Multiplicative),
    ("\u{2298}", BreakClass::Multiplicative),
    ("\u{2229}", BreakClass::Multiplicative),
    ("\u{2293}", BreakClass::Multiplicative),
    ("\u{2227}", BreakClass::Multiplicative),
    ("\u{22B2}", BreakClass::Multiplicative),
    ("\u{22B3}", BreakClass::Multiplicative),
    ("\u{22B4}", BreakClass::Multiplicative),
    ("\u{22B5}", BreakClass::Multiplicative),
    ("\u{22CF}", BreakClass::Multiplicative),
    ("\u{22D2}", BreakClass::Multiplicative),
    // Invisible times is a product; function application and invisible plus never part.
    ("\u{2062}", BreakClass::Multiplicative),
    ("\u{2061}", BreakClass::Glue),
    ("\u{2064}", BreakClass::Glue),
    (".", BreakClass::None),
];

/// Postfix operators that are accents under or over a base.
pub(super) const ACCENTS: &str = "\u{203E}\u{AF}_^\u{2C6}~\u{2DC}\u{2C7}\u{2D8}\u{23DE}\u{23DF}\u{23DC}\u{23DD}\u{23B4}\u{23B5}\
                                  \u{23E0}\u{23E1}\u{302}\u{311}\u{2D9}\u{A8}\u{B4}`\u{2DA}\u{B8}\u{2DD}\u{20DB}\u{20DC}";

/// Combining accents that stretch along the inline axis, which Core does not list.
pub(super) const INLINE_AXIS: [char; 7] = ['\u{303}', '\u{305}', '\u{30C}', '\u{332}', '\u{20D6}', '\u{20D7}', '\u{20E1}'];

const FENCE: Flags = Flags(Flags::STRETCHY.bits() | Flags::SYMMETRIC.bits() | Flags::FENCE.bits());
const STRETCHY_ACCENT: Flags = Flags(Flags::STRETCHY.bits() | Flags::ACCENT.bits());
const LARGE: Flags = Flags(Flags::SYMMETRIC.bits() | Flags::LARGEOP.bits() | Flags::MOVABLELIMITS.bits());

/// Entries that replace Core's, because formulas look better with them:
/// `:` is a relation, as in "a : b" and "{x : x > 0}", where Core has
/// punctuation; `\` is a set difference, where Core has no space; and a `|` between operands
/// stretches beside a fraction, with Core's thick spaces. Rows pair the bars of absolute values.
pub(super) const REPLACEMENTS: [(&str, Form, u8, u8, Flags, BreakClass); 3] = [
    (":", Form::Infix, 5, 5, Flags::NONE, BreakClass::Relation),
    ("\\", Form::Infix, 4, 4, Flags::NONE, BreakClass::Additive),
    ("|", Form::Infix, 5, 5, FENCE, BreakClass::None),
];

/// Entries Core does not have, with the Swift engine's values: (text, form, lspace, rspace,
/// flags, break class).
pub(super) const ADDITIONS: [(&str, Form, u8, u8, Flags, BreakClass); 56] = [
    // Relations: up tack (perpendicular), therefore, because.
    ("\u{22A5}", Form::Infix, 5, 5, Flags::NONE, BreakClass::Relation),
    ("\u{2234}", Form::Infix, 5, 5, Flags::NONE, BreakClass::Relation),
    ("\u{2235}", Form::Infix, 5, 5, Flags::NONE, BreakClass::Relation),
    // Binary operators: diamond, triangles, daggers.
    ("\u{25C7}", Form::Infix, 4, 4, Flags::NONE, BreakClass::Multiplicative),
    ("\u{25B3}", Form::Infix, 4, 4, Flags::NONE, BreakClass::Multiplicative),
    ("\u{25BD}", Form::Infix, 4, 4, Flags::NONE, BreakClass::Multiplicative),
    ("\u{25C1}", Form::Infix, 4, 4, Flags::NONE, BreakClass::Multiplicative),
    ("\u{25B7}", Form::Infix, 4, 4, Flags::NONE, BreakClass::Multiplicative),
    ("\u{2020}", Form::Infix, 4, 4, Flags::NONE, BreakClass::Multiplicative),
    ("\u{2021}", Form::Infix, 4, 4, Flags::NONE, BreakClass::Multiplicative),
    // Increment as a prefix, like nabla; and dots, unspaced.
    ("\u{2206}", Form::Prefix, 0, 0, Flags::NONE, BreakClass::None),
    ("\u{2026}", Form::Infix, 0, 0, Flags::NONE, BreakClass::None),
    ("\u{22EF}", Form::Infix, 0, 0, Flags::NONE, BreakClass::None),
    ("\u{22EE}", Form::Infix, 0, 0, Flags::NONE, BreakClass::None),
    ("\u{22F0}", Form::Infix, 0, 0, Flags::NONE, BreakClass::None),
    ("\u{22F1}", Form::Infix, 0, 0, Flags::NONE, BreakClass::None),
    // CJK angle brackets and quill brackets; broken bar, double bar and fences in every form.
    ("\u{3008}", Form::Prefix, 0, 0, FENCE, BreakClass::None),
    ("\u{2045}", Form::Prefix, 0, 0, FENCE, BreakClass::None),
    ("\u{3009}", Form::Postfix, 0, 0, FENCE, BreakClass::None),
    ("\u{2046}", Form::Postfix, 0, 0, FENCE, BreakClass::None),
    ("\u{A6}", Form::Prefix, 0, 0, FENCE, BreakClass::None),
    ("\u{A6}", Form::Infix, 0, 0, FENCE, BreakClass::None),
    ("\u{A6}", Form::Postfix, 0, 0, FENCE, BreakClass::None),
    ("\u{2016}", Form::Infix, 0, 0, FENCE, BreakClass::None),
    ("\u{2980}", Form::Infix, 0, 0, FENCE, BreakClass::None),
    ("\u{2999}", Form::Infix, 0, 0, FENCE, BreakClass::None),
    // Double-struck summation.
    ("\u{2140}", Form::Prefix, 3, 3, LARGE, BreakClass::None),
    // Function names whose limits move into scripts when inline.
    ("lim", Form::Prefix, 0, 3, Flags::MOVABLELIMITS, BreakClass::None),
    ("max", Form::Prefix, 0, 3, Flags::MOVABLELIMITS, BreakClass::None),
    ("min", Form::Prefix, 0, 3, Flags::MOVABLELIMITS, BreakClass::None),
    ("sup", Form::Prefix, 0, 3, Flags::MOVABLELIMITS, BreakClass::None),
    ("inf", Form::Prefix, 0, 3, Flags::MOVABLELIMITS, BreakClass::None),
    ("liminf", Form::Prefix, 0, 3, Flags::MOVABLELIMITS, BreakClass::None),
    ("limsup", Form::Prefix, 0, 3, Flags::MOVABLELIMITS, BreakClass::None),
    ("lim inf", Form::Prefix, 0, 3, Flags::MOVABLELIMITS, BreakClass::None),
    ("lim sup", Form::Prefix, 0, 3, Flags::MOVABLELIMITS, BreakClass::None),
    ("det", Form::Prefix, 0, 3, Flags::MOVABLELIMITS, BreakClass::None),
    ("gcd", Form::Prefix, 0, 3, Flags::MOVABLELIMITS, BreakClass::None),
    ("Pr", Form::Prefix, 0, 3, Flags::MOVABLELIMITS, BreakClass::None),
    ("inj lim", Form::Prefix, 0, 3, Flags::MOVABLELIMITS, BreakClass::None),
    ("proj lim", Form::Prefix, 0, 3, Flags::MOVABLELIMITS, BreakClass::None),
    // Combining accents: tilde, caron, overline, low line and arrows stretch; the rest do not.
    ("\u{303}", Form::Postfix, 0, 0, STRETCHY_ACCENT, BreakClass::None),
    ("\u{30C}", Form::Postfix, 0, 0, STRETCHY_ACCENT, BreakClass::None),
    ("\u{305}", Form::Postfix, 0, 0, STRETCHY_ACCENT, BreakClass::None),
    ("\u{332}", Form::Postfix, 0, 0, STRETCHY_ACCENT, BreakClass::None),
    ("\u{20D6}", Form::Postfix, 0, 0, STRETCHY_ACCENT, BreakClass::None),
    ("\u{20D7}", Form::Postfix, 0, 0, STRETCHY_ACCENT, BreakClass::None),
    ("\u{20E1}", Form::Postfix, 0, 0, STRETCHY_ACCENT, BreakClass::None),
    ("\u{300}", Form::Postfix, 0, 0, Flags::ACCENT, BreakClass::None),
    ("\u{301}", Form::Postfix, 0, 0, Flags::ACCENT, BreakClass::None),
    ("\u{304}", Form::Postfix, 0, 0, Flags::ACCENT, BreakClass::None),
    ("\u{306}", Form::Postfix, 0, 0, Flags::ACCENT, BreakClass::None),
    ("\u{307}", Form::Postfix, 0, 0, Flags::ACCENT, BreakClass::None),
    ("\u{308}", Form::Postfix, 0, 0, Flags::ACCENT, BreakClass::None),
    ("\u{30A}", Form::Postfix, 0, 0, Flags::ACCENT, BreakClass::None),
    ("\u{30B}", Form::Postfix, 0, 0, Flags::ACCENT, BreakClass::None),
];
