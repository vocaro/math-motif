//! The Presentation MathML that Content MathML is made into, and the precedence of its operators.

use crate::defaults::{INDEX, WITHIN};
use crate::mathml::Node;

pub(super) const APPLY_FUNCTION: &str = "\u{2061}";
pub(super) const INVISIBLE_TIMES: &str = "\u{2062}";

/// How tightly an expression holds together: one goes without parentheses where the place it is in
/// asks for no more than it has.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) enum Level {
    /// What reaches as far as it can: a quantifier, a function's definition, cases.
    Open,
    /// An implication or an equivalence.
    Implies,
    /// A disjunction.
    Or,
    /// A conjunction.
    And,
    /// An equation or another relation.
    Relation,
    /// A union or another operation on sets.
    Set,
    /// A sum, a difference or a negative number.
    Sum,
    /// A sum, product or integral over a domain, a limit, or a derivative before what it is of.
    Big,
    /// A product.
    Product,
    /// A function before an argument without parentheses, as in sin x, and a negation.
    Function,
    /// A fraction.
    Fraction,
    /// A power, or something else with a mark after it.
    Power,
    /// A token, something in brackets, or a function with its arguments in parentheses.
    Atom,
}

/// What an expression is drawn as.
pub(super) struct Drawn {
    pub node: Node,
    pub level: Level,
    /// The name in the table of the operator that made it, or nothing.
    pub operator: &'static str,
}

impl Drawn {
    pub fn new(node: Node, level: Level) -> Self {
        Drawn { node, level, operator: "" }
    }

    pub fn atom(node: Node) -> Self {
        Self::new(node, Level::Atom)
    }

    pub fn of(self, operator: &'static str) -> Self {
        Drawn { operator, ..self }
    }

    /// The expression where it must hold together at least as `level` does.
    pub fn at(self, level: Level) -> Node {
        if self.level >= level { self.node } else { parenthesized(self.node) }
    }
}

fn token(name: &str, text: impl Into<String>) -> Node {
    Node::new(name).with_text(text)
}

pub(super) fn mi(text: impl Into<String>) -> Node {
    token("mi", text)
}

pub(super) fn mn(text: impl Into<String>) -> Node {
    token("mn", text)
}

pub(super) fn mo(text: impl Into<String>) -> Node {
    token("mo", text)
}

/// An operator before its operand, wherever in a row it stands.
pub(super) fn prefix(text: impl Into<String>) -> Node {
    mo(text).with_attribute("form", "prefix")
}

/// An operator after its operand, likewise.
pub(super) fn postfix(text: impl Into<String>) -> Node {
    mo(text).with_attribute("form", "postfix")
}

pub(super) fn text(text: impl Into<String>) -> Node {
    token("mtext", text)
}

pub(super) fn element(name: &str, children: Vec<Node>) -> Node {
    Node::new(name).with_children(children)
}

/// `children` as a row, unless there is one, which needs none.
pub(super) fn row(mut children: Vec<Node>) -> Node {
    if children.len() == 1 { children.remove(0) } else { element("mrow", children) }
}

/// Whether `node` is a row and nothing more. The numbers of the elements that it is do not count.
pub(super) fn is_plain_row(node: &Node) -> bool {
    node.name == "mrow" && node.attributes.keys().all(|name| name == INDEX || name == WITHIN)
}

/// Adds the element `from` to those that `node` is, where the elements have numbers.
pub(super) fn identify(from: &Node, node: &mut Node) {
    if let Some(index) = from.attributes.get(INDEX) {
        add_numbers(node, INDEX, index);
    }
}

/// Adds `numbers` to the elements of `node` that its attribute `name` lists, inner first.
fn add_numbers(node: &mut Node, name: &str, numbers: &str) {
    match node.attributes.get_mut(name) {
        Some(known) => {
            known.push(' ');
            known.push_str(numbers);
        }
        None => {
            node.attributes.insert(name.to_string(), numbers.to_string());
        }
    }
}

/// The children of `node`, a [plain row](is_plain_row) that is left out. Each is a piece of the
/// elements that the row is.
pub(super) fn released(mut node: Node) -> Vec<Node> {
    let mut children = std::mem::take(&mut node.children);
    for name in [INDEX, WITHIN] {
        if let Some(numbers) = node.attributes.get(name) {
            for child in &mut children {
                add_numbers(child, WITHIN, numbers);
            }
        }
    }
    children
}

