//! Reading formulas aloud, in the built-in vocabularies or a host's.

use std::ffi::c_void;
use std::sync::Arc;

use math_motif::layout::StackAlignment;
use math_motif::speech::{Accent, Accents, Catalog, ScriptPosition, SpatialWords, Symbols, Vocabulary, Word, read};

use crate::common::{Context, MMLString, MMLText, free, give, numbered, own, slice};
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
}

numbered!(
    MMLPhrase: Join, Accent, Column, Alignment, OrdinalRoot, Fraction, Squared, Cubed, Primed, Power, Subscripted, SquareRoot, CubeRoot, Root, Under, Over, Limits, Script, Table, Row, Stack,
    Carries, CrossedOut, LongDivision, Divisor, Dividend, Result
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
    /// `MML_WORD_COUNT` words by `MMLWord`.
    pub words: *const MMLString,
    /// Accents that are said before their base: bit 0 for `MML_WORD_ACCENT_HAT`, bit 1 for the next.
    pub accents_before: u32,
    /// May be none: an index without an ordinal is read by `MML_PHRASE_ROOT`.
    pub ordinals: *const MMLOrdinal,
    pub ordinal_count: usize,
    pub context: *mut c_void,
    /// Appends a phrase to `result`, as long in proportion as its parts. May be called by any
    /// thread, by several at once.
    pub compose: Option<
        unsafe extern "C" fn(context: *mut c_void, phrase: MMLPhrase, parts: *const MMLString, part_count: usize, number: i64, flag: bool, result: *mut MMLText),
    >,
    /// Called with `context` once, on any thread, when nothing uses it any more. May be NULL.
    pub release: Option<unsafe extern "C" fn(context: *mut c_void)>,
}

type Compose = unsafe extern "C" fn(*mut c_void, MMLPhrase, *const MMLString, usize, i64, bool, *mut MMLText);

struct HostVocabulary {
    language: String,
    symbols: Symbols,
    accents: Accents,
    spatial: SpatialWords,
    ordinals: Vec<(String, String)>,
    /// From `MMLWord::EndStack`.
    last: [Word; 4],
    compose: Compose,
    context: Context,
}

impl HostVocabulary {
    /// `None` without words or a way to compose them, which releases the context.
    ///
    /// # Safety
    /// `host` must be as `MMLVocabulary` describes, and `context` its own.
    unsafe fn new(host: &MMLVocabulary, context: Context) -> Option<Self> {
        let compose = host.compose?;
        let mut words = unsafe { slice(host.words, if host.words.is_null() { 0 } else { MMLWord::Count as usize }) }.iter().map(|word| Word::Owned(unsafe { word.text() }.into_owned()));
        if words.len() == 0 {
            return None;
        }
        // In the order of `MMLWord`.
        let mut next = || words.next().unwrap_or_default();
        let symbols = Symbols::from_names(|_| next());
        let mut accent = 0;
        let accents = Accents::from_names(|_| {
            let is_before = host.accents_before >> accent & 1 == 1;
            accent += 1;
            if is_before { Accent::Before(next()) } else { Accent::After(next()) }
        });
        let spatial = SpatialWords {
            digits: std::array::from_fn(|_| next()),
            point: next(),
            comma: next(),
            space: next(),
            colon: next(),
            semicolon: next(),
            column: next(),
            alignment: next(),
            full_width: next(),
            carries_or_borrows: next(),
            alignments: std::array::from_fn(|_| next()),
            locations: std::array::from_fn(|_| next()),
            strikes: std::array::from_fn(|_| next()),
            frames: std::array::from_fn(|_| next()),
        };
        let last = std::array::from_fn(|_| next());
        let text = |string: MMLString| unsafe { string.text() }.into_owned();
        let ordinals = unsafe { slice(host.ordinals, host.ordinal_count) }.iter().map(|ordinal| (text(ordinal.index), text(ordinal.name))).collect();
        Some(HostVocabulary { language: text(host.language), symbols, accents, spatial, ordinals, last, compose, context })
    }

    fn say(&self, phrase: MMLPhrase, parts: &[&str], number: i64, flag: bool) -> String {
        let parts: Vec<MMLString> = parts.iter().map(|part| MMLString::lend(part)).collect();
        let mut result = MMLText(String::new());
        unsafe { (self.compose)(self.context.pointer, phrase, parts.as_ptr(), parts.len(), number, flag, &mut result) };
        result.0
    }
}

