//! LaTeX math, read into the tree that MathML is read into, so that layout and speech take both.
//!
//! [`parse`] reads a subset of what LaTeX has in math mode: fractions, radicals, scripts, matrices
//! and other environments, scalable delimiters, integrals, math alphabets such as `\mathbf` and
//! `\mathbb`, text, accents, colors, equation labels with `\tag`, and named symbols. It is bounded
//! as the MathML parser is.

use crate::{
    Error,
    limits::{self, Limit},
    mathml::Node,
    operator::{self, Flags, Form},
};

mod accents;
mod constructs;
mod decorations;
mod dots;
mod environments;
mod symbols;
mod text;

/// Parses a LaTeX math expression from its UTF-8 bytes into a `math` element, the tree that
/// `mathml::parse` reads MathML into.
///
/// The expression is what stands in math mode, without the `$` or `\[` around it and without a
/// preamble. Whether it is displayed is not part of it: the style of a layout says so.
///
/// ```
/// let formula = math_motif::latex::parse(br"\frac{a}{b}").unwrap();
/// assert_eq!(formula.name, "math");
/// assert_eq!(formula.children[0].name, "mfrac");
/// ```
///
/// # Errors
///
/// - [`Error::InvalidMarkup`] for bytes that are not UTF-8, and for an expression that does not
///   parse, such as one with a brace left open.
/// - [`Error::Unsupported`] for a command, an environment or a use of one that is not read, which
///   it names.
/// - [`Error::LimitExceeded`] for more than [`limits::MARKUP_BYTES`] bytes, for nesting deeper
///   than [`limits::DEPTH`] and for more than [`limits::NODES`] elements.
pub fn parse(bytes: &[u8]) -> Result<Node, Error> {
    if bytes.len() > limits::MARKUP_BYTES {
        return Err(Error::LimitExceeded(Limit::MarkupBytes));
    }
    let text = std::str::from_utf8(bytes).map_err(|_| invalid("encoding"))?;
    limits::with_stack(|| {
        let mut parser = Parser {
            rest: text,
            work: 0,
            roman: false,
            restyled: false,
            item: false,
            argument: true,
            in_index: false,
            script: false,
            before: "",
            continues: false,
            tag: Tag::Allowed,
        };
        let mut children = parser.row(0, false)?;
        if parser.peek().is_some() {
            return Err(invalid("unexpected delimiter"));
        }
        if let Tag::Read(tag) = parser.tag {
            children = vec![environments::tagged(children, tag)];
        }
        let root = Node::new("math").with_children(children);
        let mut pending = vec![(&root, 1)];
        let mut count = 0;
        while let Some((node, depth)) = pending.pop() {
            count += 1;
            if depth > limits::DEPTH || count > limits::NODES {
                return Err(Error::LimitExceeded(if depth > limits::DEPTH { Limit::Depth } else { Limit::Nodes }));
            }
            pending.extend(node.children.iter().map(|child| (child, depth + 1)));
        }
        Ok(root)
    })
}

fn invalid(reason: &str) -> Error {
    Error::InvalidMarkup(reason.into())
}

/// Keeps a delimiter or vertical arrow at its own size. MathML stretches one to cover its row, where
/// LaTeX does so only after `\left`, `\middle` and `\right`.
fn unstretched(node: Node) -> Node {
    let stretches = node.name == "mo"
        && !operator::is_horizontal(&node.text)
        && [Form::Prefix, Form::Infix, Form::Postfix].into_iter().any(|form| {
            let flags = operator::entry(&node.text, form).flags;
            flags.contains(Flags::STRETCHY) && !flags.contains(Flags::LARGEOP)
        });
    if stretches { node.with_attribute("stretchy", "false") } else { node }
}

/// Whether the operator `node` follows its operand, as `)` and `!` do. A bar can do so too, but
/// nothing here says that it does.
fn closes(node: &Node) -> bool {
    let is = |form| operator::listed_form(&node.text, form) == Some(form);
    is(Form::Postfix) && !is(Form::Infix)
}

/// What `node` puts scripts or limits on, or `node` itself.
fn unscripted(node: &Node) -> &Node {
    match node.name.as_str() {
        "msub" | "msup" | "msubsup" | "munder" | "mover" | "munderover" => node.children.first().unwrap_or(node),
        _ => node,
    }
}

