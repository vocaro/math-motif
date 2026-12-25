//! Environments: rows of cells separated by `&` and `\\`.

use super::{Parser, invalid};
use crate::{Error, limits, mathml::Node};

/// The space between rows without an argument to `\\`, in x-heights: `mtable`'s default.
const ROW_GAP: f64 = 1.0;
/// Points in an x-height of Computer Modern at 10 points, which lengths in LaTeX documents suit.
const EX: f64 = 4.30554;

/// The rows of a table as they are read.
#[derive(Default)]
struct Grid {
    rows: Vec<Node>,
    /// What each `\\` adds to the space below its row, in x-heights.
    extra: Vec<f64>,
}

impl Grid {
    /// The table, with `gap` x-heights between rows.
    fn table(self, gap: f64) -> Node {
        let gaps = &self.extra[..self.extra.len().min(self.rows.len().saturating_sub(1))];
        let spaced = gap != ROW_GAP || gaps.iter().any(|&extra| extra != 0.0);
        let mut table = Node::new("mtable");
        if spaced && !gaps.is_empty() {
            let gaps: Vec<_> = gaps.iter().map(|extra| ex(gap + extra)).collect();
            table = table.with_attribute("rowspacing", gaps.join(" "));
        }
        table.with_children(self.rows)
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
        return Err(Error::LimitExceeded);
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

    /// Rows up to the end of the environment, which a `\\` may precede without starting another row.
    fn grid(&mut self, depth: usize) -> Result<Grid, Error> {
        let mut grid = Grid::default();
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
            grid.rows.push(Node::new("mtr").with_children(cells));
            if !self.accept("\\\\") {
                return Ok(grid);
            }
            grid.extra.push(self.row_space()?);
            self.peek();
            if self.at_command("end") {
                return Ok(grid);
            }
        }
    }

    /// An environment, from the name after its `\begin`.
    pub(super) fn environment(&mut self, depth: usize) -> Result<Node, Error> {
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
        let table = self.grid(depth)?.table(ROW_GAP);
        if !self.at_command("end") {
            return Err(invalid("missing environment end"));
        }
        self.require("\\end")?;
        self.require("{")?;
        self.require(name)?;
        self.require("}")?;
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
