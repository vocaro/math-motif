//! Environments: rows of cells separated by `&` and `\\`.

use super::{Parser, Tag, invalid};
use crate::{
    Error, limits,
    mathml::Node,
    operator::{self, BreakClass, Form},
};

/// The space between rows without an argument to `\\`, in x-heights: `mtable`'s default.
const ROW_GAP: f64 = 1.0;
/// The same between equations, which TeX sets 3 points further apart.
const EQUATION_GAP: f64 = 1.7;
/// The same in tables of script size, whose lines are close together.
const SCRIPT_ROW_GAP: f64 = 0.4;
/// Points in an x-height of Computer Modern at 10 points, which lengths in LaTeX documents suit.
const EX: f64 = 4.30554;

/// The width of a table with labels. It takes them to the end of the line, where the line has one.
const LINE: &str = "100%";

/// Makes `row` one with a label, which ends where the others do.
fn label(row: &mut Node, tag: Node) {
    row.name = "mlabeledtr".into();
    row.children.insert(0, Node::new("mtd").with_attribute("columnalign", "right").with_children(vec![tag]));
}

/// A whole formula with its `\tag`, on the formula's baseline. An equation with one is displayed.
pub(super) fn tagged(formula: Vec<Node>, tag: Node) -> Node {
    let mut row = Node::new("mtr").with_children(vec![Node::new("mtd").with_children(formula)]);
    label(&mut row, tag);
    Node::new("mtable")
        .with_attribute("displaystyle", "true")
        .with_attribute("align", "baseline 1")
        .with_attribute("width", LINE)
        .with_children(vec![row])
}

/// The rows of a table as they are read.
#[derive(Default)]
struct Grid {
    rows: Vec<Node>,
    /// What each `\\` adds to the space below its row, in x-heights.
    extra: Vec<f64>,
    /// Whether there is an `\hline` above each row, then below the last.
    lines: Vec<bool>,
    /// The cells of the longest row.
    columns: usize,
    /// The `\tag` of each row.
    tags: Vec<Option<Node>>,
}

impl Grid {
    /// The table, with `gap` x-heights between rows and the inner lines.
    fn table(mut self, gap: f64) -> Node {
        let count = self.rows.len().saturating_sub(1);
        let mut table = Node::new("mtable");
        let gaps = &self.extra[..count];
        if gap != ROW_GAP && count > 0 || gaps.iter().any(|&extra| extra != 0.0) {
            let gaps: Vec<_> = gaps.iter().map(|extra| ex(gap + extra)).collect();
            table = table.with_attribute("rowspacing", gaps.join(" "));
        }
        if let Some(lines) = rules(self.lines.get(1..=count).unwrap_or_default()) {
            table = table.with_attribute("rowlines", lines);
        }
        if self.tags.iter().any(Option::is_some) {
            table = table.with_attribute("width", LINE);
            for (row, tag) in self.rows.iter_mut().zip(self.tags) {
                if let Some(tag) = tag {
                    label(row, tag);
                }
            }
        }
        table.with_children(self.rows)
    }
}

/// The columns that the argument of `array` describes.
struct Columns {
    align: Vec<&'static str>,
    /// Whether there is a line before each column, then after the last.
    lines: Vec<bool>,
}

/// Lines as `rowlines` and `columnlines` have them, or `None` without any.
fn rules(lines: &[bool]) -> Option<String> {
    let names: Vec<_> = lines.iter().map(|&line| if line { "solid" } else { "none" }).collect();
    lines.contains(&true).then(|| names.join(" "))
}

/// Keeps the space of a binary operator or relation that starts a cell on the left of an alignment,
/// where TeX has an empty operand before it, or a style with an operand before it. Elsewhere a first
/// `+` or `−` is a sign.
pub(super) fn follow_operand(cell: &mut [Node]) {
    let mut visible = cell.iter_mut().filter(|node| node.name != "mspace");
    let Some(mut core) = visible.next() else { return };
    let alone = visible.next().is_none();
    while matches!(core.name.as_str(), "msub" | "msup" | "msubsup" | "munder" | "mover" | "munderover") {
        let Some(base) = core.children.first_mut() else { return };
        core = base;
    }
    if core.name != "mo" || operator::listed_form(&core.text, Form::Infix) != Some(Form::Infix) {
        return;
    }
    let entry = operator::entry(&core.text, Form::Infix);
    let differs = match entry.break_class {
        BreakClass::Additive | BreakClass::Multiplicative => true,
        BreakClass::Relation => operator::listed_form(&core.text, Form::Prefix) == Some(Form::Prefix),
        _ => return,
    };
    if differs {
        core.attributes.insert("form".into(), "infix".into());
    }
    if alone {
        // An operator with nothing beside it gets no space but its own.
        let space = format!("{:.3}em", f64::from(entry.lspace) / 18.0);
        core.attributes.insert("lspace".into(), space);
    }
}

