//! Formulas read aloud: "x squared plus 1", for assistive technologies when the markup has no
//! `alttext`. The user guide describes the readings
//! (<https://github.com/vocaro/math-motif/blob/main/doc/user-guide.md#spoken-readings>).
//!
//! [`read`] reads a tree in the vocabulary that a [`Catalog`] has for a locale.
//! [`Catalog::standard`] has English, French, German, Spanish and Italian, and a host adds a
//! [`Vocabulary`] of its own with [`Catalog::new`].
//!
//! A vocabulary also has a flat form, for a host that is not written in Rust: its words by
//! [`Word`], and every [`Phrase`] composed by one function. [`Vocabulary::word`] and
//! [`Vocabulary::compose`] give any vocabulary in that form, and a [`FlatVocabulary`] is a vocabulary
//! that is given in it.
//!
//! A reading says what layout draws: the same child of a `semantics` or `maction`, the same columns
//! in a stack. It is bounded as layout is, but leaves out what is past a bound instead of failing, and
//! [`Reading::exceeded_limit`] says which bound that was.

mod catalog;
mod english;
mod flat;
mod french;
mod german;
mod italian;
mod numbers;
mod spanish;
mod vocabulary;

pub use catalog::Catalog;
pub(crate) use catalog::base_language;
pub use english::English;
pub use flat::{FlatVocabulary, Phrase, Word};
pub use french::French;
pub use german::German;
pub use italian::Italian;
pub use spanish::Spanish;
pub use vocabulary::{Accent, Accents, FurtherAccents, FurtherSymbols, ScriptPosition, SpatialWords, Spoken, Symbols, Vocabulary};

use std::collections::BTreeMap;

use crate::defaults;
use crate::length::Length;
use crate::limits::{self, Limit, TEXT_LENGTH};
use crate::mathml::{GLYPH_MARKER, Node};
use crate::operator::{self, BreakClass, Flags, Form};
use crate::semantics::{
    CarryLocation, Crossout, Fences, LongDivision, StackAlignment, blank_id, boolean, columns, decimal_point, glyph_alt, has_glyph, is_decimal_point, is_invisible_operator, is_silent, keep_markers, keyword, normalized,
    separators, shown_index, unmarked,
};

use crate::grapheme::graphemes;

/// A formula's reading and the language it is in.
#[derive(Clone, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub struct Reading {
    /// What is said.
    pub text: String,
    /// The tag of the vocabulary that read it, which need not be the locale asked for, so that a
    /// host can choose a matching voice. The author's own text is never translated.
    pub language: String,
    /// The bound that the formula is past, the first that was met, where the reading leaves out some of
    /// it; `None` for a reading of the whole formula.
    pub exceeded_limit: Option<Limit>,
}

impl Reading {
    /// A reading that says `text` of the whole formula, in the language of the tag `language`.
    pub fn new(text: impl Into<String>, language: impl Into<String>) -> Self {
        Reading { text: text.into(), language: language.into(), exceeded_limit: None }
    }
}

/// Reads `node` in the vocabulary of `catalog` for `locale`: the exact language, script, region and
/// variant, else the language alone, else English throughout.
///
/// A blank, an `mpadded` with an `id`, a `width`, a `height` and a `depth` around an empty `mi`, is read as the
/// vocabulary's [`Vocabulary::blank`]. [`read_with_blanks`] takes other words for it.
pub fn read(node: &Node, locale: &str, catalog: &Catalog) -> Reading {
    read_with_blanks(node, locale, catalog, &BTreeMap::new())
}

/// Reads `node` as [`read`] does, with the host's words for its blanks: `blanks` has them by the `id` of the
/// blank. They are read as they are, with white space collapsed, in place of the vocabulary's own word, and
/// count as text of the formula. A blank without words there, or with empty ones, has the vocabulary's word.
///
/// ```
/// use math_motif::speech::{Catalog, read_with_blanks};
///
/// let formula = math_motif::latex::parse(br"3+\mathblank{addend}{2em}{0.8em}{0.3em}=7").unwrap();
/// let blanks = [("addend".to_string(), "first answer".to_string())].into();
/// assert_eq!(read_with_blanks(&formula, "en", Catalog::standard(), &blanks).text, "3 plus first answer equals 7");
/// ```
pub fn read_with_blanks(node: &Node, locale: &str, catalog: &Catalog, blanks: &BTreeMap<String, String>) -> Reading {
    let (language, words) = catalog.vocabulary(locale);
    // Speech leaves out what is past a bound rather than failing.
    let resolved = defaults::resolve(node, language);
    let mut reader = Reader { words, blanks, count: 0, text_length: 0, decimal_point: None, binomial: None, closed: None, arranged: None, is_followed: false, exceeded: resolved.exceeded };
    Reading { text: reader.element(&resolved.root, 0), language: language.to_string(), exceeded_limit: reader.exceeded }
}

struct Reader<'a> {
    words: &'a dyn Vocabulary,
    /// The host's words for blanks, by `id`.
    blanks: &'a BTreeMap<String, String>,
    /// Nodes so far, bounded by [`limits::NODES`].
    count: usize,
    /// UTF-16 units of the markup's text so far, bounded by [`TEXT_LENGTH`].
    text_length: usize,
    /// The `decimalpoint` in effect.
    decimal_point: Option<&'a str>,
    /// The stack between two parentheses that is read next.
    binomial: Option<&'a Node>,
    /// The stack or struck content that says where it ends though it is of single tokens.
    closed: Option<&'a Node>,
    /// The table that is read next as what its place makes it.
    arranged: Option<(&'a Node, Arrangement)>,
    /// Whether something is said after what is read now, or may be.
    is_followed: bool,
    /// The first bound that left something out.
    exceeded: Option<Limit>,
}

/// What a table is, other than rows of cells.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Arrangement {
    /// The cases of a definition by cases: values and when each applies, after a brace that nothing closes.
    Cases,
    /// Equations or other relations, one in each row.
    Equations,
    /// The conditions under an operator, one in each row.
    Conditions,
}

/// A line of a stack, and the depth it is read at.
#[derive(Clone, Copy)]
struct StackRow<'a> {
    node: &'a Node,
    depth: usize,
    position: i64,
}

/// What stands over a base to its right: the primes that lead it, then the rest.
struct Exponent<'a> {
    primes: usize,
    /// What is read of the rest, empty where the primes are all there is.
    rest: String,
    /// The node that is all of the rest, `None` for several.
    node: Option<&'a Node>,
}

impl Exponent<'_> {
    /// Whether the rest is the number `text`.
    fn is(&self, text: &str) -> bool {
        self.rest == text && self.node.is_some_and(|node| node.name == "mn" && !has_glyph(node))
    }

    /// Whether the rest reads as one word.
    fn is_simple(&self) -> bool {
        self.node.is_some_and(is_simple)
    }
}

/// A token's text between two `mglyph`s, or an `mglyph`'s `alt`.
struct TokenPart {
    text: String,
    is_glyph: bool,
}

/// What stands in one column of a digit row.
struct Cell {
    text: String,
    is_number: bool,
    is_point: bool,
}

/// What `node` stands for through wrappers that add nothing: a row or style of one child, and the
/// shown child of a `semantics` or `maction`. Bounded, as a host may nest them deeper than markup can.
fn unwrapped(node: &Node) -> &Node {
    let mut node = node;
    for _ in 0..limits::DEPTH {
        if matches!(node.name.as_str(), "mrow" | "mstyle") && node.children.len() == 1 {
            node = &node.children[0];
        } else if let Some(shown) = shown_index(node) {
            node = &node.children[shown];
        } else {
            break;
        }
    }
    node
}

/// Whether `node` reads as one word, so that what encloses it need not say where it ends.
fn is_simple(node: &Node) -> bool {
    let node = unwrapped(node);
    node.is_token() || node.name == "mglyph" || blank_id(node).is_some()
}

