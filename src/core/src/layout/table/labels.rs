//! Labels beside a table of a set width. A label counts neither for the widths of the columns nor
//! for the places of the cells, which are centered on the whole width and not on what the label
//! leaves of it (MathML 3, 3.5.3.1). The cells are moved only where a label would otherwise be too
//! close to its row, and only as far as it needs.

use std::collections::BTreeMap;

use super::{Cell, Column, Grid, Sizing, pick, sum};
use crate::layout::paragraph::SLOP;

/// How often the room for the table is halved to find the most that keeps clear of the labels.
const PLACE_TRIALS: usize = 40;

/// The labels of a table and where they are placed.
pub(super) struct Labels<'l> {
    /// Each row's.
    pub cells: &'l [Option<Cell>],
    /// `minlabelspacing`.
    pub gap: f64,
    /// The width of the widest.
    pub widest: f64,
    pub left: bool,
    /// Whether `side` lets them overlap the rows.
    pub may_overlap: bool,
    /// Whether lines show where the table ends. Its labels are then outside of it.
    pub outlined: bool,
}

/// The cells of labeled rows that are in the same columns and aligned alike, by the one that
/// reaches farthest.
struct Reach {
    column: usize,
    column_span: usize,
    /// How much of the columns' width the end of a cell nearer to the labels moves with: all of it
    /// for a cell aligned to the labels' side, half for a centered one, none for one aligned to the
    /// other side.
    share: f64,
    /// The distance that does not depend on the columns' width: the rest of the cell's own, its
    /// label and the gap before it.
    room: f64,
}

/// How far the labeled rows reach toward the side of the labels.
pub(super) struct Reaches {
    cells: Vec<Reach>,
    /// Whether the first column is the farthest from the labels.
    from_first: bool,
}

impl Labels<'_> {
    pub fn is_empty(&self) -> bool {
        self.cells.iter().all(Option::is_none)
    }

    /// The width that the labels and the gap take beside the table.
    pub fn gutter(&self) -> f64 {
        if self.is_empty() { 0.0 } else { self.widest + self.gap }
    }

    /// How far a label is from the left of the widest: beside the table, labels are aligned with
    /// each other.
    pub fn indent(&self, label: &Cell) -> f64 {
        let slack = self.gutter() - self.gap - label.contents.width;
        match label.align.as_deref() {
            Some("right") => slack,
            Some("center") => slack / 2.0,
            _ => 0.0,
        }
    }

    /// How far the rows of `grid` with a label reach. `covers` says which cells, by their row and
    /// index in it, are operators that stretch over their columns.
    pub fn reaches(&self, grid: &Grid, table_align: &[String], right_to_left: bool, covers: impl Fn(usize, usize) -> bool) -> Reaches {
        // The room each row needs, for a label may cover several.
        let mut rooms: Vec<Option<f64>> = vec![None; grid.rows.len()];
        for (row, label) in self.cells.iter().enumerate() {
            let Some(label) = label else { continue };
            let indent = self.indent(label);
            let room = self.gap + if self.left { indent + label.contents.width } else { self.widest - indent };
            for known in &mut rooms[row..row + label.row_span] {
                *known = Some(known.unwrap_or(0.0).max(room));
            }
        }
        let mut cells = BTreeMap::new();
        for (row, line) in grid.rows.iter().enumerate() {
            for (index, cell) in line.iter().enumerate().filter(|(_, cell)| cell.contents.width > 0.0) {
                let Some(room) = rooms[row..row + cell.row_span].iter().flatten().copied().reduce(f64::max) else { continue };
                // In halves of the columns' width.
                let halves = match cell.align.as_deref().or_else(|| pick(table_align, cell.column)) {
                    _ if covers(row, index) => 2u8,
                    Some("left") => if self.left { 2 } else { 0 },
                    Some("right") => if self.left { 0 } else { 2 },
                    _ => 1,
                };
                let share = f64::from(halves) / 2.0;
                let room = room + (1.0 - share) * cell.contents.width;
                let known = cells.entry((cell.column, cell.column_span, halves)).or_insert(room);
                *known = room.max(*known);
            }
        }
        Reaches {
            cells: cells.into_iter().map(|((column, column_span, halves), room)| Reach { column, column_span, share: f64::from(halves) / 2.0, room }).collect(),
            from_first: right_to_left == self.left,
        }
    }
}

