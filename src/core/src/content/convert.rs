//! The walk over a tree with Content MathML, and what each construction becomes.

use std::collections::{HashMap, HashSet};

use crate::defaults::{INDEX, presentation_annotation};
use crate::limits::{self, Limit};
use crate::mathml::Node;
use crate::semantics::{is_content_encoding, is_markup_annotation, is_silent, shown_index};

use super::build::{
    APPLY_FUNCTION, Drawn, INVISIBLE_TIMES, Level, apart, call, element, fenced, identify, is_plain_row, listed, mi, mn, mo, parenthesized, postfix, power,
    prefix, row, scripted, separator, spread, table, text, times,
};
use super::words::{Vocabulary, Words};
use super::{Language, is_content};
use super::numbers::{self, Number};
use super::operators::{self, Kind, Operator};

const MINUS: &str = "\u{2212}";

/// The attributes of a content element that go to what is drawn for it: those that say where it is and
/// where it leads, and its colors.
const CARRIED: [&str; 4] = ["id", "href", "mathcolor", "mathbackground"];

/// Elements that the conversion may visit, each counted with its children: `share` may draw one many
/// times. A formula within [`limits::NODES`] takes at most half.
const WORK: usize = 4 * limits::NODES;

/// `root` as Presentation MathML, and the bound that what is left out of it is past.
pub(super) fn convert(root: &Node, language: Language) -> (Node, Option<Limit>) {
    let mut converter = Converter { root, language, vocabulary: None, elements: None, work: 0, bytes: 0, exceeded: None, open: Vec::new(), shared: 0, ids: HashSet::new() };
    let drawn = converter.draw(root, 0);
    (drawn.node, converter.exceeded)
}

struct Converter<'a> {
    root: &'a Node,
    language: Language<'a>,
    /// The languages of the formula, once an element needs words.
    vocabulary: Option<Vocabulary>,
    /// The elements by `id`, once a `share` has asked for one.
    elements: Option<HashMap<&'a str, &'a Node>>,
    /// What was spent of [`WORK`], and of [`limits::MARKUP_BYTES`] on text and attributes.
    work: usize,
    bytes: usize,
    exceeded: Option<Limit>,
    /// The elements being drawn, one in another.
    open: Vec<&'a Node>,
    /// How many of those are what a `share` stands for.
    shared: usize,
    /// The `id`s of what is drawn. What is drawn in several places, such as the sign of a sum, has its
    /// `id` in the first.
    ids: HashSet<&'a str>,
}

/// What an `apply`, a `bind` or a constructor holds after its operator: its arguments, its `bvar`s, and
/// what its qualifiers hold.
#[derive(Default)]
struct Parts<'a> {
    arguments: Vec<&'a Node>,
    variables: Vec<&'a Node>,
    lower: Vec<&'a Node>,
    upper: Vec<&'a Node>,
    conditions: Vec<&'a Node>,
    domains: Vec<&'a Node>,
    degrees: Vec<&'a Node>,
    bases: Vec<&'a Node>,
    centers: Vec<&'a Node>,
}

impl<'a> Parts<'a> {
    /// The parts among `children`. A qualifier that an operator of the kind `kind` has no use for is one
    /// of its arguments, so that nothing written is left out.
    fn of(children: &'a [Node], kind: Option<Kind>) -> Self {
        let mut parts = Parts::default();
        for child in children {
            let list = match child.name.as_str() {
                "bvar" => {
                    parts.variables.push(child);
                    continue;
                }
                "lowlimit" => &mut parts.lower,
                "uplimit" => &mut parts.upper,
                "condition" => &mut parts.conditions,
                "domainofapplication" => &mut parts.domains,
                "degree" if matches!(kind, Some(Kind::Root | Kind::Moment | Kind::Derivative | Kind::PartialDerivative)) => &mut parts.degrees,
                "logbase" if kind == Some(Kind::Logarithm) => &mut parts.bases,
                "momentabout" if kind == Some(Kind::Moment) => &mut parts.centers,
                "declare" => continue,
                _ => {
                    parts.arguments.push(child);
                    continue;
                }
            };
            list.extend(&child.children);
        }
        parts
    }

    /// Whether the arguments are an expression that ranges over something.
    fn has_domain(&self) -> bool {
        !self.variables.is_empty() || self.has_range()
    }

    /// Whether anything says what it ranges over.
    fn has_range(&self) -> bool {
        !(self.lower.is_empty() && self.upper.is_empty() && self.conditions.is_empty() && self.domains.is_empty())
    }

    /// The same range, of nothing yet.
    fn range(&self) -> Self {
        Parts { lower: self.lower.clone(), upper: self.upper.clone(), conditions: self.conditions.clone(), domains: self.domains.clone(), ..Parts::default() }
    }

    /// Puts what holds for the members of a set in the place of the set, where it is said of variables
    /// with the same names: {x \u{2208} R | x > 0} for x is x \u{2208} R, x > 0.
    fn open_sets(&mut self) {
        for index in 0..self.domains.len() {
            while let Some((operator, [set, function])) = application(self.domains[index]) {
                let Some(function) = function_parts(function).filter(|_| matches!(operator.kind, Kind::SuchThat(..))) else { break };
                if function.has_range() || self.variables.is_empty() || !are_same_names(self.names(), function.names()) {
                    break;
                }
                self.domains[index] = set;
                self.conditions.extend(function.arguments);
            }
        }
    }

    /// Puts the parts of a function that is the last argument in its place, as a `bvar` and an expression
    /// say the same as a function: Strict Content MathML has only the latter.
    fn open_function(&mut self) {
        let Some(function) = self.arguments.last().and_then(|last| function_parts(last)) else { return };
        if function.arguments.len() != 1 || function.variables.is_empty() {
            return;
        }
        self.arguments.pop();
        self.arguments.extend(function.arguments);
        self.variables.extend(function.variables);
        self.lower.extend(function.lower);
        self.upper.extend(function.upper);
        self.conditions.extend(function.conditions);
        self.domains.extend(function.domains);
    }

    /// The elements that name the variables.
    fn names(&self) -> impl Iterator<Item = &'a Node> {
        self.variables.iter().flat_map(|variable| variable_names(variable))
    }
}

/// The text of `node`, if it is a name and nothing more.
fn plain_name(node: &Node) -> Option<&str> {
    if node.name == "ci" && node.children.is_empty() { Some(node.text.trim()) } else { None }
}

/// Whether both are the same names in the same order, and nothing but names.
fn are_same_names<'a>(first: impl Iterator<Item = &'a Node>, second: impl Iterator<Item = &'a Node>) -> bool {
    let first: Option<Vec<&str>> = first.map(plain_name).collect();
    first.is_some() && first == second.map(plain_name).collect()
}

/// What a `bvar` names: one element, or more where it is not valid.
fn variable_names(variable: &Node) -> impl Iterator<Item = &Node> {
    variable.children.iter().filter(|child| child.name != "degree")
}

/// The operator that a `semantics` says its `ci` stands for. Strict Content MathML has no other place for what
/// is no symbol of a content dictionary (MathML 3, 4.6): a `ci` "tendsto" with `<tendsto type="above"/>`.
fn annotated_operator(node: &Node) -> Option<&Node> {
    let shown = shown_index(node)?;
    plain_name(&node.children[shown])?;
    let is_content_markup = |annotation: &&Node| {
        is_markup_annotation(&annotation.name) && !annotation.children.is_empty() && annotation.attributes.get("encoding").is_some_and(|encoding| is_content_encoding(encoding))
    };
    match node.children[shown + 1..].iter().find(is_content_markup)?.children.as_slice() {
        [only] if is_content(&only.name) && only.children.is_empty() && operators::of_element(&only.name).is_some_and(|operator| !is_constructor(operator.kind)) => Some(only),
        _ => None,
    }
}

/// What `node` is through a `semantics` that shows its child, and through `fn`, which only says that a
/// function is in it.
fn unwrapped(node: &Node) -> &Node {
    let mut node = node;
    for _ in 0..limits::DEPTH {
        let inner = match node.name.as_str() {
            "semantics" if presentation_annotation(node).is_none() => {
                annotated_operator(node).or_else(|| shown_index(node).map(|index| &node.children[index]))
            }
            "fn" if node.children.len() == 1 => node.children.first(),
            _ => None,
        };
        match inner {
            Some(inner) => node = inner,
            None => break,
        }
    }
    node
}

