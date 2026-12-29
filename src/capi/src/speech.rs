//! Reading formulas aloud, in the built-in vocabularies or a host's. The words and the phrases are the
//! core's, `math_motif::speech::Word` and `Phrase`: the header has them as `MMLWord` and `MMLPhrase`,
//! with the same values at the same numbers, and the functions here hand each call on.

use std::ffi::c_void;
use std::sync::Arc;

use math_motif::speech::{Catalog, FlatVocabulary, Phrase, Spoken, Vocabulary, Word, read_with_blanks};

use crate::common::{Context, MMLString, MMLText, free, give, name, numbered, own, slice};
use crate::guard;
use crate::node::{MMLNode, node};

/// The words a vocabulary has one by one: an index into `MMLVocabulary.words`.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MMLWord {
    /// The symbols, as `speech::Symbols` has them.
    Plus,
    Minus,
    PlusOrMinus,
    MinusOrPlus,
    Times,
    DividedBy,
    Slash,
    Equals,
    NotEqual,
    Less,
    Greater,
    LessOrEqual,
    GreaterOrEqual,
    Approximately,
    Equivalent,
    Similar,
    Proportional,
    RightArrow,
    LeftArrow,
    Implies,
    IfAndOnlyIf,
    Element,
    NotElement,
    Subset,
    SubsetOrEqual,
    Union,
    Intersection,
    Sum,
    Product,
    Integral,
    ContourIntegral,
    Partial,
    Nabla,
    SquareRoot,
    Prime,
    DoublePrime,
    Factorial,
    Percent,
    Degrees,
    Infinity,
    OpenParen,
    CloseParen,
    OpenBracket,
    CloseBracket,
    OpenBrace,
    CloseBrace,
    VerticalBar,
    DoubleVerticalBar,
    OpenAngle,
    CloseAngle,
    Ellipsis,
    ForAll,
    Exists,
    Not,
    And,
    Or,
    /// Accents, over or under a base.
    AccentHat,
    AccentTilde,
    AccentBar,
    AccentUnderbar,
    AccentDot,
    AccentDoubleDot,
    AccentVector,
    AccentCheck,
    AccentBreve,
    AccentOverbrace,
    AccentUnderbrace,
    /// Zero to nine.
    Digit0,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
    Digit5,
    Digit6,
    Digit7,
    Digit8,
    Digit9,
    /// The characters of a number.
    Point,
    Comma,
    Space,
    Colon,
    Semicolon,
    /// Elementary math: introductions to a column and to the alignment, an `msline` as wide as its stack, and a row of carries.
    Column,
    Alignment,
    FullWidth,
    CarriesOrBorrows,
    /// The alignments of a stack.
    AlignmentLeft,
    AlignmentCenter,
    AlignmentRight,
    AlignmentDecimalPoint,
    /// Where a carry stands.
    LocationWest,
    LocationNorthWest,
    LocationNorth,
    LocationNorthEast,
    LocationEast,
    LocationSouthEast,
    LocationSouth,
    LocationSouthWest,
    /// How a carry strikes out its digit.
    StrikeUpwardDiagonal,
    StrikeDownwardDiagonal,
    StrikeVertical,
    StrikeHorizontal,
    /// The notations of a long division, by `longdivstyle`.
    FrameLeftTop,
    FrameStackedRightRight,
    FrameMediumStackedRightRight,
    FrameShortStackedRightRight,
    FrameRightTop,
    FrameLeftSlashRight,
    FrameLeftParenRight,
    FrameColonRightEqualsRight,
    FrameStackedLeftLeft,
    FrameStackedLeftLineTop,
    /// The end of a stack, an `msline`, a column or row with nothing in it, and the end of a long division.
    EndStack,
    Line,
    Blank,
    EndLongDivision,
    /// More symbols, as `speech::FurtherSymbols` has them. Each may be empty: the symbol is then read as it is written.
    Parallel,
    Perpendicular,
    Bottom,
    Top,
    Congruent,
    AsymptoticallyEqual,
    MuchLess,
    MuchGreater,
    MapsTo,
    LeftRightArrow,
    UpArrow,
    DownArrow,
    EmptySet,
    SetMinus,
    Superset,
    SupersetOrEqual,
    ProperSubset,
    CircledPlus,
    CircledTimes,
    Composed,
    BigUnion,
    BigIntersection,
    DirectSum,
    Coproduct,
    DoubleIntegral,
    TripleIntegral,
    HBar,
    ScriptL,
    RealPart,
    ImaginaryPart,
    Aleph,
    Angle,
    LeftFloor,
    RightFloor,
    LeftCeiling,
    RightCeiling,
    Proves,
    Models,
    Therefore,
    Because,
    Dagger,
    Precedes,
    Succeeds,
    VerticalEllipsis,
    DiagonalEllipsis,
    ExclamationMark,
    /// More accents, over a base. Each may be empty: the accent is then read as any other script over the base is.
    AccentAcute,
    AccentGrave,
    AccentRing,
    AccentLeftArrow,
    AccentLeftRightArrow,
    /// How many words there are.
    Count,
}