impl Reaches {
    /// The least width of the table with its labels, so that none is too close to its row, with
    /// columns of these `widths`. A table with labels in reach has no frame.
    pub fn total(&self, widths: &[f64], gaps: &[f64]) -> f64 {
        let mut starts = Vec::with_capacity(widths.len());
        let mut start = 0.0;
        for (index, width) in widths.iter().enumerate() {
            starts.push(start);
            start += width + gaps.get(index).copied().unwrap_or(0.0);
        }
        let all = sum(widths) + sum(gaps);
        self.cells
            .iter()
            .map(|cell| {
                let last = cell.column + cell.column_span - 1;
                let (start, end) = (starts[cell.column], starts[last] + widths[last]);
                let before = if self.from_first { start } else { all - end };
                before + cell.share * (end - start) + cell.room
            })
            .fold(0.0, f64::max)
    }
}

impl Sizing {
    /// Whether the table has the width it is given and not that of its content.
    pub fn fills(&self) -> bool {
        self.authored.is_some() || self.columns.contains(&Column::Fit)
    }

    /// Whether the content alone says how wide the columns are, but for what is left of the
    /// table's width.
    pub fn has_plain_columns(&self) -> bool {
        !self.equal && self.columns.iter().all(|column| *column == Column::Auto)
    }

    /// The columns' widths in the widest table up to `widest` whose labels, in a `total` width of
    /// the table with them, keep clear of the rows: at that width the cells are as they would be
    /// without labels, and a narrower one moves them away from the labels' side. The space around
    /// and between the columns shrinks evenly, so equations beside each other stay evenly spaced.
    /// `None` when the table cannot be as narrow as `narrowest` with the cells as they are.
    #[allow(clippy::too_many_arguments)]
    pub fn place(&self, content: &[f64], minimum: &[f64], fixed: f64, gaps: &[f64], reaches: &Reaches, (narrowest, widest): (f64, f64), total: f64) -> Option<Vec<f64>> {
        let placed = |width: f64, tolerance: f64| -> Option<Vec<f64>> {
            let alone = Sizing { equal: self.equal, columns: self.columns.clone(), authored: Some(width), label_gutter: 0.0 };
            let mut widths: Vec<f64> = alone.allocate(content, minimum, width, fixed).iter().zip(content).map(|(&a, &b)| a.max(b)).collect();
            if self.equal {
                widths = vec![widths.iter().copied().fold(0.0, f64::max); widths.len()];
            }
            (sum(&widths) + fixed <= width + SLOP && reaches.total(&widths, gaps) <= total + tolerance).then_some(widths)
        };
        if let Some(widths) = placed(widest, 0.0) {
            return Some(widths);
        }
        let mut kept = placed(narrowest, SLOP)?;
        let (mut low, mut high) = (narrowest, widest);
        for _ in 0..PLACE_TRIALS {
            let width = (low + high) / 2.0;
            match placed(width, 0.0) {
                Some(widths) => (kept, low) = (widths, width),
                None => high = width,
            }
        }
        Some(kept)
    }
}

/// The columns of a table once its cells are wrapped.
pub(super) struct Tracks {
    pub widths: Vec<f64>,
    /// The least the table can be, without the gutter of labels that may overlap its rows.
    pub minimum: f64,
    /// Whether labels are beside the rows and not above or below them.
    pub beside: bool,
    /// The width beside the table that its labels have. It is less than they need where they are
    /// in the space beside the cells.
    pub margin: f64,
}