/// The operator that `node` is the symbol of: an empty element, or a `csymbol` of a content dictionary.
fn operator(node: &Node) -> Option<&'static Operator> {
    if node.name != "csymbol" {
        let operator = if is_content(&node.name) { operators::of_element(&node.name) } else { None };
        // A constructor with something in it is a value, which may be a function: (x \u{21A6} x + 1)(2).
        return operator.filter(|operator| node.children.is_empty() || !is_constructor(operator.kind));
    }
    if !node.children.is_empty() {
        return None;
    }
    if let Some(dictionary) = node.attributes.get("cd") {
        return operators::of_symbol(dictionary.trim(), node.text.trim());
    }
    // "http://www.openmath.org/cd/arith1#plus" says the same (4.2.3.2).
    let (dictionary, symbol) = node.attributes.get("definitionURL")?.trim().rsplit_once('#')?;
    let (folder, dictionary) = dictionary.rsplit_once('/')?;
    if folder.ends_with("/cd") { operators::of_symbol(dictionary, symbol) } else { None }
}

/// What `node` applies, and to what: an `apply`, a `bind` or a constructor.
fn application(node: &Node) -> Option<(&'static Operator, &[Node])> {
    let node = unwrapped(node);
    match node.name.as_str() {
        "apply" | "bind" | "reln" => {
            let (first, rest) = node.children.split_first()?;
            Some((operator(unwrapped(first))?, rest))
        }
        "interval" | "lambda" | "list" | "matrixrow" | "piece" | "otherwise" => Some((operators::of_element(&node.name)?, &node.children)),
        _ => None,
    }
}

/// The parts of `node`, where it is a function written with `lambda`.
fn function_parts(node: &Node) -> Option<Parts<'_>> {
    let (operator, rest) = application(node)?;
    (operator.kind == Kind::Lambda).then(|| Parts::of(rest, None))
}

/// The two ends of `node`, where it is an interval.
fn interval_ends(node: &Node) -> Option<[&Node; 2]> {
    let (operator, rest) = application(node)?;
    match (operator.kind, rest) {
        (Kind::Interval(..), [first, last]) => Some([first, last]),
        _ => None,
    }
}

/// The text of `token` and the elements in it, in the order they are written.
enum Piece<'a> {
    Text(&'a str),
    Element(&'a Node),
}

fn pieces(token: &Node) -> Vec<Piece<'_>> {
    let mut result = Vec::with_capacity(2 * token.children.len() + 1);
    let mut start = 0;
    for child in &token.children {
        // A host may say any place, and one that says none means the end.
        let mut end = child.token_text_offset.unwrap_or(token.text.len()).clamp(start, token.text.len());
        while !token.text.is_char_boundary(end) {
            end -= 1;
        }
        result.push(Piece::Text(&token.text[start..end]));
        result.push(Piece::Element(child));
        start = end;
    }
    result.push(Piece::Text(&token.text[start..]));
    result.retain(|piece| !matches!(piece, Piece::Text(text) if text.trim().is_empty()));
    result
}

/// Whether the first of `children` is a bracket that the last closes.
fn is_bracketed(children: &[Node]) -> bool {
    let [first, inner @ .., last] = children else { return false };
    let (open, close) = (first.text.trim(), last.text.trim());
    let is_pair = matches!((open, close), ("(", ")") | ("[", "]") | ("{", "}") | ("|", "|") | ("\u{2016}", "\u{2016}") | ("\u{27E8}", "\u{27E9}") | ("\u{230A}", "\u{230B}") | ("\u{2308}", "\u{2309}"));
    let mut depth = 0;
    is_pair && [first, last].iter().all(|bracket| bracket.name == "mo") && inner.iter().filter(|child| child.name == "mo").all(|child| {
        // One that closes the first before the end, as in (a) + (b).
        let text = child.text.trim();
        depth += i32::from(text == open) - i32::from(text == close);
        depth >= 0 && (open != close || text != open)
    })
}

/// How tightly the Presentation MathML `node` holds together, as far as its elements show.
fn level(node: &Node) -> Level {
    match node.name.as_str() {
        "mfrac" => Level::Fraction,
        "msub" | "msup" | "msubsup" | "mmultiscripts" => Level::Power,
        "mrow" | "mstyle" | "mpadded" | "mphantom" | "math" => match node.children.as_slice() {
            [] => Level::Atom,
            [only] => level(only),
            children if is_bracketed(children) => Level::Atom,
            children if children.iter().any(|child| child.name == "mo" && !matches!(child.text.trim(), APPLY_FUNCTION | INVISIBLE_TIMES)) => Level::Open,
            _ => Level::Product,
        },
        _ => Level::Atom,
    }
}

/// The whole number that `node` is, if it is one.
fn integer(node: &Node) -> Option<usize> {
    if node.name == "mn" { node.text.trim().parse().ok() } else { None }
}

impl<'a> Converter<'a> {
    // MARK: Bounds

    /// Counts `node` against the bounds. Once they are passed nothing more is drawn.
    fn spend(&mut self, node: &Node) -> bool {
        self.work += 1 + node.children.len();
        self.spend_bytes(node.text.len() + node.attributes.iter().filter(|(name, _)| *name != INDEX).map(|(name, value)| name.len() + value.len()).sum::<usize>());
        if self.work > WORK {
            self.exceeded.get_or_insert(Limit::Nodes);
        }
        self.exceeded.is_none()
    }

    fn spend_bytes(&mut self, count: usize) {
        self.bytes += count;
        if self.bytes > limits::MARKUP_BYTES {
            self.exceeded.get_or_insert(Limit::MarkupBytes);
        }
    }

    // MARK: Elements

    /// What `node` is drawn as, whatever kind of element it is.
    fn draw(&mut self, node: &'a Node, depth: usize) -> Drawn {
        if depth >= limits::DEPTH {
            self.exceeded.get_or_insert(Limit::Depth);
        }
        if self.exceeded.is_some() || !self.spend(node) {
            return Drawn::atom(Node::new("mrow"));
        }
        self.open.push(node);
        let drawn = limits::with_stack(|| if is_content(&node.name) { self.content(node, depth + 1) } else { self.presentation(node, depth + 1) });
        self.open.pop();
        drawn
    }