/// The phrases a vocabulary composes: the parts that each is given, already read, then what `number`
/// and `flag` are. They are zero and false for the others. A part is empty where the formula leaves
/// it out or the bounds do. `mml_builtin_compose` takes one as a number.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MMLPhrase {
    /// Any number of parts to join, such as a row's. Leave empty ones out.
    Join,
    /// The accent's word and its base. `flag`: the word goes before the base.
    Accent,
    /// `number`: the column, which may be negative.
    Column,
    /// The alignment's word. `number`: which it is, from 0 for `MML_WORD_ALIGNMENT_LEFT`.
    Alignment,
    /// The radicand and the index's ordinal.
    OrdinalRoot,
    /// The numerator and the denominator. `flag`: both are single tokens.
    Fraction,
    Squared,
    Cubed,
    /// The base. `number`: how many primes.
    Primed,
    /// The base and the exponent. `flag`: the exponent is a single token.
    Power,
    /// The base and the script.
    Subscripted,
    /// The radicand. `flag`: it is more than a single token, so say where it ends.
    SquareRoot,
    CubeRoot,
    /// The radicand and the index.
    Root,
    /// The base and the script.
    Under,
    Over,
    /// The base, the lower limit and the upper limit.
    Limits,
    /// The script. `number`: an `MMLScriptPosition`. `flag`: it is a single token.
    Script,
    /// `number`: how many rows.
    Table,
    /// `number`: which row of a table or stack, from 1.
    Row,
    /// `number`: how many rows of digits.
    Stack,
    /// The carries or borrows over a row, joined.
    Carries,
    /// The carry.
    CrossedOut,
    /// `number`: how many rows of working.
    LongDivision,
    Divisor,
    Dividend,
    Result,
    /// `number`: which line of several equations, from 1.
    EquationLine,
    /// The label of an equation, without the parentheses around it.
    Label,
    /// The upper and the lower part of a binomial coefficient. `flag`: both are single tokens, and nothing
    /// follows that could be heard as part of them.
    Binomial,
    /// The upper and the lower part of a stack without a line or parentheses. `flag`: as for a binomial.
    Above,
    /// What is struck out. `flag`: it is a single token, and nothing follows that could be heard as part of it.
    Struck,
    /// What has a box around it. `flag`: as for struck content.
    Boxed,
    /// The cases of a definition by cases, joined, each after its `MML_PHRASE_CASE_LINE`, without the brace before
    /// them. `number`: how many. `flag`: nothing follows them in the formula.
    Cases,
    /// `number`: which case, from 1.
    CaseLine,
    /// Two or more conditions under an operator, with a comma between each.
    Conditions,
    /// A base of more than one part that a brace, or what is over or under it, belongs to.
    Quantity,
    /// The base and the script over it, which is neither a limit nor an accent.
    WithAbove,
    /// The base and the script under it, likewise.
    WithBelow,
}

// The core's words, one for one: `tests/interface.rs` holds each name to the number that the core gives it.
const _: () = assert!(MMLWord::Count as usize == Word::ALL.len());

/// Gives `MMLPhrase` the way from a number, and both ways between it and the core's `Phrase`. A phrase that
/// one of the two has and the other lacks does not compile.
macro_rules! phrases {
    ($($phrase:ident),+) => {
        numbered!(MMLPhrase: $($phrase),+);

        impl From<Phrase> for MMLPhrase {
            fn from(phrase: Phrase) -> Self {
                match phrase {
                    $(Phrase::$phrase => MMLPhrase::$phrase),+
                }
            }
        }

        impl From<MMLPhrase> for Phrase {
            fn from(phrase: MMLPhrase) -> Self {
                match phrase {
                    $(MMLPhrase::$phrase => Phrase::$phrase),+
                }
            }
        }
    };
}

phrases!(
    Join, Accent, Column, Alignment, OrdinalRoot, Fraction, Squared, Cubed, Primed, Power, Subscripted, SquareRoot, CubeRoot, Root, Under, Over, Limits, Script, Table, Row, Stack, Carries,
    CrossedOut, LongDivision, Divisor, Dividend, Result, EquationLine, Label, Binomial, Above, Struck, Boxed, Cases,
    CaseLine, Conditions, Quantity, WithAbove, WithBelow
);

