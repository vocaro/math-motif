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
pub use english::English;
pub use flat::{FlatVocabulary, Phrase, Word};
pub use french::French;
pub use german::German;
pub use italian::Italian;
pub use spanish::Spanish;
pub use vocabulary::{Accent, Accents, FurtherAccents, FurtherSymbols, ScriptPosition, SpatialWords, Spoken, Symbols, Vocabulary};

use crate::defaults;
use crate::limits::{self, Limit, TEXT_LENGTH};
use crate::mathml::{GLYPH_MARKER, Node};
use crate::operator::{self, Flags, Form};
use crate::semantics::{
    CarryLocation, Crossout, Fences, LongDivision, StackAlignment, boolean, columns, decimal_point, glyph_alt, has_glyph, is_decimal_point, is_invisible_operator, is_silent, keep_markers, normalized,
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
pub fn read(node: &Node, locale: &str, catalog: &Catalog) -> Reading {
    let (language, words) = catalog.vocabulary(locale);
    // Speech leaves out what is past a bound rather than failing.
    let resolved = defaults::resolve(node);
    let exceeded = resolved.truncated.then_some(Limit::MarkupBytes);
    let mut reader = Reader { words, count: 0, text_length: 0, decimal_point: None, exceeded };
    Reading { text: reader.element(&resolved.root, 0), language: language.to_string(), exceeded_limit: reader.exceeded }
}

struct Reader<'a> {
    words: &'a dyn Vocabulary,
    /// Nodes so far, bounded by [`limits::NODES`].
    count: usize,
    /// UTF-16 units of the markup's text so far, bounded by [`TEXT_LENGTH`].
    text_length: usize,
    /// The `decimalpoint` in effect.
    decimal_point: Option<&'a str>,
    /// The first bound that left something out.
    exceeded: Option<Limit>,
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
    node.is_token() || node.name == "mglyph"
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
        let reading = limits::with_stack(|| match node.name.as_str() {
            "mi" | "mo" => self.token(node, depth, true),
            "mn" | "mtext" | "ms" => self.token(node, depth, false),
            "mglyph" => self.said(glyph_alt(node)),
            "mfrac" => self.fraction(node, depth),
            "msup" => self.superscript(node, depth),
            "msub" => {
                let (base, script) = (self.child(node, 0, depth), self.script(node, 1, depth));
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
            "mtable" => self.table(node, depth),
            "mfenced" => self.fenced(node, depth),
            "mstack" => self.stack(node, depth),
            "mlongdiv" => self.long_division(node, depth),
            "semantics" | "maction" => self.selected(node, depth),
            "mphantom" | "mspace" => String::new(),
            name if is_silent(name) => String::new(),
            _ => self.row(&node.children, depth + 1),
        });
        self.decimal_point = outer;
        reading
    }

    fn child(&mut self, node: &'a Node, index: usize, depth: usize) -> String {
        node.children.get(index).map_or(String::new(), |child| self.element(child, depth + 1))
    }

    /// The child of `node` at `index`, which is a script.
    fn script(&mut self, node: &'a Node, index: usize, depth: usize) -> String {
        node.children.get(index).map_or(String::new(), |script| {
            let reading = self.element(script, depth + 1);
            self.alone(script, reading)
        })
    }

    /// What `script`, read as `reading`, says alone in its place. A "∥" or "⊥" there is the relation, as in the
    /// component of a vector parallel to a line, and a "∘" composes nothing.
    fn alone(&self, script: &Node, reading: String) -> String {
        if reading.is_empty() || script.name == "mi" || script.name == "mn" {
            return reading;
        }
        let Some(token) = simple_operator(script) else { return reading };
        if token.text.contains('∘') && normalized(&token.text, true) == "∘" { "∘".to_string() } else { self.relation(token).unwrap_or(reading) }
    }

    /// The nodes of a row one after the other. A "⊥" between two operands is a relation, and so is a "∥" that
    /// is the only one of its row: two enclose a norm.
    fn row(&mut self, nodes: &'a [Node], depth: usize) -> String {
        let mut parts = Vec::new();
        // The last node that says something, the relation that waits for its right operand, and the "∥"s.
        let mut last: Option<&Node> = None;
        let mut waiting: Option<(usize, String)> = None;
        let (mut bars, mut parallel) = (0, None);
        for node in nodes {
            if self.are_nodes_spent() {
                break;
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
            parts.push(reading);
        }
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
        let (numerator, denominator) = (self.child(node, 0, depth), self.child(node, 1, depth));
        self.words.fraction(&numerator, &denominator, simple)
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
                true => (self.child(base, 0, depth + 1), Some(self.script(base, 1, depth + 1))),
                false => (String::new(), None),
            },
            _ => (self.child(node, 0, depth), None),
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
        let (base, lower) = (self.child(node, 0, depth), self.script(node, 1, depth));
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
            _ => Accent::After(self.words.under("", &self.words.accent(accent, "")).into()),
        })
    }

    /// `base` with the script at `index`, read as `script`, over or under it.
    fn with_script(&self, node: &Node, base: String, index: usize, script: &str, under: bool) -> String {
        if script.is_empty() {
            return base;
        }
        let explicit = boolean(node, if under { "accentunder" } else { "accent" });
        match self.accent(&node.children[index], under, explicit) {
            Some(accent) => self.words.accent(&accent, &base),
            None if under => self.words.under(&base, script),
            None => self.words.over(&base, script),
        }
    }

    fn under_or_over(&mut self, node: &'a Node, depth: usize) -> String {
        let base = self.child(node, 0, depth);
        if node.name == "mover" && node.children.first().is_some_and(is_limit_operator) {
            let exponent = self.exponent(node, 1, depth);
            if exponent.primes > 0 {
                let base = self.primed(base, exponent.primes, None);
                return if exponent.rest.is_empty() { base } else { self.words.over(&base, &exponent.rest) };
            }
            return self.with_script(node, base, 1, &exponent.rest, false);
        }
        let script = self.script(node, 1, depth);
        self.with_script(node, base, 1, &script, node.name == "munder")
    }

    fn under_over(&mut self, node: &'a Node, depth: usize) -> String {
        let (base, lower) = (self.child(node, 0, depth), self.script(node, 1, depth));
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
        let is_accent = |index: usize, under: bool, name: &str| node.children.get(index).is_some_and(|script| self.accent(script, under, boolean(node, name)).is_some());
        if !is_accent(1, true, "accentunder") && !is_accent(2, false, "accent") {
            return self.words.limits(&base, &lower, &upper);
        }
        let base = self.with_script(node, base, 1, &lower, true);
        self.with_script(node, base, 2, &upper, false)
    }

    /// The base, the pairs to its right, then those to its left, each in source order. A `none` is
    /// silent but takes its place in a pair.
    fn multiscripts(&mut self, node: &'a Node, depth: usize) -> String {
        let mut parts = vec![self.child(node, 0, depth)];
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

    fn table(&mut self, node: &'a Node, depth: usize) -> String {
        if let [row] = &node.children[..] {
            if let ("mlabeledtr", [label, equation]) = (row.name.as_str(), &row.children[..]) {
                // An equation with a number, which is read after it.
                self.count += 1;
                let equation = self.element(equation, depth + 2);
                let label = self.element(label, depth + 2);
                return self.phrase(&[equation, ",".to_string(), label]);
            }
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

    fn fenced(&mut self, node: &'a Node, depth: usize) -> String {
        let fences = Fences::of(node);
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
            parts.push(reading);
        }
        parts.push(self.fence(fences.close));
        self.phrase(&parts)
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
