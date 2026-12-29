//! Labels beside a table of a set width. A label counts neither for the widths of the columns nor
//! for the places of the cells, which are centered on the whole width and not on what the label
//! leaves of it (MathML 3, 3.5.3.1). An equation is moved only where its label would otherwise be
//! too close to it, and only as far as the label needs. Equations beside each other are spaced over
//! what the labels leave instead ([`Placement`]).

use super::{Cell, pick, sum};
use crate::layout::paragraph::SLOP;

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

/// How the rows of a table are placed beside its labels.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Placement {
    /// The labels have a gutter, and the columns share the rest of the width.
    Gutter,
    /// Each row is an equation centered by itself: one column of centered cells without alignment
    /// groups. A row keeps clear of its own label alone.
    Apart,
    /// The rows are one aligned equation: another single column, or two without space between them
    /// that are aligned toward each other. They keep their alignment, so they move together.
    Together,
}

/// A cell of a labeled row: how far it reaches toward the labels, from the farthest end of the
/// table, for given widths of the columns.
struct Reach {
    /// The column that is farther from the labels than the cell's, if any.
    before: Option<usize>,
    column: usize,
    /// How much of its column's width the cell's nearer end moves with: all of it for a cell
    /// aligned to the labels' side, half for a centered one, none for one aligned to the other side.
    share: f64,
    /// The rest: of the cell's own width, its label and the gap before it.
    room: f64,
}

impl Reach {
    fn at(&self, widths: &[f64]) -> f64 {
        self.before.map_or(0.0, |column| widths[column]) + self.share * widths[self.column] + self.room
    }
}

/// How far the labeled rows of [`Placement::Together`] reach toward the labels.
pub(super) struct Reaches(Vec<Reach>);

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

    /// The width that the label of each row needs with the gap before it, for the rows that have
    /// one or are covered by one of several rows.
    pub fn rooms(&self) -> Vec<Option<f64>> {
        let mut rooms: Vec<Option<f64>> = vec![None; self.cells.len()];
        for (row, label) in self.cells.iter().enumerate() {
            let Some(label) = label else { continue };
            let indent = self.indent(label);
            let room = self.gap + if self.left { indent + label.contents.width } else { self.widest - indent };
            for known in &mut rooms[row..row + label.row_span] {
                *known = Some(known.unwrap_or(0.0).max(room));
            }
        }
        rooms
    }

    /// How the rows of a table without lines around or between them are placed in its set width.
    /// `rows` are its cells before their groups were aligned, and `covers` says which of them, by
    /// row and index, are operators that stretch over their column.
    pub fn placement(&self, columns: usize, rows: &[Vec<Cell>], gaps: &[f64], table_align: &[String], right_to_left: bool, covers: impl Fn(usize, usize) -> bool) -> Placement {
        let align = |cell: &Cell| align(cell, table_align);
        let mut cells = rows.iter().flatten();
        match columns {
            1 => {
                let alone = cells.all(|cell| align(cell) == Align::Center && cell.contents.alignment.is_empty())
                    && !rows.iter().enumerate().any(|(row, cells)| (0..cells.len()).any(|index| covers(row, index)));
                if alone { Placement::Apart } else { Placement::Together }
            }
            2 if gaps[0] <= SLOP => {
                let toward = |cell: &Cell| if (cell.column == 0) == right_to_left { Align::Left } else { Align::Right };
                if cells.all(|cell| cell.column_span == 1 && align(cell) == toward(cell)) { Placement::Together } else { Placement::Gutter }
            }
            _ => Placement::Gutter,
        }
    }

    /// The least width of a table of [`Placement::Apart`] with its labels, with cells as wide as
    /// `width` says, given their row and index.
    pub fn apart(&self, rows: &[Vec<Cell>], width: impl Fn(usize, usize) -> f64) -> f64 {
        let rooms = self.rooms();
        let cells = rows.iter().enumerate().flat_map(|(row, cells)| cells.iter().enumerate().map(move |(index, cell)| (row, index, cell)));
        cells.map(|(row, index, cell)| width(row, index) + room(&rooms, row, cell).unwrap_or(0.0)).fold(0.0, f64::max)
    }

    /// How far the labeled rows of a table of [`Placement::Together`] reach.
    pub fn reaches(&self, columns: usize, rows: &[Vec<Cell>], table_align: &[String], right_to_left: bool, covers: impl Fn(usize, usize) -> bool) -> Reaches {
        let rooms = self.rooms();
        let farthest = if right_to_left == self.left { 0 } else { columns - 1 };
        let mut reaches = Vec::new();
        for (row, cells) in rows.iter().enumerate() {
            for (index, cell) in cells.iter().enumerate().filter(|(_, cell)| cell.contents.width > 0.0) {
                let Some(room) = room(&rooms, row, cell) else { continue };
                let share = match align(cell, table_align) {
                    _ if covers(row, index) => 1.0,
                    Align::Center => 0.5,
                    side => if (side == Align::Left) == self.left { 1.0 } else { 0.0 },
                };
                reaches.push(Reach {
                    before: (cell.column != farthest).then_some(farthest),
                    column: cell.column,
                    share,
                    room: room + (1.0 - share) * cell.contents.width,
                });
            }
        }
        Reaches(reaches)
    }
}

/// The room that a cell keeps clear, `None` in rows without a label.
pub(super) fn room(rooms: &[Option<f64>], row: usize, cell: &Cell) -> Option<f64> {
    rooms[row..row + cell.row_span].iter().flatten().copied().reduce(f64::max)
}

#[derive(Clone, Copy, PartialEq)]
enum Align {
    Left,
    Center,
    Right,
}

fn align(cell: &Cell, table_align: &[String]) -> Align {
    match cell.align.as_deref().or_else(|| pick(table_align, cell.column)) {
        Some("left") => Align::Left,
        Some("right") => Align::Right,
        _ => Align::Center,
    }
}

impl Reaches {
    /// The least width of the table with its labels, so that none is too close to its row, with
    /// columns of these `widths`.
    pub fn total(&self, widths: &[f64]) -> f64 {
        self.0.iter().map(|reach| reach.at(widths)).fold(0.0, f64::max)
    }

    /// `content`, the least widths of the columns, with as much space shared among them as makes
    /// the table `widest` or keeps the labels clear, in a `total` width of the table with them. In
    /// the widest one the cells are where they would be without labels, and less space moves them
    /// away from the labels.
    pub fn spread(&self, content: &[f64], widest: f64, total: f64) -> Vec<f64> {
        let wider: Vec<f64> = content.iter().map(|width| width + 1.0).collect();
        let mut space = (widest - sum(content)) / content.len() as f64;
        for reach in &self.0 {
            let (least, more) = (reach.at(content), reach.at(&wider));
            if more > least {
                space = space.min((total - least) / (more - least));
            }
        }
        content.iter().map(|width| width + space.max(0.0)).collect()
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
    pub placement: Placement,
}
