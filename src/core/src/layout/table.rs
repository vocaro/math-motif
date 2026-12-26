//! Tables (MathML Core 3.5, with MathML 3's attributes), ported from the Swift engine's
//! `Elements.swift`, `TableGrid.swift`, `TableSizing.swift` and `TableStretching.swift`: a grid
//! of cells with spans, labels, alignment, spacing, lines, frame, column widths and stretchy
//! operators that cover their row or column. Cells too wide for the line wrap
//! (`LineBreaking.swift`'s `wrapCells`), and then the alignment groups of each column line up
//! ([`super::align`]).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use super::align::{Columns, Scope, column_group_align, group_align, has_groups, scope};
use super::row::{Rows, TableId};
use super::token::{has_glyph, operator_flags};
use super::lines::IndentAlign;
use super::paragraph::{Paragraph, SLOP};
use super::wrap::WrapPart;
use super::{AlignmentKind, Context, Embellishment, Engine, MathBox, Stretch};
use crate::display::{Color, Frame, Item};
use crate::error::Error;
use crate::geometry::{Path, Point, Rect};
use crate::length::{Length, Unit, flag};
use crate::limits;
use crate::mathml::Node;
use crate::operator::Flags;

/// A source cell's rectangle in the table, apart from the label column.
#[derive(Clone, Debug)]
struct Cell {
    contents: MathBox,
    /// The contents before their groups were aligned, to align again once an operator stretches.
    unaligned: Option<MathBox>,
    align: Option<String>,
    /// The alignment of each of its groups.
    group_align: Vec<String>,
    row_align: String,
    column: usize,
    row_span: usize,
    column_span: usize,
    /// The math axis of the cell's own context.
    axis: f64,
}

/// Sparse occupancy, bounded apart from the number of source nodes. A cell starts at the first
/// completely free rectangle at or after the cell before it. Rows past the table are clipped;
/// malformed spans are one, and excessive valid ones are refused.
#[derive(Clone, Debug)]
struct Grid {
    rows: Vec<Vec<Cell>>,
    occupied: HashSet<usize>,
    columns: usize,
    work: usize,
}

/// A whitespace-separated list attribute, lowercased.
fn list(value: Option<&String>) -> Vec<String> {
    value.map_or_else(Vec::new, |value| value.split_whitespace().map(str::to_lowercase).collect())
}

/// The value for `index`, the last one repeating.
fn pick(values: &[String], index: usize) -> Option<&str> {
    values.get(index.min(values.len().saturating_sub(1))).map(String::as_str)
}

fn vertical(value: Option<&str>) -> Option<String> {
    let value = value?.trim().to_lowercase();
    ["top", "bottom", "center", "baseline", "axis"].contains(&value.as_str()).then_some(value)
}

fn sum(values: &[f64]) -> f64 {
    values.iter().sum()
}

impl Grid {
    fn new(row_count: usize) -> Result<Grid, Error> {
        if row_count > limits::NODES {
            return Err(Error::LimitExceeded);
        }
        Ok(Grid { rows: vec![Vec::new(); row_count], occupied: HashSet::new(), columns: 0, work: 0 })
    }

    fn span(value: Option<&String>) -> Result<usize, Error> {
        let Some(value) = value else { return Ok(1) };
        let digits = value.trim();
        if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return Ok(1);
        }
        let mut result = 0usize;
        for digit in digits.bytes() {
            result = result * 10 + usize::from(digit - b'0');
            if result > limits::NODES {
                return Err(Error::LimitExceeded);
            }
        }
        Ok(result.max(1))
    }

    fn insert(&mut self, mut cell: Cell, row: usize, budget: usize) -> Result<(), Error> {
        let row_span = cell.row_span.min(self.rows.len() - row);
        let column_span = cell.column_span;
        if row_span == 0 || column_span == 0 || column_span > limits::NODES || row_span > (limits::NODES - self.occupied.len()) / column_span {
            return Err(Error::LimitExceeded);
        }
        let allowance = (limits::TABLE_WORK - self.work).min(budget);
        let mut probes = 0;
        let mut column = self.rows[row].last().map_or(0, |last| last.column + last.column_span);
        'search: loop {
            if column > limits::NODES - column_span {
                return Err(Error::LimitExceeded);
            }
            for r in row..row + row_span {
                for c in column..column + column_span {
                    if probes >= allowance {
                        return Err(Error::LimitExceeded);
                    }
                    self.work += 1;
                    probes += 1;
                    if self.occupied.contains(&(r * limits::NODES + c)) {
                        column = c + 1;
                        continue 'search;
                    }
                }
            }
            break;
        }
        for r in row..row + row_span {
            for c in column..column + column_span {
                self.occupied.insert(r * limits::NODES + c);
            }
        }
        self.columns = self.columns.max(column + column_span);
        cell.column = column;
        cell.row_span = row_span;
        self.rows[row].push(cell);
        Ok(())
    }

    /// Single-column widths first, then what spanning cells lack shared equally among their
    /// columns. Gaps inside a span count toward its width.
    fn widths(&self, equal: bool, gaps: &[f64]) -> Vec<f64> {
        self.widths_by(equal, gaps, |_, _, cell| cell.contents.width)
    }

    /// As `widths`, with each cell as wide as `metric` says: given its row, its index in the row,
    /// and the cell.
    fn widths_by(&self, equal: bool, gaps: &[f64], metric: impl Fn(usize, usize, &Cell) -> f64) -> Vec<f64> {
        let metric = &metric;
        let cells = || self.rows.iter().enumerate().flat_map(move |(row, cells)| cells.iter().enumerate().map(move |(index, cell)| (metric(row, index, cell), cell)));
        if equal {
            let width = cells()
                .map(|(width, cell)| (width - sum(&gaps[cell.column..cell.column + cell.column_span - 1])) / cell.column_span as f64)
                .fold(0.0, f64::max);
            return vec![width; self.columns];
        }
        let mut widths = vec![0.0f64; self.columns];
        for (width, cell) in cells().filter(|(_, cell)| cell.column_span == 1) {
            widths[cell.column] = widths[cell.column].max(width);
        }
        for (width, cell) in cells().filter(|(_, cell)| cell.column_span > 1) {
            let extra = (width - span_width(cell, &widths, gaps)).max(0.0) / cell.column_span as f64;
            for width in &mut widths[cell.column..cell.column + cell.column_span] {
                *width += extra;
            }
        }
        widths
    }
}

impl Grid {
    /// Lines up the alignment groups of each column (MathML 3, 3.5.5.10): each group takes the room
    /// of the widest on either side of its point. Only cells that span the same columns align.
    fn align_columns(&mut self, scopes: &[String], right_to_left: bool) -> Result<(), Error> {
        let scope_of = |cell: &Cell| scope(scopes, cell.column, cell.column_span);
        let mut columns = Columns::new();
        for (row, cells) in self.rows.iter_mut().enumerate() {
            for (index, cell) in cells.iter_mut().enumerate() {
                cell.contents.resolve_alignment_targets();
                match scope_of(cell) {
                    Scope::Local => {
                        let groups = cell.contents.alignment_groups(&cell.group_align);
                        if !groups.is_empty() {
                            columns.entry((cell.column, cell.column_span)).or_default().push((row, index, groups));
                        }
                    }
                    Scope::Inherited => cell.contents.alignment.retain(|event| event.kind == AlignmentKind::Mark),
                    Scope::Mixed => cell.contents.alignment.clear(),
                }
            }
        }
        for entries in columns.values() {
            let count = entries.iter().map(|(_, _, groups)| groups.len()).max().unwrap_or(0);
            let (mut left, mut right) = (vec![0.0f64; count], vec![0.0f64; count]);
            for (_, _, groups) in entries {
                for (index, group) in groups.iter().enumerate() {
                    left[index] = left[index].max(group.point - group.start);
                    right[index] = right[index].max(group.end - group.point);
                }
            }
            let width = sum(&left) + sum(&right);
            if !(width.is_finite() && width <= limits::EXTENT) {
                return Err(Error::LimitExceeded);
            }
            for (row, index, groups) in entries {
                let mut position = if right_to_left { width } else { 0.0 };
                let (mut shifts, mut sections) = (Vec::new(), Vec::new());
                for (index, group) in groups.iter().enumerate() {
                    let size = left[index] + right[index];
                    if right_to_left {
                        sections.push((position - size, position));
                        shifts.push(position - right[index] - group.point);
                        position -= size;
                    } else {
                        sections.push((position, position + size));
                        shifts.push(position + left[index] - group.point);
                        position += size;
                    }
                }
                let cell = &mut self.rows[*row][*index];
                let aligned = cell.contents.aligning(groups, &shifts, width, right_to_left, &sections);
                cell.unaligned = Some(std::mem::replace(&mut cell.contents, aligned));
            }
        }
        for cell in self.rows.iter_mut().flatten() {
            if scope_of(cell) != Scope::Inherited {
                cell.contents.alignment.clear();
            }
        }
        Ok(())
    }
}