/// A row gap as an attribute has it. Rows never overlap, so a negative one is none.
fn ex(value: f64) -> String {
    format!("{}ex", (value.max(0.0) * 1000.0).round() / 1000.0)
}

/// A TeX length in x-heights.
fn length(text: &str) -> Result<f64, Error> {
    let text = text.trim();
    if let Some(start) = text.find('\\') {
        let name = text[start + 1..].bytes().take_while(u8::is_ascii_alphabetic).count();
        return Err(Error::Unsupported(text[start..start + 1 + name].into()));
    }
    let (sign, text) = match text.strip_prefix('-') {
        Some(rest) => (-1.0, rest.trim_start()),
        None => (1.0, text.strip_prefix('+').unwrap_or(text).trim_start()),
    };
    let digits = text.bytes().take_while(|byte| byte.is_ascii_digit() || *byte == b'.').count();
    let (number, unit) = text.split_at(digits);
    let number: f64 = number.parse().map_err(|_| invalid("length"))?;
    let points = match unit.trim_start() {
        "pt" => 1.0,
        "em" => 10.0,
        "ex" => EX,
        "pc" => 12.0,
        "in" => 72.27,
        "bp" => 72.27 / 72.0,
        "cm" => 72.27 / 2.54,
        "mm" => 72.27 / 25.4,
        _ => return Err(invalid("length")),
    };
    let value = number * points / EX;
    if value > limits::EXTENT {
        return Err(Error::LimitExceeded(limits::Limit::Extent));
    }
    Ok(sign * value)
}