/// The token `node` stands for, unless it has an `mglyph`: only its text is compared with symbols.
fn simple_token(node: &Node) -> Option<&Node> {
    Some(unwrapped(node)).filter(|node| node.is_token() && !has_glyph(node))
}

fn simple_operator(node: &Node) -> Option<&Node> {
    simple_token(node).filter(|node| node.name == "mo")
}

fn is_limit_operator(node: &Node) -> bool {
    simple_operator(node).is_some_and(|token| {
        boolean(token, "largeop").unwrap_or_else(|| operator::entry(&normalized(&token.text, true), Form::Prefix).flags.contains(Flags::LARGEOP))
    })
}

/// How many primes a text of nothing but primes stands for.
fn prime_count(text: &str) -> Option<usize> {
    let text = normalized(text, true);
    let counts = text.chars().map(|character| match character {
        '′' | '\'' => Some(1),
        '″' => Some(2),
        '‴' => Some(3),
        '⁗' => Some(4),
        _ => None,
    });
    counts.sum::<Option<usize>>().filter(|&count| count > 0)
}

/// How many primes an operator of nothing but primes stands for.
fn primes(node: &Node) -> Option<usize> {
    simple_operator(node).and_then(|token| prime_count(&token.text))
}

/// Whether `node` is one part above another without a line between them, as layout draws an `mfrac` whose
/// `linethickness` is zero or less.
fn is_stack(node: &Node) -> bool {
    node.name == "mfrac"
        && node.children.len() == 2
        && keyword(node, "linethickness").and_then(|thickness| Length::parse(&thickness)).is_some_and(|thickness| thickness.value <= 0.0)
        && boolean(node, "bevelled") != Some(true)
}

/// The notations of an `menclose` that strike its content out. An arrow through it does not.
const STRIKES: [&str; 4] = ["updiagonalstrike", "downdiagonalstrike", "verticalstrike", "horizontalstrike"];

/// Whether `node` is struck out, whatever else is drawn around it.
fn is_struck(node: &Node) -> bool {
    node.name == "menclose" && node.attributes.get("notation").is_some_and(|notation| notation.split_whitespace().any(|name| STRIKES.contains(&name)))
}

/// Whether `node` has a box around it, with square corners or round ones.
fn is_boxed(node: &Node) -> bool {
    node.name == "menclose" && node.attributes.get("notation").is_some_and(|notation| notation.split_whitespace().any(|name| matches!(name, "box" | "roundedbox")))
}

/// Whether what is under and over `node` are its limits: a large operator, one that moves its limits, or a name of
/// several letters, such as "lim".
fn takes_limits(node: &Node) -> bool {
    is_limit_operator(node)
        || simple_token(node).is_some_and(|token| {
            let is_name = matches!(token.name.as_str(), "mi" | "mo" | "mtext") && token.text.trim().chars().nth(1).is_some();
            token.name == "mo" && boolean(token, "movablelimits") == Some(true) || is_name && token.text.trim().chars().all(|character| character.is_alphabetic() || character.is_whitespace())
        })
}

/// Whether `table` has lines drawn in it or around it, as tables of data have.
fn is_ruled(table: &Node) -> bool {
    ["frame", "rowlines", "columnlines"].iter().any(|name| keyword(table, name).is_some_and(|lines| lines.split_whitespace().any(|line| line != "none")))
}