impl Vocabulary for HostVocabulary {
    fn language(&self) -> &str {
        &self.language
    }
    fn symbols(&self) -> &Symbols {
        &self.symbols
    }
    fn accents(&self) -> &Accents {
        &self.accents
    }
    fn spatial(&self) -> &SpatialWords {
        &self.spatial
    }
    fn ordinal(&self, index: &str) -> Option<&str> {
        self.ordinals.iter().find(|(known, _)| known == index).map(|(_, name)| name.as_str())
    }
    fn phrase(&self, parts: &[&str]) -> String {
        self.say(MMLPhrase::Join, parts, 0, false)
    }
    fn accent(&self, accent: &Accent, base: &str) -> String {
        let (Accent::After(name) | Accent::Before(name)) = accent;
        self.say(MMLPhrase::Accent, &[name, base], 0, matches!(accent, Accent::Before(_)))
    }
    fn column(&self, number: i64) -> String {
        self.say(MMLPhrase::Column, &[], number, false)
    }
    fn alignment(&self, alignment: StackAlignment) -> String {
        self.say(MMLPhrase::Alignment, &[&self.spatial.alignments[alignment as usize]], alignment as i64, false)
    }
    fn ordinal_root(&self, radicand: &str, ordinal: &str) -> String {
        self.say(MMLPhrase::OrdinalRoot, &[radicand, ordinal], 0, false)
    }
    fn fraction(&self, numerator: &str, denominator: &str, simple: bool) -> String {
        self.say(MMLPhrase::Fraction, &[numerator, denominator], 0, simple)
    }
    fn squared(&self, base: &str) -> String {
        self.say(MMLPhrase::Squared, &[base], 0, false)
    }
    fn cubed(&self, base: &str) -> String {
        self.say(MMLPhrase::Cubed, &[base], 0, false)
    }
    fn primed(&self, base: &str, count: usize) -> String {
        self.say(MMLPhrase::Primed, &[base], count as i64, false)
    }
    fn power(&self, base: &str, exponent: &str, simple: bool) -> String {
        self.say(MMLPhrase::Power, &[base, exponent], 0, simple)
    }
    fn subscripted(&self, base: &str, script: &str) -> String {
        self.say(MMLPhrase::Subscripted, &[base, script], 0, false)
    }
    fn square_root(&self, radicand: &str, closed: bool) -> String {
        self.say(MMLPhrase::SquareRoot, &[radicand], 0, closed)
    }
    fn cube_root(&self, radicand: &str) -> String {
        self.say(MMLPhrase::CubeRoot, &[radicand], 0, false)
    }
    fn root(&self, radicand: &str, index: &str) -> String {
        self.say(MMLPhrase::Root, &[radicand, index], 0, false)
    }
    fn under(&self, base: &str, script: &str) -> String {
        self.say(MMLPhrase::Under, &[base, script], 0, false)
    }
    fn over(&self, base: &str, script: &str) -> String {
        self.say(MMLPhrase::Over, &[base, script], 0, false)
    }
    fn limits(&self, base: &str, lower: &str, upper: &str) -> String {
        self.say(MMLPhrase::Limits, &[base, lower, upper], 0, false)
    }
    fn script(&self, script: &str, position: ScriptPosition, simple: bool) -> String {
        let position = match position {
            ScriptPosition::RightSubscript => MMLScriptPosition::RightSubscript,
            ScriptPosition::RightSuperscript => MMLScriptPosition::RightSuperscript,
            ScriptPosition::LeftSubscript => MMLScriptPosition::LeftSubscript,
            ScriptPosition::LeftSuperscript => MMLScriptPosition::LeftSuperscript,
        };
        self.say(MMLPhrase::Script, &[script], position as i64, simple)
    }
    fn table(&self, rows: usize) -> String {
        self.say(MMLPhrase::Table, &[], rows as i64, false)
    }
    fn row(&self, number: usize) -> String {
        self.say(MMLPhrase::Row, &[], number as i64, false)
    }
    fn stack(&self, rows: usize) -> String {
        self.say(MMLPhrase::Stack, &[], rows as i64, false)
    }
    fn end_stack(&self) -> &str {
        &self.last[0]
    }
    fn line(&self) -> &str {
        &self.last[1]
    }
    fn carries(&self, carries: &str) -> String {
        self.say(MMLPhrase::Carries, &[carries], 0, false)
    }
    fn blank(&self) -> &str {
        &self.last[2]
    }
    fn crossed_out(&self, carry: &str) -> String {
        self.say(MMLPhrase::CrossedOut, &[carry], 0, false)
    }
    fn long_division(&self, rows: usize) -> String {
        self.say(MMLPhrase::LongDivision, &[], rows as i64, false)
    }
    fn divisor(&self, divisor: &str) -> String {
        self.say(MMLPhrase::Divisor, &[divisor], 0, false)
    }
    fn dividend(&self, dividend: &str) -> String {
        self.say(MMLPhrase::Dividend, &[dividend], 0, false)
    }
    fn result(&self, result: &str) -> String {
        self.say(MMLPhrase::Result, &[result], 0, false)
    }
    fn end_long_division(&self) -> &str {
        &self.last[3]
    }
}

