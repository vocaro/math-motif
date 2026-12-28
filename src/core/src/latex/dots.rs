//! The height of `\dots`: centered beside operators and between parenthesized factors, on the
//! baseline elsewhere.

use super::{Parser, symbols::symbol};
use crate::operator::{self, BreakClass, Flags, Form};

/// The most tokens that are looked through for what follows the dots.
const LOOKAHEAD: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Token<'a> {
    Character(char),
    Command(&'a str),
}

/// What a token beside the dots says about their height.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A binary operator, a large operator or an integral.
    Operator,
    Relation,
    /// A comma or semicolon, as in a list.
    Separator,
    Other,
}

/// The first token of `text`, and what is after it.
fn token(text: &str) -> Option<(Token<'_>, &str)> {
    let text = text.trim_start_matches(char::is_whitespace);
    let first = text.chars().next()?;
    let rest = &text[first.len_utf8()..];
    if first != '\\' {
        return Some((Token::Character(first), rest));
    }
    let letters = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
    let length = if letters > 0 { letters } else { rest.chars().next()?.len_utf8() };
    let (name, rest) = rest.split_at(length);
    Some((Token::Command(name), rest))
}

/// Whether `token` says nothing of its own: a space, a brace, or a command that changes only how the
/// token after it looks.
fn is_transparent(token: Token) -> bool {
    match token {
        Token::Character(character) => matches!(character, '{' | '~'),
        Token::Command(name) => matches!(
            name,
            "," | ":" | ";" | "!" | " " | "quad" | "qquad" | "boldsymbol" | "bm" | "displaystyle" | "textstyle"
                | "scriptstyle" | "scriptscriptstyle"
        ),
    }
}

fn kind(token: Token) -> Kind {
    let name = match token {
        Token::Character('+' | '-' | '*') => return Kind::Operator,
        Token::Character('=' | '<' | '>' | ':') => return Kind::Relation,
        Token::Character(',' | ';') => return Kind::Separator,
        Token::Character(_) => return Kind::Other,
        Token::Command(name) => name,
    };
    match name {
        // Ordinary symbols and punctuation, whose characters the dictionary has as operators.
        "backslash" | "bot" | "cdotp" | "colon" | "triangle" => return Kind::Other,
        // Binary operators and relations that the dictionary lacks, or has as something else.
        "bigcirc" | "bmod" | "diamond" => return Kind::Operator,
        "backepsilon" | "blacktriangleleft" | "blacktriangleright" | "frown" | "not" | "smallfrown" | "smallsmile"
        | "smile" | "stackrel" | "xleftarrow" | "xrightarrow" => return Kind::Relation,
        _ => {}
    }
    let Some(node) = symbol(name).filter(|node| node.name == "mo") else { return Kind::Other };
    let entry = operator::entry(&node.text, Form::Infix);
    if entry.flags.contains(Flags::LARGEOP) {
        return Kind::Operator;
    }
    match entry.break_class {
        _ if operator::listed_form(&node.text, Form::Infix) != Some(Form::Infix) => Kind::Other,
        BreakClass::Relation => Kind::Relation,
        BreakClass::Additive | BreakClass::Multiplicative => Kind::Operator,
        _ => Kind::Other,
    }
}

/// `text` from its first token that is not transparent.
fn next(mut text: &str) -> Option<&str> {
    for _ in 0..LOOKAHEAD {
        let (token, rest) = token(text)?;
        if !is_transparent(token) {
            return Some(text);
        }
        text = rest;
    }
    None
}

/// Whether `text` starts with one of two delimiters, a character or a command, by itself or after a
/// command that sizes it: `sizing`, which is `left` or `right`, or `\big` and its relatives.
fn is_delimiter(text: &str, sizing: &str, (characters, command): (&str, &str)) -> bool {
    let Some((mut first, mut rest)) = token(text) else { return false };
    let sized = |name: &str| name == sizing || matches!(name.trim_end_matches(['l', 'r', 'm']), "big" | "Big" | "bigg" | "Bigg");
    if matches!(first, Token::Command(name) if sized(name)) {
        // The delimiter of `\big` can be in braces.
        loop {
            let Some(next) = token(rest) else { return false };
            let braced = first != Token::Character('{') && next.0 == Token::Character('{');
            (first, rest) = next;
            if !braced {
                break;
            }
        }
    }
    match first {
        Token::Character(character) => characters.contains(character),
        Token::Command(name) => command == name,
    }
}

/// Whether a list goes on in `text`, which follows a comma, rather than the formula or clause ending.
fn list_continues(text: &str) -> bool {
    token(text).is_some_and(|(token, _)| match token {
        Token::Character(character) => !matches!(character, '}' | '&' | '$'),
        Token::Command(name) => !matches!(name, "\\" | "end" | "mbox" | "quad" | "qquad" | "right" | "tag" | "text"),
    })
}

impl<'a> Parser<'a> {
    /// Records the atom that starts `text`, and has just been read, as what precedes the next one. A
    /// brace group or a command such as `\textcolor` leaves the last atom inside it, and `\left` its
    /// `\right`.
    pub(super) fn precede(&mut self, text: &'a str) {
        let inner = |token| {
            is_transparent(token) || matches!(token, Token::Command("color" | "left" | "overset" | "textcolor" | "underset"))
        };
        if !token(text).is_some_and(|(token, _)| inner(token)) {
            self.before = text;
        }
    }

    /// Whether `\dots`, which has just been read, is centered: `…` becomes `⋯`. Dots beside an operator
    /// stand for its operands, those after a comma for the items of a list, and those beside a parenthesis
    /// for the factors of a product, as in "(1 − x)(1 − x²)⋯(1 − xⁿ)".
    pub(super) fn centers_dots(&self) -> bool {
        // The dots of "n = …, −1, 0, 1" are in a list, where "a = b = …," ends a formula.
        let after = next(self.rest).unwrap_or_default();
        let in_list = || matches!(token(after), Some((Token::Character(','), rest)) if list_continues(rest));
        let kind_of = |text| token(text).map_or(Kind::Other, |(token, _)| kind(token));
        match kind_of(self.before) {
            Kind::Operator => true,
            Kind::Relation => !in_list(),
            Kind::Separator => false,
            Kind::Other if is_delimiter(self.before, "right", (")]", "rbrack")) => !in_list(),
            Kind::Other => {
                matches!(kind_of(after), Kind::Operator | Kind::Relation) || is_delimiter(after, "left", ("([", "lbrack"))
            }
        }
    }
}