fn span_width(cell: &Cell, widths: &[f64], gaps: &[f64]) -> f64 {
    let end = cell.column + cell.column_span;
    sum(&widths[cell.column..end]) + sum(&gaps[cell.column..end - 1])
}

/// A column's authored width: a floor when fixed, a share of the table's width when relative.
#[derive(Clone, Copy, PartialEq)]
enum Column {
    Auto,
    Fit,
    Fixed(f64),
    Fraction(f64),
}

/// Authored widths are preferences above the content's widths. Fixed column lengths are floors;
/// percentages divide the table's width, and fit columns take the remaining space.
struct Sizing {
    equal: bool,
    columns: Vec<Column>,
    requested: Option<f64>,
    label_gutter: f64,
}

impl Sizing {
    /// Makes room for labels beside the table.
    fn reserve(&mut self, gutter: f64) {
        self.label_gutter += gutter;
        self.requested = self.requested.map(|width| width + gutter);
    }

    fn is_active(&self) -> bool {
        self.equal || self.requested.is_some() || self.columns.iter().any(|column| *column != Column::Auto)
    }

    fn minimum(&self, content: &[f64]) -> Vec<f64> {
        let mut result: Vec<f64> = content
            .iter()
            .zip(&self.columns)
            .map(|(&width, column)| if let Column::Fixed(fixed) = column { width.max(*fixed) } else { width })
            .collect();
        if self.equal {
            let widest = result.iter().copied().fold(0.0, f64::max);
            result = vec![widest; result.len()];
        }
        result
    }

    /// The columns' widths: content and floors first, then authored preferences, reduced
    /// toward the floors when they ask for more than the table has, with what is left to fit
    /// columns, or else automatic ones. Fit columns fill the `budget` the table wraps to.
    fn allocate(&self, content: &[f64], minimum: &[f64], budget: f64, fixed: f64) -> Vec<f64> {
        if content.is_empty() {
            return Vec::new();
        }
        let preferred: f64 = content
            .iter()
            .zip(minimum)
            .zip(&self.columns)
            .map(|((&content, &minimum), column)| match column {
                Column::Fixed(_) | Column::Fit => minimum,
                _ => content.max(minimum),
            })
            .sum::<f64>()
            + fixed;
        let fit = self.columns.contains(&Column::Fit);
        let desired = self.requested.unwrap_or(if fit { budget } else { preferred });
        let target = (sum(minimum) + fixed).max(desired.min(budget));
        let room = (target - fixed).max(0.0);
        if self.equal {
            let widest = minimum.iter().copied().fold(0.0, f64::max);
            return vec![widest.max(room / content.len() as f64); content.len()];
        }
        let mut upper: Vec<f64> = content.iter().zip(minimum).map(|(&a, &b)| a.max(b)).collect();
        for (index, column) in self.columns.iter().enumerate() {
            match *column {
                Column::Fixed(width) => upper[index] = minimum[index].max(width),
                Column::Fraction(fraction) => upper[index] = minimum[index].max(fraction * (target - self.label_gutter).max(0.0)),
                Column::Fit => upper[index] = minimum[index],
                Column::Auto => {}
            }
        }
        let occupied = sum(&upper);
        if occupied > room {
            // Even oversubscribed percentages stay bounded: keep content and fixed floors, and
            // reduce the preferences toward them to fit.
            let (mut low, mut high) = (0.0f64, 1.0f64);
            for _ in 0..48 {
                let level = (low + high) / 2.0;
                let total: f64 = upper.iter().zip(minimum).map(|(&upper, &minimum)| minimum + (upper - minimum) * level).sum();
                if total <= room { low = level } else { high = level }
            }
            return upper.iter().zip(minimum).map(|(&upper, &minimum)| minimum + (upper - minimum) * low).collect();
        }
        let indices = |wanted: Column| -> Vec<usize> { (0..upper.len()).filter(|&index| self.columns[index] == wanted).collect() };
        let mut flexible = indices(Column::Fit);
        if flexible.is_empty() {
            flexible = indices(Column::Auto);
        }
        if flexible.is_empty() {
            flexible = (0..upper.len()).collect();
        }
        let extra = (room - occupied) / flexible.len() as f64;
        for index in flexible {
            upper[index] += extra;
        }
        upper
    }
}

/// A nested table's cells as they were first laid out, before they were wrapped to its columns.
#[derive(Debug)]
struct Measured {
    attributes: BTreeMap<String, String>,
    context: Context,
    grid: Grid,
    labels: Vec<Option<Cell>>,
    /// Each row's.
    contexts: Vec<Context>,
    row_axes: Vec<f64>,
    nodes: usize,
    work: usize,
}

/// The nested tables of one pass. A cell laid out again, narrower, takes the cells of the tables in
/// it from here: laid out afresh they would break to the width of the whole cell, whatever is
/// beside them, and each level of nesting would multiply the work.
#[derive(Default, Debug)]
pub(crate) struct MeasuredTables {
    /// By the `mtable`, or the `mtr` outside a table. Only the formula's own nodes have an identity:
    /// a table that layout copies is not kept.
    tables: HashMap<TableId, Vec<Arc<Measured>>>,
    /// How many tables the cell being laid out is in.
    depth: usize,
    /// Whether a cell is being laid out again.
    again: bool,
}

/// What a table lays out again: the cell's node and its row's context.
struct Source<'n> {
    node: &'n Node,
    context: Context,
}

/// A stretchy operator that is all of a cell: its core, and the path of child indices to it.
struct OperatorCell {
    core: Node,
    path: Vec<usize>,
    horizontal: bool,
}

/// The core of an `mtd` that holds one embellished operator, with the path to it.
fn table_operator_core(rows: &Rows, source: &Node) -> Option<(Node, Vec<usize>)> {
    if source.name != "mtd" || source.children.len() != 1 {
        return None;
    }
    let mut node = &source.children[0];
    let mut path = vec![0];
    for _ in 0..limits::DEPTH {
        if node.name == "mo" {
            return Some((node.clone(), path));
        }
        let child = rows.core_index(node)?;
        path.push(child);
        node = node.children.get(child)?;
    }
    None
}

/// `source` with the node at `path` replaced by `core`.
fn replacing_core(source: &Node, path: &[usize], core: Node) -> Node {
    let Some((&first, rest)) = path.split_first() else { return core };
    let mut copy = source.clone();
    copy.children[first] = replacing_core(&source.children[first], rest, core);
    copy
}

