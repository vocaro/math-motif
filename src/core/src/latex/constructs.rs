//! Scripts, primes, limit placement, binomials, continued fractions, style declarations and
//! delimiters.

use super::{Parser, invalid, symbols};
use crate::{
    Error, limits,
    mathml::Node,
    operator::{self, Flags, Form},
};

/// A relation's space in eighteenths of an em, as the operator dictionary gives it.
const RELATION: u8 = 5;

/// Whether `node` is an operator whose limits a command can place: a large operator, an operator
/// with movable limits or a named function.
fn takes_limits(node: &Node) -> bool {
    match node.name.as_str() {
        "mo" => {
            let flags = operator::entry(&node.text, Form::Prefix).flags;
            has_movable_limits(node) || flags.contains(Flags::LARGEOP) || flags.contains(Flags::MOVABLELIMITS)
        }
        "mi" => node.text.chars().count() > 1 && !node.attributes.contains_key("mathvariant"),
        _ => false,
    }
}

fn has_movable_limits(node: &Node) -> bool {
    node.attributes.get("movablelimits").is_some_and(|value| value == "true")
}

/// `count` primes as one operator, with the characters that stand for several where there are such.
fn primes(count: usize) -> Node {
    let text = match count {
        2 => "″".into(),
        3 => "‴".into(),
        4 => "⁗".into(),
        _ => "′".repeat(count),
    };
    Node::new("mo").with_text(text)
}

/// A delimiter that stretches about the axis and has `space` on each side in `form`. An attribute
/// says only what the operator dictionary does not.
fn stretched(text: String, form: Form, space: u8) -> Node {
    let entry = operator::entry(&text, form);
    let mut node = Node::new("mo").with_text(text).with_attribute("stretchy", "true");
    if !entry.flags.contains(Flags::SYMMETRIC) {
        node = node.with_attribute("symmetric", "true");
    }
    if (entry.lspace, entry.rspace) != (space, space) {
        let width = if space == 0 { "0" } else { "0.278em" };
        node = node.with_attribute("lspace", width).with_attribute("rspace", width);
    }
    node
}