/// The corner of an `mmultiscripts` base that a script is at.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MMLScriptPosition {
    RightSubscript,
    RightSuperscript,
    LeftSubscript,
    LeftSuperscript,
}

/// An ordinal for the root of an index: "4" and "fourth".
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MMLOrdinal {
    pub index: MMLString,
    pub name: MMLString,
}

/// A host's vocabulary. doc/user-guide.md#custom-vocabularies says what one must supply. Its strings are copied.
#[repr(C)]
pub struct MMLVocabulary {
    /// A BCP 47 tag: a language, and perhaps a script, a region and variants.
    pub language: MMLString,
    /// `MML_WORD_COUNT` words by `MMLWord`. Those from `MML_WORD_PARALLEL` on may be empty.
    pub words: *const MMLString,
    /// Accents that are said before their base: bit 0 for `MML_WORD_ACCENT_HAT` and so on to bit 10 for
    /// `MML_WORD_ACCENT_UNDERBRACE`, then bit 11 for `MML_WORD_ACCENT_ACUTE` and so on.
    pub accents_before: u32,
    /// May be none: an index without an ordinal is read by `MML_PHRASE_ROOT`.
    pub ordinals: *const MMLOrdinal,
    pub ordinal_count: usize,
    pub context: *mut c_void,
    /// Appends a phrase to `result`, as long in proportion as its parts. May be called by any
    /// thread, by several at once. It may leave `result` empty for a phrase from `MML_PHRASE_EQUATION_LINE` on:
    /// a line of equations is then read as `MML_PHRASE_ROW`, a binomial as `MML_PHRASE_FRACTION` in
    /// parentheses, a stack as `MML_PHRASE_FRACTION`, cases as `MML_PHRASE_TABLE` after
    /// the brace, each as `MML_PHRASE_ROW`, a script as `MML_PHRASE_OVER` or `MML_PHRASE_UNDER`, and a label, content
    /// that is struck or boxed, conditions or a base alone.
    pub compose: Option<
        unsafe extern "C" fn(context: *mut c_void, phrase: MMLPhrase, parts: *const MMLString, part_count: usize, number: i64, flag: bool, result: *mut MMLText),
    >,
    /// Called with `context` once, on any thread, when nothing uses it any more. May be NULL.
    pub release: Option<unsafe extern "C" fn(context: *mut c_void)>,
}

/// How many words a vocabulary has: the library's `MML_WORD_COUNT`. `mml_builtin_words` writes this
/// many strings and `mml_catalog_new` reads this many of each vocabulary, so a host that states the
/// words again, and not from this header, compares its own number with this one before either call.
#[unsafe(no_mangle)]
pub extern "C" fn mml_word_count() -> usize {
    guard!(0, MMLWord::Count as usize)
}

/// How many phrases a vocabulary composes: one more than the library's last `MMLPhrase`. A host that
/// states the phrases again, and not from this header, compares its own number with this one before a
/// vocabulary of its own composes any.
#[unsafe(no_mangle)]
pub extern "C" fn mml_phrase_count() -> usize {
    guard!(0, MMLPhrase::ALL.len())
}

/// A host's `compose` with the context that it is called with.
struct Composer {
    compose: unsafe extern "C" fn(*mut c_void, MMLPhrase, *const MMLString, usize, i64, bool, *mut MMLText),
    context: Context,
}

impl Composer {
    fn say(&self, phrase: Phrase, parts: &[&str], number: i64, flag: bool) -> String {
        let parts: Vec<MMLString> = parts.iter().map(|part| MMLString::lend(part)).collect();
        let mut result = MMLText(String::new());
        unsafe { (self.compose)(self.context.pointer, phrase.into(), parts.as_ptr(), parts.len(), number, flag, &mut result) };
        result.0
    }
}

/// The bit of `accents_before` for `word`: bit 0 for the first of the core's accents, bit 1 for the next. A
/// word that is no accent has none.
fn accent_bit(word: Word) -> u32 {
    const { assert!(Word::ACCENTS.len() <= u32::BITS as usize) };
    Word::ACCENTS.iter().position(|&accent| accent == word).map_or(0, |place| 1 << place)
}