impl Engine<'_> {
    fn count_table_work(&mut self, count: usize) -> Result<(), Error> {
        self.pass.table_work += count;
        if self.pass.table_work > limits::TABLE_WORK { Err(Error::LimitExceeded) } else { Ok(()) }
    }

    fn axis(&self, context: &Context) -> f64 {
        self.constant(|c| c.axis_height, context)
    }

    /// Lays a cell out again with its rows broken to `width`, apart from the formula: what it counts
    /// does not count twice.
    fn relayout(&mut self, node: &Node, context: &Context, width: f64, embellishment: Embellishment, depth: usize) -> Result<MathBox, Error> {
        let none = HashMap::new();
        let tables = std::mem::take(&mut self.pass.measured_tables.tables);
        let (result, tables) = self.apart(Some((&(0..0), &none, width, width)), |engine| {
            engine.pass.measured_tables = MeasuredTables { tables, depth: 0, again: true };
            let result = engine.layout(node, context, embellishment, depth);
            (result, std::mem::take(&mut engine.pass.measured_tables.tables))
        });
        self.pass.measured_tables.tables = tables;
        result
    }

    /// Narrows the columns of a table wider than the line, and wraps the cells that no longer fit
    /// theirs into stacked rows: a column's width "should be used as the line wrapping width for
    /// linebreaking, and each entry in an mtable is linewrapped as needed" (MathML 3, 3.1.7.1).
    /// Columns narrower than an equal share keep their width and the rest share what is left,
    /// none below its widest unbreakable unit. A cell with a forced break is stacked whatever the
    /// width. `fixed` is the width of everything but the columns. Labels that may overlap the rows
    /// go beside the table where the budget has room for it whole and for `overlap_gutter`, which
    /// `sizing` then has. Returns the columns' widths and the least the table can be, which is its
    /// width without that gutter.
    #[allow(clippy::too_many_arguments)]
    fn wrap_cells(&mut self, grid: &mut Grid, sources: &[Vec<Source>], column_align: &[String], gaps: &[f64], mut fixed: f64, overlap_gutter: Option<f64>, scopes: &[String], right_to_left: bool, sizing: &mut Sizing, depth: usize) -> Result<(Vec<f64>, f64), Error> {
        let part = self.pass.wrapped.parts.len();
        let budget = self.next_wrap_width();
        self.pass.wrapped.parts.push(WrapPart { natural: 0.0, width: 0.0, minimum: 0.0 });
        let align = |cell: &Cell| -> IndentAlign {
            let name = cell.align.clone().or_else(|| column_align.get(cell.column.min(column_align.len().saturating_sub(1))).cloned());
            match name.as_deref() {
                Some("left") => IndentAlign::Left,
                Some("right") => IndentAlign::Right,
                _ => IndentAlign::Center,
            }
        };
        let original = grid.rows.clone();
        let has_groups = grid.rows.iter().flatten().any(|cell| {
            scope(scopes, cell.column, cell.column_span) == Scope::Local && !cell.contents.alignment_groups(&cell.group_align).is_empty()
        });
        // Asked before a forced break stacks a cell, which is then a box and no row.
        let several = grid.rows.iter().flatten().any(|cell| cell.contents.row.as_ref().is_some_and(|row| row.several));
        let mut paragraphs: Vec<Vec<Option<Paragraph>>> = grid.rows.iter().map(|row| row.iter().map(|_| None).collect()).collect();
        for row in 0..grid.rows.len() {
            for column in 0..grid.rows[row].len() {
                let cell = &grid.rows[row][column];
                if !cell.contents.row.as_ref().is_some_and(|row| row.forced) {
                    continue;
                }
                let paragraph = Paragraph::new(cell.contents.clone(), 0.0);
                let alignment = align(cell);
                if let Some(stacked) = self.wrapped_paragraph(&paragraph, f64::INFINITY, alignment) {
                    grid.rows[row][column].contents = stacked;
                }
                paragraphs[row][column] = Some(paragraph);
            }
        }
        let unaligned_rows = grid.rows.clone();
        grid.align_columns(scopes, right_to_left)?;
        let mut natural = grid.widths(sizing.equal, gaps);
        let natural_rows = std::mem::replace(&mut grid.rows, unaligned_rows);
        let without_gutter = fixed;
        if let Some(gutter) = overlap_gutter {
            let table = (sum(&sizing.minimum(&natural)) + fixed).max(sizing.requested.unwrap_or(0.0));
            if table + gutter <= budget + SLOP {
                fixed += gutter;
                sizing.reserve(gutter);
            }
        }
        let mut width = sum(&natural) + fixed;
        self.pass.wrapped.parts[part] = WrapPart { natural: width, width, minimum: width };
        for row in 0..grid.rows.len() {
            for column in 0..grid.rows[row].len() {
                if paragraphs[row][column].is_none() {
                    paragraphs[row][column] = Some(Paragraph::new(grid.rows[row][column].contents.clone(), 0.0));
                }
            }
        }
        let mut cell_minima = vec![Vec::new(); grid.rows.len()];
        for row in 0..grid.rows.len() {
            for column in 0..grid.rows[row].len() {
                let paragraph = paragraphs[row][column].as_ref().unwrap();
                let least = if paragraph.has_table() {
                    Paragraph::minimum_tables(&original[row][column].contents).widest(self)
                } else {
                    paragraph.widest(self)
                };
                cell_minima[row].push(least.min(grid.rows[row][column].contents.width));
            }
        }
        let mut least = grid.widths_by(sizing.equal, gaps, |row, index, _| cell_minima[row][index]);
        let mut minimum = sum(&least) + without_gutter;
        // The least an aligned column can be is the shared room of its broken groups, not its widest
        // unit: lay the cells out as narrow as they go and align them.
        let mut minimum_rows = None;
        if has_groups {
            let unaligned_rows = grid.rows.clone();
            for row in 0..grid.rows.len() {
                for column in 0..grid.rows[row].len() {
                    let rebuilt = if paragraphs[row][column].as_ref().unwrap().has_table() {
                        let rebuilt = self.relayout(sources[row][column].node, &sources[row][column].context, 0.0, Embellishment::NONE, depth + 2)?;
                        grid.rows[row][column].contents = rebuilt.clone();
                        Some(Paragraph::new(rebuilt, 0.0))
                    } else {
                        None
                    };
                    let paragraph = rebuilt.as_ref().or(paragraphs[row][column].as_ref()).unwrap();
                    let alignment = align(&grid.rows[row][column]);
                    if let Some(stacked) = self.wrapped_paragraph(paragraph, 0.0, alignment) {
                        grid.rows[row][column].contents = stacked;
                    }
                }
            }
            grid.align_columns(scopes, right_to_left)?;
            let smallest = grid.widths(sizing.equal, gaps);
            let smallest_rows = std::mem::replace(&mut grid.rows, unaligned_rows);
            // Negative spacing, or ink that depends on height, may make breaking wider.
            if sum(&smallest) + fixed < width {
                minimum = sum(&smallest) + without_gutter;
                least = smallest;
                minimum_rows = Some(smallest_rows);
            } else {
                minimum = sum(&natural) + without_gutter;
                least = natural.clone();
                minimum_rows = Some(natural_rows.clone());
            }
        }
        // Wraps each cell wider than its share of `shares`.
        let mut wrap_to = |engine: &mut Self, grid: &mut Grid, shares: &[f64]| -> Result<(), Error> {
            for row in 0..grid.rows.len() {
                for column in 0..grid.rows[row].len() {
                    let share = span_width(&grid.rows[row][column], shares, gaps);
                    if grid.rows[row][column].contents.width <= share + SLOP {
                        continue;
                    }
                    let mut paragraph = paragraphs[row][column].take().unwrap();
                    if paragraph.has_table() {
                        let rebuilt = engine.relayout(sources[row][column].node, &sources[row][column].context, share, Embellishment::NONE, depth + 2)?;
                        grid.rows[row][column].contents = rebuilt.clone();
                        paragraph = Paragraph::new(rebuilt, 0.0);
                    }
                    let alignment = align(&grid.rows[row][column]);
                    if let Some(stacked) = engine.wrapped_paragraph(&paragraph, share, alignment) {
                        grid.rows[row][column].contents = stacked;
                    }
                    paragraphs[row][column] = Some(paragraph);
                }
            }
            Ok(())
        };
        if sizing.is_active() {
            least = sizing.minimum(&least);
            minimum = sum(&least) + without_gutter;
            if least.is_empty() {
                if let Some(desired) = sizing.requested {
                    width = fixed.max(desired.min(budget));
                    if width > minimum + SLOP {
                        self.loose(width);
                    }
                    self.pass.wrapped.parts[part] = WrapPart { natural: width, width, minimum };
                    self.note(width, minimum, true);
                    return Ok((vec![(width - fixed).max(0.0)], minimum));
                }
            }
            let shares = sizing.allocate(&natural, &least, budget, fixed);
            wrap_to(self, grid, &shares)?;
            grid.align_columns(scopes, right_to_left)?;
            let mut measured = grid.widths(sizing.equal, gaps);
            // Breaking a cell takes no account of the room other cells add to its groups.
            if let Some(rows) = minimum_rows.filter(|_| sum(&measured) > sum(&shares) + SLOP) {
                grid.rows = rows;
                measured = grid.widths(sizing.equal, gaps);
            }
            let mut tracks: Vec<f64> = shares.iter().zip(&measured).map(|(&a, &b)| a.max(b)).collect();
            if sizing.equal {
                tracks = vec![tracks.iter().copied().fold(0.0, f64::max); tracks.len()];
            }
            width = sum(&tracks) + fixed;
            if width > minimum + SLOP {
                self.loose(width);
            }
            self.pass.wrapped.parts[part] = WrapPart { natural: width.max(sum(&natural) + fixed), width, minimum };
            self.note(width, minimum, true);
            return Ok((tracks, minimum));
        }
        // Nested minima are found even without a finite budget: the containing table needs them.
        let line = self.wrap.line_width;
        if !(line.is_finite() && width > budget.min(line / 2.0)) {
            grid.rows = natural_rows;
            if several || width > minimum + SLOP {
                self.loose(width);
            }
            self.pass.wrapped.parts[part].minimum = minimum;
            return Ok((natural, minimum));
        }
        if budget <= minimum + SLOP {
            if let Some(rows) = minimum_rows {
                grid.rows = rows;
                self.pass.wrapped.parts[part].width = minimum;
                self.pass.wrapped.parts[part].minimum = minimum;
                return Ok((least, minimum));
            }
        }
        if width > budget + SLOP {
            let room = budget - fixed;
            let upper: Vec<f64> = natural.iter().zip(&least).map(|(&a, &b)| a.max(b)).collect();
            let filled = |level: f64| -> f64 { upper.iter().zip(&least).map(|(&upper, &least)| upper.min(least.max(level))).sum() };
            let (mut low, mut high) = (0.0f64, upper.iter().copied().fold(0.0, f64::max));
            if filled(0.0) < room {
                for _ in 0..48 {
                    let level = (low + high) / 2.0;
                    if filled(level) <= room { low = level } else { high = level }
                }
            }
            let shares: Vec<f64> = upper.iter().zip(&least).map(|(&upper, &least)| upper.min(least.max(low))).collect();
            wrap_to(self, grid, &shares)?;
            grid.align_columns(scopes, right_to_left)?;
            natural = grid.widths(sizing.equal, gaps);
            width = sum(&natural) + fixed;
            if let Some(rows) = minimum_rows.filter(|_| width > budget + SLOP) {
                grid.rows = rows;
                width = minimum;
            }
        } else {
            grid.rows = natural_rows;
        }
        if width > minimum + SLOP {
            self.loose(width);
        }
        self.pass.wrapped.parts[part].width = width;
        self.pass.wrapped.parts[part].minimum = minimum;
        self.note(width, minimum, true);
        Ok((grid.widths(sizing.equal, gaps), minimum))
    }

    /// `mtable`: a grid of rows aligned on their baselines with `columnalign`, `rowspacing`,
    /// `columnspacing`, lines and frame, centered on the math axis by default. `mlabeledtr`
    /// labels form a column at the side. Spanning cells reserve rectangles in a bounded grid.
    /// An `mtr` or `mlabeledtr` outside a table is one with that row and no attributes.
    pub(crate) fn table(&mut self, node: &Node, context: &Context, depth: usize) -> Result<MathBox, Error> {
        if depth + 2 >= limits::DEPTH {
            return Err(Error::LimitExceeded);
        }
        let none = BTreeMap::new();
        let (attributes, row_nodes) = if node.name == "mtable" { (&node.attributes, &node.children[..]) } else { (&none, std::slice::from_ref(node)) };
        // Cells are in text style whatever surrounds the table, unless the table itself says
        // otherwise (MathML Core 3.5.1).
        let mut cell_context = context.clone();
        cell_context.display = flag(attributes.get("displaystyle").map(String::as_str)).unwrap_or(false);
        cell_context.track_alignment = context.track_alignment || row_nodes.iter().any(has_groups);
        cell_context.alignment_baseline = true;
        let table_groups = column_group_align(attributes.get("groupalign").or(context.table_group_align.as_ref()));
        let table_row_align = list(attributes.get("rowalign").or(context.table_row_align.as_ref()));
        let id = self.rows.table_id(node);
        if let Some(id) = id.filter(|_| self.pass.measured_tables.again) {
            let known = self.pass.measured_tables.tables.get(&id).and_then(|known| known.iter().find(|known| known.attributes == *attributes && known.context == *context)).cloned();
            if let Some(known) = known {
                self.count_nodes(known.nodes)?;
                self.count_table_work(known.work)?;
                let mut grid = known.grid.clone();
                for cell in grid.rows.iter_mut().flatten() {
                    self.restamp_alignment(&mut cell.contents);
                }
                let sources: Vec<Vec<Source>> = row_nodes.iter().zip(&known.contexts).map(|(row, context)| {
                    let cells = match row.name.as_str() {
                        "mtr" => &row.children[..],
                        "mlabeledtr" => row.children.get(1..).unwrap_or_default(),
                        _ => std::slice::from_ref(row),
                    };
                    cells.iter().map(|node| Source { node, context: context.clone() }).collect()
                }).collect();
                return self.assemble_table(attributes, row_nodes, context, grid, known.labels.clone(), &sources, &known.row_axes, depth);
            }
        }
        let (nodes, work) = (self.pass.nodes, self.pass.table_work);
        self.pass.measured_tables.depth += 1;
        let mut contexts = Vec::new();
        let mut grid = Grid::new(row_nodes.len())?;
        let mut labels: Vec<Option<Cell>> = Vec::new();
        let mut sources: Vec<Vec<Source>> = Vec::new();
        let mut row_axes = Vec::new();
        for (row_index, row_node) in row_nodes.iter().enumerate() {
            let is_row = matches!(row_node.name.as_str(), "mtr" | "mlabeledtr");
            let (row_context, mut cell_nodes) = if is_row {
                // A row is a node as its cells are, though only they are laid out.
                self.count_nodes(1)?;
                (self.inherit(row_node, &cell_context), &row_node.children[..])
            } else {
                (cell_context.clone(), std::slice::from_ref(row_node))
            };
            let mut label = None;
            if row_node.name == "mlabeledtr" && !cell_nodes.is_empty() {
                label = Some(&cell_nodes[0]);
                cell_nodes = &cell_nodes[1..];
            }
            let row_align = list(row_node.attributes.get("columnalign"));
            let row_groups = column_group_align(row_node.attributes.get("groupalign"));
            let row_vertical = is_row
                .then(|| vertical(row_node.attributes.get("rowalign").map(String::as_str)))
                .flatten()
                .or_else(|| vertical(pick(&table_row_align, row_index)))
                .unwrap_or_else(|| "baseline".to_string());
            row_axes.push(self.axis(&row_context));
            contexts.push(row_context.clone());
            let mut row_sources = Vec::new();
            for cell in cell_nodes {
                row_sources.push(Source { node: cell, context: row_context.clone() });
                let contents = self.layout(cell, &row_context, Embellishment::NONE, depth + 2)?;
                let cell_context = self.inherit(cell, &row_context);
                let entry = Cell {
                    contents,
                    unaligned: None,
                    group_align: Vec::new(),
                    align: cell.attributes.get("columnalign").map(|value| value.trim().to_lowercase()),
                    row_align: vertical(cell.attributes.get("rowalign").map(String::as_str)).unwrap_or_else(|| row_vertical.clone()),
                    column: 0,
                    row_span: Grid::span(cell.attributes.get("rowspan"))?,
                    column_span: Grid::span(cell.attributes.get("columnspan"))?,
                    axis: self.axis(&cell_context),
                };
                let old_work = grid.work;
                grid.insert(entry, row_index, limits::TABLE_WORK.saturating_sub(self.pass.table_work))?;
                self.count_table_work(grid.work - old_work)?;
                // Row alignment lists address grid columns, occupied ones included.
                let inserted = grid.rows[row_index].last_mut().unwrap();
                let pick_groups = |lists: &[Vec<String>]| lists.get(inserted.column.min(lists.len().saturating_sub(1))).cloned();
                inserted.group_align = cell.attributes.get("groupalign").map(|value| group_align(value))
                    .or_else(|| pick_groups(&row_groups))
                    .or_else(|| pick_groups(&table_groups))
                    .unwrap_or_default();
                if inserted.align.is_none() {
                    inserted.align = pick(&row_align, inserted.column).map(str::to_string);
                }
            }
            sources.push(row_sources);
            labels.push(match label {
                Some(label) => {
                    // Labels have their own gutter; spans reserve no place in the grid for them
                    // (MathML 3, 3.5.4.2), but still touch row tracks.
                    let row_span = Grid::span(label.attributes.get("rowspan"))?.min(grid.rows.len() - row_index);
                    Grid::span(label.attributes.get("columnspan"))?;
                    self.count_table_work(row_span)?;
                    let mut contents = self.layout(label, &row_context, Embellishment::NONE, depth + 2)?;
                    contents.alignment.clear();
                    let label_context = self.inherit(label, &row_context);
                    Some(Cell {
                        contents,
                        unaligned: None,
                        group_align: Vec::new(),
                        // A row's attributes apply to its label too (MathML 3, 3.5.3.2).
                        align: label.attributes.get("columnalign").or(row_node.attributes.get("columnalign")).and_then(|value| value.split_whitespace().next()).map(str::to_lowercase),
                        row_align: vertical(label.attributes.get("rowalign").map(String::as_str)).unwrap_or(row_vertical),
                        column: 0,
                        row_span,
                        column_span: 1,
                        axis: self.axis(&label_context),
                    })
                }
                None => None,
            });
        }
        self.pass.measured_tables.depth -= 1;
        if let Some(id) = id.filter(|_| self.pass.measured_tables.depth > 0 && !self.pass.measured_tables.again) {
            let measured = Measured {
                attributes: attributes.clone(),
                context: context.clone(),
                grid: grid.clone(),
                labels: labels.clone(),
                contexts,
                row_axes: row_axes.clone(),
                nodes: self.pass.nodes - nodes,
                work: self.pass.table_work - work,
            };
            self.pass.measured_tables.tables.entry(id).or_default().push(Arc::new(measured));
        }
        self.assemble_table(attributes, row_nodes, context, grid, labels, &sources, &row_axes, depth)
    }

    fn sizing(&self, attributes: &BTreeMap<String, String>, context: &Context, columns: usize, label_gutter: f64) -> Sizing {
        let parse = |text: Option<&str>| -> Column {
            let Some(text) = text else { return Column::Auto };
            if text == "fit" {
                return Column::Fit;
            }
            let Some(value) = Length::parse(text).filter(|value| value.value >= 0.0) else { return Column::Auto };
            match value.unit {
                Unit::Percent | Unit::Multiple => Column::Fraction(value.value.min(1000.0)),
                Unit::Points | Unit::Em | Unit::Ex => value
                    .resolve(context.font_size, self.x_height(context), None, None)
                    .map_or(Column::Auto, Column::Fixed),
                _ => Column::Auto,
            }
        };
        let widths = list(attributes.get("columnwidth"));
        // A relative table width is relative to the line, when there is one.
        let line = self.wrap.line_width;
        let requested = match parse(attributes.get("width").map(|value| value.trim().to_lowercase()).as_deref()) {
            Column::Fixed(width) => Some(width + label_gutter),
            Column::Fraction(fraction) if line.is_finite() => Some((fraction * line).min(1000.0 * context.font_size) + label_gutter),
            _ => None,
        };
        // "fit" shares what is left of a width (MathML 3, 3.5.1.2). With none there is nothing to share.
        let has_width = requested.is_some() || self.next_wrap_width().is_finite();
        let column = |index: usize| Some(parse(pick(&widths, index))).filter(|&column| has_width || column != Column::Fit).unwrap_or(Column::Auto);
        Sizing {
            equal: flag(attributes.get("equalcolumns").map(String::as_str)) == Some(true),
            columns: (0..columns).map(column).collect(),
            requested,
            label_gutter,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn assemble_table(&mut self, attributes: &BTreeMap<String, String>, row_nodes: &[Node], context: &Context, mut grid: Grid, labels: Vec<Option<Cell>>, sources: &[Vec<Source>], row_axes: &[f64], depth: usize) -> Result<MathBox, Error> {
        let columns = grid.columns;
        let row_count = grid.rows.len();
        let (em, ex) = (context.font_size, self.x_height(context));
        let spacing = |engine: &Self, name: &str, standard: f64, count: usize| -> Vec<f64> {
            let values = list(attributes.get(name));
            (0..count)
                .map(|index| {
                    pick(&values, index)
                        .and_then(|value| engine.length(Some(&value.to_string()), context, Some(em)))
                        .map_or(standard, |value| value.max(0.0))
                })
                .collect()
        };
        let row_gaps = spacing(self, "rowspacing", ex, row_count.saturating_sub(1));
        let column_gaps = spacing(self, "columnspacing", 0.8 * em, columns.saturating_sub(1));
        let row_lines = list(attributes.get("rowlines"));
        let column_lines = list(attributes.get("columnlines"));
        let frame = attributes.get("frame").map_or("none".to_string(), |value| value.trim().to_lowercase());
        let framing = list(attributes.get("framespacing"));
        let frame_length = |index: usize, standard: f64| pick(&framing, index).and_then(|value| self.length(Some(&value.to_string()), context, None)).unwrap_or(standard);
        let frame_x = if frame == "none" { 0.0 } else { frame_length(0, 0.4 * em) };
        let frame_y = if frame == "none" { 0.0 } else { frame_length(1, 0.5 * ex) };
        let table_align = list(attributes.get("columnalign"));
        let label_gap = self.length(attributes.get("minlabelspacing"), context, Some(em)).unwrap_or(0.8 * em).max(0.0);
        let side = attributes.get("side").map_or("right".to_string(), |value| value.trim().to_lowercase());
        let may_overlap = side == "leftoverlap" || side == "rightoverlap";
        let label_gutter = labels.iter().flatten().map(|label| label.contents.width).reduce(f64::max).map_or(0.0, |width| width + label_gap);
        let mut sizing = self.sizing(attributes, context, columns, if may_overlap { 0.0 } else { label_gutter });
        let fixed = sum(&column_gaps) + 2.0 * frame_x + sizing.label_gutter;
        // Cells too wide for their columns wrap, as narrow as the line asks.
        let scopes = list(attributes.get("alignmentscope"));
        let rtl = context.right_to_left;
        let (mut widths, minimum) = self.wrap_cells(&mut grid, sources, &table_align, &column_gaps, fixed, may_overlap.then_some(label_gutter), &scopes, rtl, &mut sizing, depth)?;
        let label_width = sizing.label_gutter;
        let overlaps = label_width < label_gutter;
        let allocated = if sizing.is_active() { widths.clone() } else { Vec::new() };
        self.stretch_cells(&mut grid, sources, &row_gaps, &column_gaps, &widths, &allocated, depth)?;
        grid.align_columns(&scopes, rtl)?;
        let stretched = grid.widths(sizing.equal, &column_gaps);
        if columns > 0 {
            widths = widths.iter().zip(&stretched).map(|(&a, &b)| a.max(b)).collect();
        }
        if sizing.equal {
            widths = vec![widths.iter().copied().fold(0.0, f64::max); widths.len()];
        }

        let with_label = |row: &[Cell], index: usize| -> Vec<Cell> {
            let mut cells = row.to_vec();
            if !overlaps {
                cells.extend(labels[index].clone());
            }
            cells
        };
        let mut ascents = vec![0.0f64; row_count];
        let mut descents = vec![0.0f64; row_count];
        for (index, row) in grid.rows.iter().enumerate() {
            let mut tallest = 0.0f64;
            for cell in with_label(row, index) {
                if cell.row_span == 1 {
                    tallest = tallest.max(cell.contents.height());
                }
                if cell.row_align != "baseline" && cell.row_align != "axis" {
                    continue;
                }
                let shift = if cell.row_align == "axis" { row_axes[index] - cell.axis } else { 0.0 };
                ascents[index] = ascents[index].max(cell.contents.ascent + shift);
                if cell.row_span == 1 {
                    descents[index] = descents[index].max(cell.contents.descent - shift);
                }
            }
            let extra = (tallest - ascents[index] - descents[index]).max(0.0) / 2.0;
            ascents[index] += extra;
            descents[index] += extra;
        }
        for (index, row) in grid.rows.iter().enumerate() {
            for cell in with_label(row, index).into_iter().filter(|cell| cell.row_span > 1) {
                let end = index + cell.row_span;
                let anchored = cell.row_align == "baseline" || cell.row_align == "axis";
                let shift = if cell.row_align == "axis" { row_axes[index] - cell.axis } else { 0.0 };
                let available = sum(&descents[index..end]) + sum(&ascents[index + 1..end]) + sum(&row_gaps[index..end - 1])
                    + if anchored { 0.0 } else { ascents[index] };
                let required = if anchored { cell.contents.descent - shift } else { cell.contents.height() };
                let extra = (required - available).max(0.0) / cell.row_span as f64;
                for descent in &mut descents[index..end] {
                    *descent += extra;
                }
            }
        }
        if flag(attributes.get("equalrows").map(String::as_str)) == Some(true) {
            let tallest = ascents.iter().zip(&descents).map(|(a, d)| a + d).fold(0.0, f64::max);
            for index in 0..row_count {
                let extra = (tallest - ascents[index] - descents[index]).max(0.0) / 2.0;
                ascents[index] += extra;
                descents[index] += extra;
            }
        }

        let grid_width = sum(&widths) + sum(&column_gaps);
        let height = sum(&ascents) + sum(&descents) + sum(&row_gaps) + 2.0 * frame_y;
        // `align`: axis (default), center or baseline, top, bottom, for the whole table or for
        // the row whose number follows, counted from the bottom when negative. A number that
        // names no row is ignored (MathML 3, 3.5.1.2).
        let align_parts = list(attributes.get("align"));
        let mut baselines = Vec::with_capacity(row_count);
        let mut y = frame_y;
        for index in 0..row_count {
            baselines.push(y + ascents[index]);
            y += ascents[index] + descents[index] + row_gaps.get(index).copied().unwrap_or(0.0);
        }
        let axis = self.axis(context);
        let alignment = align_parts.first().map_or("axis", String::as_str);
        let rows = row_count as i64;
        let numbered = align_parts.get(1).and_then(|number| number.parse::<i64>().ok()).filter(|&number| number != 0 && (-rows..=rows).contains(&number));
        let top = match numbered {
            Some(number) => {
                let row = if number > 0 { number - 1 } else { rows + number } as usize;
                match alignment {
                    "top" => baselines[row] - ascents[row],
                    "bottom" => baselines[row] + descents[row],
                    "center" => baselines[row] + (descents[row] - ascents[row]) / 2.0,
                    "axis" => baselines[row] - row_axes[row] + axis,
                    _ => baselines[row],
                }
            }
            None => match alignment {
                "top" => 0.0,
                "bottom" => height,
                "center" | "baseline" => height / 2.0,
                _ => height / 2.0 + axis,
            },
        };
        let mut result = MathBox::default();
        let labels_left = side.starts_with("left");
        let grid_x = if labels_left { label_width } else { 0.0 };
        let mut column_starts = Vec::with_capacity(columns);
        let mut column_ends = Vec::with_capacity(columns);
        let mut x = grid_x + frame_x;
        for (index, width) in widths.iter().enumerate() {
            column_starts.push(x);
            column_ends.push(x + width);
            x += width + column_gaps.get(index).copied().unwrap_or(0.0);
        }
        // Grid indices stay in source order. Reflect column edges, not cells, physical column
        // alignment or the labels, which are placed apart.
        if rtl {
            for index in 0..widths.len() {
                let start = column_starts[index];
                column_starts[index] = 2.0 * grid_x + grid_width + 2.0 * frame_x - column_ends[index];
                column_ends[index] = 2.0 * grid_x + grid_width + 2.0 * frame_x - start;
            }
        }
        let cell_baseline = |cell: &Cell, row: usize| {
            let end = row + cell.row_span - 1;
            let cell_top = top - baselines[row] + ascents[row];
            let cell_bottom = top - baselines[end] - descents[end];
            match cell.row_align.as_str() {
                "top" => cell_top - cell.contents.ascent,
                "bottom" => cell_bottom + cell.contents.descent,
                "center" => (cell_top + cell_bottom - cell.contents.ascent + cell.contents.descent) / 2.0,
                "axis" => top - baselines[row] + row_axes[row] - cell.axis,
                _ => top - baselines[row],
            }
        };
        // A row's background is behind its cells and the gaps between them, and reaches over its
        // label where that is beside the table. The gaps between rows are not a row's
        // (`rowspacing`, MathML 3, 3.5.1.2). All are behind the cells, which may span rows.
        let band = |index: usize| {
            let (mut left, mut right) = (grid_x + frame_x, grid_x + frame_x + grid_width);
            if labels[index].is_some() && !overlaps {
                if labels_left { left = 0.0 } else { right += frame_x + label_width }
            }
            Rect::new(left, top - baselines[index] - descents[index], right - left, ascents[index] + descents[index])
        };
        let is_row = |row: &&Node| matches!(row.name.as_str(), "mtr" | "mlabeledtr");
        let mut filled = vec![false; row_count];
        for (index, row) in row_nodes.iter().enumerate().filter(|(_, row)| is_row(row)) {
            let Some(color) = row.attributes.get("mathbackground").and_then(|value| Color::parse(value)) else { continue };
            result.items.push(Item::Rect(band(index), color));
            filled[index] = true;
        }
        for (index, row) in grid.rows.iter().enumerate() {
            // A marked row's box is its band, made larger to cover what its cells draw. A row that
            // draws nothing has none.
            let element = row_nodes.get(index).filter(is_row).and_then(|row| self.element(row));
            let mut frame = element.filter(|_| filled[index]).map(|_| band(index));
            let mut cover = |contents: &MathBox, at: Point| {
                if let Some(ink) = element.and_then(|_| contents.ink()) {
                    let ink = Rect::new(ink.x + at.x, ink.y + at.y, ink.width, ink.height);
                    frame = Some(frame.unwrap_or_else(|| band(index)).union(&ink));
                }
            };
            for cell in row {
                let width = span_width(cell, &widths, &column_gaps);
                let offset = match cell.align.as_deref().or_else(|| pick(&table_align, cell.column)).unwrap_or("center") {
                    "left" => 0.0,
                    "right" => width - cell.contents.width,
                    _ => (width - cell.contents.width) / 2.0,
                };
                let start = column_starts[if rtl { cell.column + cell.column_span - 1 } else { cell.column }];
                let at = Point::new(start + offset, cell_baseline(cell, index));
                cover(&cell.contents, at);
                result.add(&cell.contents, at);
            }
            if let Some(label) = &labels[index] {
                // Beside the table, labels are aligned with each other.
                let slack = label_width - label_gap - label.contents.width;
                let indent = match label.align.as_deref() {
                    Some("right") => slack,
                    Some("center") => slack / 2.0,
                    _ => 0.0,
                };
                let label_x = match (overlaps, labels_left) {
                    (true, true) => grid_x,
                    (true, false) => grid_x + grid_width + 2.0 * frame_x - label.contents.width,
                    (false, true) => indent,
                    (false, false) => grid_x + grid_width + 2.0 * frame_x + label_gap + indent,
                };
                let label_y = if !overlaps {
                    cell_baseline(label, index)
                } else if label.row_align == "top" {
                    top - baselines[index] + ascents[index] + label_gap + label.contents.descent
                } else {
                    let last = index + label.row_span - 1;
                    top - baselines[last] - descents[last] - label_gap - label.contents.ascent
                };
                cover(&label.contents, Point::new(label_x, label_y));
                result.add(&label.contents, Point::new(label_x, label_y));
            }
            if let (Some(element), Some(rect)) = (element, frame) {
                result.frames.push(Frame { element, rect });
            }
        }

        // Lines, half-way through the gaps. A stroke reaches half its thickness to either side of
        // its path and, with round caps, as far past its ends, so lines keep that far inside the
        // table's edges, as the frame does. A table too small to hold a line that way has none.
        let stroke = self.constant(|c| c.fraction_rule_thickness, context);
        let (mut solid, mut dashed) = (Path::new(), Path::new());
        let (grid_left, grid_right) = (grid_x, grid_x + grid_width + 2.0 * frame_x);
        let (inside_left, inside_right) = (grid_left + stroke / 2.0, grid_right - stroke / 2.0);
        let (inside_top, inside_bottom) = (top - stroke / 2.0, top - height + stroke / 2.0);
        let has_room = inside_left <= inside_right && inside_bottom <= inside_top;
        let mut row_blocks: Vec<Vec<(f64, f64)>> = vec![Vec::new(); row_gaps.len()];
        let mut column_blocks: Vec<Vec<(f64, f64)>> = vec![Vec::new(); column_gaps.len()];
        for (index, row) in grid.rows.iter().enumerate() {
            for cell in row {
                let last_column = cell.column + cell.column_span - 1;
                let leading = match (cell.column == 0, rtl) {
                    (true, true) => inside_right,
                    (true, false) => inside_left,
                    (false, true) => column_ends[cell.column] + column_gaps[cell.column - 1] / 2.0,
                    (false, false) => column_starts[cell.column] - column_gaps[cell.column - 1] / 2.0,
                };
                let trailing = match (last_column == columns - 1, rtl) {
                    (true, true) => inside_left,
                    (true, false) => inside_right,
                    (false, true) => column_starts[last_column] - column_gaps[last_column] / 2.0,
                    (false, false) => column_ends[last_column] + column_gaps[last_column] / 2.0,
                };
                let (left, right) = (leading.min(trailing), leading.max(trailing));
                for boundary in index..index + cell.row_span - 1 {
                    if left <= right {
                        row_blocks[boundary].push((left, right));
                    }
                }
                let last_row = index + cell.row_span - 1;
                let upper = if index == 0 { inside_top } else { top - baselines[index] + ascents[index] + row_gaps[index - 1] / 2.0 };
                let lower = if last_row == row_count - 1 { inside_bottom } else { top - baselines[last_row] - descents[last_row] - row_gaps[last_row] / 2.0 };
                for boundary in cell.column..last_column {
                    if lower <= upper {
                        column_blocks[boundary].push((lower, upper));
                    }
                }
            }
        }
        // What is left of a line after spanning cells, its round caps kept outside them.
        let segments = |from: f64, to: f64, blocks: &mut Vec<(f64, f64)>| -> Vec<(f64, f64)> {
            blocks.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut result = Vec::new();
            let mut cursor = from;
            for &(low, high) in blocks.iter() {
                let (start, end) = (from.max(low - stroke / 2.0), to.min(high + stroke / 2.0));
                if start > end {
                    continue;
                }
                if start > cursor {
                    result.push((cursor, start));
                }
                cursor = cursor.max(end);
            }
            if cursor < to {
                result.push((cursor, to));
            }
            result
        };
        let mut line_y = top - frame_y;
        for index in 0..row_gaps.len() {
            line_y -= ascents[index] + descents[index] + row_gaps[index] / 2.0;
            if let Some(style) = pick(&row_lines, index).filter(|style| *style != "none" && has_room) {
                let path = if style == "dashed" { &mut dashed } else { &mut solid };
                let y = line_y.max(inside_bottom).min(inside_top);
                for (left, right) in segments(inside_left, inside_right, &mut row_blocks[index]) {
                    path.move_to(Point::new(left, y));
                    path.line_to(Point::new(right, y));
                }
            }
            line_y -= row_gaps[index] / 2.0;
        }
        let mut line_x = grid_x + frame_x;
        for index in 0..column_gaps.len() {
            line_x += widths[index] + column_gaps[index] / 2.0;
            if let Some(style) = pick(&column_lines, index).filter(|style| *style != "none" && has_room) {
                let physical = if rtl { grid_left + grid_right - line_x } else { line_x };
                let path = if style == "dashed" { &mut dashed } else { &mut solid };
                let x = physical.max(inside_left).min(inside_right);
                for (bottom, top) in segments(inside_bottom, inside_top, &mut column_blocks[index]) {
                    path.move_to(Point::new(x, top));
                    path.line_to(Point::new(x, bottom));
                }
            }
            line_x += column_gaps[index] / 2.0;
        }
        if frame != "none" && has_room {
            let rect = Rect::new(grid_left + stroke / 2.0, top - height + stroke / 2.0, grid_right - grid_left - stroke, height - stroke);
            if frame == "dashed" { dashed.add_rect(rect) } else { solid.add_rect(rect) }
        }
        if !solid.is_empty() {
            result.items.push(Item::Path { path: solid, line_width: stroke, color: context.color, fill: false });
        }
        if !dashed.is_empty() {
            result.items.push(Item::Dashes { path: dashed, line_width: stroke, color: context.color, lengths: vec![stroke * 4.0, stroke * 3.0] });
        }
        result.width = grid_width + 2.0 * frame_x + label_width;
        result.ascent = top;
        result.descent = height - top;
        if overlaps {
            if let Some(ink) = result.ink() {
                result.ascent = result.ascent.max(ink.max_y());
                result.descent = result.descent.max(-ink.y);
                if ink.x < 0.0 {
                    // A label wider than the grid moves the drawing right.
                    let shift = -ink.x;
                    let mut moved = MathBox::new(result.width + shift, result.ascent, result.descent);
                    moved.add(&result, Point::new(shift, 0.0));
                    moved.width = moved.width.max(ink.max_x() + shift);
                    result = moved;
                } else {
                    result.width = result.width.max(ink.max_x());
                }
            }
        }
        let widest_label = labels.iter().flatten().map(|label| label.contents.width).fold(0.0, f64::max);
        result.table_minimum_width = Some(if may_overlap { minimum.max(widest_label) } else { minimum });
        Ok(result)
    }

    /// MathML 3, 3.2.5.8: a cell that is an embellished operator stretches to cover its row or
    /// column. A spanning neighbor counts only when its whole span is within the operator's.
    /// Every target is measured before any cell is laid out again.
    #[allow(clippy::too_many_arguments)]
    fn stretch_cells(&mut self, grid: &mut Grid, sources: &[Vec<Source>], row_gaps: &[f64], column_gaps: &[f64], widths: &[f64], allocated_widths: &[f64], depth: usize) -> Result<(), Error> {
        let measured = grid.rows.clone();
        let mut operators: Vec<Vec<Option<OperatorCell>>> = Vec::new();
        for row in sources {
            let mut found = Vec::new();
            for source in row {
                found.push(table_operator_core(&self.rows, source.node).filter(|(core, _)| {
                    operator_flags(core, None).contains(Flags::STRETCHY)
                        && (!has_glyph(core) || flag(core.attributes.get("stretchy").map(String::as_str)) == Some(true))
                }).map(|(core, path)| {
                    let horizontal = self.is_horizontal(&core);
                    OperatorCell { core, path, horizontal }
                }));
            }
            operators.push(found);
        }
        let mut natural: Vec<Vec<Option<MathBox>>> = measured.iter().map(|row| vec![None; row.len()]).collect();
        let mut plans: Vec<(usize, usize, Node, Stretch)> = Vec::new();
        for row in 0..measured.len() {
            for index in 0..measured[row].len() {
                let Some(op) = &operators[row][index] else { continue };
                let cell = &measured[row][index];
                // Authored widths are a further target, apart from the content's widths.
                let allocated = if op.horizontal && allocated_widths.len() == grid.columns { span_width(cell, allocated_widths, column_gaps) } else { 0.0 };
                let mut peers = Vec::new();
                let mut stretchy_peers = Vec::new();
                for other_row in 0..measured.len() {
                    // Row spans can only hold cells that start within their rows.
                    if !op.horizontal && !(row..row + cell.row_span).contains(&other_row) {
                        continue;
                    }
                    for other_index in 0..measured[other_row].len() {
                        self.count_table_work(1)?;
                        if row == other_row && index == other_index {
                            continue;
                        }
                        let other = &measured[other_row][other_index];
                        let contained = if op.horizontal {
                            other.column >= cell.column && other.column + other.column_span <= cell.column + cell.column_span
                        } else {
                            other_row + other.row_span <= row + cell.row_span
                        };
                        if !contained {
                            continue;
                        }
                        if operators[other_row][other_index].as_ref().map(|other| other.horizontal) == Some(op.horizontal) {
                            stretchy_peers.push((other_row, other_index));
                        } else {
                            peers.push((other_row, other_index));
                        }
                    }
                }
                // No neighbor means nothing to stretch to. When every neighbor stretches, use
                // their sizes before stretching.
                if peers.is_empty() && stretchy_peers.is_empty() && !op.core.attributes.contains_key("minsize") && allocated <= cell.contents.width {
                    continue;
                }
                let all_stretchy = peers.is_empty();
                if all_stretchy {
                    peers = stretchy_peers;
                    peers.push((row, index));
                }
                let mut boxes = Vec::with_capacity(peers.len());
                for &(peer_row, peer_index) in &peers {
                    if !all_stretchy {
                        boxes.push(measured[peer_row][peer_index].contents.clone());
                        continue;
                    }
                    if natural[peer_row][peer_index].is_none() {
                        let size = match &operators[peer_row][peer_index] {
                            None => measured[peer_row][peer_index].contents.clone(),
                            Some(peer) => {
                                let mut core = peer.core.clone();
                                core.attributes.insert("stretchy".into(), "false".into());
                                let source = &sources[peer_row][peer_index];
                                let node = replacing_core(source.node, &peer.path, core);
                                self.relayout(&node, &source.context, span_width(&measured[peer_row][peer_index], widths, column_gaps), Embellishment::NONE, depth + 2)?
                            }
                        };
                        natural[peer_row][peer_index] = Some(size);
                    }
                    boxes.push(natural[peer_row][peer_index].clone().unwrap());
                }
                let source = &sources[row][index];
                let stretch = if op.horizontal {
                    let mut target = boxes.iter().map(|peer| peer.width).fold(allocated, f64::max);
                    // The same author bounds as vertical stretching, relative to the core's own
                    // width, without scripts or limits.
                    if op.core.attributes.contains_key("minsize") || op.core.attributes.contains_key("maxsize") {
                        let mut outer = self.inherit(source.node, &source.context);
                        let mut node = source.node;
                        for (position, &child) in op.path.iter().enumerate() {
                            node = &node.children[child];
                            if position + 1 < op.path.len() {
                                outer = self.inherit(node, &outer);
                            }
                        }
                        let core_context = self.inherit(&op.core, &outer);
                        let mut core = op.core.clone();
                        core.attributes.insert("stretchy".into(), "false".into());
                        let normal = self.relayout(&core, &outer, f64::INFINITY, Embellishment::NONE, depth + 2)?;
                        let minimum = self.length(op.core.attributes.get("minsize"), &core_context, Some(normal.width)).unwrap_or(0.0).max(0.0);
                        target = target.max(minimum);
                        if let Some(maximum) = self.length(op.core.attributes.get("maxsize"), &core_context, Some(normal.width)) {
                            target = target.min(maximum.max(minimum));
                        }
                    }
                    Stretch::Horizontal { width: target }
                } else {
                    let mut ascents = vec![0.0f64; cell.row_span];
                    let mut descents = vec![0.0f64; cell.row_span];
                    let mut spanning = Vec::new();
                    for (&(peer_row, peer_index), peer) in peers.iter().zip(boxes) {
                        let other = &measured[peer_row][peer_index];
                        let mut peer = peer;
                        if other.row_align == "axis" {
                            let shift = self.axis(&sources[peer_row][peer_index].context) - other.axis;
                            peer.ascent += shift;
                            peer.descent -= shift;
                        }
                        let offset = peer_row - row;
                        if other.row_span == 1 {
                            ascents[offset] = ascents[offset].max(peer.ascent);
                            descents[offset] = descents[offset].max(peer.descent);
                        } else {
                            spanning.push((offset, other.row_span, peer));
                        }
                    }
                    for (offset, span, peer) in spanning {
                        let end = offset + span;
                        ascents[offset] = ascents[offset].max(peer.ascent);
                        let available = sum(&ascents[offset + 1..end]) + sum(&descents[offset..end]) + sum(&row_gaps[row + offset..row + end - 1]);
                        let extra = (peer.descent - available).max(0.0) / span as f64;
                        for descent in &mut descents[offset..end] {
                            *descent += extra;
                        }
                    }
                    let own_shift = if cell.row_align == "axis" { self.axis(&source.context) - cell.axis } else { 0.0 };
                    Stretch::Vertical {
                        ascent: ascents[0] - own_shift,
                        descent: sum(&descents) + sum(&ascents[1..]) + sum(&row_gaps[row..row + cell.row_span - 1]) + own_shift,
                    }
                };
                // Symmetric stretching in a table applies only to baseline and axis alignment.
                let node = if !op.horizontal && cell.row_align != "baseline" && cell.row_align != "axis" {
                    let mut core = op.core.clone();
                    core.attributes.insert("symmetric".into(), "false".into());
                    replacing_core(source.node, &op.path, core)
                } else {
                    source.node.clone()
                };
                plans.push((row, index, node, stretch));
            }
        }
        if plans.is_empty() {
            return Ok(());
        }
        // An operator that stretches may change the room of its group, and so every cell's place in
        // the column.
        for cell in grid.rows.iter_mut().flatten() {
            if let Some(unaligned) = cell.unaligned.take() {
                cell.contents = unaligned;
            }
        }
        for (row, index, node, stretch) in plans {
            let context = sources[row][index].context.clone();
            let width = span_width(&measured[row][index], widths, column_gaps);
            grid.rows[row][index].contents = self.relayout(&node, &context, width, Embellishment { stretch: Some(stretch), ..Embellishment::NONE }, depth + 2)?;
        }
        for cell in grid.rows.iter_mut().flatten() {
            self.restamp_alignment(&mut cell.contents);
        }
        Ok(())
    }
}