impl Parser<'_> {
    /// The rest of a `\\`: its star, which only concerns page breaks, and the space in x-heights that
    /// it adds below the row. A `[` after a space is the next cell's, as with `amsmath`.
    fn row_space(&mut self) -> Result<f64, Error> {
        self.rest = self.rest.strip_prefix('*').unwrap_or(self.rest);
        let Some(rest) = self.rest.strip_prefix('[') else {
            return Ok(0.0);
        };
        let end = rest.find(']').ok_or_else(|| invalid("missing delimiter"))?;
        self.rest = &rest[end + 1..];
        length(&rest[..end])
    }

    /// Whether an `\hline` is next. A second one has no equivalent in `mtable`.
    fn line(&mut self) -> Result<bool, Error> {
        self.peek();
        if !self.at_command("hline") {
            return Ok(false);
        }
        self.require("\\hline")?;
        self.peek();
        if self.at_command("hline") {
            return Err(Error::Unsupported("\\hline\\hline".into()));
        }
        Ok(true)
    }

    /// Rows of at most `most` cells up to an `\end` or a closing brace, which a `\\` may precede
    /// without starting another row.
    fn grid(&mut self, most: usize, depth: usize) -> Result<Grid, Error> {
        let mut grid = Grid::default();
        loop {
            grid.lines.push(self.line()?);
            if !grid.rows.is_empty() && (self.peek() == Some('}') || self.at_command("end")) {
                return Ok(grid);
            }
            let mut cells = Vec::new();
            self.peek();
            let first = self.place();
            loop {
                self.work += 1;
                if self.work > limits::NODES {
                    return Err(Error::LimitExceeded(limits::Limit::Nodes));
                }
                if cells.len() == most {
                    return Err(invalid("too many columns"));
                }
                self.peek();
                let start = self.place();
                let mut cell = Node::new("mtd").with_children(self.row(depth, false)?);
                let end = self.end(start);
                self.placed(&mut cell, start..end);
                cells.push(cell);
                if !self.accept("&") {
                    break;
                }
            }
            grid.columns = grid.columns.max(cells.len());
            let mut row = Node::new("mtr").with_children(cells);
            let end = self.end(first);
            self.placed(&mut row, first..end);
            grid.rows.push(row);
            grid.tags.push(match std::mem::replace(&mut self.tag, Tag::Allowed) {
                Tag::Read(tag) => Some(tag),
                Tag::Allowed => None,
                Tag::Forbidden => {
                    self.tag = Tag::Forbidden;
                    None
                }
            });
            if !self.accept("\\\\") {
                grid.lines.push(false);
                return Ok(grid);
            }
            grid.extra.push(self.row_space()?);
        }
    }

    /// `\substack`: centered lines in script size, as the limits of an operator are.
    pub(super) fn substack(&mut self, depth: usize) -> Result<Node, Error> {
        let outer = std::mem::replace(&mut self.tag, Tag::Forbidden);
        let grid = if self.accept("{") {
            let grid = self.grid(1, depth)?;
            self.require("}")?;
            if grid.lines.contains(&true) {
                return Err(Error::Unsupported("\\hline".into()));
            }
            grid
        } else {
            let cell = Node::new("mtd").with_children(vec![self.atom(depth)?]);
            Grid { rows: vec![Node::new("mtr").with_children(vec![cell])], ..Grid::default() }
        };
        self.tag = outer;
        Ok(grid.table(SCRIPT_ROW_GAP).with_attribute("scriptlevel", "1"))
    }

    /// The columns of an `array`: `l`, `c` and `r`, with `|` for lines.
    fn columns(&mut self) -> Result<Columns, Error> {
        self.require("{")?;
        let mut columns = Columns { align: Vec::new(), lines: vec![false] };
        loop {
            self.work += 1;
            if self.work > limits::NODES {
                return Err(Error::LimitExceeded(limits::Limit::Nodes));
            }
            let align = match self.take().ok_or_else(|| invalid("missing delimiter"))? {
                'l' => "left",
                'c' => "center",
                'r' => "right",
                '|' => {
                    let line = columns.lines.last_mut().unwrap();
                    if std::mem::replace(line, true) {
                        return Err(Error::Unsupported("array column ||".into()));
                    }
                    continue;
                }
                '}' if columns.align.is_empty() => return Err(invalid("no columns")),
                '}' => return Ok(columns),
                other => return Err(Error::Unsupported(format!("array column {other}"))),
            };
            columns.align.push(align);
            columns.lines.push(false);
        }
    }

    /// The `[t]`, `[c]` or `[b]` after a `\begin`, as `mtable`'s `align`: the row whose baseline is
    /// the table's, or `None` for a centered table.
    fn position(&mut self) -> Result<Option<&'static str>, Error> {
        if !self.rest.starts_with('[') {
            return Ok(None);
        }
        for (option, align) in [("[t]", Some("baseline 1")), ("[c]", None), ("[b]", Some("baseline -1"))] {
            if self.accept(option) {
                return Ok(align);
            }
        }
        Err(invalid("table position"))
    }

    fn array(&mut self, depth: usize) -> Result<Node, Error> {
        self.peek();
        let position = self.position()?;
        let columns = self.columns()?;
        let count = columns.align.len();
        let mut grid = self.grid(count, depth)?;
        let inner = rules(&columns.lines[1..count]);
        if inner.is_some() && grid.columns < count {
            // A line beside columns that no row fills is still drawn.
            grid.rows[0].children.resize_with(count, || Node::new("mtd"));
        }
        let sides = [columns.lines[0], columns.lines[count], grid.lines[0], grid.lines[grid.rows.len()]];
        let mut table = grid.table(ROW_GAP);
        if columns.align.iter().any(|&align| align != "center") {
            table = table.with_attribute("columnalign", columns.align.join(" "));
        }
        if let Some(lines) = inner {
            table = table.with_attribute("columnlines", lines);
        }
        if let Some(align) = position {
            table = table.with_attribute("align", align);
        }
        match sides {
            [false, false, false, false] => Ok(table),
            [true, true, true, true] => Ok(table.with_attribute("frame", "solid")),
            _ => Err(Error::Unsupported("array with lines on some sides".into())),
        }
    }

    /// Equations in display style. Columns are right- and left-aligned by turns, each pair an equation.
    fn aligned(&mut self, most: usize, depth: usize) -> Result<Node, Error> {
        let mut grid = self.grid(most, depth)?;
        for row in &mut grid.rows {
            for cell in row.children.iter_mut().skip(1).step_by(2) {
                follow_operand(&mut cell.children);
            }
        }
        let by_turns = |values: [&str; 2], count: usize| {
            let values: Vec<_> = values.into_iter().cycle().take(count).collect();
            values.join(" ")
        };
        let count = grid.columns;
        let mut table = plain(grid, EQUATION_GAP)?.with_attribute("displaystyle", "true").with_attribute("columnalign", by_turns(["right", "left"], count));
        if count > 1 {
            table = table.with_attribute("columnspacing", by_turns(["0em", "1em"], count - 1));
        }
        Ok(table)
    }

    /// An environment, from the name after its `\begin`.
    pub(super) fn environment(&mut self, depth: usize) -> Result<Node, Error> {
        let start = self.called.start;
        self.require("{")?;
        let end = self
            .rest
            .find('}')
            .ok_or_else(|| invalid("missing environment name"))?;
        let name = &self.rest[..end];
        self.rest = &self.rest[end + 1..];
        let opening = start..self.place();
        let fences = match name {
            "pmatrix" => ["(", ")"],
            "bmatrix" => ["[", "]"],
            "Bmatrix" => ["{", "}"],
            "vmatrix" => ["|", "|"],
            "Vmatrix" => ["‖", "‖"],
            "cases" => ["{", ""],
            _ => ["", ""],
        };
        // Each line of these is an equation, which can have a tag. Other environments are parts of one.
        let lines = matches!(name, "align*" | "gather*") && !matches!(self.tag, Tag::Forbidden);
        let outer = std::mem::replace(&mut self.tag, if lines { Tag::Allowed } else { Tag::Forbidden });
        let any = usize::MAX;
        let table = match name {
            "matrix" | "pmatrix" | "bmatrix" | "Bmatrix" | "vmatrix" | "Vmatrix" => plain(self.grid(any, depth)?, ROW_GAP)?,
            "smallmatrix" => plain(self.grid(any, depth)?, SCRIPT_ROW_GAP)?.with_attribute("scriptlevel", "1").with_attribute("columnspacing", "0.4em"),
            "cases" => plain(self.grid(2, depth)?, ROW_GAP)?.with_attribute("columnalign", "left").with_attribute("columnspacing", "1em"),
            "aligned" | "gathered" => {
                let position = self.position()?;
                let table = if name == "aligned" { self.aligned(any, depth)? } else { self.gathered(depth)? };
                match position {
                    Some(align) => table.with_attribute("align", align),
                    None => table,
                }
            }
            "align*" => self.aligned(any, depth)?,
            "split" => self.aligned(2, depth)?,
            "gather*" => self.gathered(depth)?,
            "array" => self.array(depth)?,
            _ => return Err(Error::Unsupported(name.into())),
        };
        self.tag = outer;
        if !self.at_command("end") {
            return Err(invalid("missing environment end"));
        }
        let start = self.place();
        self.require("\\end")?;
        self.require("{")?;
        self.require(name)?;
        self.require("}")?;
        let closing = start..self.place();
        let [left, right] = [(fences[0], opening), (fences[1], closing)].map(|(fence, markup)| {
            (!fence.is_empty()).then(|| {
                let mut node = Node::new("mo").with_text(fence);
                self.placed(&mut node, markup);
                node
            })
        });
        if left.is_none() && right.is_none() {
            return Ok(table);
        }
        Ok(Node::new("mrow").with_children(left.into_iter().chain([table]).chain(right).collect()))
    }

    fn gathered(&mut self, depth: usize) -> Result<Node, Error> {
        Ok(plain(self.grid(1, depth)?, EQUATION_GAP)?.with_attribute("displaystyle", "true"))
    }
}

/// The table of an environment that has no lines at its edges, with `gap` x-heights between rows.
fn plain(grid: Grid, gap: f64) -> Result<Node, Error> {
    if grid.lines[0] || grid.lines[grid.rows.len()] {
        return Err(Error::Unsupported("\\hline at an edge".into()));
    }
    Ok(grid.table(gap))
}