/// Whether `node` is a function such as `\sin`, with or without scripts.
fn is_function(node: &Node) -> bool {
    let name = unscripted(node);
    name.name == "mi" && name.text.chars().count() > 1 && !name.attributes.contains_key("mathvariant")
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

/// The `\tag` of the equation being read.
enum Tag {
    /// What is being read is not a whole equation, or not one of its own.
    Forbidden,
    Allowed,
    /// The label's content.
    Read(Node),
}

struct Parser<'a> {
    rest: &'a str,
    work: usize,
    /// Inside `\mathrm`, where adjacent letters spell one identifier.
    roman: bool,
    /// Inside an alphabet command that does not reach math in text; only `\boldsymbol` does.
    restyled: bool,
    /// The next atom is an item of a row, which a declaration can be.
    item: bool,
    /// The atom being read is an argument, not an item of a row.
    argument: bool,
    /// The row being read is a `\sqrt[...]` index, which `]` ends.
    in_index: bool,
    /// Inside a subscript or superscript.
    script: bool,
    /// The expression from the start of the atom before the one being read, empty at the start of a
    /// row: what `\dots` follows.
    before: &'a str,
    /// The row or group about to be read goes on from what is before it, as the rest of a group after
    /// `\color` does.
    continues: bool,
    tag: Tag,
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
            return Err(Error::LimitExceeded(Limit::Depth));
        }
        let outer_index = std::mem::replace(&mut self.in_index, stop_at_bracket);
        if !std::mem::take(&mut self.continues) {
            self.before = "";
        }
        let mut nodes: Vec<Node> = Vec::new();
        // Whether the last node is a run of letters that the next one can join.
        let mut letters = false;
        while !matches!(self.peek(), None | Some('}' | '&' | '$'))
            && !(stop_at_bracket && self.rest.starts_with(']'))
            && !self.rest.starts_with("\\\\")
            && !self.at_command("end")
            && !self.at_command("right")
            && !self.at_command("middle")
        {
            if self.at_command("tag") {
                let before = self.before;
                self.tag(depth)?;
                self.before = before;
                continue;
            }
            let letter = self.peek().is_some_and(char::is_alphabetic);
            self.item = true;
            let mut base = self.atom(depth)?;
            // A styled number is a whole argument: `\mathbf12` has one bold digit.
            if base.name == "mn" && !base.attributes.contains_key("mathvariant") {
                self.number(&mut base.text)?;
            }
            let before = self.before;
            let (sub, sup, stacked) = self.scripts(&mut base, depth)?;
            self.before = before;
            let joins = self.roman && letter && sub.is_none() && sup.is_none();
            if joins && letters {
                if let Some(run) = nodes.last_mut() {
                    run.text.push_str(&base.text);
                    continue;
                }
            }
            letters = joins;
            if let Some(last) = nodes.last() {
                if base.name == "mstyle" && base.children.len() > 1 && last.name != "mo" {
                    // An operator after `\color` or `\displaystyle` still has an operand before it.
                    environments::follow_operand(&mut base.children);
                }
                let operands = !matches!(unscripted(&base).name.as_str(), "mo" | "mspace")
                    && match unscripted(last) {
                        node if node.name == "mo" => closes(node),
                        node => node.name != "mspace",
                    };
                if operands && !self.roman && is_function(last) {
                    // Function application, which sets the argument apart from the name.
                    nodes.push(Node::new("mo").with_text("\u{2061}"));
                } else if operands && !self.roman && !self.script && is_function(&base) {
                    // A thin space sets a name apart from a factor before it, but not in scripts.
                    nodes.push(Node::new("mspace").with_attribute("width", "0.167em"));
                }
            }
            nodes.push(match (sub, sup) {
                (Some(sub), Some(sup)) => Node::new(if stacked {
                    "munderover"
                } else {
                    "msubsup"
                })
                .with_children(vec![base, sub, sup]),
                (Some(sub), None) => Node::new(if stacked { "munder" } else { "msub" })
                    .with_children(vec![base, sub]),
                (None, Some(sup)) => Node::new(if stacked { "mover" } else { "msup" })
                    .with_children(vec![base, sup]),
                _ => base,
            });
        }
        self.in_index = outer_index;
        Ok(nodes)
    }

    /// Adds the digits that follow to a number, with the periods between them. A period with a space
    /// or anything but a digit beside it is punctuation.
    fn number(&mut self, digits: &mut String) -> Result<(), Error> {
        loop {
            if self
                .rest
                .strip_prefix('.')
                .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
            {
                self.rest = &self.rest[1..];
                digits.push('.');
            }
            if !self.peek().is_some_and(|c| c.is_ascii_digit()) {
                return Ok(());
            }
            self.work += 1;
            if self.work > limits::NODES {
                return Err(Error::LimitExceeded(Limit::Nodes));
            }
            digits.extend(self.take());
        }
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
            return Err(Error::LimitExceeded(if depth >= limits::DEPTH { Limit::Depth } else { Limit::Nodes }));
        }
        self.argument = !std::mem::take(&mut self.item);
        let continues = std::mem::take(&mut self.continues) || !self.argument;
        let start = self.rest;
        let node = match self.take().ok_or_else(|| invalid("missing operand"))? {
            '{' => {
                self.continues = continues;
                let nodes = limits::with_stack(|| self.row(depth + 1, false))?;
                self.require("}")?;
                Ok(Self::group(nodes))
            }
            '\\' => limits::with_stack(|| self.command(depth + 1)),
            '~' => Ok(Self::tie()),
            c if c.is_alphabetic() => Ok(Node::new("mi").with_text(c.to_string())),
            c if c.is_ascii_digit() => Ok(Node::new("mn").with_text(c.to_string())),
            c @ ('+' | '-' | '=' | '(' | ')' | '[' | ']' | ',' | '.' | '/' | '*' | '<' | '>'
            | '|' | '!' | ':' | ';') => Ok(unstretched(Node::new("mo").with_text(if c == '-' {
                "−".into()
            } else {
                c.to_string()
            }))),
            _ => Err(invalid("unexpected character")),
        }?;
        self.precede(start);
        Ok(node)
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
            "begin" => self.environment(depth),
            "substack" => self.substack(depth),
            "text" | "mbox" | "textrm" | "textbf" | "textit" | "textsf" | "texttt" => {
                self.text(name, depth)
            }
            "operatorname" => self.operator_name(),
            "hat" | "check" | "tilde" | "acute" | "grave" | "dot" | "ddot" | "breve" | "bar"
            | "vec" | "mathring" | "widehat" | "widetilde" | "overline" | "underline"
            | "overrightarrow" | "overleftarrow" | "overleftrightarrow" | "overbrace"
            | "underbrace" => self.accent(name, depth),
            "overset" | "underset" | "stackrel" => self.stack(name, depth),
            "xrightarrow" => self.labeled_arrow("→", depth),
            "xleftarrow" => self.labeled_arrow("←", depth),
            "left" => self.fenced(depth),
            "tag" => Err(invalid("tag as an argument")),
            "right" | "middle" => Err(invalid("unexpected delimiter")),
            "binom" | "dbinom" | "tbinom" => self.binomial(name, depth),
            "cfrac" => self.continued_fraction(depth),
            "displaystyle" | "textstyle" | "scriptstyle" | "scriptscriptstyle" => {
                self.style(name, depth)
            }
            "limits" | "nolimits" => Err(invalid("limits without an operator")),
            "big" | "Big" | "bigg" | "Bigg" | "bigl" | "Bigl" | "biggl" | "Biggl" | "bigr"
            | "Bigr" | "biggr" | "Biggr" | "bigm" | "Bigm" | "biggm" | "Biggm" => {
                self.sized_delimiter(name)
            }
            "{" | "}" | "$" | "&" | "#" | "%" | "_" => {
                Ok(unstretched(Node::new("mo").with_text(name)))
            }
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
            "color" | "textcolor" => self.colored(name, depth),
            "cancel" | "bcancel" | "xcancel" | "boxed" => self.enclosed(name, depth),
            "phantom" | "hphantom" | "vphantom" => self.phantom(name, depth),
            "not" => self.negation(depth),
            "pmod" | "mod" | "pod" => self.modulus(name, depth),
            // Nothing is beside dots that are an argument, as in `x^\dots+y`.
            "dots" if !self.argument && self.centers_dots() => Ok(Node::new("mo").with_text("⋯")),
            _ => symbols::symbol(name).map(unstretched).ok_or_else(|| Error::Unsupported(format!("\\{name}"))),
        }
    }

    /// A math alphabet command's argument, its identifiers and numbers in `variant`.
    fn alphabet(&mut self, variant: &str, depth: usize) -> Result<Node, Error> {
        let outer = std::mem::replace(&mut self.roman, variant == "normal");
        let restyled = std::mem::replace(&mut self.restyled, variant != "bold-italic");
        let mut argument = self.atom(depth)?;
        self.roman = outer;
        self.restyled = restyled;
        set_variant(&mut argument, variant);
        Ok(argument)
    }
}