/// `host` as the core has a vocabulary in flat form. `None` without a way to compose its phrases, which
/// releases the context. One without words has every word empty, and the catalog leaves it out.
///
/// # Safety
/// `host` must be as `MMLVocabulary` describes, and `context` its own.
unsafe fn flat(host: &MMLVocabulary, context: Context) -> Option<FlatVocabulary> {
    let composer = Composer { compose: host.compose?, context };
    let text = |string: MMLString| unsafe { string.text() }.into_owned();
    let words = unsafe { slice(host.words, MMLWord::Count as usize) };
    let word = |word: Word| Spoken::Owned(words.get(word as usize).map_or_else(String::new, |&word| text(word)));
    let is_before = |accent: Word| host.accents_before & accent_bit(accent) != 0;
    let ordinals = unsafe { slice(host.ordinals, host.ordinal_count) }.iter().map(|ordinal| (text(ordinal.index), text(ordinal.name))).collect();
    Some(FlatVocabulary::new(text(host.language), word, is_before, ordinals, move |phrase, parts, number, flag| composer.say(phrase, parts, number, flag)))
}

/// The vocabularies a reading may choose from.
pub struct MMLCatalog(Catalog);

/// `count` vocabularies of a host's, ahead of the built-in ones. The first for a tag wins. One with a
/// malformed tag, a word missing that may not be, an ordinal without a name or no `compose` is left out, and released.
/// Free the catalog with `mml_catalog_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_catalog_new(vocabularies: *const MMLVocabulary, count: usize) -> *mut MMLCatalog {
    guard!(std::ptr::null_mut(), {
        let hosts = unsafe { slice(vocabularies, count) };
        // Every context first, so that whatever comes of the rest releases each of them once.
        let contexts: Vec<Context> = hosts.iter().map(|host| Context { pointer: host.context, release: host.release }).collect();
        let known = hosts.iter().zip(contexts).filter_map(|(host, context)| unsafe { flat(host, context) });
        let known: Vec<Arc<dyn Vocabulary>> = known.map(|words| Arc::new(words) as Arc<dyn Vocabulary>).collect();
        own(Some(MMLCatalog(Catalog::new(known))))
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_catalog_free(catalog: *mut MMLCatalog) {
    guard!((), unsafe { free(catalog) })
}

/// # Safety
/// `catalog` must be NULL, for the built-in vocabularies, or a catalog.
unsafe fn catalog<'a>(catalog: *const MMLCatalog) -> &'a Catalog {
    unsafe { catalog.as_ref() }.map_or_else(|| Catalog::standard(), |catalog| &catalog.0)
}

/// How many vocabularies a catalog has; NULL is the built-in ones.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_catalog_language_count(catalog: *const MMLCatalog) -> usize {
    guard!(0, unsafe { self::catalog(catalog) }.languages().count())
}

/// The tag of the vocabulary at `index`, empty past the last.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_catalog_language(catalog: *const MMLCatalog, index: usize) -> MMLString {
    guard!(MMLString::EMPTY, unsafe { self::catalog(catalog) }.languages().nth(index).map_or(MMLString::EMPTY, MMLString::lend))
}

/// A host's words for a blank, an `mpadded` with an `id`, a `width`, a `height` and a `depth` around an empty `mi`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MMLBlank {
    /// The `id` of the blank.
    pub id: MMLString,
    /// What is read for it. Empty for the vocabulary's own `MML_WORD_BLANK`.
    pub words: MMLString,
}

/// Reads a formula aloud in the vocabulary for `locale`, a BCP 47 tag or a POSIX or ICU identifier:
/// that of its exact language, script, region and variants, else of its language, else English.
/// `catalog` may be NULL for the built-in vocabularies. `*language`, unless `language` is NULL, is the
/// tag of the vocabulary that was used. Free both texts with `mml_text_free`. What is past a bound on
/// untrusted input is left out, and `*exceeded`, unless `exceeded` is NULL, is the name of the first
/// such bound, as `MML_STATUS_LIMIT_EXCEEDED` has it: empty for a reading of all of `node`, and static.
/// A tree that is itself without some of the host's says so by `mml_tree_exceeded` alone.
/// A blank is read as the vocabulary's `MML_WORD_BLANK`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_node_read(node: *const MMLNode, locale: MMLString, catalog: *const MMLCatalog, language: *mut *mut MMLText, exceeded: *mut MMLString) -> *mut MMLText {
    guard!(unsafe { none(language, exceeded) }, unsafe { reading(node, locale, catalog, &[], language, exceeded) })
}

/// Reads as `mml_node_read` does, with the host's words for the blanks of the formula. The strings are only read
/// during the call. The first entry for an `id` counts, and an entry for no blank of the formula does nothing.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_node_read_with_blanks(
    node: *const MMLNode,
    locale: MMLString,
    catalog: *const MMLCatalog,
    blanks: *const MMLBlank,
    blank_count: usize,
    language: *mut *mut MMLText,
    exceeded: *mut MMLString,
) -> *mut MMLText {
    guard!(unsafe { none(language, exceeded) }, unsafe { reading(node, locale, catalog, slice(blanks, blank_count), language, exceeded) })
}

