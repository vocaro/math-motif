//! A table's grid: where a cell with spans goes, how wide the cells make each column, and the alignment groups of each column lined up
//! (MathML 3, 3.5.5.10).

use std::collections::HashSet;

use super::{Cell, Grid, sum};
use crate::error::Error;
use crate::layout::AlignmentKind;
use crate::layout::align::{AlignmentGroup, Columns, Scope, scope};
use crate::limits::{self, Limit};

impl Grid {
    pub(super) fn new(row_count: usize) -> Result<Grid, Error> {
        if row_count > limits::NODES {
            return Err(Error::LimitExceeded(Limit::Nodes));
        }
        Ok(Grid { rows: vec![Vec::new(); row_count], occupied: HashSet::new(), columns: 0, work: 0 })
    }

    pub(super) fn span(value: Option<&String>) -> Result<usize, Error> {
        let Some(value) = value else { return Ok(1) };
        let digits = value.trim();
        if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return Ok(1);
        }
        let mut result = 0usize;
        for digit in digits.bytes() {
            result = result * 10 + usize::from(digit - b'0');
            if result > limits::NODES {
                return Err(Error::LimitExceeded(Limit::TableWork));
            }
        }
        Ok(result.max(1))
    }

    pub(super) fn insert(&mut self, mut cell: Cell, row: usize, budget: usize) -> Result<(), Error> {
        let row_span = cell.row_span.min(self.rows.len() - row);
        let column_span = cell.column_span;
        if row_span == 0 || column_span == 0 || column_span > limits::NODES || row_span > (limits::NODES - self.occupied.len()) / column_span {
            return Err(Error::LimitExceeded(Limit::TableWork));
        }
        let allowance = (limits::TABLE_WORK - self.work).min(budget);
        let mut probes = 0;
        let mut column = self.rows[row].last().map_or(0, |last| last.column + last.column_span);
        'search: loop {
            if column > limits::NODES - column_span {
                return Err(Error::LimitExceeded(Limit::TableWork));
            }
            for r in row..row + row_span {
                for c in column..column + column_span {
                    if probes >= allowance {
                        return Err(Error::LimitExceeded(Limit::TableWork));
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
    pub(super) fn widths(&self, equal: bool, gaps: &[f64]) -> Vec<f64> {
        self.widths_by(equal, gaps, |_, _, cell| cell.contents.width)
    }

    /// As `widths`, with each cell as wide as `metric` says: given its row, its index in the row,
    /// and the cell.
    pub(super) fn widths_by(&self, equal: bool, gaps: &[f64], metric: impl Fn(usize, usize, &Cell) -> f64) -> Vec<f64> {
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
    pub(super) fn align_columns(&mut self, scopes: &[String], right_to_left: bool) -> Result<(), Error> {
        let scope_of = |cell: &Cell| scope(scopes, cell.column, cell.column_span);
        let mut columns = Columns::new();
        for (row, cells) in self.rows.iter_mut().enumerate() {
            for (index, cell) in cells.iter_mut().enumerate() {
                cell.contents.resolve_alignment_targets();
                match scope_of(cell) {
                    Scope::Local => {
                        let groups = cell.contents.alignment_groups(&cell.group_align, right_to_left);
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
            let sides = group_sides(entries.iter().map(|(_, _, groups)| groups.as_slice()));
            let (width, GroupSides { left, right }) = (sides.total(), sides);
            if !(width.is_finite() && width <= limits::EXTENT) {
                return Err(Error::LimitExceeded(Limit::Extent));
            }
            for (row, index, groups) in entries {
                let mut position = if right_to_left { width } else { 0.0 };
                // The room of each group of the column, which its parts on every line share.
                let places: Vec<(f64, f64)> = left
                    .iter()
                    .zip(&right)
                    .map(|(left, right)| {
                        let start = position;
                        position += if right_to_left { -(left + right) } else { left + right };
                        (start.min(position), start.max(position))
                    })
                    .collect();
                let sections: Vec<(f64, f64)> = groups.iter().map(|group| places[group.index]).collect();
                let shifts: Vec<f64> = groups
                    .iter()
                    .map(|group| {
                        let ((start, end), index) = (places[group.index], group.index);
                        (if right_to_left { end - right[index] } else { start + left[index] }) - group.point
                    })
                    .collect();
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

/// The room each group of a column takes on the left and on the right of its point: that of the
/// widest part of it in any cell and on any line.
#[derive(Clone, Default)]
pub(super) struct GroupSides {
    pub left: Vec<f64>,
    pub right: Vec<f64>,
}

impl GroupSides {
    /// Widens the room of each group where a cell's `groups` take more.
    pub fn widen(&mut self, groups: &[AlignmentGroup]) {
        let count = groups.last().map_or(0, |group| group.index + 1);
        if count > self.left.len() {
            self.left.resize(count, 0.0);
            self.right.resize(count, 0.0);
        }
        for group in groups {
            let index = group.index;
            self.left[index] = self.left[index].max(group.point - group.start);
            self.right[index] = self.right[index].max(group.end - group.point);
        }
    }

    /// The width of all the groups.
    pub fn total(&self) -> f64 {
        sum(&self.left) + sum(&self.right)
    }
}

/// The room of each group, given the groups of every cell that lines up.
pub(super) fn group_sides<'g>(cells: impl Iterator<Item = &'g [AlignmentGroup]>) -> GroupSides {
    let mut sides = GroupSides::default();
    for groups in cells {
        sides.widen(groups);
    }
    sides
}

pub(super) fn span_width(cell: &Cell, widths: &[f64], gaps: &[f64]) -> f64 {
    let end = cell.column + cell.column_span;
    sum(&widths[cell.column..end]) + sum(&gaps[cell.column..end - 1])
}