/// The vocabularies a reading may choose from.
pub struct MMLCatalog(Catalog);

/// `count` vocabularies of a host's, ahead of the built-in ones. The first for a tag wins. One with a
/// malformed tag, a word missing or no `compose` is left out, and released. Free the catalog with
/// `mml_catalog_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_catalog_new(vocabularies: *const MMLVocabulary, count: usize) -> *mut MMLCatalog {
    guard!(std::ptr::null_mut(), {
        let hosts = unsafe { slice(vocabularies, count) };
        // Every context first, so that whatever comes of the rest releases each of them once.
        let contexts: Vec<Context> = hosts.iter().map(|host| Context { pointer: host.context, release: host.release }).collect();
        let known = hosts.iter().zip(contexts).filter_map(|(host, context)| unsafe { HostVocabulary::new(host, context) });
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

/// Reads a formula aloud in the vocabulary for `locale`, a BCP 47 tag or a POSIX or ICU identifier:
/// that of its exact language, script, region and variants, else of its language, else English.
/// `catalog` may be NULL for the built-in vocabularies. `*language`, unless `language` is NULL, is the
/// tag of the vocabulary that was used. Free both texts with `mml_text_free`. What is past the bounds
/// on untrusted input is left out.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_node_read(node: *const MMLNode, locale: MMLString, catalog: *const MMLCatalog, language: *mut *mut MMLText) -> *mut MMLText {
    guard!(unsafe { none(language) }, {
        let Some(root) = (unsafe { self::node(node) }) else { return unsafe { none(language) } };
        let reading = read(root, &unsafe { locale.text() }, unsafe { self::catalog(catalog) });
        unsafe { give(language, Some(MMLText(reading.language))) };
        own(Some(MMLText(reading.text)))
    })
}

/// No reading, and no language in `*language` unless that is NULL.
///
/// # Safety
/// `language` must be NULL or writable.
unsafe fn none(language: *mut *mut MMLText) -> *mut MMLText {
    unsafe { give(language, None) };
    std::ptr::null_mut()
}

/// Supplies the words of an exact built-in language tag, with accent placement. The returned
/// strings are borrowed from the built-in vocabulary. `words` has room for MML_WORD_COUNT
/// strings. Returns false, and writes nothing, for an unknown tag.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_builtin_words(
    language: MMLString,
    words: *mut MMLString,
    accents_before: *mut u32,
) -> bool {
    guard!(false, {
        let Some(vocabulary) = Catalog::standard().exact(&unsafe { language.text() }) else {
            return false;
        };
        if words.is_null() || accents_before.is_null() {
            return false;
        }
        let mut names: Vec<&str> = vocabulary.symbols().all().map(Word::as_ref).collect();
        let mut before = 0;
        for (bit, accent) in vocabulary.accents().all().enumerate() {
            match accent {
                Accent::Before(name) => {
                    before |= 1 << bit;
                    names.push(name);
                }
                Accent::After(name) => names.push(name),
            }
        }
        let spatial = vocabulary.spatial();
        names.extend(spatial.digits.iter().map(Word::as_ref));
        names.extend(
            [
                &spatial.point,
                &spatial.comma,
                &spatial.space,
                &spatial.colon,
                &spatial.semicolon,
                &spatial.column,
                &spatial.alignment,
                &spatial.full_width,
                &spatial.carries_or_borrows,
            ]
            .into_iter()
            .map(Word::as_ref),
        );
        for group in [
            &spatial.alignments[..],
            &spatial.locations,
            &spatial.strikes,
            &spatial.frames,
        ] {
            names.extend(group.iter().map(Word::as_ref));
        }
        names.extend([
            vocabulary.end_stack(),
            vocabulary.line(),
            vocabulary.blank(),
            vocabulary.end_long_division(),
        ]);
        // The caller's room is for exactly this many.
        if names.len() != MMLWord::Count as usize {
            return false;
        }
        for (index, name) in names.into_iter().enumerate() {
            unsafe { words.add(index).write(MMLString::lend(name)) };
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
        const INDICES: [&str; 9] = ["1", "4", "5", "6", "7", "8", "9", "10", "n"];
        let known = Catalog::standard().exact(&unsafe { language.text() });
        known
            .and_then(|vocabulary| {
                INDICES
                    .into_iter()
                    .filter_map(|key| vocabulary.ordinal(key).map(|name| (key, name)))
                    .nth(index)
            })
            .map_or(NO_ORDINAL, |(key, name)| MMLOrdinal {
                index: MMLString::lend(key),
                name: MMLString::lend(name),
            })
    })
}

/// Composes already-read parts with an exact built-in language's rules. `phrase` is an `MMLPhrase`.
/// Free the result with mml_text_free. Returns NULL for an unknown language or a `phrase` that is no
/// `MMLPhrase`, and empty text for parts or a `number` that the phrase does not take.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_builtin_compose(
    language: MMLString,
    phrase: u32,
    parts: *const MMLString,
    part_count: usize,
    number: i64,
    flag: bool,
) -> *mut MMLText {
    guard!(std::ptr::null_mut(), {
        let Some(v) = Catalog::standard().exact(&unsafe { language.text() }) else {
            return std::ptr::null_mut();
        };
        let Some(phrase) = MMLPhrase::numbered(phrase) else {
            return std::ptr::null_mut();
        };
        let parts: Vec<_> = unsafe { slice(parts, part_count) }
            .iter()
            .map(|part| unsafe { part.text() })
            .collect();
        let parts: Vec<&str> = parts.iter().map(|part| part.as_ref()).collect();
        let n = || usize::try_from(number).unwrap_or_default();
        use MMLPhrase::*;
        let said = match (phrase, parts.as_slice()) {
            (Join, parts) => v.phrase(parts),
            (Accent, [name, base]) => v.accent(
                &if flag {
                    math_motif::speech::Accent::Before((*name).to_owned().into())
                } else {
                    math_motif::speech::Accent::After((*name).to_owned().into())
                },
                base,
            ),
            (Column, []) => v.column(number),
            (Alignment, [_]) if (0..4).contains(&number) => v.alignment(
                [
                    StackAlignment::Left,
                    StackAlignment::Center,
                    StackAlignment::Right,
                    StackAlignment::DecimalPoint,
                ][n()],
            ),
            (OrdinalRoot, [a, b]) => v.ordinal_root(a, b),
            (Fraction, [a, b]) => v.fraction(a, b, flag),
            (Squared, [a]) => v.squared(a),
            (Cubed, [a]) => v.cubed(a),
            (Primed, [a]) if (1..=4 * math_motif::layout::TEXT_LENGTH as i64).contains(&number) => {
                v.primed(a, n())
            }
            (Power, [a, b]) => v.power(a, b, flag),
            (Subscripted, [a, b]) => v.subscripted(a, b),
            (SquareRoot, [a]) => v.square_root(a, flag),
            (CubeRoot, [a]) => v.cube_root(a),
            (Root, [a, b]) => v.root(a, b),
            (Under, [a, b]) => v.under(a, b),
            (Over, [a, b]) => v.over(a, b),
            (Limits, [a, b, c]) => v.limits(a, b, c),
            (Script, [a]) if (0..4).contains(&number) => v.script(
                a,
                [
                    ScriptPosition::RightSubscript,
                    ScriptPosition::RightSuperscript,
                    ScriptPosition::LeftSubscript,
                    ScriptPosition::LeftSuperscript,
                ][n()],
                flag,
            ),
            (Table, []) => v.table(n()),
            (Row, []) => v.row(n()),
            (Stack, []) => v.stack(n()),
            (Carries, [a]) => v.carries(a),
            (CrossedOut, [a]) => v.crossed_out(a),
            (LongDivision, []) => v.long_division(n()),
            (Divisor, [a]) => v.divisor(a),
            (Dividend, [a]) => v.dividend(a),
            (Result, [a]) => v.result(a),
            _ => String::new(),
        };
        own(Some(MMLText(said)))
    })
}
