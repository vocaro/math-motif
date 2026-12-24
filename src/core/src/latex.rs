//! Bounded parser for a subset of LaTeX math, producing the shared presentation tree.

use crate::{Error, limits, mathml::Node};

mod symbols;

pub fn parse(bytes: &[u8]) -> Result<Node, Error> {
    if bytes.len() > limits::MARKUP_BYTES {
        return Err(Error::LimitExceeded);
    }
    let text = std::str::from_utf8(bytes).map_err(|_| invalid("encoding"))?;
    limits::with_stack(|| {
        let mut parser = Parser {
            rest: text,
            work: 0,
            roman: false,
        };
        let children = parser.row(0, false)?;
        if parser.peek().is_some() {
            return Err(invalid("unexpected delimiter"));
        }
        let root = Node::new("math").with_children(children);
        let mut pending = vec![(&root, 1)];
        let mut count = 0;
        while let Some((node, depth)) = pending.pop() {
            count += 1;
            if depth > limits::DEPTH || count > limits::NODES {
                return Err(Error::LimitExceeded);
            }
            pending.extend(node.children.iter().map(|child| (child, depth + 1)));
        }
        Ok(root)
    })
}

fn invalid(reason: &str) -> Error {
    Error::InvalidMarkup(reason.into())
}

/// Gives the tokens of `root` a `mathvariant`, leaving those that an inner command styled.
/// `\boldsymbol` also covers numbers and nabla, which have a bold form but no bold italic one.
fn set_variant(root: &mut Node, variant: &str) {
    let symbols = variant == "bold-italic";
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        let value = match node.name.as_str() {
            "mi" if symbols && node.text.chars().count() > 1 => Some("bold"),
            "mn" if symbols => Some("bold"),
            "mo" if symbols && node.text == "∇" => Some("bold"),
            "mi" | "mn" => Some(variant),
            _ => None,
        };
        if let Some(value) = value {
            node.attributes.entry("mathvariant".into()).or_insert_with(|| value.into());
        }
        pending.extend(node.children.iter_mut());
    }
}

struct Parser<'a> {
    rest: &'a str,
    work: usize,
    /// Inside `\mathrm`, where adjacent letters spell one identifier.
    roman: bool,
}

impl<'a> Parser<'a> {
    fn peek(&mut self) -> Option<char> {
        self.rest = self.rest.trim_start_matches(char::is_whitespace);
        self.rest.chars().next()
    }

    fn take(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.rest = &self.rest[c.len_utf8()..];
        Some(c)
    }

    fn accept(&mut self, text: &str) -> bool {
        self.peek();
        if let Some(rest) = self.rest.strip_prefix(text) {
            self.rest = rest;
            true
        } else {
            false
        }
    }

    fn require(&mut self, text: &str) -> Result<(), Error> {
        if self.accept(text) {
            Ok(())
        } else {
            Err(invalid("missing delimiter"))
        }
    }

