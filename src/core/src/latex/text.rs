//! Words in a formula: `\text` and its relatives, and the names that `\operatorname` makes.

use super::source::{Piece, SOURCE};
use super::{Parser, Tag, invalid, symbols};
use crate::{Error, limits, mathml::{GLYPH_MARKER, Node}};

const NO_BREAK_SPACE: char = '\u{A0}';

/// White space that TeX reads as a space token. Any other is a character of the text.
fn is_blank(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r')
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Family {
    #[default]
    Roman,
    Sans,
    Monospace,
}

/// The font of a run of text. Family, weight and shape are set apart from each other, so that nested
/// commands add up.
#[derive(Clone, Copy, Default)]
struct Style {
    family: Family,
    bold: bool,
    italic: bool,
}

impl Style {
    fn within(mut self, command: &str) -> Self {
        match command {
            "textrm" => self.family = Family::Roman,
            "textsf" => self.family = Family::Sans,
            "texttt" => self.family = Family::Monospace,
            "textbf" => self.bold = true,
            "textit" => self.italic = true,
            _ => {}
        }
        self
    }

    /// The `mathvariant` of the style, `None` for upright roman, which is how `mtext` is drawn.
    fn variant(self) -> Result<Option<&'static str>, Error> {
        Ok(match (self.family, self.bold, self.italic) {
            (Family::Roman, false, false) => None,
            (Family::Roman, true, false) => Some("bold"),
            (Family::Roman, false, true) => Some("italic"),
            (Family::Roman, true, true) => Some("bold-italic"),
            (Family::Sans, false, false) => Some("sans-serif"),
            (Family::Sans, true, false) => Some("bold-sans-serif"),
            (Family::Sans, false, true) => Some("sans-serif-italic"),
            (Family::Sans, true, true) => Some("sans-serif-bold-italic"),
            (Family::Monospace, false, false) => Some("monospace"),
            // MathML has no such variant.
            (Family::Monospace, _, _) => return Err(Error::Unsupported("\\texttt with \\textbf or \\textit".into())),
        })
    }
}

/// The parts of a text argument read so far, and the text that the next part starts with.
#[derive(Default)]
struct Content {
    nodes: Vec<Node>,
    run: String,
    /// What each part of the text is read from.
    pieces: Vec<Piece>,
}

impl Content {
    /// `mtext` collapses U+0020 but keeps one at an edge, so a second one in a row is a
    /// no-break space.
    fn space(&mut self) {
        self.run.push(if self.run.ends_with(' ') { NO_BREAK_SPACE } else { ' ' });
    }

    fn end_run(&mut self, style: Style, parser: &mut Parser) -> Result<(), Error> {
        if self.run.is_empty() {
            return Ok(());
        }
        let mut node = Node::new("mtext").with_text(std::mem::take(&mut self.run));
        parser.spelled(&mut node, std::mem::take(&mut self.pieces));
        self.nodes.push(match style.variant()? {
            Some(variant) => node.with_attribute("mathvariant", variant),
            None => node,
        });
        Ok(())
    }
}

/// Gives letters and numbers the variant that they are drawn in without one, so that an alphabet
/// command around the text leaves them alone.
fn keep_default_variants(nodes: &mut [Node]) {
    let mut pending: Vec<&mut Node> = nodes.iter_mut().collect();
    while let Some(node) = pending.pop() {
        let variant = match node.name.as_str() {
            "mi" if node.text.chars().count() == 1 => Some("italic"),
            "mi" | "mn" => Some("normal"),
            _ => None,
        };
        if let Some(variant) = variant {
            node.attributes.entry("mathvariant".into()).or_insert_with(|| variant.into());
        }
        pending.extend(node.children.iter_mut());
    }
}