    fn draw_all(&mut self, nodes: &[&'a Node], depth: usize) -> Vec<Node> {
        if self.exceeded.is_some() {
            return Vec::new();
        }
        // One among others needs what separates it from them to be seen.
        let level = if nodes.len() > 1 { Level::Implies } else { Level::Open };
        nodes.iter().map(|node| self.draw(node, depth).at(level)).collect()
    }

    /// What `nodes`, qualifiers, hold, with commas between.
    fn draw_within(&mut self, nodes: &[&'a Node], depth: usize) -> Drawn {
        match nodes {
            [node] => self.draw(node, depth),
            _ => Drawn::new(listed(self.draw_all(nodes, depth)), Level::Open),
        }
    }

    /// Whether what is drawn for `node` has its `id`: where it is written, and not where a `share` leads to
    /// it, and once.
    fn has_id(&mut self, node: &'a Node) -> bool {
        self.shared == 0 && node.attributes.get("id").is_some_and(|id| self.ids.insert(id))
    }

    /// `node` with what a content element carries over to what it is drawn as.
    fn carry(&mut self, from: &'a Node, mut node: Node) -> Node {
        if from.attributes.is_empty() {
            return node;
        }
        identify(from, &mut node);
        let has_id = self.has_id(from);
        // Where a `share` leads is no link.
        let carried = |name: &str| if name == "id" && !has_id || name == "href" && from.name == "share" { None } else { from.attributes.get(name) };
        if !CARRIED.iter().any(|name| carried(name).is_some()) {
            return node;
        }
        if CARRIED.iter().any(|name| node.attributes.contains_key(*name)) {
            node = element("mrow", vec![node]);
        }
        let mut bytes = 0;
        for name in CARRIED {
            if let Some(value) = carried(name) {
                bytes += value.len();
                node.attributes.insert(name.to_string(), value.clone());
            }
        }
        self.spend_bytes(bytes);
        node
    }

    /// An element of Presentation MathML, with what is in it converted.
    fn presentation(&mut self, node: &'a Node, depth: usize) -> Drawn {
        if node.name == "semantics" {
            let drawn = if let Some(index) = presentation_annotation(node) {
                let children = node.children[index].children.iter().map(|child| self.draw(child, depth).node).collect();
                let mut annotation = row(children);
                identify(&node.children[index], &mut annotation);
                let level = level(&annotation);
                Drawn::new(annotation, level)
            } else if let Some(index) = shown_index(node) {
                self.draw(&node.children[index], depth)
            } else {
                Drawn::atom(Node::new("mrow"))
            };
            return Drawn { node: self.carry(node, drawn.node), ..drawn };
        }
        let mut result = Node::new(node.name.clone()).with_text(node.text.clone());
        result.attributes = node.attributes.clone();
        result.token_text_offset = node.token_text_offset;
        if !self.has_id(node) {
            result.attributes.remove("id");
        }
        if node.is_token() {
            result.children = node.children.clone();
        } else if !is_silent(&node.name) {
            result.children = node.children.iter().map(|child| self.draw(child, depth).node).collect();
        }
        let level = level(&result);
        Drawn::new(result, level)
    }

    fn content(&mut self, node: &'a Node, depth: usize) -> Drawn {
        let drawn = match node.name.as_str() {
            "apply" | "bind" | "reln" => self.application(node, depth),
            "ci" | "csymbol" => match operator(node) {
                Some(operator) => self.symbol(operator, node),
                None => self.identifier(node, depth),
            },
            "cn" => self.number(node, depth),
            "cs" => Drawn::atom(Node::new("ms").with_text(node.text.replace([' ', '\t', '\n', '\r'], "\u{A0}"))),
            "cerror" => self.error(node, depth),
            "share" => self.shared(node, depth),
            "bvar" => self.variable(node, depth),
            "cbytes" | "declare" | "sep" => Drawn::atom(Node::new("mrow")),
            name => match operators::of_element(name) {
                Some(operator) if is_constructor(operator.kind) => self.applied(operator, node, &node.children, depth),
                Some(operator) => self.symbol(operator, node),
                // A qualifier apart from what it qualifies, or `fn`.
                None => self.draw_within(&node.children.iter().collect::<Vec<_>>(), depth),
            },
        };
        Drawn { node: self.carry(node, drawn.node), ..drawn }
    }

    /// Keep a sign or an international name as it is. The language belongs to the operator, which
    /// can have a tag of its own inside the application. Only speech expands the abbreviations.
    fn name(&mut self, operator: &'static Operator, from: &Node) -> &'static str {
        let spoken = matches!(self.language, Language::Spoken(_));
        let mut words = || self.words(from);
        match operator.name() {
            "true" => words().truth,
            "false" => words().falsehood,
            "domain" => words().domain,
            "codomain" => words().codomain,
            "image" => words().image,
            "median" => words().median,
            "mode" => words().mode,
            "gcd" => if spoken { words().gcd.1 } else { words().gcd.0 },
            "lcm" => if spoken { words().lcm.1 } else { words().lcm.0 },
            _ => operator.text,
        }
    }

    /// An operator that is not applied to anything.
    fn symbol(&mut self, operator: &'static Operator, from: &Node) -> Drawn {
        let name = self.name(operator, from);
        let is_number = name.starts_with(|c: char| c.is_ascii_digit());
        Drawn::atom(if is_number { mn(name) } else { mi(name) }).of(operator.name())
    }

    /// `ci` and `csymbol`: a name, or Presentation MathML that stands for one.
    fn identifier(&mut self, node: &'a Node, depth: usize) -> Drawn {
        let mut only = Level::Atom;
        let parts: Vec<Node> = pieces(node)
            .into_iter()
            .map(|piece| match piece {
                Piece::Text(text) => mi(text),
                Piece::Element(child) => {
                    let drawn = self.draw(child, depth);
                    only = drawn.level;
                    drawn.node
                }
            })
            .collect();
        // It is one name whatever it is drawn as, but a script on another script needs parentheses.
        let level = if parts.len() == 1 && only == Level::Power { Level::Power } else { Level::Atom };
        Drawn::new(if parts.is_empty() { mi("") } else { row(parts) }, level)
    }

    fn number(&mut self, node: &'a Node, depth: usize) -> Drawn {
        let kind = node.attributes.get("type").map_or("real", |kind| kind.trim());
        let base = node.attributes.get("base").map(|base| base.trim()).filter(|&base| !base.is_empty() && base != "10");
        let mut parts = vec![Vec::new()];
        for piece in pieces(node) {
            match piece {
                Piece::Element(child) if child.name == "sep" => parts.push(Vec::new()),
                piece => parts.last_mut().expect("there is a part before the first `sep`").push(piece),
            }
        }
        let has_one = parts.len() == 1;
        let parts = parts
            .into_iter()
            .map(|part| match part.as_slice() {
                [] => numbers::number("", None),
                [Piece::Text(text)] if has_one => numbers::plain(kind, base, text),
                [Piece::Text(text)] => numbers::number(text, base.filter(|_| kind != "e-notation")),
                [Piece::Element(child)] => Number::of(self.draw(child, depth)),
                _ => {
                    let children = part.iter().map(|piece| match piece {
                        Piece::Text(text) => mn(*text),
                        Piece::Element(child) => self.draw(child, depth).node,
                    });
                    Number::of(Drawn::atom(row(children.collect())))
                }
            })
            .collect();
        numbers::typed(kind, base, parts).drawn()
    }

    /// A `bvar` apart from what binds it.
    fn variable(&mut self, node: &'a Node, depth: usize) -> Drawn {
        let names: Vec<_> = variable_names(node).collect();
        let degrees: Vec<_> = node.children.iter().filter(|child| child.name == "degree").collect();
        let name = self.draw_within(&names, depth);
        if degrees.is_empty() {
            return name;
        }
        Drawn::new(power(name.at(Level::Atom), self.draw_within(&degrees, depth).node), Level::Power)
    }

    /// `cerror`: its symbol, then what is wrong (4.2.9).
    fn error(&mut self, node: &'a Node, depth: usize) -> Drawn {
        let mut children = Vec::new();
        if let Some((first, rest)) = node.children.split_first() {
            let is_name = first.name == "csymbol" && first.children.is_empty();
            let colon = if rest.is_empty() { "" } else { ":\u{A0}" };
            if is_name {
                self.spend(first);
                let mut name = text(format!("{}{colon}", first.text.trim()));
                identify(first, &mut name);
                children.push(name);
            } else {
                children.push(self.draw(first, depth).node);
                children.push(text(colon));
            }
            children.push(listed(self.draw_all(&rest.iter().collect::<Vec<_>>(), depth)));
        }
        Drawn::atom(element("merror", children))
    }

    /// `share`: the element that it leads to (4.2.7), or where it leads if that is not in the formula or
    /// is around the `share` itself.
    fn shared(&mut self, node: &'a Node, depth: usize) -> Drawn {
        let reference = node.attributes.get("href").or_else(|| node.attributes.get("src")).map_or("", |reference| reference.trim());
        let root = self.root;
        let elements = self.elements.get_or_insert_with(|| {
            let (mut elements, mut pending) = (HashMap::new(), vec![root]);
            while let Some(node) = pending.pop() {
                if let Some(id) = node.attributes.get("id").filter(|id| !id.is_empty()) {
                    elements.entry(id.as_str()).or_insert(node);
                }
                pending.extend(node.children.iter().rev());
            }
            elements
        });
        let target = reference.strip_prefix('#').and_then(|id| elements.get(id).copied());
        match target.filter(|&target| !self.open.iter().any(|&open| std::ptr::eq(open, target))) {
            Some(target) => {
                self.shared += 1;
                let drawn = self.draw(target, depth);
                self.shared -= 1;
                drawn
            }
            None => Drawn::atom(text(reference)),
        }
    }

    // MARK: Applications

    fn application(&mut self, node: &'a Node, depth: usize) -> Drawn {
        let Some((first, rest)) = node.children.split_first() else { return Drawn::atom(Node::new("mrow")) };
        if let Some(operator) = operator(unwrapped(first)).filter(|operator| operator.kind != Kind::Constant) {
            return self.applied(operator, first, rest, depth);
        }
        let parts = Parts::of(rest, None);
        if is_applied_to_its_variables(first, &parts) {
            return self.draw(first, depth);
        }
        let mut function = self.draw(first, depth).at(Level::Power);
        if node.name == "bind" {
            let mut children = vec![function];
            if let Some(domain) = self.domain(&parts, depth) {
                children.extend([domain, separator(".")]);
            }
            children.push(self.draw_within(&parts.arguments, depth).node);
            return Drawn::new(element("mrow", children), Level::Open);
        }
        if let Some(domain) = self.domain(&parts, depth) {
            function = scripted(function, Some(domain), None, false);
        }
        call(function, self.draw_all(&parts.arguments, depth))
    }

    /// An operator's text with what its element, `from`, carries.
    fn sign(&mut self, from: &'a Node, sign: Node) -> Node {
        let inner = unwrapped(from);
        let sign = if is_constructor_name(&inner.name) { sign } else { self.carry(inner, sign) };
        if std::ptr::eq(inner, from) { sign } else { self.carry(from, sign) }
    }

    /// `operator`, whose symbol is `from`, applied to what `rest` holds.
    fn applied(&mut self, operator: &'static Operator, from: &'a Node, rest: &'a [Node], depth: usize) -> Drawn {
        let mut parts = Parts::of(rest, Some(operator.kind));
        let is_strict = unwrapped(from).name == "csymbol";
        if matches!(operator.kind, Kind::Series | Kind::Integral | Kind::Derivative | Kind::PartialDerivative | Kind::Limit) {
            parts.open_function();
        }
        parts.open_sets();
        let count = parts.arguments.len();
        let drawn = match operator.kind {
            Kind::Series => Some(self.series(operator.text, from, &mut parts, depth)),
            Kind::Infix { large, .. } if parts.has_domain() && !large.is_empty() => Some(self.series(large, from, &mut parts, depth)),
            Kind::Plus if parts.has_domain() => Some(self.series("\u{2211}", from, &mut parts, depth)),
            Kind::Times if parts.has_domain() => Some(self.series("\u{220F}", from, &mut parts, depth)),
            Kind::Integral => Some(self.integral(from, &mut parts, depth)),
            Kind::Derivative | Kind::PartialDerivative if count > 0 => self.derivative(operator, from, &mut parts, depth),
            Kind::Limit => Some(self.limit(from, &mut parts, depth)),
            Kind::Quantifier if count > 0 || parts.has_domain() => Some(self.quantifier(operator, from, &parts, depth)),
            Kind::Lambda => Some(self.function(&parts, depth)),
            Kind::Extreme | Kind::Named | Kind::Variance if parts.has_domain() => {
                let mut name = mi(self.name(operator, unwrapped(from)));
                if operator.kind == Kind::Variance {
                    name = power(mi("\u{3C3}"), mn("2"));
                }
                let name = self.sign(from, name);
                let members = self.builder("{", &parts, "}", depth);
                Some(Drawn::new(element("mrow", vec![name, mo(APPLY_FUNCTION), members]), Level::Atom))
            }
            Kind::Fence(open, close) if parts.has_domain() => Some(Drawn::atom(self.builder(open, &parts, close, depth))),
            Kind::Interval(open, close) => {
                let (open, close) = match from.attributes.get("closure").map(|closure| closure.trim()) {
                    Some("open") => ("(", ")"),
                    Some("open-closed") => ("(", "]"),
                    Some("closed-open") => ("[", ")"),
                    Some("closed") => ("[", "]"),
                    _ => (open, close),
                };
                Some(Drawn::atom(self.builder(open, &parts, close, depth)))
            }
            Kind::Collection(open, close) => Some(Drawn::atom(self.builder(open, &parts, close, depth))),
            Kind::Vector if parts.has_domain() => Some(Drawn::atom(self.builder("(", &parts, ")", depth))),
            Kind::Vector => {
                let rows = self.draw_each(&parts.arguments, depth).into_iter().map(|cell| vec![cell]).collect();
                Some(Drawn::atom(parenthesized(table(rows))))
            }
            Kind::Matrix => Some(self.matrix(&parts, depth)),
            Kind::MatrixRow if parts.has_domain() => Some(Drawn::atom(self.builder("(", &parts, ")", depth))),
            Kind::MatrixRow => Some(Drawn::atom(parenthesized(table(vec![self.draw_each(&parts.arguments, depth)])))),
            Kind::Piecewise => Some(self.piecewise(&parts, depth)),
            Kind::Piece | Kind::Otherwise => {
                // A case that is in no `piecewise` is the element being drawn.
                let words = self.words(self.open.last().copied().unwrap_or(self.root));
                let cells = self.piece(operator.kind, words, &parts.arguments, depth);
                Some(Drawn::new(element("mrow", cells), Level::Open))
            }
            // Over a domain there is only the general form of what is left.
            _ if parts.has_domain() => None,
            _ => self.simple(operator, from, &parts, is_strict, depth),
        };
        drawn.map_or_else(|| self.called(operator, from, &parts, depth), |drawn| if drawn.operator.is_empty() { drawn.of(operator.name()) } else { drawn })
    }

    /// `operator` as a function of its arguments, whatever they are: how it is drawn where it is given
    /// what it does not take.
    fn called(&mut self, operator: &'static Operator, from: &'a Node, parts: &Parts<'a>, depth: usize) -> Drawn {
        let symbol = self.symbol(operator, unwrapped(from)).node;
        let mut symbol = self.sign(from, symbol);
        if let Some(domain) = self.domain(parts, depth) {
            symbol = scripted(symbol, Some(domain), None, false);
        }
        if parts.arguments.is_empty() {
            return Drawn::atom(symbol);
        }
        call(symbol, self.draw_all(&parts.arguments, depth))
    }

    /// The operators that take nothing but arguments, where they have as many as they take.
    fn simple(&mut self, operator: &'static Operator, from: &'a Node, parts: &Parts<'a>, is_strict: bool, depth: usize) -> Option<Drawn> {
        let arguments = parts.arguments.as_slice();
        Some(match (operator.kind, arguments) {
            // Members of the same set. A row of signs would say that the first is a member of the second.
            (Kind::Infix { .. }, [members @ .., set]) if members.len() > 1 && matches!(operator.name(), "in" | "notin") => {
                let mut children = Vec::with_capacity(2 * members.len() + 1);
                for member in members {
                    if !children.is_empty() {
                        children.push(separator(","));
                    }
                    children.push(self.draw(member, depth).at(Level::Set));
                }
                children.push(self.sign(from, mo(operator.text).with_attribute("form", "infix")));
                children.push(self.draw(set, depth).at(Level::Set));
                Drawn::new(element("mrow", children), Level::Relation)
            }
            (Kind::Infix { level, associative, .. }, [_, _, ..]) => self.chain(operator, level, associative, from, arguments, depth),
            (Kind::Plus, [_, _, ..]) => self.sum(from, arguments, depth),
            (Kind::Minus, [only]) => {
                let sign = self.sign(from, prefix(MINUS));
                let operand = self.draw(only, depth);
                let name = if operand.level >= Level::Product { "negative" } else { "negated" };
                Drawn::new(element("mrow", vec![sign, operand.at(Level::Big)]), Level::Sum).of(name)
            }
            (Kind::Minus, [first, second]) => {
                let first = self.draw(first, depth).at(Level::Sum);
                let sign = self.sign(from, mo(MINUS));
                let second = self.draw(second, depth);
                let (result, level) = if second.operator == "piecewise" { (Level::Open, Level::Open) } else { (Level::Sum, Level::Big) };
                Drawn::new(element("mrow", vec![first, sign, second.at(level)]), result)
            }
            (Kind::Times, [_, _, ..]) => self.product(from, arguments, depth),
            (Kind::Divide, [first, second]) => {
                Drawn::new(element("mfrac", vec![self.draw(first, depth).node, self.draw(second, depth).node]), Level::Fraction)
            }
            (Kind::Power, [base, exponent]) => {
                Drawn::new(power(self.draw(base, depth).at(Level::Atom), self.draw(exponent, depth).node), Level::Power)
            }
            (Kind::Root, [radicand, degrees @ ..]) if degrees.len() < 2 => {
                let radicand = self.draw(radicand, depth).node;
                let degrees = if degrees.is_empty() { parts.degrees.as_slice() } else { degrees };
                let index = if degrees.is_empty() { None } else { Some(self.draw_within(degrees, depth).node) };
                Drawn::atom(match index.filter(|index| integer(index) != Some(2)) {
                    Some(index) => element("mroot", vec![radicand, index]),
                    None => element("msqrt", spread(radicand)),
                })
            }
            (Kind::Quotient, [first, second]) => {
                let (first, second) = (self.draw(first, depth).at(Level::Product), self.draw(second, depth).at(Level::Fraction));
                Drawn::atom(fenced("\u{230A}", element("mrow", vec![first, mo("/"), second]), "\u{230B}"))
            }
            (Kind::Factorial, [only]) => {
                let operand = self.draw(only, depth).at(Level::Atom);
                let sign = self.sign(from, postfix("!"));
                Drawn::new(element("mrow", vec![operand, sign]), Level::Power)
            }
            (Kind::Exponential, [only]) => {
                let base = self.sign(from, mi("e"));
                Drawn::new(power(base, self.draw(only, depth).node), Level::Power)
            }
            (Kind::Fence(open, close), [_, others @ ..]) if others.is_empty() || operator.element == "mean" => {
                Drawn::atom(fenced(open, listed(self.draw_all(arguments, depth)), close))
            }
            (Kind::Function | Kind::Extreme, [only]) => {
                let name = self.sign(from, mi(operator.text));
                let argument = self.draw(only, depth);
                if operator.kind == Kind::Function {
                    return Some(function_of(name, argument));
                }
                // The braces of a set are those that the members of one are drawn in.
                if argument.level == Level::Atom && argument.node.children.first().is_some_and(|open| open.name == "mo" && open.text == "{") {
                    return Some(Drawn::atom(element("mrow", vec![name, mo(APPLY_FUNCTION), argument.node])));
                }
                call(name, vec![argument.node])
            }
            (Kind::Logarithm, _) => {
                let mut name = self.sign(from, mi("log"));
                let mut arguments = arguments;
                let mut bases = parts.bases.clone();
                // OpenMath's logarithm has its base first.
                if let (true, [base, others @ ..], true) = (is_strict, arguments, arguments.len() == 2) {
                    bases = vec![*base];
                    arguments = others;
                }
                if !bases.is_empty() {
                    name = scripted(name, Some(self.draw_within(&bases, depth).node), None, false);
                }
                match arguments {
                    [] => Drawn::new(name, Level::Power),
                    [only] => self.function_of(name, only, depth),
                    _ => call(name, self.draw_all(arguments, depth)),
                }
            }
            (Kind::Extreme, [_, _, ..]) => {
                let name = self.sign(from, mi(operator.text));
                let members = fenced("{", listed(self.draw_all(arguments, depth)), "}");
                Drawn::atom(element("mrow", vec![name, mo(APPLY_FUNCTION), members]))
            }
            (Kind::Variance, [_, ..]) => {
                let name = self.sign(from, power(mi("\u{3C3}"), mn("2")));
                call(name, self.draw_all(arguments, depth))
            }
            (Kind::Prefix, [only]) => {
                let sign = self.sign(from, prefix(operator.text));
                let operand = self.draw(only, depth).at(Level::Function);
                Drawn::new(element("mrow", vec![sign, operand]), Level::Function)
            }
            (Kind::Nabla(second), [only]) => self.nabla(second, from, only, depth),
            (Kind::Conjugate, [only]) => {
                let bar = self.sign(from, mo("\u{AF}"));
                Drawn::atom(element("mover", vec![self.draw(only, depth).node, bar]).with_attribute("accent", "true"))
            }
            (Kind::Transpose, [only]) => {
                let sign = self.sign(from, mi("T").with_attribute("mathvariant", "normal"));
                Drawn::new(power(self.draw(only, depth).at(Level::Atom), sign), Level::Power)
            }
            (Kind::Inverse, [only]) => {
                let sign = self.sign(from, element("mrow", vec![prefix(MINUS), mn("1")]));
                Drawn::new(power(self.draw(only, depth).at(Level::Atom), sign), Level::Power)
            }
            (Kind::Determinant, [only]) => {
                let mut operand = self.draw(only, depth);
                // The bars of a determinant are the brackets of its matrix.
                if operand.operator == "matrix" && operand.node.children.len() == 3 && is_plain_row(&operand.node) {
                    let mut entries = operand.node.children.swap_remove(1);
                    identify(&operand.node, &mut entries);
                    return Some(Drawn::atom(fenced("|", entries, "|")));
                }
                let name = self.sign(from, mi("det"));
                function_of(name, operand)
            }
            (Kind::Selector, [_, _, ..]) => {
                // OpenMath has what is selected from last.
                let (object, places) = match arguments {
                    [places @ .., object] if is_strict => (object, places),
                    [object, places @ ..] => (object, places),
                    [] => return None,
                };
                let object = self.draw(object, depth).at(Level::Atom);
                Drawn::new(scripted(object, Some(listed(self.draw_all(places, depth))), None, false), Level::Power)
            }
            (Kind::Moment, [_, ..]) => self.moment(parts, is_strict, depth),
            (Kind::TendsTo, [first, second]) => {
                let first = self.draw(first, depth).at(Level::Set);
                let arrow = self.sign(from, mo("\u{2192}"));
                let second = self.draw(second, depth).at(Level::Set);
                let side = unwrapped(from).attributes.get("type").map_or("", |side| side.trim());
                Drawn::new(element("mrow", vec![first, arrow, approached(second, side)]), Level::Relation)
            }
            (Kind::Restriction, [function, domain]) => {
                let function = self.draw(function, depth).at(Level::Power);
                let bar = postfix("|").with_attribute("fence", "true");
                let domain = self.draw(domain, depth).node;
                Drawn::new(scripted(element("mrow", vec![function, bar]), Some(domain), None, false), Level::Power)
            }
            (Kind::SuchThat(open, close), [set, function]) => {
                let mut condition = function_parts(function)?;
                condition.domains.insert(0, *set);
                let members = self.domain(&Parts { variables: condition.variables, domains: condition.domains, ..Parts::default() }, depth)?;
                let condition = self.draw_within(&condition.arguments, depth).node;
                Drawn::atom(fenced(open, element("mrow", vec![members, bar(), condition]), close))
            }
            (Kind::Image(open, close), [function, set]) => {
                let mut members = function_parts(function)?;
                members.domains.push(*set);
                members.open_sets();
                Drawn::atom(self.builder(open, &members, close, depth))
            }
            (Kind::OnList, [applied, list]) => {
                let (operator, members) = (self::operator(unwrapped(applied))?, members(list)?);
                if operator.kind == Kind::OnList {
                    return None;
                }
                self.applied(operator, applied, members, depth)
            }
            (Kind::Number(kind), _) => return self.strict_number(kind, arguments, depth),
            _ => return None,
        })
    }

    /// Each of `nodes` for a place of its own, such as a cell.
    fn draw_each(&mut self, nodes: &[&'a Node], depth: usize) -> Vec<Node> {
        nodes.iter().map(|node| self.draw(node, depth).node).collect()
    }

    fn function_of(&mut self, name: Node, argument: &'a Node, depth: usize) -> Drawn {
        let argument = self.draw(argument, depth);
        function_of(name, argument)
    }

    /// `arguments` with the sign of `operator` between.
    fn chain(&mut self, operator: &'static Operator, level: Level, associative: bool, from: &'a Node, arguments: &[&'a Node], depth: usize) -> Drawn {
        let mut children = Vec::with_capacity(2 * arguments.len());
        let mut result = level;
        for (index, argument) in arguments.iter().enumerate() {
            let argument = self.draw(argument, depth);
            let is_last = index + 1 == arguments.len();
            let is_same = associative && argument.level == level && argument.operator == operator.name();
            // What reaches as far as it can does no harm at the end, but then the whole reaches as far.
            let is_open = is_last && argument.level == Level::Open && (argument.operator == "piecewise" || level <= Level::Relation && is_definite(argument.operator));
            if !children.is_empty() {
                let sign = self.sign(from, mo(operator.text).with_attribute("form", "infix"));
                children.push(sign);
            }
            if is_open {
                result = Level::Open;
            }
            children.push(if is_same || is_open || argument.level > level { argument.node } else { parenthesized(argument.node) });
        }
        Drawn::new(element("mrow", children), result)
    }

    fn sum(&mut self, from: &'a Node, arguments: &[&'a Node], depth: usize) -> Drawn {
        let mut children = Vec::with_capacity(2 * arguments.len());
        let mut result = Level::Sum;
        for (index, argument) in arguments.iter().enumerate() {
            let mut argument = self.draw(argument, depth);
            if children.is_empty() {
                children.push(argument.at(Level::Sum));
                continue;
            }
            // a + (-b) is a - b.
            let is_negative = is_plain_row(&argument.node) && argument.node.children.len() > 1 && argument.level == Level::Sum
                && argument.node.children[0].text == MINUS && argument.node.children[0].attributes.keys().filter(|name| *name != INDEX).count() == 1;
            if is_negative {
                let mut sign = mo(MINUS);
                identify(&argument.node.children.remove(0), &mut sign);
                children.push(self.sign(from, sign));
                let mut rest = row(std::mem::take(&mut argument.node.children));
                identify(&argument.node, &mut rest);
                children.push(rest);
                continue;
            }
            children.push(self.sign(from, mo("+")));
            if argument.operator == "piecewise" && index + 1 == arguments.len() {
                result = Level::Open;
                children.push(argument.node);
            } else if starts_with_sign(&argument.node) {
                children.push(argument.at(Level::Product));
            } else {
                children.push(argument.at(Level::Sum));
            }
        }
        Drawn::new(element("mrow", children), result)
    }

    fn product(&mut self, from: &'a Node, arguments: &[&'a Node], depth: usize) -> Drawn {
        let mut factors: Vec<Drawn> = arguments.iter().map(|argument| self.draw(argument, depth)).collect();
        let functions: Vec<bool> = factors.iter().map(|factor| factor.level == Level::Function).collect();
        let last = factors.len() - 1;
        let is_negative = factors[0].operator == "negative";
        let mut result = if is_negative { Level::Sum } else { Level::Product };
        if !is_negative && (functions[last] || factors[last].level == Level::Big) {
            result = Level::Big;
        }
        let mut children: Vec<Node> = Vec::with_capacity(2 * factors.len());
        for (index, factor) in factors.drain(..).enumerate() {
            let holds = match factor.level {
                Level::Sum => index == 0 && is_negative,
                Level::Big => index == last,
                // a (b c) is a b c, and a (b mod c) is not.
                Level::Product => matches!(factor.operator, "times" | ""),
                // sin x cos y needs no parentheses, and (sin x) y does.
                Level::Function => index == last || functions[index + 1],
                level => level > Level::Function,
            };
            let is_first_negative = index == 0 && is_negative;
            let node = if holds { factor.node } else { parenthesized(factor.node) };
            if let Some(previous) = children.last() {
                let sign = self.sign(from, times(previous, &node));
                children.push(sign);
            }
            if is_first_negative { children.extend(spread(node)) } else { children.push(node) }
        }
        Drawn::new(element("mrow", children), result)
    }

    // MARK: Domains

    /// `mi`s and the like for the variables, with commas between: `None` without any.
    fn names(&mut self, parts: &Parts<'a>, depth: usize) -> Option<Node> {
        let names: Vec<_> = parts.names().collect();
        if names.is_empty() { None } else { Some(listed(self.draw_all(&names, depth))) }
    }

    /// What the variables range over, as one row: "x \u{2208} S", "0 \u{2264} x \u{2264} 1", or the condition. The
    /// variables themselves where nothing is said of them.
    fn domain(&mut self, parts: &Parts<'a>, depth: usize) -> Option<Node> {
        let mut items = Vec::new();
        let mut is_named = false;
        if !parts.lower.is_empty() || !parts.upper.is_empty() {
            let mut children = Vec::new();
            for (limits, is_upper) in [(&parts.lower, false), (&parts.upper, true)] {
                if is_upper {
                    children.extend(self.names(parts, depth));
                    is_named = !children.is_empty();
                }
                if !limits.is_empty() {
                    let limit = self.draw_within(limits, depth).at(Level::Set);
                    children.extend(if is_upper { [mo("\u{2264}"), limit] } else { [limit, mo("\u{2264}")] });
                }
            }
            items.push(element("mrow", children));
        }
        for domain in &parts.domains {
            let names = self.names(parts, depth);
            is_named |= names.is_some();
            let set = self.draw(domain, depth);
            items.push(match names {
                Some(names) => element("mrow", vec![names, mo("\u{2208}"), set.at(Level::Set)]),
                None => set.node,
            });
        }
        if !is_named && !self.says_all(&parts.conditions, parts) {
            items.extend(self.names(parts, depth));
        }
        items.extend(self.draw_all(&parts.conditions, depth));
        if items.is_empty() { None } else { Some(listed(items)) }
    }

    /// Whether `conditions` say something of each of the variables, which then need not be written before
    /// them.
    fn says_all(&mut self, conditions: &[&'a Node], parts: &Parts<'a>) -> bool {
        if conditions.is_empty() {
            return parts.variables.is_empty();
        }
        let mut said = HashSet::new();
        let mut pending = conditions.to_vec();
        while let Some(node) = pending.pop() {
            if !self.spend(node) {
                return false;
            }
            if node.name == "ci" && node.children.is_empty() {
                said.insert(node.text.trim());
            }
            pending.extend(&node.children);
        }
        parts.names().all(|name| name.children.is_empty() && said.contains(name.text.trim()))
    }

    /// The members of a set or the like, listed, or as an expression and what its variables range over.
    fn builder(&mut self, open: &str, parts: &Parts<'a>, close: &str, depth: usize) -> Node {
        if !parts.has_domain() {
            return fenced(open, listed(self.draw_all(&parts.arguments, depth)), close);
        }
        let expression = if parts.arguments.is_empty() { self.names(parts, depth) } else { Some(self.draw_within(&parts.arguments, depth).at(Level::Implies)) };
        let mut children: Vec<Node> = expression.into_iter().collect();
        // Variables of which nothing is said are the expression, where there is no other.
        if !parts.arguments.is_empty() || parts.has_range() {
            let conditions = if parts.arguments.is_empty() && parts.lower.is_empty() && parts.upper.is_empty() && parts.domains.is_empty() {
                Some(self.draw_within(&parts.conditions, depth).node)
            } else {
                self.domain(parts, depth)
            };
            if !children.is_empty() {
                children.push(bar());
            }
            children.extend(conditions);
        }
        fenced(open, element("mrow", children), close)
    }

    /// The scripts of a large operator: where its variables start and end, or what they range over.
    fn limits(&mut self, parts: &Parts<'a>, is_integral: bool, depth: usize) -> (Option<Node>, Option<Node>) {
        // The ends of one interval are what a `lowlimit` and an `uplimit` say.
        let mut ends = [parts.lower.clone(), parts.upper.clone()];
        let mut has_ends = !(ends[0].is_empty() && ends[1].is_empty());
        if !has_ends && parts.conditions.is_empty() && (is_integral || !parts.variables.is_empty()) {
            if let [interval] = parts.domains[..] {
                if let Some([first, last]) = interval_ends(interval) {
                    ends = [vec![first], vec![last]];
                    has_ends = true;
                }
            }
        }
        if !has_ends {
            // The variables of an integral are after it, and need not be under it too.
            let is_named = !is_integral || !parts.conditions.is_empty();
            return (if is_named { self.domain(parts, depth) } else { self.domain(&parts.range(), depth) }, None);
        }
        let end = |converter: &mut Self, nodes: &[&'a Node]| if nodes.is_empty() { None } else { Some(converter.draw_within(nodes, depth)) };
        let (lower, upper) = (end(self, &ends[0]), end(self, &ends[1]).map(|upper| upper.node));
        let names = if is_integral { None } else { self.names(parts, depth) };
        let mut lower = match (names, lower) {
            (Some(names), Some(lower)) => Some(element("mrow", vec![names, mo("="), lower.at(Level::Set)])),
            (names, lower) => names.or(lower.map(|lower| lower.node)),
        };
        // What else is said goes below them.
        let others = Parts { conditions: parts.conditions.clone(), domains: if parts.lower.is_empty() && parts.upper.is_empty() { Vec::new() } else { parts.domains.clone() }, ..Parts::default() };
        if let Some(others) = self.domain(&others, depth) {
            lower = Some(listed(lower.into_iter().chain([others]).collect()));
        }
        (lower, upper)
    }

    // MARK: Constructions

    /// A large operator over a domain, before its expression.
    fn series(&mut self, sign: &str, from: &'a Node, parts: &mut Parts<'a>, depth: usize) -> Drawn {
        take_domain(parts);
        let sign = self.sign(from, prefix(sign));
        let (lower, upper) = self.limits(parts, false, depth);
        let mut children = vec![scripted(sign, lower, upper, true)];
        if !parts.arguments.is_empty() {
            children.push(self.draw_within(&parts.arguments, depth).at(Level::Big));
        }
        Drawn::new(row(children), Level::Big)
    }

    fn integral(&mut self, from: &'a Node, parts: &mut Parts<'a>, depth: usize) -> Drawn {
        take_domain(parts);
        let sign = self.sign(from, prefix("\u{222B}"));
        let (lower, upper) = self.limits(parts, true, depth);
        let mut children = vec![scripted(sign, lower, upper, false)];
        if !parts.arguments.is_empty() {
            children.push(self.draw_within(&parts.arguments, depth).at(Level::Big));
        }
        for name in parts.names().collect::<Vec<_>>() {
            let name = self.draw(name, depth).at(Level::Power);
            children.push(Node::new("mspace").with_attribute("width", "0.1667em"));
            children.push(element("mrow", vec![mi("d"), name]));
        }
        Drawn::new(row(children), Level::Big)
    }

    fn limit(&mut self, from: &'a Node, parts: &mut Parts<'a>, depth: usize) -> Drawn {
        let mut side = "";
        // OpenMath has where the variable goes, and from which side, before the function.
        if let [first, second, _] = parts.arguments[..] {
            if unwrapped(from).name == "csymbol" {
                side = unwrapped(second).text.trim();
                parts.arguments.drain(..2);
                parts.lower = vec![first];
            }
        }
        let ends = std::mem::take(&mut parts.lower);
        let mut below = Vec::new();
        if !ends.is_empty() {
            let end = approached(self.draw_within(&ends, depth).at(Level::Set), side);
            below.push(match self.names(parts, depth) {
                Some(names) => element("mrow", vec![names, mo("\u{2192}"), end]),
                None => end,
            });
        }
        let others = Parts { conditions: std::mem::take(&mut parts.conditions), domains: std::mem::take(&mut parts.domains), ..Parts::default() };
        let is_said = !ends.is_empty() || self.says_all(&others.conditions, parts);
        if !is_said {
            below.extend(self.names(parts, depth));
        }
        below.extend(self.domain(&others, depth));
        let name = self.sign(from, prefix("lim"));
        let mut children = vec![scripted(name, if below.is_empty() { None } else { Some(listed(below)) }, None, true)];
        if !parts.arguments.is_empty() {
            children.push(self.draw_within(&parts.arguments, depth).at(Level::Big));
        }
        Drawn::new(row(children), Level::Big)
    }

    fn quantifier(&mut self, operator: &'static Operator, from: &'a Node, parts: &Parts<'a>, depth: usize) -> Drawn {
        let mut children = vec![self.sign(from, prefix(operator.text))];
        let domain = self.domain(parts, depth);
        let has_domain = domain.is_some();
        children.extend(domain);
        if !parts.arguments.is_empty() {
            if has_domain {
                children.push(separator(".").with_attribute("lspace", "0").with_attribute("rspace", "0.2778em"));
            }
            let level = if has_domain { Level::Open } else { Level::Fraction };
            children.push(self.draw_within(&parts.arguments, depth).at(level));
        }
        Drawn::new(element("mrow", children), Level::Open)
    }

    /// `lambda`: x \u{21A6} an expression.
    fn function(&mut self, parts: &Parts<'a>, depth: usize) -> Drawn {
        let expression = self.draw_within(&parts.arguments, depth);
        let Some(names) = self.names(parts, depth) else {
            // Without a variable it is the function that it holds, over a smaller domain.
            let Some(domain) = self.domain(parts, depth) else { return expression };
            let bar = postfix("|").with_attribute("fence", "true");
            return Drawn::new(scripted(element("mrow", vec![expression.at(Level::Power), bar]), Some(domain), None, false), Level::Power);
        };
        let variables = if parts.has_range() { self.domain(parts, depth).unwrap_or(names) } else if parts.names().nth(1).is_some() { parenthesized(names) } else { names };
        let mut children = vec![variables, mo("\u{21A6}")];
        if !parts.arguments.is_empty() {
            children.push(expression.node);
        }
        Drawn::new(element("mrow", children), Level::Open)
    }

    fn derivative(&mut self, operator: &'static Operator, from: &'a Node, parts: &mut Parts<'a>, depth: usize) -> Option<Drawn> {
        // A derivative has no place for a range, which `called` has.
        if parts.has_range() {
            return None;
        }
        let is_partial = operator.kind == Kind::PartialDerivative;
        // Each variable with the degree it is derived to.
        let mut variables: Vec<(&'a Node, Vec<&'a Node>, usize)> = Vec::new();
        for variable in &parts.variables {
            let degrees: Vec<_> = variable.children.iter().filter(|child| child.name == "degree").flat_map(|degree| &degree.children).collect();
            variables.extend(variable_names(variable).map(|name| (name, degrees.clone(), 1)));
        }
        let mut total = parts.degrees.clone();
        match (operator.name(), parts.arguments.len()) {
            ("nthdiff", 2) => {
                let degree = vec![parts.arguments.remove(0)];
                match variables.as_mut_slice() {
                    [variable] => variable.1 = degree,
                    _ => total = degree,
                }
            }
            ("partialdiffdegree", 3) => {
                let degrees = parts.arguments.remove(0);
                total = vec![parts.arguments.remove(0)];
                for (variable, degree) in variables.iter_mut().zip(members(degrees)?) {
                    variable.1 = vec![degree];
                }
            }
            ("partialdiff", 2) if is_partial => {
                let places = members(parts.arguments[0])?;
                let mut counts = vec![0; variables.len()];
                let is_plain = !variables.is_empty() && places.iter().all(|place| {
                    let place = place.text.trim().parse::<usize>().ok().and_then(|place| place.checked_sub(1));
                    place.and_then(|place| counts.get_mut(place)).map(|count| *count += 1).is_some()
                });
                if !is_plain {
                    // Of a function without named variables: D with their places.
                    let places: Vec<_> = places.iter().collect();
                    let sign = self.sign(from, mi("D"));
                    let places = listed(self.draw_all(&places, depth));
                    let function = self.draw(parts.arguments[1], depth).at(Level::Power);
                    return Some(Drawn::new(element("mrow", vec![scripted(sign, Some(places), None, false), function]), Level::Function));
                }
                for (variable, count) in variables.iter_mut().zip(counts) {
                    variable.2 = count;
                }
                variables.retain(|variable| variable.2 > 0);
                parts.arguments.remove(0);
            }
            _ => {}
        }
        let [function] = parts.arguments[..] else { return None };
        let function = self.draw(function, depth);
        // Strict Content MathML has 1 + 1 for the degree of two derivatives.
        let sum = if let [total] = total[..] { sum_of_integers(total) } else { None };
        let mut degree = match sum {
            Some(sum) => Some(mn(sum.to_string())),
            None if total.is_empty() => None,
            None => Some(self.draw_within(&total, depth).node),
        };
        if variables.is_empty() {
            return Some(derived(function, degree, is_partial));
        }
        let sign = |converter: &mut Self| {
            let sign = if is_partial { prefix("\u{2202}") } else { mi("d") };
            converter.sign(from, sign)
        };
        let raised = |base: Node, degree: Option<Node>| match degree {
            Some(degree) if integer(&degree) != Some(1) => power(base, degree),
            _ => base,
        };
        let (mut below, mut whole, mut named) = (Vec::new(), 0, Vec::new());
        for (name, degrees, count) in variables {
            let own = if !degrees.is_empty() {
                Some(self.draw_within(&degrees, depth))
            } else if count > 1 {
                Some(Drawn::atom(mn(count.to_string())))
            } else {
                None
            };
            if degree.is_none() {
                match own.as_ref().map_or(Some(1), |own| integer(&own.node)) {
                    Some(count) => whole += count.min(limits::NODES),
                    None => named.push(own.as_ref().map(|own| (own.node.clone(), own.level))),
                }
            }
            below.push(sign(self));
            let name = self.draw(name, depth).at(Level::Atom);
            below.push(raised(name, own.map(|own| own.node)));
        }
        if degree.is_none() {
            // The degree of the whole is the sum of the degrees.
            let mut terms: Vec<Node> = Vec::new();
            for term in named.into_iter().flatten().map(|(node, level)| Drawn::new(node, level).at(Level::Big)).chain((whole > 0).then(|| mn(whole.to_string()))) {
                if !terms.is_empty() {
                    terms.push(mo("+"));
                }
                terms.push(term);
            }
            degree = Some(row(terms));
        }
        let mut above = vec![raised(sign(self), degree)];
        // What is short goes above the line, and what is not after it.
        let is_short = function.level >= Level::Power && matches!(function.operator, "");
        if is_short {
            above.push(function.node);
            return Some(Drawn::new(element("mfrac", vec![row(above), element("mrow", below)]), Level::Fraction));
        }
        let fraction = element("mfrac", vec![row(above), element("mrow", below)]);
        let mut children = vec![fraction];
        children.extend(apart(function.at(Level::Function)));
        Some(Drawn::new(element("mrow", children), Level::Big))
    }

    /// The operators of vector calculus, with a nabla: before a function's name, or before what the
    /// function maps its variables to.
    fn nabla(&mut self, second: &str, from: &'a Node, argument: &'a Node, depth: usize) -> Drawn {
        let mut sign = prefix("\u{2207}");
        if second == "2" {
            sign = power(sign, mn("2"));
        }
        let mut children = vec![self.sign(from, sign)];
        if !matches!(second, "" | "2") {
            children.push(mo(second).with_attribute("form", "infix"));
        }
        children.push(self.draw(argument, depth).at(Level::Power));
        Drawn::new(element("mrow", children), Level::Function)
    }

    /// \u{27E8}X\u{B3}\u{27E9}, with what the moment is about as its subscript.
    fn moment(&mut self, parts: &Parts<'a>, is_strict: bool, depth: usize) -> Drawn {
        let mut arguments = parts.arguments.as_slice();
        let (mut degrees, mut centers) = (parts.degrees.clone(), parts.centers.clone());
        if let (true, [degree, center, others @ ..]) = (is_strict && degrees.is_empty() && arguments.len() > 2, arguments) {
            (degrees, centers, arguments) = (vec![*degree], vec![*center], others);
        }
        let mut content = match arguments {
            [only] if degrees.is_empty() => self.draw(only, depth).node,
            [only] => self.draw(only, depth).at(Level::Atom),
            _ if degrees.is_empty() => listed(self.draw_all(arguments, depth)),
            _ => parenthesized(listed(self.draw_all(arguments, depth))),
        };
        if !degrees.is_empty() {
            content = power(content, self.draw_within(&degrees, depth).node);
        }
        let brackets = fenced("\u{27E8}", content, "\u{27E9}");
        if centers.is_empty() {
            return Drawn::atom(brackets);
        }
        Drawn::new(scripted(brackets, Some(self.draw_within(&centers, depth).node), None, false), Level::Power)
    }

    fn matrix(&mut self, parts: &Parts<'a>, depth: usize) -> Drawn {
        if parts.has_domain() {
            // By a rule for its entries (4.4.9.2).
            let names = self.names(parts, depth);
            let entry = scripted(mi("m"), names, None, false);
            let names = self.names(parts, depth);
            let same_entry = scripted(mi("m"), names, None, false);
            let expression = self.draw_within(&parts.arguments, depth).at(Level::Set);
            let mut children = vec![entry, bar(), same_entry, mo("="), expression];
            let is_named = !(parts.domains.is_empty() && parts.lower.is_empty() && parts.upper.is_empty());
            let conditions = if is_named { self.domain(parts, depth) } else { self.domain(&parts.range(), depth) };
            if let Some(conditions) = conditions {
                children.extend([separator(";"), conditions]);
            }
            return Drawn::atom(fenced("[", element("mrow", children), "]"));
        }
        let mut rows = Vec::with_capacity(parts.arguments.len());
        for argument in &parts.arguments {
            let cells = match application(argument) {
                Some((operator, cells)) if operator.kind == Kind::MatrixRow => {
                    if !self.spend(argument) {
                        break;
                    }
                    cells.iter().collect()
                }
                _ => vec![*argument],
            };
            let cells = self.draw_each(&cells, depth + 1);
            rows.push(cells);
        }
        Drawn::atom(parenthesized(identified(table(rows), &parts.arguments)))
    }

    fn piecewise(&mut self, parts: &Parts<'a>, depth: usize) -> Drawn {
        let mut rows = Vec::with_capacity(parts.arguments.len());
        for argument in &parts.arguments {
            let cells = match application(argument) {
                Some((operator, cells)) if matches!(operator.kind, Kind::Piece | Kind::Otherwise) => {
                    if !self.spend(argument) {
                        break;
                    }
                    let words = self.words(unwrapped(argument));
                    self.piece(operator.kind, words, &cells.iter().collect::<Vec<_>>(), depth + 1)
                }
                _ => vec![self.draw(argument, depth).node],
            };
            rows.push(cells);
        }
        let brace = prefix("{").with_attribute("fence", "true");
        let cases = identified(table(rows), &parts.arguments).with_attribute("columnalign", "left");
        Drawn::new(element("mrow", vec![brace, cases]), Level::Open)
    }

    /// The words that `node` is drawn with.
    fn words(&mut self, node: &Node) -> &'static Words {
        let (root, language) = (self.root, self.language);
        self.vocabulary.get_or_insert_with(|| Vocabulary::new(root, language)).words(node)
    }

    /// One case: its value, and when it is that.
    fn piece(&mut self, kind: Kind, words: &Words, arguments: &[&'a Node], depth: usize) -> Vec<Node> {
        let mut cells = self.draw_each(arguments, depth);
        match kind {
            Kind::Otherwise => cells.push(text(words.otherwise)),
            _ if cells.len() > 1 => {
                let conditions = listed(cells.split_off(1));
                cells.push(element("mrow", vec![text(format!("{}\u{A0}", words.condition)), conditions]));
            }
            _ => {}
        }
        cells
    }

    /// The parts of a `cn`, given as arguments.
    fn strict_number(&mut self, kind: &str, arguments: &[&'a Node], depth: usize) -> Option<Drawn> {
        let base = match (kind, arguments) {
            ("based", [base, digits]) => {
                let (base, digits) = (self.draw(base, depth).node, unwrapped(digits));
                self.spend(digits);
                return Some(Drawn::new(scripted(mn(digits.text.trim()), Some(base), None, false), Level::Power));
            }
            ("e-notation", [_, base, _]) => Some(unwrapped(base).text.trim()),
            ("rational" | "complex-cartesian" | "complex-polar", [_, _]) => None,
            _ => return None,
        };
        let mut part = |node: &'a Node| {
            let number = unwrapped(node);
            if number.name == "cn" && number.children.is_empty() && !number.attributes.contains_key("base") && self.spend(number) {
                return numbers::number(&number.text, None);
            }
            let drawn = self.draw(node, depth);
            Number::of(if kind == "rational" { drawn } else { Drawn::atom(drawn.at(Level::Fraction)) })
        };
        let parts = vec![part(arguments[0]), part(arguments[arguments.len() - 1])];
        Some(numbers::typed(kind, base, parts).drawn())
    }
}

/// The members of a list, where `node` is one.
fn members(node: &Node) -> Option<&[Node]> {
    application(node).filter(|(operator, _)| matches!(operator.kind, Kind::Collection(..))).map(|(_, members)| members)
}

/// What `node` adds up to, where it is a sum of whole numbers that are written out.
fn sum_of_integers(node: &Node) -> Option<usize> {
    let (_, terms) = application(node).filter(|(operator, _)| operator.kind == Kind::Plus)?;
    terms.iter().try_fold(0, |sum: usize, term| {
        let term = unwrapped(term);
        let is_plain = term.name == "cn" && term.children.is_empty() && !term.attributes.contains_key("base");
        sum.checked_add(if is_plain { term.text.trim().parse().ok()? } else { return None })
    })
}

/// The first of two arguments as the domain of the second: an interval or a set before a function.
fn take_domain(parts: &mut Parts) {
    if parts.arguments.len() == 2 && !parts.has_range() {
        parts.domains.push(parts.arguments.remove(0));
        parts.open_sets();
    }
}

/// `table` with each row the one of `elements` that it is made from.
fn identified(mut table: Node, elements: &[&Node]) -> Node {
    for (row, element) in table.children.iter_mut().zip(elements) {
        if matches!(unwrapped(element).name.as_str(), "matrixrow" | "piece" | "otherwise") {
            identify(unwrapped(element), row);
        }
    }
    table
}

/// The bar between the members of a set and what holds for them.
fn bar() -> Node {
    mo("|").with_attribute("form", "infix")
}

/// `name` before its argument, in parentheses if that does not hold together.
fn function_of(name: Node, argument: Drawn) -> Drawn {
    if argument.level < Level::Fraction {
        return call(name, vec![argument.node]);
    }
    Drawn::new(element("mrow", vec![name, mo(APPLY_FUNCTION), argument.node]), Level::Function)
}

/// `end`, approached from the side that `tendsto` or `limit1` names.
fn approached(end: Node, side: &str) -> Node {
    match side {
        "above" => power(end, mo("+")),
        "below" => power(end, mo(MINUS)),
        _ => end,
    }
}

/// `function` with a prime for each time it is derived, or the degree in parentheses.
fn derived(function: Drawn, degree: Option<Node>, is_partial: bool) -> Drawn {
    let function = function.at(Level::Atom);
    let mark = match degree {
        None if is_partial => return Drawn::new(element("mrow", vec![prefix("\u{2202}"), function]), Level::Function),
        None => postfix("\u{2032}"),
        Some(degree) => match integer(&degree) {
            Some(1) => postfix("\u{2032}"),
            Some(2) => postfix("\u{2033}"),
            Some(3) => postfix("\u{2034}"),
            _ => parenthesized(degree),
        },
    };
    Drawn::new(power(function, mark), Level::Power)
}

/// Whether the operator says where what it makes ends only by its place: a quantifier or a function's
/// definition.
fn is_definite(operator: &str) -> bool {
    matches!(operator, "forall" | "exists" | "lambda")
}

/// Whether the line that `node` is written on begins with a minus sign.
fn starts_with_sign(node: &Node) -> bool {
    let mut node = node;
    while node.name == "mrow" {
        match node.children.first() {
            Some(first) => node = first,
            None => break,
        }
    }
    node.name == "mo" && node.text == MINUS
}

fn is_constructor(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Interval(..) | Kind::Collection(..) | Kind::Lambda | Kind::Vector | Kind::Matrix | Kind::MatrixRow | Kind::Piecewise | Kind::Piece | Kind::Otherwise
    )
}

fn is_constructor_name(name: &str) -> bool {
    operators::of_element(name).is_some_and(|operator| is_constructor(operator.kind))
}

/// Whether `function`, a derivative or an integral of a function of some variables, is applied to those
/// variables: Strict Content MathML's way to write the derivative of an expression (4.4.4.2).
fn is_applied_to_its_variables<'a>(function: &'a Node, parts: &Parts<'a>) -> bool {
    let Some((operator, rest)) = application(function) else { return false };
    if !matches!(operator.kind, Kind::Derivative | Kind::PartialDerivative | Kind::Integral) || parts.has_domain() || parts.arguments.is_empty() {
        return false;
    }
    let Some(inner) = rest.last().and_then(function_parts) else { return false };
    are_same_names(inner.names(), parts.arguments.iter().copied())
}