/// # Safety
/// As `mml_node_read` describes, and the strings of `blanks` as `MMLString` does.
unsafe fn reading(node: *const MMLNode, locale: MMLString, catalog: *const MMLCatalog, blanks: &[MMLBlank], language: *mut *mut MMLText, exceeded: *mut MMLString) -> *mut MMLText {
    let Some(root) = (unsafe { self::node(node) }) else { return unsafe { none(language, exceeded) } };
    let text = |string: MMLString| unsafe { string.text() }.into_owned();
    // From the last, so that the first for an `id` is the one that stays.
    let blanks = blanks.iter().rev().map(|blank| (text(blank.id), text(blank.words))).collect();
    let reading = read_with_blanks(root, &unsafe { locale.text() }, unsafe { self::catalog(catalog) }, &blanks);
    unsafe { give(language, Some(MMLText(reading.language))) };
    if !exceeded.is_null() {
        unsafe { exceeded.write(name(reading.exceeded_limit)) };
    }
    own(Some(MMLText(reading.text)))
}

/// No reading, and no language and no bound in `*language` and `*exceeded` unless those are NULL.
///
/// # Safety
/// `language` and `exceeded` must each be NULL or writable.
unsafe fn none(language: *mut *mut MMLText, exceeded: *mut MMLString) -> *mut MMLText {
    unsafe { give(language, None) };
    if !exceeded.is_null() {
        unsafe { exceeded.write(MMLString::EMPTY) };
    }
    std::ptr::null_mut()
}

/// The vocabulary of an exact built-in language tag.
///
/// # Safety
/// `language` must be as `MMLString` describes.
unsafe fn built_in(language: MMLString) -> Option<&'static dyn Vocabulary> {
    Catalog::standard().exact(&unsafe { language.text() })
}

/// Supplies the words of an exact built-in language tag, with accent placement. The returned
/// strings are borrowed from the built-in vocabulary. `words` has room for MML_WORD_COUNT
/// strings. Returns false, and writes nothing, for an unknown tag.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_builtin_words(language: MMLString, words: *mut MMLString, accents_before: *mut u32) -> bool {
    guard!(false, {
        let Some(vocabulary) = (unsafe { built_in(language) }) else { return false };
        if words.is_null() || accents_before.is_null() {
            return false;
        }
        let mut before = 0;
        for (number, &word) in Word::ALL.iter().enumerate() {
            unsafe { words.add(number).write(MMLString::lend(vocabulary.word(word))) };
            // Only an accent is said before anything.
            if vocabulary.is_before(word) {
                before |= accent_bit(word);
            }
        }
        unsafe { accents_before.write(before) };
        true
    })
}

const NO_ORDINAL: MMLOrdinal = MMLOrdinal { index: MMLString::EMPTY, name: MMLString::EMPTY };

/// An ordinal of the exact built-in language tag, with an empty index past the last.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_builtin_ordinal(language: MMLString, index: usize) -> MMLOrdinal {
    guard!(NO_ORDINAL, {
        let ordinal = unsafe { built_in(language) }.and_then(|vocabulary| vocabulary.ordinals().into_iter().nth(index));
        ordinal.map_or(NO_ORDINAL, |(index, name)| MMLOrdinal { index: MMLString::lend(index), name: MMLString::lend(name) })
    })
}

/// Composes already-read parts with an exact built-in language's rules. `phrase` is an `MMLPhrase`.
/// Free the result with mml_text_free. Returns NULL for an unknown language or a `phrase` that is no
/// `MMLPhrase`, and empty text for parts or a `number` that the phrase does not take.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_builtin_compose(language: MMLString, phrase: u32, parts: *const MMLString, part_count: usize, number: i64, flag: bool) -> *mut MMLText {
    guard!(std::ptr::null_mut(), {
        let (Some(vocabulary), Some(phrase)) = (unsafe { built_in(language) }, MMLPhrase::numbered(phrase)) else { return std::ptr::null_mut() };
        let parts: Vec<_> = unsafe { slice(parts, part_count) }.iter().map(|part| unsafe { part.text() }).collect();
        let parts: Vec<&str> = parts.iter().map(|part| part.as_ref()).collect();
        own(Some(MMLText(vocabulary.compose(phrase.into(), &parts, number, flag))))
    })
}