impl Parser<'_> {
    /// Counts one step of a loop that reads no atom.
    fn step(&mut self) -> Result<(), Error> {
        self.work += 1;
        if self.work > limits::NODES {
            return Err(Error::LimitExceeded(limits::Limit::Nodes));
        }
        Ok(())
    }

    fn script(&mut self, depth: usize) -> Result<Node, Error> {
        let outer = std::mem::replace(&mut self.script, true);
        let script = self.atom(depth);
        self.script = outer;
        script
    }

    /// The subscript and superscript after `base`, and whether they go under and over it.
    pub(super) fn scripts(&mut self, base: &mut Node, depth: usize) -> Result<(Option<Node>, Option<Node>, bool), Error> {
        let mut sub = None;
        let mut sup = None;
        let mut stacked = has_movable_limits(base);
        loop {
            match self.peek() {
                Some('_') => {
                    self.take();
                    if sub.is_some() {
                        return Err(invalid("duplicate script"));
                    }
                    sub = Some(self.script(depth + 1)?);
                }
                Some('^') => {
                    self.take();
                    if sup.is_some() {
                        return Err(invalid("duplicate script"));
                    }
                    sup = Some(self.script(depth + 1)?);
                }
                Some('\'') => {
                    if sup.is_some() {
                        return Err(invalid("duplicate script"));
                    }
                    let start = self.place();
                    let mut count = 0;
                    while self.accept("'") {
                        self.step()?;
                        count += 1;
                    }
                    let mut primes = primes(count);
                    let end = self.end(start);
                    self.placed(&mut primes, start..end);
                    // A superscript right after primes is one with them.
                    sup = Some(if self.accept("^") {
                        Node::new("mrow").with_children(vec![primes, self.script(depth + 1)?])
                    } else {
                        primes
                    });
                }
                Some('\\') if self.at_command("limits") || self.at_command("nolimits") => {
                    self.step()?;
                    if !takes_limits(base) {
                        return Err(invalid("limits without an operator"));
                    }
                    stacked = self.accept("\\limits");
                    if stacked {
                        // Limits that a command places stay in inline style.
                        if has_movable_limits(base) {
                            base.attributes.insert("movablelimits".into(), "false".into());
                        }
                    } else {
                        self.accept("\\nolimits");
                    }
                }
                _ => return Ok((sub, sup, stacked)),
            }
        }
    }

    /// What a declaration such as `\displaystyle` applies to: the items up to the end of the group,
    /// table cell, `\left...\right` part or root index that it is in. A declaration is no argument:
    /// `\sqrt\displaystyle x` is an error.
    pub(super) fn rest_of_group(&mut self, depth: usize) -> Result<Vec<Node>, Error> {
        if self.argument {
            return Err(invalid("declaration as an argument"));
        }
        self.continues = true;
        self.row(depth, self.in_index)
    }

    pub(super) fn style(&mut self, name: &str, depth: usize) -> Result<Node, Error> {
        let (display, level) = match name {
            "displaystyle" => ("true", "0"),
            "textstyle" => ("false", "0"),
            "scriptstyle" => ("false", "1"),
            _ => ("false", "2"),
        };
        Ok(Node::new("mstyle")
            .with_attribute("displaystyle", display)
            .with_attribute("scriptlevel", level)
            .with_children(self.rest_of_group(depth)?))
    }

    pub(super) fn binomial(&mut self, name: &str, depth: usize) -> Result<Node, Error> {
        let called = self.called.clone();
        let mut stack = Node::new("mfrac")
            .with_attribute("linethickness", "0")
            .with_children(vec![self.atom(depth)?, self.atom(depth)?]);
        if name != "binom" {
            stack = stack.with_attribute("displaystyle", if name == "dbinom" { "true" } else { "false" });
        }
        let [open, close] = ["(", ")"].map(|text| {
            let mut parenthesis = Node::new("mo").with_text(text);
            self.placed(&mut parenthesis, called.clone());
            parenthesis
        });
        Ok(Node::new("mrow").with_children(vec![open, stack, close]))
    }

    /// `\cfrac`, whose option puts the numerator at the left or right.
    pub(super) fn continued_fraction(&mut self, depth: usize) -> Result<Node, Error> {
        let mut fraction = Node::new("mfrac").with_attribute("displaystyle", "true");
        if self.accept("[") {
            match self.take() {
                Some('l') => fraction = fraction.with_attribute("numalign", "left"),
                Some('r') => fraction = fraction.with_attribute("numalign", "right"),
                Some('c') => {}
                _ => return Err(invalid("invalid numerator position")),
            }
            self.require("]")?;
        }
        Ok(fraction.with_children(vec![self.atom(depth)?, self.atom(depth)?]))
    }

    /// `~`, the space of `\ `. Lines do not break at a space with a width.
    pub(super) fn tie() -> Node {
        Node::new("mspace").with_attribute("width", "0.333em")
    }

    /// The character of the delimiter that is next, or `None` for `.`, which draws none.
    fn delimiter(&mut self) -> Result<Option<String>, Error> {
        let token = self.take().ok_or_else(|| invalid("missing delimiter"))?;
        let text = match token {
            '.' => return Ok(None),
            '(' | ')' | '[' | ']' | '|' | '/' => return Ok(Some(token.into())),
            '<' => "⟨",
            '>' => "⟩",
            '\\' => match self.command_name()? {
                "{" | "lbrace" => "{",
                "}" | "rbrace" => "}",
                "lbrack" => "[",
                "rbrack" => "]",
                "langle" => "⟨",
                "rangle" => "⟩",
                "lceil" => "⌈",
                "rceil" => "⌉",
                "lfloor" => "⌊",
                "rfloor" => "⌋",
                "lgroup" => "⟮",
                "rgroup" => "⟯",
                "vert" | "lvert" | "rvert" => "|",
                "|" | "Vert" | "lVert" | "rVert" => "‖",
                "backslash" => "\\",
                "uparrow" => "↑",
                "downarrow" => "↓",
                "updownarrow" => "↕",
                "Uparrow" => "⇑",
                "Downarrow" => "⇓",
                "Updownarrow" => "⇕",
                name @ ("ulcorner" | "urcorner" | "llcorner" | "lrcorner" | "lmoustache" | "rmoustache") => {
                    return Err(Error::Unsupported(format!("\\{name}")));
                }
                name if name.bytes().all(|byte| byte.is_ascii_alphabetic()) && symbols::symbol(name).is_none() => {
                    return Err(Error::Unsupported(format!("\\{name}")));
                }
                _ => return Err(invalid("invalid delimiter")),
            },
            _ => return Err(invalid("invalid delimiter")),
        };
        Ok(Some(text.into()))
    }

    /// The delimiter that is next, for the command at `start`.
    fn fence(&mut self, start: usize, form: Form) -> Result<Option<Node>, Error> {
        let Some(text) = self.delimiter()? else { return Ok(None) };
        let mut node = stretched(text, form, 0);
        self.placed(&mut node, start..self.place());
        Ok(Some(node))
    }

    /// `\left...\right`, with any `\middle` between them.
    pub(super) fn fenced(&mut self, depth: usize) -> Result<Node, Error> {
        let mut children = Vec::new();
        children.extend(self.fence(self.called.start, Form::Prefix)?);
        loop {
            children.extend(self.row(depth, false)?);
            if !self.at_command("middle") {
                break;
            }
            self.step()?;
            let start = self.place();
            self.require("\\middle")?;
            children.extend(self.fence(start, Form::Infix)?);
        }
        if !self.at_command("right") {
            return Err(invalid("missing right delimiter"));
        }
        self.before = self.rest;
        let start = self.place();
        self.require("\\right")?;
        children.extend(self.fence(start, Form::Postfix)?);
        Ok(Node::new("mrow").with_children(children))
    }

    /// `\big` and its relatives: a delimiter of one size, whatever is beside it. The `l` and `r`
    /// forms open and close, the `m` forms are relations, and the others have no space.
    pub(super) fn sized_delimiter(&mut self, name: &str) -> Result<Node, Error> {
        let (size, form) = match name.strip_suffix(['l', 'r', 'm']) {
            Some(size) => (size, name.chars().next_back()),
            None => (name, None),
        };
        let size = match size {
            "big" => "1.2em",
            "Big" => "1.8em",
            "bigg" => "2.4em",
            _ => "3em",
        };
        // The delimiter is an argument, which braces can enclose.
        let braced = self.accept("{");
        let text = self.delimiter()?;
        if braced {
            self.require("}")?;
        }
        let Some(text) = text else { return Ok(Node::new("mrow")) };
        let node = match form {
            Some('l') => stretched(text, Form::Prefix, 0).with_attribute("form", "prefix"),
            Some('r') => stretched(text, Form::Postfix, 0).with_attribute("form", "postfix"),
            Some(_) => stretched(text, Form::Infix, RELATION).with_attribute("form", "infix"),
            None => stretched(text, Form::Infix, 0),
        };
        Ok(node.with_attribute("minsize", size).with_attribute("maxsize", size))
    }
}