/// Whether an operator in one of the cells of `table` relates what is around it, as "=" does. Tables in the cells are
/// not looked into, so that no element is looked at for more than one table.
fn has_relation(table: &Node) -> bool {
    let mut nodes: Vec<&Node> = table.children.iter().flat_map(|row| &row.children).flat_map(|cell| &cell.children).collect();
    while let Some(node) = nodes.pop() {
        match node.name.as_str() {
            "mrow" | "mstyle" | "mpadded" => nodes.extend(&node.children),
            // What is over or under a relation or beside it does not change what it is.
            "munder" | "mover" | "munderover" | "msub" | "msup" | "msubsup" => nodes.extend(node.children.first()),
            "mo" if !has_glyph(node) => {
                let text = normalized(&node.text, true);
                if operator::listed_form(&text, Form::Infix) == Some(Form::Infix) && operator::entry(&text, Form::Infix).break_class == BreakClass::Relation {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

/// Whether `table` is lines of equations by its own attributes, as LaTeX's `aligned`, `align*`, `split` and `gathered`
/// and their converters write them. A table that only may be is none: a matrix has to keep its rows and columns.
fn is_equations(table: &Node) -> bool {
    if is_ruled(table) {
        return false;
    }
    let is_displayed = boolean(table, "displaystyle") == Some(true);
    let columns = table.children.iter().map(|row| row.children.len()).max().unwrap_or(0);
    if columns < 2 {
        return is_displayed && has_relation(table);
    }
    // The sides of an equation meet: the first column ends where the second begins.
    let meet = keyword(table, "columnspacing").and_then(|spacing| Length::parse(spacing.split_whitespace().next()?)).is_some_and(|space| space.value == 0.0);
    let alternate = keyword(table, "columnalign").is_some_and(|columnalign| {
        let mut sides = columnalign.split_whitespace();
        (0..columns).all(|column| sides.next() == Some(if column % 2 == 0 { "right" } else { "left" }))
    });
    // KaTeX sets the style in each cell.
    let is_cell_displayed = || {
        let cell = table.children.iter().flat_map(|row| &row.children).flat_map(|cell| &cell.children).next();
        cell.is_some_and(|content| content.name == "mstyle" && boolean(content, "displaystyle") == Some(true))
    };
    meet && alternate && (is_displayed || is_cell_displayed())
}

/// What `table` is after a brace that nothing closes: cases if a second column says when each applies, equations if
/// it has none or goes on with the first, and `None` if the markup does not tell.
fn braced(table: &Node) -> Option<Arrangement> {
    let is_left = keyword(table, "columnalign").is_some_and(|columnalign| !columnalign.is_empty() && columnalign.split_whitespace().all(|side| side == "left"));
    if !is_left || is_ruled(table) || table.children.iter().any(|row| row.children.len() > 2) {
        return None;
    }
    let mut second = table.children.iter().filter_map(|row| row.children.get(1)).filter(|cell| !cell.children.iter().all(is_blank));
    match second.any(|cell| !starts_with_infix(cell)) {
        true => Some(Arrangement::Cases),
        false => has_relation(table).then_some(Arrangement::Equations),
    }
}

/// The places in `nodes` of each "{" that no "}" after it closes, in order.
fn open_braces(nodes: &[Node]) -> Vec<usize> {
    let mut open = Vec::new();
    for (index, node) in nodes.iter().enumerate() {
        if is_operator(node, "{") {
            open.push(index);
        } else if is_operator(node, "}") {
            open.pop();
        }
    }
    open
}

/// The part of `node` that says where it ends when something is said after it, where there is one: a stack, or
/// content that is struck out or boxed.
fn closed_part(node: &Node) -> Option<&Node> {
    let node = unwrapped(node);
    match node.name.as_str() {
        "mfenced" => fenced_binomial(node),
        _ if is_stack(node) || is_struck(node) || is_boxed(node) => Some(node),
        _ if node.children.len() == 3 => binomial(&node.children, 1),
        _ => None,
    }
}

/// Whether a listener cannot hear where `base` starts once something is said of it. What is over or under an inner
/// base is said of that one already.
fn is_open_base(base: &Node) -> bool {
    !is_simple(base) && closed_part(base).is_none() && !matches!(unwrapped(base).name.as_str(), "munder" | "mover" | "munderover")
}

/// Whether `node` is the operator `text` and nothing else.
fn is_operator(node: &Node, text: &str) -> bool {
    simple_operator(node).is_some_and(|token| token.text.trim() == text)
}

/// The stack at `index` of `nodes` if parentheses are around it, which makes it a binomial coefficient.
fn binomial(nodes: &[Node], index: usize) -> Option<&Node> {
    let is_enclosed = index > 0 && index + 1 < nodes.len() && is_operator(&nodes[index - 1], "(") && is_operator(&nodes[index + 1], ")");
    Some(&nodes[index]).filter(|_| is_enclosed).map(unwrapped).filter(|node| is_stack(node))
}

/// The binomial coefficient that an `mfenced` is.
fn fenced_binomial(node: &Node) -> Option<&Node> {
    let fences = Fences::of(node);
    let [only] = &node.children[..] else { return None };
    Some(only).filter(|_| fences.open.trim() == "(" && fences.close.trim() == ")").map(unwrapped).filter(|node| is_stack(node))
}

/// Whether `node` is a placeholder for an operand: a token without text or a row of nothing.
fn is_blank(node: &Node) -> bool {
    match node.name.as_str() {
        "mrow" | "mspace" => node.children.is_empty(),
        _ => node.is_token() && node.children.is_empty() && node.text.trim().is_empty(),
    }
}

/// Whether what is first in the cell `node` stands between two operands, so that the cell goes on with the one
/// before it: "= b" after "a". A placeholder before an operator says so of any that may stand there, as the empty
/// `mi` does that LaTeX converters put at the start of a cell.
fn starts_with_infix(node: &Node) -> bool {
    let (mut node, mut follows_blank) = (node, false);
    for _ in 0..limits::DEPTH {
        if !matches!(node.name.as_str(), "mtd" | "mrow" | "mstyle") {
            break;
        }
        let Some(first) = node.children.iter().position(|child| !is_blank(child)) else { return false };
        follows_blank |= first > 0;
        node = &node.children[first];
    }
    if node.name != "mo" || has_glyph(node) {
        return false;
    }
    let form = match keyword(node, "form").as_deref() {
        Some("infix") => return true,
        Some("prefix" | "postfix") => return false,
        _ if follows_blank => Form::Infix,
        _ => Form::Prefix,
    };
    operator::listed_form(&normalized(&node.text, true), form) == Some(Form::Infix)
}

/// Whether the text of `parts` is in one pair of parentheses: "(1)" and not "(1) and (2)".
fn is_in_parentheses(parts: &[String]) -> bool {
    let mut characters = parts.iter().flat_map(|part| part.chars());
    let mut open = 0_usize;
    while let Some(character) = characters.next() {
        match character {
            '(' => open += 1,
            ')' => open = open.saturating_sub(1),
            _ => {}
        }
        // Where the first is closed, or there is none, nothing may follow.
        if open == 0 {
            return character == ')' && characters.next().is_none();
        }
    }
    false
}

/// `nodes` without the parentheses around all of them, if the first and the last are a pair.
fn between_parentheses(nodes: &[Node]) -> Option<&[Node]> {
    let [first, inner @ .., last] = nodes else { return None };
    if !is_operator(first, "(") || !is_operator(last, ")") {
        return None;
    }
    let mut open = 0_usize;
    for node in inner {
        if is_operator(node, "(") {
            open += 1;
        } else if is_operator(node, ")") {
            open = open.checked_sub(1)?;
        }
    }
    Some(inner)
}

/// Whether an operator says that it is a fence, or that it stands before or after its operand alone.
fn is_no_infix(token: &Node) -> bool {
    boolean(token, "fence") == Some(true) || token.attributes.get("form").is_some_and(|form| matches!(form.trim(), "prefix" | "postfix"))
}

/// Whether what `node` is part of ends with it, or begins with it, so that an operand is on that side of the
/// operator next to it: anything but an operator, or a closing or an opening one.
fn is_operand(node: &Node, form: Form) -> bool {
    node.name != "mo" || operator::listed_form(&normalized(&node.text, true), form) == Some(form)
}

fn is_digits(node: &Node) -> bool {
    node.name != "msline" && node.name != "mscarries"
}

fn digit_rows(rows: &[StackRow]) -> usize {
    rows.iter().filter(|row| is_digits(row.node)).count()
}

/// `name`, or `text` where there is none or it is empty.
fn named(name: Option<&Spoken>, text: String) -> String {
    name.filter(|name| !name.is_empty()).map_or(text, |name| name.to_string())
}

impl<'a> Reader<'a> {
    /// Past the bound on text none of the markup's is read or looked at: a host's tree may hold one
    /// long string in many nodes.
    fn is_text_spent(&self) -> bool {
        self.text_length > TEXT_LENGTH
    }

    /// Notes that something was left out for being past `limit`.
    fn leave_out(&mut self, limit: Limit) {
        self.exceeded.get_or_insert(limit);
    }

    /// Whether the nodes so far are all that are read. Ask it of a node there is: it is left out then.
    fn are_nodes_spent(&mut self) -> bool {
        let are_spent = self.count >= limits::NODES;
        if are_spent {
            self.leave_out(Limit::Nodes);
        }
        are_spent
    }

    /// Whether `depth` is past what is read. Ask it of a node there is: it is left out then.
    fn is_too_deep(&mut self, depth: usize) -> bool {
        let is_too_deep = depth >= limits::DEPTH;
        if is_too_deep {
            self.leave_out(Limit::Depth);
        }
        is_too_deep
    }

    /// Counts a node, and says whether it is read.
    fn takes(&mut self, depth: usize) -> bool {
        let is_left_out = self.are_nodes_spent() || self.is_too_deep(depth);
        self.count += 1;
        !is_left_out && !self.is_text_spent()
    }

    /// Text of the markup as it is read (a token's, an `alt`, a fence), counted against the bound.
    fn said(&mut self, text: String) -> String {
        if !self.is_text_spent() {
            self.text_length += text.encode_utf16().count();
            if !self.is_text_spent() {
                return text;
            }
            self.leave_out(Limit::TextLength);
        }
        String::new()
    }

    fn phrase(&self, parts: &[String]) -> String {
        self.words.phrase(&parts.iter().map(String::as_str).collect::<Vec<_>>())
    }

    /// The name of `text`, or `text` where it has none. A "∥" is the fence of a norm and a "⊥" is the least
    /// element, unless [`Reader::relation`] says what they are.
    fn symbol(&self, text: String) -> String {
        if text.len() == 1 && text.as_bytes()[0].is_ascii_alphanumeric() {
            return text;
        }
        let symbols = self.words.symbols();
        let name = match text.as_str() {
            "∥" => Some(&symbols.double_vertical_bar),
            _ => symbols.get(&text).or_else(|| self.words.further_symbols().get(&text)),
        };
        named(name, text)
    }

    /// What a "∥" or "⊥" is called as a relation, `None` for anything else and for one that says it is none.
    fn relation(&self, token: &Node) -> Option<String> {
        if !token.text.contains(['∥', '⊥']) || is_no_infix(token) {
            return None;
        }
        let words = self.words.further_symbols();
        let text = normalized(&token.text, true);
        let name = match text.as_str() {
            "∥" => &words.parallel,
            "⊥" => &words.perpendicular,
            _ => return None,
        };
        Some(named(Some(name), text))
    }

    // MARK: Tokens

    /// A token's text and the `alt` of each of its `mglyph`s where it stands, as layout pairs them:
    /// glyphs without a marker follow the text, and markers without a glyph are dropped.
    fn token_parts(&mut self, node: &Node, depth: usize) -> Vec<TokenPart> {
        let source = self.said(normalized(&node.text, true));
        if self.is_text_spent() {
            return Vec::new();
        }
        let mut glyphs = Vec::new();
        if depth + 1 < limits::DEPTH {
            for child in &node.children {
                if self.are_nodes_spent() {
                    break;
                }
                self.count += 1;
                if child.name == "mglyph" {
                    glyphs.push(child);
                }
            }
        } else if has_glyph(node) {
            self.leave_out(Limit::Depth);
        }
        // Paired before normalizing, so a dropped marker leaves no extra space.
        let mut paired = keep_markers(&source, glyphs.len());
        let missing = glyphs.len() - paired.chars().filter(|&character| character == GLYPH_MARKER).count();
        // White space that ended the text is inside it once glyphs follow.
        if missing > 0 && !paired.is_empty() && node.text.ends_with([' ', '\t', '\n', '\r']) {
            paired += &self.said(" ".to_string());
            if self.is_text_spent() {
                return Vec::new();
            }
        }
        paired.extend(std::iter::repeat_n(GLYPH_MARKER, missing));
        let mut parts = Vec::new();
        for (index, run) in normalized(&paired, true).split(GLYPH_MARKER).enumerate() {
            if index > 0 {
                let text = self.said(glyph_alt(glyphs[index - 1]));
                if self.is_text_spent() {
                    break;
                }
                parts.push(TokenPart { text, is_glyph: true });
            }
            parts.push(TokenPart { text: run.to_string(), is_glyph: false });
        }
        parts
    }

    /// A token as written, or with its symbols named. A glyph's `alt` is the author's own words.
    fn token(&mut self, node: &Node, depth: usize, names_symbols: bool) -> String {
        let is_operator = node.name == "mo";
        let named = |reader: &Self, text: String| match names_symbols {
            true if is_operator && is_invisible_operator(&text) => String::new(),
            true => reader.symbol(text),
            false => text,
        };
        if !has_glyph(node) && !node.text.contains(GLYPH_MARKER) {
            let text = self.said(normalized(&node.text, true));
            return named(self, text);
        }
        let parts: Vec<String> = self
            .token_parts(node, depth)
            .into_iter()
            .map(|part| {
                let text = normalized(&part.text, true);
                if part.is_glyph { text } else { named(self, text) }
            })
            .collect();
        normalized(&parts.join(" "), true)
    }

    /// An `mfenced`'s fence, which is an attribute but text all the same.
    fn fence(&mut self, text: &str) -> String {
        if self.is_text_spent() {
            return String::new();
        }
        let text = self.said(text.to_string());
        self.symbol(text)
    }

    // MARK: Elements

    fn element(&mut self, node: &'a Node, depth: usize) -> String {
        if !self.takes(depth) {
            return String::new();
        }
        let outer = self.decimal_point;
        if matches!(node.name.as_str(), "math" | "mstyle" | "mstack" | "mlongdiv") {
            self.decimal_point = decimal_point(node).or(outer);
        }
        let is_followed = self.is_followed;
        // What is in anything but a row may have more said after it, such as the end of a fraction.
        self.is_followed |= !matches!(node.name.as_str(), "math" | "mrow" | "mstyle" | "mpadded" | "merror" | "semantics" | "maction" | "mfenced");
        let reading = limits::with_stack(|| match node.name.as_str() {
            "mi" | "mo" => self.token(node, depth, true),
            "mn" | "mtext" | "ms" => self.token(node, depth, false),
            "mglyph" => self.said(glyph_alt(node)),
            "mfrac" => self.fraction(node, depth),
            "msup" => self.superscript(node, depth),
            "msub" => {
                let (base, script) = (self.closed(node, 0, depth), self.lower(node, depth));
                self.words.subscripted(&base, &script)
            }
            "msubsup" => self.sub_superscript(node, depth),
            "msqrt" => {
                let closed = node.children.len() != 1 || !is_simple(&node.children[0]);
                let radicand = self.row(&node.children, depth + 1);
                self.words.square_root(&radicand, closed)
            }
            "mroot" => self.root(node, depth),
            "munder" | "mover" => self.under_or_over(node, depth),
            "munderover" => self.under_over(node, depth),
            "mmultiscripts" => self.multiscripts(node, depth),
            "mtable" => self.table(node, depth, is_followed),
            // One outside a table.
            "mlabeledtr" => {
                let parts = self.equation(node, depth);
                self.phrase(&parts)
            }
            "menclose" if is_struck(node) || is_boxed(node) => self.enclosed(node, depth),
            "mfenced" => self.fenced(node, depth),
            "mstack" => self.stack(node, depth),
            "mlongdiv" => self.long_division(node, depth),
            "semantics" | "maction" => self.selected(node, depth),
            "mphantom" | "mspace" => String::new(),
            "mpadded" if blank_id(node).is_some() => self.blank(node),
            name if is_silent(name) => String::new(),
            _ => self.row(&node.children, depth + 1),
        });
        self.decimal_point = outer;
        self.is_followed = is_followed;
        reading
    }

    /// The host's words for the blank `node`, or the vocabulary's.
    fn blank(&mut self, node: &Node) -> String {
        let words = blank_id(node).and_then(|id| self.blanks.get(id)).map(|words| normalized(words, true)).filter(|words| !words.is_empty());
        words.map_or_else(|| self.words.blank().to_string(), |words| self.said(words))
    }

    fn child(&mut self, node: &'a Node, index: usize, depth: usize) -> String {
        node.children.get(index).map_or(String::new(), |child| self.element(child, depth + 1))
    }

    /// The child of `node` at `index`, which something is said after: a base, or an upper part. A stack or struck
    /// content that is all of it says where it ends, or what follows would be heard as part of it.
    fn closed(&mut self, node: &'a Node, index: usize, depth: usize) -> String {
        self.closed = node.children.get(index).and_then(closed_part);
        self.child(node, index, depth)
    }

    /// Whether `node` is what [`Reader::closed`] found.
    fn is_closed(&self, node: &Node) -> bool {
        self.closed.is_some_and(|closed| std::ptr::eq(closed, node))
    }

    /// The child of `node` at `index`, which is a script.
    fn script(&mut self, node: &'a Node, index: usize, depth: usize) -> String {
        node.children.get(index).map_or(String::new(), |script| {
            let reading = self.element(script, depth + 1);
            self.alone(script, reading)
        })
    }

    /// The child of `node` after its base, which is a script below it. Under an operator with limits, the lines of a
    /// column are conditions.
    fn lower(&mut self, node: &'a Node, depth: usize) -> String {
        if let [base, script, ..] = &node.children[..] {
            let table = unwrapped(script);
            if table.name == "mtable" && takes_limits(base) && !is_ruled(table) && table.children.iter().all(|row| row.name == "mtr" && row.children.len() < 2) {
                self.arranged = Some((table, Arrangement::Conditions));
            }
        }
        self.script(node, 1, depth)
    }

    /// What `script`, read as `reading`, says alone in its place. A "∥" or "⊥" there is the relation, as in the
    /// component of a vector parallel to a line, a "∘" composes nothing, and a "!" has nothing to be the factorial of.
    fn alone(&self, script: &Node, reading: String) -> String {
        if reading.is_empty() || script.name == "mi" || script.name == "mn" {
            return reading;
        }
        let Some(token) = simple_operator(script) else { return reading };
        match token.text.trim() {
            "∘" => "∘".to_string(),
            "!" => named(Some(&self.words.further_symbols().exclamation_mark), "!".to_string()),
            _ => self.relation(token).unwrap_or(reading),
        }
    }

    /// The nodes of a row one after the other. A "⊥" between two operands is a relation, and so is a "∥" that
    /// is the only one of its row: two enclose a norm. The parentheses of a binomial coefficient are not said, nor is
    /// the brace of cases.
    fn row(&mut self, nodes: &'a [Node], depth: usize) -> String {
        let mut parts = Vec::new();
        // The last node that says something, the relation that waits for its right operand, and the "∥"s.
        let mut last: Option<&Node> = None;
        let mut waiting: Option<(usize, String)> = None;
        let (mut bars, mut parallel) = (0, None);
        let mut closes_binomial = false;
        let mut braces = None;
        let is_followed = self.is_followed;
        let end = nodes.iter().rposition(|node| !is_blank(node)).unwrap_or(0);
        for (index, node) in nodes.iter().enumerate() {
            if self.are_nodes_spent() {
                break;
            }
            self.is_followed = is_followed || index < end;
            let table = unwrapped(node);
            let mut has_cases = false;
            if table.name == "mtable" && index > 0 && is_operator(&nodes[index - 1], "{") {
                let is_open = braces.get_or_insert_with(|| open_braces(nodes)).binary_search(&(index - 1)).is_ok();
                self.arranged = braced(table).filter(|_| is_open).map(|arrangement| (table, arrangement));
                has_cases = self.arranged.is_some_and(|(_, arrangement)| arrangement == Arrangement::Cases);
            }
            let binomial = binomial(nodes, index);
            if binomial.is_some() {
                self.binomial = binomial;
            }
            let reading = self.element(node, depth);
            if !reading.is_empty() {
                if let Some((index, relation)) = waiting.take().filter(|_| is_operand(node, Form::Prefix)) {
                    if nodes[index].text.contains('∥') {
                        parallel = Some((index, relation));
                    } else {
                        parts[index] = relation;
                    }
                }
                if node.name == "mo" && node.text.contains(['∥', '⊥']) && !has_glyph(node) {
                    bars += usize::from(node.text.contains('∥'));
                    if last.is_some_and(|last| is_operand(last, Form::Postfix)) {
                        waiting = self.relation(node).map(|relation| (parts.len(), relation));
                    }
                }
                last = Some(node);
            }
            let is_said = !std::mem::replace(&mut closes_binomial, binomial.is_some() && !reading.is_empty());
            if closes_binomial || has_cases && !reading.is_empty() {
                parts[index - 1] = String::new();
            }
            parts.push(if is_said { reading } else { String::new() });
        }
        self.is_followed = is_followed;
        if let Some((index, relation)) = parallel.filter(|_| bars == 1) {
            parts[index] = relation;
        }
        self.phrase(&parts)
    }

    /// `nodes` with a comma between each, which a voice renders as a pause.
    fn list(&mut self, nodes: &'a [Node], depth: usize) -> String {
        let mut parts = Vec::new();
        for (index, node) in nodes.iter().enumerate() {
            if self.are_nodes_spent() {
                break;
            }
            if index > 0 {
                parts.push(",".to_string());
            }
            parts.push(self.element(node, depth));
        }
        self.phrase(&parts)
    }

    fn fraction(&mut self, node: &'a Node, depth: usize) -> String {
        let simple = node.children.len() == 2 && node.children.iter().all(is_simple);
        if !is_stack(node) {
            let (numerator, denominator) = (self.closed(node, 0, depth), self.child(node, 1, depth));
            return self.words.fraction(&numerator, &denominator, simple);
        }
        let is_binomial = self.binomial.is_some_and(|binomial| std::ptr::eq(binomial, node));
        let simple = simple && !self.is_closed(node);
        // Either part may be said first: "k parmi n".
        let (upper, lower) = (self.closed(node, 0, depth), self.closed(node, 1, depth));
        match (is_binomial, upper.is_empty() && lower.is_empty()) {
            (_, true) => String::new(),
            (true, _) => self.words.binomial(&upper, &lower, simple),
            (false, _) => self.words.above(&upper, &lower, simple),
        }
    }

    /// The content of an `menclose` that strikes it out, puts a box around it, or both. What else is drawn is not said.
    fn enclosed(&mut self, node: &'a Node, depth: usize) -> String {
        let simple = node.children.len() == 1 && is_simple(&node.children[0]) && !self.is_closed(node);
        let mut content = self.row(&node.children, depth + 1);
        if content.is_empty() {
            return content;
        }
        if is_struck(node) {
            content = self.words.struck(&content, simple);
        }
        if is_boxed(node) { self.words.boxed(&content, simple) } else { content }
    }

    /// What the child at `index` says over a base: its primes, which are no power, apart from what follows them.
    fn exponent(&mut self, node: &'a Node, index: usize, depth: usize) -> Exponent<'a> {
        let Some(power) = node.children.get(index) else { return Exponent { primes: 0, rest: String::new(), node: None } };
        let [first, _, ..] = &power.children[..] else { return self.whole_exponent(node, index, depth) };
        if power.name != "mrow" || self.is_text_spent() || primes(first).is_none() {
            return self.whole_exponent(node, index, depth);
        }
        // A row that primes lead, read here as `element` would, but for the primes.
        let (mut count, mut led) = (0, 0);
        if self.takes(depth + 1) {
            while let Some(child) = power.children.get(led) {
                if self.is_text_spent() || self.are_nodes_spent() {
                    break;
                }
                let Some(more) = primes(child) else { break };
                if !self.element(child, depth + 2).is_empty() {
                    count += more;
                }
                led += 1;
            }
        }
        let rest = &power.children[led..];
        let reading = if count > 0 { self.row(rest, depth + 2) } else { String::new() };
        Exponent { primes: count, rest: reading, node: if let [only] = rest { Some(only) } else { None } }
    }

    /// The child at `index` over a base, which is primes alone or none.
    fn whole_exponent(&mut self, node: &'a Node, index: usize, depth: usize) -> Exponent<'a> {
        let (rest, power) = (self.script(node, index, depth), &node.children[index]);
        match primes(power).filter(|_| !rest.is_empty()) {
            Some(primes) => Exponent { primes, rest: String::new(), node: None },
            None => Exponent { primes: 0, rest, node: Some(power) },
        }
    }

    /// `base` with its primes and then its subscript: a prime after the subscript would be heard as the
    /// subscript's.
    fn primed(&self, base: String, primes: usize, lower: Option<&str>) -> String {
        let base = if primes > 0 { self.words.primed(&base, primes) } else { base };
        match lower {
            Some(lower) => self.words.subscripted(&base, lower),
            None => base,
        }
    }

    fn superscript(&mut self, node: &'a Node, depth: usize) -> String {
        // A base with a subscript is read here, for the primes to go between the two.
        let (base, lower) = match node.children.first() {
            Some(base) if base.name == "msub" => match self.takes(depth + 1) {
                true => (self.closed(base, 0, depth + 1), Some(self.lower(base, depth + 1))),
                false => (String::new(), None),
            },
            _ => (self.closed(node, 0, depth), None),
        };
        let exponent = self.exponent(node, 1, depth);
        let base = self.primed(base, exponent.primes, lower.as_deref());
        if exponent.rest.is_empty() {
            return base;
        }
        if exponent.is("2") {
            return self.words.squared(&base);
        }
        if exponent.is("3") {
            return self.words.cubed(&base);
        }
        let is_degrees = exponent.primes == 0
            && exponent.node.and_then(simple_operator).is_some_and(|token| matches!(normalized(&token.text, true).as_str(), "∘" | "°"))
            && simple_token(&node.children[0]).is_some_and(|token| token.name == "mn");
        if is_degrees {
            return self.words.phrase(&[&base, &self.words.symbols().degrees]);
        }
        self.words.power(&base, &exponent.rest, exponent.is_simple())
    }

    fn sub_superscript(&mut self, node: &'a Node, depth: usize) -> String {
        let (base, lower) = (self.closed(node, 0, depth), self.lower(node, depth));
        let exponent = self.exponent(node, 2, depth);
        if exponent.primes > 0 && exponent.rest.is_empty() {
            return self.primed(base, exponent.primes, Some(&lower));
        }
        if node.children.first().is_some_and(is_limit_operator) {
            return self.words.limits(&self.primed(base, exponent.primes, None), &lower, &exponent.rest);
        }
        let is_simple = exponent.node.is_none_or(is_simple) && (exponent.node.is_some() || node.children.len() < 3);
        self.words.power(&self.primed(base, exponent.primes, Some(&lower)), &exponent.rest, is_simple)
    }

    fn root(&mut self, node: &'a Node, depth: usize) -> String {
        let (radicand, index) = (self.child(node, 0, depth), self.child(node, 1, depth));
        if radicand.is_empty() || index.is_empty() {
            return radicand;
        }
        let token = simple_token(&node.children[1]).map_or("", |token| token.name.as_str());
        match (token, index.as_str()) {
            ("mn", "2") => self.words.square_root(&radicand, true),
            ("mn", "3") => self.words.cube_root(&radicand),
            _ => match self.words.ordinal(&index).filter(|_| matches!(token, "mi" | "mn")) {
                Some(ordinal) => self.words.ordinal_root(&radicand, ordinal),
                None => self.words.root(&radicand, &index),
            },
        }
    }

    /// The accent that a script over or under a base is, unless the base's element (`explicit`) or
    /// the script itself says it is none.
    fn accent(&self, script: &Node, under: bool, explicit: Option<bool>) -> Option<Accent> {
        let token = simple_operator(script)?;
        if !explicit.or(boolean(token, "accent")).unwrap_or(true) {
            return None;
        }
        let text = normalized(&token.text, true);
        let (accents, further) = (self.words.accents(), self.words.further_accents());
        let accent = accents.get(&text).or_else(|| further.get(&text)).filter(|accent| !accent.name().is_empty())?;
        Some(match text.as_str() {
            _ if !under => accent.clone(),
            "_" | "¯" | "‾" | "\u{305}" | "\u{332}" => accents.underbar.clone(),
            "⏟" => accents.underbrace.clone(),
            // Their names say that they are above.
            "←" | "↔" | "\u{20D6}" | "\u{20E1}" => return None,
            _ => Accent::After(self.words.with_below("", &self.words.accent(accent, "")).into()),
        })
    }

    /// The accent that the child of `node` at `index` is, under its base or over it.
    fn script_accent(&self, node: &Node, index: usize, under: bool) -> Option<Accent> {
        self.accent(node.children.get(index)?, under, boolean(node, if under { "accentunder" } else { "accent" }))
    }

    /// `base`, the base of `node` as it is read, between words that say where it starts and ends if they are needed
    /// for what the script at `index` says of it. An accent other than a brace is on what is next to it.
    fn delimited(&self, node: &Node, base: String, index: usize, under: bool) -> String {
        let is_brace = |script: &Node| simple_operator(script).is_some_and(|token| matches!(token.text.trim(), "⏞" | "⏟"));
        let Some(script) = node.children.get(index) else { return base };
        let is_accent = !is_brace(script) && self.script_accent(node, index, under).is_some();
        if is_accent || base.is_empty() || !is_open_base(&node.children[0]) { base } else { self.words.quantity(&base) }
    }

    /// `base` with the script at `index`, read as `script`, over or under it.
    fn with_script(&self, node: &Node, base: String, index: usize, script: &str, under: bool) -> String {
        if script.is_empty() {
            return base;
        }
        match self.script_accent(node, index, under) {
            Some(accent) => self.words.accent(&accent, &base),
            None if !under => self.words.with_above(&base, script),
            None if takes_limits(&node.children[0]) => self.words.under(&base, script),
            None => self.words.with_below(&base, script),
        }
    }

    fn under_or_over(&mut self, node: &'a Node, depth: usize) -> String {
        let base = self.closed(node, 0, depth);
        if node.name == "mover" && node.children.first().is_some_and(is_limit_operator) {
            let exponent = self.exponent(node, 1, depth);
            if exponent.primes > 0 {
                let base = self.primed(base, exponent.primes, None);
                return if exponent.rest.is_empty() { base } else { self.words.with_above(&base, &exponent.rest) };
            }
            return self.with_script(node, base, 1, &exponent.rest, false);
        }
        let under = node.name == "munder";
        let script = if under { self.lower(node, depth) } else { self.script(node, 1, depth) };
        let base = if script.is_empty() { base } else { self.delimited(node, base, 1, under) };
        self.with_script(node, base, 1, &script, under)
    }

    fn under_over(&mut self, node: &'a Node, depth: usize) -> String {
        let (base, lower) = (self.closed(node, 0, depth), self.lower(node, depth));
        let upper = if node.children.first().is_some_and(is_limit_operator) {
            let exponent = self.exponent(node, 2, depth);
            if exponent.primes > 0 {
                // The primes of an operator whose limits stand over and under it.
                let base = self.primed(base, exponent.primes, None);
                return if exponent.rest.is_empty() { self.with_script(node, base, 1, &lower, true) } else { self.words.limits(&base, &lower, &exponent.rest) };
            }
            exponent.rest
        } else {
            self.script(node, 2, depth)
        };
        let has_accent = self.script_accent(node, 1, true).is_some() || self.script_accent(node, 2, false).is_some();
        if node.children.first().is_some_and(takes_limits) && !has_accent {
            return self.words.limits(&base, &lower, &upper);
        }
        // Said once, before the first script that needs it.
        let marked = if lower.is_empty() { base.clone() } else { self.delimited(node, base.clone(), 1, true) };
        let marked = if marked == base && !upper.is_empty() { self.delimited(node, base, 2, false) } else { marked };
        let base = self.with_script(node, marked, 1, &lower, true);
        self.with_script(node, base, 2, &upper, false)
    }

    /// The base, the pairs to its right, then those to its left, each in source order. A `none` is
    /// silent but takes its place in a pair.
    fn multiscripts(&mut self, node: &'a Node, depth: usize) -> String {
        let mut parts = vec![self.closed(node, 0, depth)];
        let (mut is_left, mut is_superscript) = (false, false);
        for item in node.children.iter().skip(1) {
            if self.are_nodes_spent() {
                break;
            }
            match item.name.as_str() {
                "mprescripts" => {
                    self.count += 1;
                    (is_left, is_superscript) = (true, false);
                    continue;
                }
                "none" => self.count += 1,
                _ => {
                    let script = self.element(item, depth + 1);
                    let script = self.alone(item, script);
                    let position = match (is_left, is_superscript) {
                        (false, false) => ScriptPosition::RightSubscript,
                        (false, true) => ScriptPosition::RightSuperscript,
                        (true, false) => ScriptPosition::LeftSubscript,
                        (true, true) => ScriptPosition::LeftSuperscript,
                    };
                    if !script.is_empty() {
                        parts.push(self.words.script(&script, position, is_simple(item)));
                    }
                }
            }
            is_superscript = !is_superscript;
        }
        self.phrase(&parts)
    }

    /// `is_followed`: whether something is said after the table, or may be.
    fn table(&mut self, node: &'a Node, depth: usize, is_followed: bool) -> String {
        let arrangement = self.arranged.filter(|(table, _)| std::ptr::eq(*table, node)).map(|(_, arrangement)| arrangement);
        if node.children.iter().any(|row| row.name == "mlabeledtr") {
            return self.equations(&node.children, depth);
        }
        match arrangement {
            Some(Arrangement::Cases) => return self.cases(&node.children, depth, is_followed),
            Some(Arrangement::Conditions) => return self.conditions(&node.children, depth),
            Some(Arrangement::Equations) => return self.equations(&node.children, depth),
            None if is_equations(node) => return self.equations(&node.children, depth),
            None => {}
        }
        let mut parts = vec![self.words.table(node.children.len())];
        for (index, row) in node.children.iter().enumerate() {
            if self.are_nodes_spent() {
                break;
            }
            // A row is not read as an element of its own, so it is counted here.
            self.count += 1;
            parts.push(self.words.row(index + 1));
            parts.push(self.list(&row.children, depth + 2));
        }
        self.phrase(&parts)
    }

    /// The rows of the table that a brace stands before, each a case.
    fn cases(&mut self, rows: &'a [Node], depth: usize, is_followed: bool) -> String {
        let mut parts = Vec::new();
        for (index, row) in rows.iter().enumerate() {
            if self.are_nodes_spent() {
                break;
            }
            // Counted here, as a row of a table is.
            self.count += 1;
            parts.push(self.words.case_line(index + 1));
            parts.extend(self.equation(row, depth + 1));
        }
        self.words.cases(&self.phrase(&parts), rows.len(), !is_followed)
    }

    /// The rows of a table of one column under an operator, each a condition. A single one is read as if it were in
    /// no table.
    fn conditions(&mut self, rows: &'a [Node], depth: usize) -> String {
        let mut parts = Vec::new();
        for row in rows {
            if self.are_nodes_spent() {
                break;
            }
            // Counted here, as a row of a table is.
            self.count += 1;
            let condition = self.equation(row, depth + 1);
            if condition.is_empty() {
                continue;
            }
            if !parts.is_empty() {
                parts.push(",".to_string());
            }
            parts.push(self.phrase(&condition));
        }
        let conditions = self.phrase(&parts);
        if parts.len() < 2 { conditions } else { self.words.conditions(&conditions) }
    }

    /// The rows of a table that are equations: each is a line, and a single one is not numbered.
    fn equations(&mut self, rows: &'a [Node], depth: usize) -> String {
        let mut parts = Vec::new();
        for (index, row) in rows.iter().enumerate() {
            if self.are_nodes_spent() {
                break;
            }
            // Counted here, as a row of a table is.
            self.count += 1;
            if rows.len() > 1 {
                parts.push(self.words.equation_line(index + 1));
            }
            parts.extend(self.equation(row, depth + 1));
        }
        self.phrase(&parts)
    }

    /// The cells of `row`, then its label, which is its first child if it is an `mlabeledtr`. A comma, which a
    /// voice renders as a pause, is before the label and between two cells, unless the second goes on with
    /// the first.
    fn equation(&mut self, row: &'a Node, depth: usize) -> Vec<String> {
        let (label, cells) = match row.children.split_first() {
            Some((label, cells)) if row.name == "mlabeledtr" => (Some(label), cells),
            _ => (None, &row.children[..]),
        };
        let mut parts = Vec::new();
        for cell in cells {
            if self.are_nodes_spent() {
                break;
            }
            let reading = self.element(cell, depth + 1);
            if reading.is_empty() {
                continue;
            }
            let follows_comma = parts.last().is_some_and(|part: &String| part.ends_with(','));
            if !parts.is_empty() && !follows_comma && !starts_with_infix(cell) {
                parts.push(",".to_string());
            }
            parts.push(reading);
        }
        let label = label.map_or(String::new(), |label| self.label(label, depth + 1));
        if !label.is_empty() {
            if !parts.is_empty() {
                parts.push(",".to_string());
            }
            parts.push(self.words.label(&label));
        }
        parts
    }

    /// What the cell `node` says as a label. The parentheses that a label is printed in are not said.
    fn label(&mut self, node: &'a Node, depth: usize) -> String {
        let (mut node, mut depth) = (node, depth);
        while matches!(node.name.as_str(), "mtd" | "mrow" | "mstyle") {
            if !self.takes(depth) {
                return String::new();
            }
            let [only] = &node.children[..] else {
                if node.children.iter().all(|child| child.name == "mtext") {
                    return self.label_text(&node.children, depth + 1);
                }
                let inner = between_parentheses(&node.children);
                self.count += if inner.is_some() { 2 } else { 0 };
                return self.row(inner.unwrap_or(&node.children), depth + 1);
            };
            (node, depth) = (only, depth + 1);
        }
        if node.is_token() { self.label_text(std::slice::from_ref(node), depth) } else { self.element(node, depth) }
    }

    /// The tokens of a label, several where it has text in more than one style.
    fn label_text(&mut self, nodes: &'a [Node], depth: usize) -> String {
        let mut parts = Vec::new();
        for node in nodes {
            if self.are_nodes_spent() {
                break;
            }
            parts.push(self.element(node, depth));
        }
        parts.retain(|part| !part.is_empty());
        if is_in_parentheses(&parts) {
            parts[0].remove(0);
            parts.last_mut().and_then(String::pop);
            parts.iter_mut().for_each(|part| *part = part.trim().to_string());
        }
        self.phrase(&parts)
    }

    fn fenced(&mut self, node: &'a Node, depth: usize) -> String {
        let fences = Fences::of(node);
        let binomial = fenced_binomial(node);
        if binomial.is_some() {
            self.binomial = binomial;
        }
        let is_followed = self.is_followed;
        self.is_followed |= node.children.len() > 1 || !fences.close.trim().is_empty();
        let mut has_cases = false;
        if let ([only], "{", "") = (&node.children[..], fences.open.trim(), fences.close.trim()) {
            let table = unwrapped(only);
            self.arranged = Some(table).filter(|table| table.name == "mtable").and_then(braced).map(|arrangement| (table, arrangement));
            has_cases = self.arranged.is_some_and(|(_, arrangement)| arrangement == Arrangement::Cases);
        }
        let mut parts = vec![self.fence(fences.open)];
        let text = self.said(fences.separators.to_string());
        let separators = separators(&text);
        for (index, item) in node.children.iter().enumerate() {
            if self.are_nodes_spent() {
                break;
            }
            let reading = self.element(item, depth + 1);
            if reading.is_empty() {
                continue;
            }
            if index > 0 && !separators.is_empty() {
                parts.push(self.symbol(separators[(index - 1).min(separators.len() - 1)].to_string()));
            }
            if has_cases {
                parts[0] = String::new();
            }
            parts.push(reading);
        }
        self.is_followed = is_followed;
        parts.push(self.fence(fences.close));
        match (binomial, &mut parts[..]) {
            // The parentheses of a binomial coefficient are not said.
            (Some(_), [_, reading, _]) => std::mem::take(reading),
            _ => self.phrase(&parts),
        }
    }

    /// The child that layout draws. Annotations passed over to find it count as layout counts them.
    fn selected(&mut self, node: &'a Node, depth: usize) -> String {
        let shown = shown_index(node);
        if node.name == "semantics" {
            self.count += shown.unwrap_or(node.children.len());
        }
        shown.map_or(String::new(), |index| self.child(node, index, depth))
    }

    // MARK: Elementary math

    fn stack(&mut self, node: &'a Node, depth: usize) -> String {
        let mut rows = Vec::new();
        self.gather(&node.children, depth + 1, 0, 0, &mut rows);
        let alignment = StackAlignment::of(node);
        let mut parts = vec![self.words.stack(digit_rows(&rows)), self.words.alignment(alignment)];
        self.lines(&rows, alignment, &mut parts);
        parts.push(self.words.end_stack().to_string());
        self.phrase(&parts)
    }

    /// The divisor, the result, then a stack whose first row of digits is the dividend (MathML 3,
    /// 3.6.2). The result is named after the dividend, the order a division is said in.
    fn long_division(&mut self, node: &'a Node, depth: usize) -> String {
        let (alignment, frame) = (StackAlignment::of(node), LongDivision::of(node));
        let divisor = node.children.first().map_or(String::new(), |child| self.operand(child, depth + 1, alignment));
        let result = match node.children.get(1) {
            Some(child) if child.name == "mn" && frame.has_result_on_top() => self.digits(StackRow { node: child, depth: depth + 1, position: 0 }, alignment),
            Some(child) => self.operand(child, depth + 1, alignment),
            None => String::new(),
        };
        let mut rows = Vec::new();
        self.gather(node.children.get(2..).unwrap_or_default(), depth + 1, 0, 0, &mut rows);
        let dividend = rows.iter().position(|row| is_digits(row.node)).unwrap_or(rows.len());
        let working = rows.get(dividend + 1..).unwrap_or_default();
        let mut parts = vec![self.words.long_division(digit_rows(working)), self.words.spatial().frame(frame).to_string(), self.words.alignment(alignment)];
        if !divisor.is_empty() {
            parts.push(self.words.divisor(&divisor));
        }
        // Borrows may be marked above the dividend. They are read before it, as they are written.
        self.lines(&rows[..dividend], alignment, &mut parts);
        if let Some(&row) = rows.get(dividend) {
            let digits = self.digits(row, alignment);
            parts.push(self.words.dividend(&digits));
        }
        if !result.is_empty() {
            parts.push(self.words.result(&result));
        }
        self.lines(working, alignment, &mut parts);
        parts.push(self.words.end_long_division().to_string());
        self.phrase(&parts)
    }

    /// The lines of a stack, its groups opened, each at the position layout gives it. Lines waiting
    /// and nodes visited share one bound.
    fn gather(&mut self, nodes: &'a [Node], depth: usize, position: i64, shift: i64, rows: &mut Vec<StackRow<'a>>) {
        for (index, node) in nodes.iter().enumerate() {
            let are_nodes_spent = rows.len() + self.count >= limits::NODES;
            if are_nodes_spent {
                self.leave_out(Limit::Nodes);
            }
            if are_nodes_spent || self.is_too_deep(depth) || self.is_text_spent() {
                break;
            }
            let own = if matches!(node.name.as_str(), "msgroup" | "msrow" | "mscarries" | "msline") { columns(node, "position") } else { 0 };
            let position = position + index as i64 * shift + own;
            if node.name == "msgroup" {
                self.count += 1;
                limits::with_stack(|| self.gather(&node.children, depth + 1, position, columns(node, "shift"), rows));
            } else {
                rows.push(StackRow { node, depth, position });
            }
        }
    }

    /// What stands in each column: a character of an `mn`, an `mglyph` in one, or anything else
    /// whole, an `mstyle` counting as its children.
    fn cells(&mut self, nodes: &'a [Node], depth: usize, point: Option<&'a str>, cells: &mut Vec<Cell>) {
        for node in nodes {
            if self.are_nodes_spent() || self.is_too_deep(depth) || self.is_text_spent() {
                break;
            }
            match node.name.as_str() {
                "mstyle" => {
                    self.count += 1;
                    limits::with_stack(|| self.cells(&node.children, depth + 1, decimal_point(node).or(point), cells));
                }
                "mn" => {
                    self.count += 1;
                    for part in self.token_parts(node, depth) {
                        if part.is_glyph {
                            // A glyph without an `alt` is silent but takes its column.
                            cells.push(Cell { text: part.text, is_number: true, is_point: false });
                            continue;
                        }
                        cells.extend(graphemes(&part.text).map(|character| Cell {
                            text: self.words.spatial().character(character).to_string(),
                            is_number: true,
                            is_point: is_decimal_point(character, point),
                        }));
                    }
                }
                name => {
                    let text = self.element(node, depth);
                    let is_point = node.is_token() && is_decimal_point(&normalized(&unmarked(&node.text), true), point);
                    cells.push(Cell { text: if name == "none" { self.words.blank().to_string() } else { text }, is_number: false, is_point });
                }
            }
        }
    }

    /// A row of digits, each after its column.
    fn digits(&mut self, row: StackRow<'a>, alignment: StackAlignment) -> String {
        let mut cells = Vec::new();
        if row.node.name == "msrow" {
            self.count += 1;
            if row.depth + 1 >= limits::DEPTH {
                if !row.node.children.is_empty() {
                    self.leave_out(Limit::Depth);
                }
                return String::new();
            }
            self.cells(&row.node.children, row.depth + 1, self.decimal_point, &mut cells);
        } else {
            self.cells(std::slice::from_ref(row.node), row.depth, self.decimal_point, &mut cells);
        }
        if cells.is_empty() {
            let is_left_out = self.is_text_spent() || self.count >= limits::NODES || row.depth >= limits::DEPTH;
            return if is_left_out { String::new() } else { self.words.blank().to_string() };
        }
        // A number without a point has it after its last digit.
        let point = cells.iter().position(|cell| cell.is_point).or_else(|| {
            let first = cells.iter().position(|cell| cell.is_number)?;
            Some(first + cells[first..].iter().take_while(|cell| cell.is_number).count())
        });
        let start = alignment.first_column(cells.len() as i64, point, row.position);
        let parts: Vec<String> = cells
            .iter()
            .enumerate()
            .filter(|(_, cell)| !cell.text.is_empty())
            .map(|(index, cell)| self.words.phrase(&[&self.words.column(start + index as i64), &cell.text]))
            .collect();
        self.phrase(&parts)
    }

    /// A divisor, a result or a carry: a number is spelled out, without columns it would share with
    /// the dividend.
    fn operand(&mut self, node: &'a Node, depth: usize, alignment: StackAlignment) -> String {
        match node.name.as_str() {
            "msrow" | "msgroup" | "msline" | "mscarries" | "mstyle" => {
                let mut rows = Vec::new();
                self.gather(std::slice::from_ref(node), depth, 0, 0, &mut rows);
                let mut parts = Vec::new();
                limits::with_stack(|| self.lines(&rows, alignment, &mut parts));
                self.phrase(&parts)
            }
            "mn" | "mscarry" => {
                if !self.takes(depth) {
                    return String::new();
                }
                let mut parts = Vec::new();
                if node.name == "mn" {
                    for part in self.token_parts(node, depth) {
                        parts.push(if part.is_glyph { part.text } else { self.words.phrase(&self.words.spatial().spelled(&part.text)) });
                    }
                } else {
                    for child in &node.children {
                        if self.are_nodes_spent() {
                            break;
                        }
                        parts.push(limits::with_stack(|| self.operand(child, depth + 1, alignment)));
                    }
                }
                self.phrase(&parts)
            }
            _ => self.element(node, depth),
        }
    }

    /// Each line of a stack, the rows of digits numbered.
    fn lines(&mut self, rows: &[StackRow<'a>], alignment: StackAlignment, parts: &mut Vec<String>) {
        let mut number = 0;
        for &row in rows {
            if self.is_too_deep(row.depth) || self.are_nodes_spent() || self.is_text_spent() {
                break;
            }
            match row.node.name.as_str() {
                "msline" => {
                    self.count += 1;
                    let length = columns(row.node, "length").max(0);
                    let line = self.words.line();
                    parts.push(if length == 0 {
                        self.words.phrase(&[line, &self.words.spatial().full_width])
                    } else {
                        // Its ends only: `length` may be any number of columns.
                        let start = alignment.first_column(length, None, row.position);
                        self.words.phrase(&[line, &self.words.column(start), &self.words.column(start + length - 1)])
                    });
                }
                "mscarries" => parts.push(self.carries(row, alignment)),
                _ => {
                    number += 1;
                    let digits = self.digits(row, alignment);
                    if !digits.is_empty() {
                        parts.push(self.words.row(number));
                        parts.push(digits);
                    }
                }
            }
        }
    }

    /// Carries or borrows: MathML does not say which, so both are named, with where each stands.
    fn carries(&mut self, row: StackRow<'a>, alignment: StackAlignment) -> String {
        let node = row.node;
        self.count += 1;
        if row.depth + 1 >= limits::DEPTH {
            if !node.children.is_empty() {
                self.leave_out(Limit::Depth);
            }
            return String::new();
        }
        let start = alignment.first_column(node.children.len() as i64, None, row.position);
        let shared_location = CarryLocation::of(node).unwrap_or(CarryLocation::N);
        let shared_crossout = Crossout::of(node).unwrap_or_default();
        let mut parts = Vec::new();
        for (index, carry) in node.children.iter().enumerate() {
            if self.are_nodes_spent() || self.is_text_spent() {
                break;
            }
            let text = self.operand(carry, row.depth + 1, StackAlignment::DecimalPoint);
            let (is_none, is_carry) = (carry.name == "none", carry.name == "mscarry");
            let is_blank = is_none || is_carry && carry.children.iter().all(|child| child.name == "none");
            if text.is_empty() && !is_blank {
                continue;
            }
            let spatial = self.words.spatial();
            let mut entry = if is_blank { self.words.blank().to_string() } else { text };
            let mut place = "";
            if !is_none {
                place = spatial.location(CarryLocation::of(carry).filter(|_| is_carry).unwrap_or(shared_location));
                let crossout = Crossout::of(carry).filter(|_| is_carry).unwrap_or(shared_crossout);
                let drawn = [crossout.up, crossout.down, crossout.vertical, crossout.horizontal];
                let strikes: Vec<&str> = spatial.strikes.iter().zip(drawn).filter(|(_, drawn)| *drawn).map(|(name, _)| name.as_ref()).collect();
                if !strikes.is_empty() {
                    entry = self.words.phrase(&[&self.words.crossed_out(&entry), &self.words.phrase(&strikes)]);
                }
            }
            parts.push(self.words.phrase(&[&self.words.column(start + index as i64), place, &entry]));
        }
        if parts.is_empty() { String::new() } else { self.words.carries(&self.phrase(&parts)) }
    }
}
