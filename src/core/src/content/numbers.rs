//! `cn`: numbers by their types (MathML 3, 4.2.1).

use crate::mathml::Node;
use crate::semantics::normalized;

use super::build::{Drawn, INVISIBLE_TIMES, Level, element, listed, mi, mn, mo, power, prefix, row, scripted};

/// A number without its sign, and whether that is a minus.
pub(super) struct Number {
    pub negative: bool,
    pub node: Node,
    /// How tightly the number holds together without its sign.
    level: Level,
}

impl Number {
    /// What is drawn as `drawn`, as the part of a number.
    pub fn of(mut drawn: Drawn) -> Self {
        // A negative number is a minus and the number: see `drawn`.
        let node = &drawn.node;
        if drawn.operator == "negative" && node.name == "mrow" && node.attributes.is_empty() && node.children.len() == 2 {
            return Number { negative: true, node: drawn.node.children.remove(1), level: Level::Product };
        }
        Number { negative: false, node: drawn.node, level: drawn.level }
    }

    pub fn drawn(self) -> Drawn {
        if !self.negative {
            return Drawn::new(self.node, self.level);
        }
        Drawn::new(row(vec![prefix("\u{2212}"), self.node]), Level::Sum).of("negative")
    }
}

/// The number written as `text`. One without a digit is a name: `cn` may hold what stands for a number.
pub(super) fn number(text: &str, base: Option<&str>) -> Number {
    let text = normalized(text, true);
    let (negative, digits) = match text.strip_prefix(['-', '\u{2212}']) {
        Some(digits) => (true, digits.trim_start()),
        None => (false, text.as_str()),
    };
    // A sign alone is no number's.
    if negative && digits.is_empty() {
        return Number { negative: false, node: mn(text), level: Level::Atom };
    }
    let is_name = base.is_none() && !digits.contains(char::is_numeric);
    let node = if is_name { mi(digits) } else { mn(digits) };
    match base {
        Some(base) => Number { negative, node: scripted(node, Some(mn(base)), None, false), level: Level::Power },
        None => Number { negative, node, level: Level::Atom },
    }
}

/// `significand` times ten, or the base of the number, to the power of `exponent`.
fn scientific(significand: Number, base: &str, exponent: Number) -> Number {
    let factor = power(mn(base), exponent.drawn().node);
    Number { negative: significand.negative, node: element("mrow", vec![significand.node, mo("\u{D7}"), factor]), level: Level::Product }
}

/// A number in the lexical form of a `double`: "-1E4", "INF".
fn double(text: &str) -> Number {
    let trimmed = text.trim();
    let name = trimmed.trim_start_matches('-');
    if name == "INF" {
        return Number { negative: trimmed.starts_with('-'), node: mi("\u{221E}"), level: Level::Atom };
    }
    match trimmed.split_once(['e', 'E']) {
        Some((significand, exponent)) if [significand, exponent].iter().all(|part| part.contains(|c: char| c.is_ascii_digit())) => {
            scientific(number(significand, None), "10", number(exponent.trim_start_matches('+'), None))
        }
        _ => number(text, None),
    }
}

/// The number of the type `kind` whose parts, between its `sep`s, are `parts`.
pub(super) fn typed(kind: &str, base: Option<&str>, mut parts: Vec<Number>) -> Number {
    let whole = |node, level| Number { negative: false, node, level };
    if parts.len() != 2 {
        if parts.len() == 1 {
            return parts.remove(0);
        }
        return whole(listed(parts.into_iter().map(|part| part.drawn().node).collect()), Level::Open);
    }
    let (second, first) = (parts.remove(1), parts.remove(0));
    match kind {
        "e-notation" => scientific(first, base.unwrap_or("10"), second),
        "rational" => {
            let negative = first.negative;
            Number { negative, node: element("mfrac", vec![first.node, second.drawn().node]), level: Level::Fraction }
        }
        "complex-cartesian" => {
            let sign = mo(if second.negative { "\u{2212}" } else { "+" });
            whole(element("mrow", vec![first.drawn().node, sign, second.node, mo(INVISIBLE_TIMES), mi("i")]), Level::Sum)
        }
        "complex-polar" => polar(first, second.drawn()),
        _ => whole(listed(vec![first.drawn().node, second.drawn().node]), Level::Open),
    }
}

/// The complex number with this magnitude and angle.
fn polar(magnitude: Number, angle: Drawn) -> Number {
    let exponent = element("mrow", vec![mi("i"), mo(INVISIBLE_TIMES), angle.at(Level::Product)]);
    Number { negative: magnitude.negative, node: element("mrow", vec![magnitude.node, mo(INVISIBLE_TIMES), power(mi("e"), exponent)]), level: Level::Product }
}

/// The number of a `cn` of the type `kind` that holds nothing but `text`.
pub(super) fn plain(kind: &str, base: Option<&str>, text: &str) -> Number {
    match kind {
        "double" => double(text),
        "hexdouble" => {
            let digits = text.trim();
            let digits = digits.strip_prefix("0x").unwrap_or(digits);
            Number { negative: false, node: mn(format!("0x{digits}")), level: Level::Atom }
        }
        "constant" => Number { negative: false, node: mi(text), level: Level::Atom },
        _ => number(text, base),
    }
}