/// What `node` adds to a row it is put in: its children, if it is a row and nothing more. That keeps the
/// tree no deeper than it needs to be.
pub(super) fn spread(node: Node) -> Vec<Node> {
    if is_plain_row(&node) { released(node) } else { vec![node] }
}

pub(super) fn fenced(open: &str, content: Node, close: &str) -> Node {
    let mut children = vec![prefix(open).with_attribute("fence", "true")];
    children.extend(spread(content));
    children.push(postfix(close).with_attribute("fence", "true"));
    element("mrow", children)
}

pub(super) fn parenthesized(node: Node) -> Node {
    fenced("(", node, ")")
}

pub(super) fn separator(text: &str) -> Node {
    mo(text).with_attribute("separator", "true")
}

/// `nodes` with a comma between each.
pub(super) fn listed(nodes: Vec<Node>) -> Node {
    let mut children = Vec::with_capacity(nodes.len() * 2);
    for node in nodes {
        if !children.is_empty() {
            children.push(separator(","));
        }
        children.push(node);
    }
    row(children)
}

/// `function` applied to arguments in parentheses.
pub(super) fn call(function: Node, arguments: Vec<Node>) -> Drawn {
    Drawn::atom(element("mrow", vec![function, mo(APPLY_FUNCTION), parenthesized(listed(arguments))]))
}

/// `base` with a script, or two, at its side or under and over it.
pub(super) fn scripted(base: Node, lower: Option<Node>, upper: Option<Node>, limits: bool) -> Node {
    let names = if limits { ["munder", "mover", "munderover"] } else { ["msub", "msup", "msubsup"] };
    match (lower, upper) {
        (Some(lower), Some(upper)) => element(names[2], vec![base, lower, upper]),
        (Some(lower), None) => element(names[0], vec![base, lower]),
        (None, Some(upper)) => element(names[1], vec![base, upper]),
        (None, None) => base,
    }
}

pub(super) fn power(base: Node, exponent: Node) -> Node {
    scripted(base, None, Some(exponent), false)
}

/// The rows of a table, each of its cells.
pub(super) fn table(rows: Vec<Vec<Node>>) -> Node {
    let cell = |node: Node| element("mtd", spread(node));
    element("mtable", rows.into_iter().map(|cells| element("mtr", cells.into_iter().map(cell).collect())).collect())
}

/// The token that `node` begins with, or ends with, in the line it is written on.
fn edge(node: &Node, last: bool) -> &Node {
    let mut node = node;
    loop {
        let inner = match node.name.as_str() {
            "mrow" | "mstyle" if last => node.children.last(),
            "mrow" | "mstyle" | "mfrac" | "msub" | "msup" | "msubsup" => node.children.first(),
            _ => None,
        };
        match inner {
            Some(inner) => node = inner,
            None => return node,
        }
    }
}

/// The width of a thin space.
const THIN_SPACE: &str = "0.1667em";

/// `node` with a thin space before it if it begins with a function's name, which would otherwise run into what
/// is before it: x cos y.
pub(super) fn apart(node: Node) -> Vec<Node> {
    if begins_with_function(&node) {
        let space = Node::new("mspace").with_attribute("width", THIN_SPACE);
        vec![space, node]
    } else {
        vec![node]
    }
}

/// The multiplication sign between two factors.
pub(super) fn times(left: &Node, right: &Node) -> Node {
    if needs_times(left, right) {
        return mo("\u{D7}");
    }
    let sign = mo(INVISIBLE_TIMES);
    if begins_with_function(right) { sign.with_attribute("rspace", THIN_SPACE) } else { sign }
}

/// Whether `node` is a function of more than one letter before its argument.
fn begins_with_function(node: &Node) -> bool {
    node.name == "mrow" && node.children.get(1).is_some_and(|sign| sign.text == APPLY_FUNCTION) && is_word(edge(node, false))
}

fn is_word(node: &Node) -> bool {
    node.name == "mi" && node.text.trim().chars().nth(1).is_some()
}

fn is_number(node: &Node) -> bool {
    node.name == "mn" || node.text.trim_start().starts_with(char::is_numeric)
}

/// Whether a multiplication sign must be seen between two factors, because without one they would read
/// as one number or one word: before a digit, and between names of more than one letter.
fn needs_times(left: &Node, right: &Node) -> bool {
    let next = edge(right, false);
    is_number(next) || is_word(left) && next.name == "mi" || is_word(right) && edge(left, true).name == "mi"
}