impl Parser<'_> {
    fn count_work(&mut self) -> Result<(), Error> {
        self.work += 1;
        if self.work > limits::NODES { Err(Error::LimitExceeded(limits::Limit::Nodes)) } else { Ok(()) }
    }

    /// The next character as written, white space included.
    fn take_raw(&mut self) -> Option<char> {
        let c = self.rest.chars().next()?;
        self.rest = &self.rest[c.len_utf8()..];
        Some(c)
    }

    fn accept_raw(&mut self, text: &str) -> bool {
        let rest = self.rest.strip_prefix(text);
        self.rest = rest.unwrap_or(self.rest);
        rest.is_some()
    }

    fn skip_blanks(&mut self) {
        self.rest = self.rest.trim_start_matches(is_blank);
    }

    /// The argument of the text command `name`: one `mtext`, or a row where the font changes or
    /// `$...$` holds math.
    pub(super) fn text(&mut self, name: &str, depth: usize) -> Result<Node, Error> {
        let start = self.called.start;
        let mut content = Content::default();
        self.text_argument(Style::default().within(name), depth, &mut content)?;
        let mut text = if content.nodes.is_empty() { Node::new("mtext") } else { Self::group(content.nodes) };
        self.replaced(&mut text, start..self.place());
        Ok(text)
    }

    /// `\tag`, whose text is the equation's label in parentheses, and `\tag*`, which adds none.
    /// It can be anywhere in its equation.
    pub(super) fn tag(&mut self, depth: usize) -> Result<(), Error> {
        let start = self.place();
        self.require("\\tag")?;
        let called = start..self.place();
        match self.tag {
            Tag::Allowed => {}
            Tag::Forbidden => return Err(invalid("tag inside an equation")),
            Tag::Read(_) => return Err(invalid("two tags for one equation")),
        }
        let [open, close] = if self.accept("*") { ["", ""] } else { ["(", ")"] };
        let style = Style::default();
        let mut content = Content::default();
        content.run.push_str(open);
        content.pieces.extend((!open.is_empty()).then(|| Piece::new(open.len(), called.clone())));
        self.text_argument(style, depth, &mut content)?;
        // The parenthesis joins the text before it where that has the same font.
        match content.nodes.last_mut() {
            Some(last) if last.name == "mtext" && last.attributes.keys().all(|name| name == SOURCE) => {
                last.text.push_str(close);
                self.lengthened(last, vec![Piece::new(close.len(), called)]);
            }
            _ if close.is_empty() => {}
            _ => {
                content.run.push_str(close);
                content.pieces.push(Piece::new(close.len(), called));
                content.end_run(style, self)?;
            }
        }
        let mut label = if content.nodes.is_empty() { Node::new("mtext") } else { Self::group(content.nodes) };
        self.replaced(&mut label, start..self.place());
        self.tag = Tag::Read(label);
        Ok(())
    }

    fn text_argument(&mut self, style: Style, depth: usize, content: &mut Content) -> Result<(), Error> {
        let first = self.take().ok_or_else(|| invalid("missing operand"))?;
        if first == '$' {
            return Err(invalid("math as the argument of a text command"));
        }
        self.text_item(first, style, depth, content)?;
        content.end_run(style, self)
    }

    /// One character of text, or the group, command or formula that `c` starts.
    fn text_item(&mut self, c: char, style: Style, depth: usize, content: &mut Content) -> Result<(), Error> {
        self.count_work()?;
        if depth >= limits::DEPTH {
            return Err(Error::LimitExceeded(limits::Limit::Depth));
        }
        let start = self.place() - c.len_utf8();
        let before = content.run.len();
        match c {
            '{' => loop {
                match self.take_raw().ok_or_else(|| invalid("missing delimiter"))? {
                    '}' => return Ok(()),
                    c => self.text_item(c, style, depth + 1, content)?,
                }
            },
            '\\' => return self.text_command(style, depth, content),
            '$' => return self.math_in_text(style, depth, content),
            c if is_blank(c) => {
                self.skip_blanks();
                content.space();
            }
            '~' => content.run.push(NO_BREAK_SPACE),
            // TeX's ligatures.
            '`' => content.run.push(if self.accept_raw("`") { '“' } else { '‘' }),
            '\'' => content.run.push(if self.accept_raw("'") { '”' } else { '’' }),
            '-' if style.family != Family::Monospace && self.accept_raw("--") => content.run.push('—'),
            '-' if style.family != Family::Monospace && self.accept_raw("-") => content.run.push('–'),
            '}' | '^' | '_' | '&' | '#' | '%' | GLYPH_MARKER => return Err(self.fault(start, invalid("unexpected character in text"))),
            c if c.is_control() => return Err(self.fault(start, invalid("unexpected character in text"))),
            c => content.run.push(c),
        }
        self.read_text(content, before, start);
        Ok(())
    }

    /// Notes that what `content` has after the first `before` bytes of its run is read from `start` on.
    fn read_text(&self, content: &mut Content, before: usize, start: usize) {
        if self.is_recorded() {
            content.pieces.push(Piece::new(content.run.len() - before, start..self.place()));
        }
    }

    fn text_command(&mut self, style: Style, depth: usize, content: &mut Content) -> Result<(), Error> {
        let begin = self.place() - 1;
        let before = content.run.len();
        let start = self.rest;
        let name = self.command_name()?;
        if name.starts_with(|c: char| c.is_ascii_alphabetic() || is_blank(c)) {
            self.skip_blanks();
        }
        match name {
            "{" | "}" | "$" | "&" | "#" | "%" | "_" => content.run.push_str(name),
            "textbackslash" => content.run.push('\\'),
            " " | "\t" | "\n" | "\r" => content.space(),
            "text" | "mbox" | "textrm" | "textbf" | "textit" | "textsf" | "texttt" => {
                content.end_run(style, self)?;
                self.text_argument(style.within(name), depth + 1, content)?;
                return Ok(());
            }
            "quad" | "qquad" | "," | ":" | ";" | "!" => {
                content.end_run(style, self)?;
                let after = std::mem::replace(&mut self.rest, start);
                let mut space = self.command(depth + 1)?;
                self.placed(&mut space, begin..self.place());
                content.nodes.push(space);
                self.rest = after;
                return Ok(());
            }
            _ => return Err(self.fault(begin, Error::Unsupported(format!("\\{name} in \\text")))),
        }
        self.read_text(content, before, begin);
        Ok(())
    }

    /// `$...$` in text: a formula in inline style, which no alphabet command around the text reaches.
    fn math_in_text(&mut self, style: Style, depth: usize, content: &mut Content) -> Result<(), Error> {
        let start = self.place() - 1;
        content.end_run(style, self)?;
        let roman = std::mem::replace(&mut self.roman, false);
        let restyled = std::mem::replace(&mut self.restyled, false);
        let tag = std::mem::replace(&mut self.tag, Tag::Forbidden);
        let mut nodes = self.row(depth + 1, false)?;
        self.tag = tag;
        self.roman = roman;
        self.restyled = restyled;
        if !self.accept_raw("$") {
            return Err(invalid("missing $"));
        }
        if restyled {
            keep_default_variants(&mut nodes);
        }
        if !nodes.is_empty() {
            let mut formula = Node::new("mstyle").with_attribute("displaystyle", "false").with_children(nodes);
            self.placed(&mut formula, start..self.place());
            content.nodes.push(formula);
        }
        Ok(())
    }

    /// `\operatorname`: an identifier like that of `\sin`, or with a star an operator like that of
    /// `\max`, whose spacing and limits an unlisted `mo` does not have by itself.
    pub(super) fn operator_name(&mut self) -> Result<Node, Error> {
        let starred = self.accept("*");
        let (name, pieces) = self.name_argument()?;
        let mut node = if starred {
            Node::new("mo")
                .with_text(name)
                .with_attribute("form", "prefix")
                .with_attribute("lspace", "0")
                .with_attribute("rspace", "0.167em")
                .with_attribute("movablelimits", "true")
        } else if name.chars().count() == 1 {
            Node::new("mi").with_text(name).with_attribute("mathvariant", "normal")
        } else {
            Node::new("mi").with_text(name)
        };
        self.spelled(&mut node, pieces);
        Ok(node)
    }

    /// A name's characters. White space in it means nothing, as anywhere in math, and a spacing
    /// command makes one space, as in the text of `\limsup`.
    fn name_argument(&mut self) -> Result<(String, Vec<Piece>), Error> {
        let mut name = String::new();
        let mut pieces = Vec::new();
        let mut open = 0usize;
        loop {
            self.count_work()?;
            self.peek();
            let (start, before) = (self.place(), name.len());
            match self.take().ok_or_else(|| invalid("missing operand"))? {
                '{' => open += 1,
                '}' if open > 0 => open -= 1,
                '\\' => match self.command_name()? {
                    "," | ":" | ";" | " " => {
                        if !name.ends_with(' ') {
                            name.push(' ');
                        }
                    }
                    escaped @ ("$" | "&" | "#" | "%" | "_") => name.push_str(escaped),
                    command => match symbols::symbol(command) {
                        Some(symbol) if symbol.name == "mi" && symbol.attributes.is_empty() => name.push_str(&symbol.text),
                        _ => return Err(Error::Unsupported(format!("\\{command} in \\operatorname"))),
                    },
                },
                c if c.is_ascii_alphanumeric() || !c.is_ascii() && !c.is_control() && c != GLYPH_MARKER => name.push(c),
                // The punctuation that amsopn sets as text in a name.
                c @ ('-' | '*' | '.' | '/' | ':') => name.push(c),
                '\'' => name.push('’'),
                c @ ('^' | '_') => return Err(Error::Unsupported(format!("{c} in \\operatorname"))),
                _ => return Err(self.fault(start, invalid("unexpected character in an operator name"))),
            }
            if self.is_recorded() && name.len() > before {
                pieces.push(Piece::new(name.len() - before, start..self.place()));
            }
            if open == 0 {
                return Ok((name, pieces));
            }
        }
    }
}