    fn row(&mut self, depth: usize, stop_at_bracket: bool) -> Result<Vec<Node>, Error> {
        if depth >= limits::DEPTH {
            return Err(Error::LimitExceeded);
        }
        let mut nodes: Vec<Node> = Vec::new();
        // Whether the last node is a run of letters that the next one can join.
        let mut letters = false;
        while !matches!(self.peek(), None | Some('}' | '&'))
            && !(stop_at_bracket && self.rest.starts_with(']'))
            && !self.rest.starts_with("\\\\")
            && !self.at_command("end")
            && !self.at_command("right")
        {
            let letter = self.peek().is_some_and(char::is_alphabetic);
            let mut base = self.atom(depth)?;
            // A styled number is a whole argument: `\mathbf12` has one bold digit.
            if base.name == "mn" && !base.attributes.contains_key("mathvariant") {
                while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                    self.work += 1;
                    if self.work > limits::NODES {
                        return Err(Error::LimitExceeded);
                    }
                    base.text.push(self.take().unwrap());
                }
            }
            let movable_limits = base
                .attributes
                .get("movablelimits")
                .is_some_and(|value| value == "true");
            let mut sub = None;
            let mut sup = None;
            while let Some(c @ ('_' | '^')) = self.peek() {
                self.take();
                let slot = if c == '_' { &mut sub } else { &mut sup };
                if slot.is_some() {
                    return Err(invalid("duplicate script"));
                }
                *slot = Some(self.atom(depth + 1)?);
            }
            let joins = self.roman && letter && sub.is_none() && sup.is_none();
            if joins && letters {
                if let Some(run) = nodes.last_mut() {
                    run.text.push_str(&base.text);
                    continue;
                }
            }
            letters = joins;
            nodes.push(match (sub, sup) {
                (Some(sub), Some(sup)) => Node::new(if movable_limits {
                    "munderover"
                } else {
                    "msubsup"
                })
                .with_children(vec![base, sub, sup]),
                (Some(sub), None) => Node::new(if movable_limits { "munder" } else { "msub" })
                    .with_children(vec![base, sub]),
                (None, Some(sup)) => Node::new(if movable_limits { "mover" } else { "msup" })
                    .with_children(vec![base, sup]),
                _ => base,
            });
        }
        Ok(nodes)
    }

    fn group(nodes: Vec<Node>) -> Node {
        if nodes.len() == 1 {
            nodes.into_iter().next().unwrap()
        } else {
            Node::new("mrow").with_children(nodes)
        }
    }

    fn atom(&mut self, depth: usize) -> Result<Node, Error> {
        self.work += 1;
        if depth >= limits::DEPTH || self.work > limits::NODES {
            return Err(Error::LimitExceeded);
        }
        match self.take().ok_or_else(|| invalid("missing operand"))? {
            '{' => {
                let nodes = self.row(depth + 1, false)?;
                self.require("}")?;
                Ok(Self::group(nodes))
            }
            '\\' => self.command(depth + 1),
            c if c.is_alphabetic() => Ok(Node::new("mi").with_text(c.to_string())),
            c if c.is_ascii_digit() => Ok(Node::new("mn").with_text(c.to_string())),
            c @ ('+' | '-' | '=' | '(' | ')' | '[' | ']' | ',' | '.' | '/' | '*' | '<' | '>'
            | '|' | '!' | ':' | ';') => Ok(Node::new("mo").with_text(if c == '-' {
                "−".into()
            } else {
                c.to_string()
            })),
            _ => Err(invalid("unexpected character")),
        }
    }

    fn at_command(&self, name: &str) -> bool {
        self.rest
            .strip_prefix('\\')
            .and_then(|rest| rest.strip_prefix(name))
            .is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_alphabetic()))
    }

    fn command_name(&mut self) -> Result<&'a str, Error> {
        let length = self
            .rest
            .bytes()
            .take_while(u8::is_ascii_alphabetic)
            .count();
        let length = if length == 0 {
            self.rest
                .chars()
                .next()
                .ok_or_else(|| invalid("missing command name"))?
                .len_utf8()
        } else {
            length
        };
        let (name, rest) = self.rest.split_at(length);
        self.rest = rest;
        Ok(name)
    }

    fn command(&mut self, depth: usize) -> Result<Node, Error> {
        let name = self.command_name()?;
        match name {
            "frac" | "dfrac" | "tfrac" => {
                let mut fraction =
                    Node::new("mfrac").with_children(vec![self.atom(depth)?, self.atom(depth)?]);
                if name != "frac" {
                    fraction = fraction.with_attribute(
                        "displaystyle",
                        if name == "dfrac" { "true" } else { "false" },
                    );
                }
                Ok(fraction)
            }
            "sqrt" => {
                let index = if self.accept("[") {
                    let index = Self::group(self.row(depth, true)?);
                    self.require("]")?;
                    Some(index)
                } else {
                    None
                };
                let radicand = self.atom(depth)?;
                Ok(match index {
                    Some(index) => Node::new("mroot").with_children(vec![radicand, index]),
                    None => Node::new("msqrt").with_children(vec![radicand]),
                })
            }
            "mathbf" => self.alphabet("bold", depth),
            "mathrm" => self.alphabet("normal", depth),
            "mathit" => self.alphabet("italic", depth),
            "boldsymbol" | "bm" => self.alphabet("bold-italic", depth),
            "mathbb" => self.alphabet("double-struck", depth),
            "mathcal" | "mathscr" => self.alphabet("script", depth),
            "mathfrak" => self.alphabet("fraktur", depth),
            "mathsf" => self.alphabet("sans-serif", depth),
            "mathtt" => self.alphabet("monospace", depth),
            "begin" => self.matrix(depth),
            "left" => self.fenced(depth),
            "{" | "}" | "$" | "&" | "#" | "%" | "_" => Ok(Node::new("mo").with_text(name)),
            "\\" => Ok(Node::new("mo").with_text("\\")),
            "quad" | "qquad" | "," | ":" | ";" | "!" | " " => {
                let width = match name {
                    "quad" => "1em",
                    "qquad" => "2em",
                    "," => "0.167em",
                    ":" => "0.222em",
                    ";" => "0.278em",
                    "!" => "-0.167em",
                    _ => "0.333em",
                };
                Ok(Node::new("mspace").with_attribute("width", width))
            }
            _ => symbols::symbol(name).ok_or_else(|| Error::Unsupported(format!("\\{name}"))),
        }
    }

    /// A math alphabet command's argument, its identifiers and numbers in `variant`.
    fn alphabet(&mut self, variant: &str, depth: usize) -> Result<Node, Error> {
        let outer = std::mem::replace(&mut self.roman, variant == "normal");
        let mut argument = self.atom(depth)?;
        self.roman = outer;
        set_variant(&mut argument, variant);
        Ok(argument)
    }

    fn delimiter(&mut self) -> Result<Option<Node>, Error> {
        let token = self.take().ok_or_else(|| invalid("missing delimiter"))?;
        let delimiter = match token {
            '.' => return Ok(None),
            '(' | ')' | '[' | ']' | '|' => token.to_string(),
            '<' => "⟨".into(),
            '>' => "⟩".into(),
            '\\' => match self.command_name()? {
                "{" | "lbrace" => "{".into(),
                "}" | "rbrace" => "}".into(),
                "langle" => "⟨".into(),
                "rangle" => "⟩".into(),
                "lceil" => "⌈".into(),
                "rceil" => "⌉".into(),
                "lfloor" => "⌊".into(),
                "rfloor" => "⌋".into(),
                "vert" => "|".into(),
                "|" | "Vert" => "‖".into(),
                _ => return Err(invalid("invalid delimiter")),
            },
            _ => return Err(invalid("invalid delimiter")),
        };
        Ok(Some(
            Node::new("mo")
                .with_text(delimiter)
                .with_attribute("stretchy", "true"),
        ))
    }

    fn fenced(&mut self, depth: usize) -> Result<Node, Error> {
        let mut children: Vec<_> = self.delimiter()?.into_iter().collect();
        children.extend(self.row(depth, false)?);
        if !self.at_command("right") {
            return Err(invalid("missing right delimiter"));
        }
        self.require("\\right")?;
        children.extend(self.delimiter()?);
        Ok(Node::new("mrow").with_children(children))
    }

    fn matrix(&mut self, depth: usize) -> Result<Node, Error> {
        self.require("{")?;
        let end = self
            .rest
            .find('}')
            .ok_or_else(|| invalid("missing environment name"))?;
        let name = &self.rest[..end];
        self.rest = &self.rest[end + 1..];
        let fences = match name {
            "matrix" => None,
            "pmatrix" => Some(("(", ")")),
            "bmatrix" => Some(("[", "]")),
            _ => return Err(Error::Unsupported(name.into())),
        };
        let mut rows = Vec::new();
        loop {
            let mut cells = Vec::new();
            loop {
                self.work += 1;
                if self.work > limits::NODES {
                    return Err(Error::LimitExceeded);
                }
                cells.push(Node::new("mtd").with_children(self.row(depth, false)?));
                if !self.accept("&") {
                    break;
                }
            }
            rows.push(Node::new("mtr").with_children(cells));
            if !self.accept("\\\\") {
                break;
            }
        }
        if !self.at_command("end") {
            return Err(invalid("missing environment end"));
        }
        self.require("\\end")?;
        self.require("{")?;
        self.require(name)?;
        self.require("}")?;
        let table = Node::new("mtable").with_children(rows);
        Ok(match fences {
            Some((left, right)) => Node::new("mrow").with_children(vec![
                Node::new("mo").with_text(left),
                table,
                Node::new("mo").with_text(right),
            ]),
            None => table,
        })
    }
}
