//! Wrapping a table to the line: the columns of a table wider than the line are narrowed, and the cells
//! that no longer fit theirs are broken into stacked rows.

use std::collections::BTreeMap;

use super::grid::{GroupSides, group_sides, span_width};
use super::labels::{Labels, Placement, Tracks, room};
use super::{Cell, Grid, Sizing, Source, sum};
use crate::error::Error;
use crate::layout::align::{AlignmentGroup, Scope, scope};
use crate::layout::lines::IndentAlign;
use crate::layout::paragraph::{Paragraph, SLOP};
use crate::layout::wrap::WrapPart;
use crate::layout::{Embellishment, Engine, MathBox};

/// How often a column's grouped cells are broken again to find the widest lines that fit: enough for
/// a width within about one part in a hundred of the one sought.
const GROUP_TRIALS: usize = 10;

/// The widths grouped cells are broken to, as powers of two of an em: from a quarter of an em to
/// more than any formula may be.
const GROUP_WIDTHS: (f64, f64) = (-2.0, 14.0);

/// How much of the room of a column's groups may be added so that a cell stays whole: enough for the
/// larger fences of a whole row and the space that a break removes.
const WHOLE_GROWTH: f64 = 0.08;

/// A cell whose groups line up with those of other cells: as it is unbroken, and as narrow as it goes.
struct GroupedCell<'c, 'n> {
    cell: &'c Cell,
    narrowest: &'c MathBox,
    source: &'c Source<'n>,
    paragraph: &'c Paragraph,
    align: IndentAlign,
}

impl Engine<'_> {
    /// A cell broken to `width`, the tables in it narrowed to that too; `None` when it stays as it is.
    fn broken_cell(&mut self, source: &Source, paragraph: &Paragraph, width: f64, align: IndentAlign, depth: usize) -> Result<Option<MathBox>, Error> {
        if !paragraph.has_table() {
            return Ok(self.wrapped_paragraph(paragraph, width, align));
        }
        let rebuilt = self.relayout(source.node, &source.context, width, Embellishment::NONE, depth + 2)?;
        let paragraph = Paragraph::new(rebuilt.clone(), 0.0);
        Ok(Some(self.wrapped_paragraph(&paragraph, width, align).unwrap_or(rebuilt)))
    }

    /// Breaks cells whose groups line up so that together they are no wider than `share`; `None`
    /// when they fit unbroken. A group takes the room of its widest part in any cell and on any
    /// line, so lines no wider than the share may need more than it. All the cells are therefore
    /// broken to one width. A cell whose groups, unbroken, hardly need more than the room that the
    /// groups of the column then have, and fit the share, is put back whole, which lays nothing out:
    /// what it needs is measured already.
    ///
    /// Halving looks for the widest width that fits, over [`GROUP_WIDTHS`] whatever the share and
    /// the cells are. The widths tried for a share and for a greater one are then the same up to the
    /// first that fits only the greater, so the widest found never falls as the share grows, even
    /// where a greater width fits and a lesser does not. Of the widths tried that fit, the widest
    /// is kept unless a lesser one leaves more cells whole and all of them together less tall.
    ///
    /// A table in a cell is laid out again for each trial. One with groups of its own does not
    /// search then, or each level of nesting would multiply the work: where breaking its cells to
    /// its share does not fit, it is as narrow as it goes.
    fn wrap_groups(&mut self, cells: &[GroupedCell], share: f64, right_to_left: bool, depth: usize) -> Option<Vec<MathBox>> {
        let measured = |cell: &GroupedCell, contents: &MathBox| {
            let mut contents = contents.clone();
            contents.resolve_alignment_targets();
            contents.alignment_groups(&cell.cell.group_align, right_to_left)
        };
        let natural: Vec<Vec<AlignmentGroup>> = cells.iter().map(|cell| measured(cell, &cell.cell.contents)).collect();
        if group_sides(natural.iter().map(Vec::as_slice)).total() <= share + SLOP {
            return None;
        }
        let mut order: Vec<(f64, usize)> = natural.iter().enumerate().map(|(index, groups)| (group_sides([groups.as_slice()].into_iter()).total(), index)).collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0));
        // Puts back what fits whole beside the other `broken` cells, the narrowest first, and
        // measures them all.
        let settle = |mut broken: Vec<Option<MathBox>>| {
            let mut room = GroupSides::default();
            for ((cell, natural), broken) in cells.iter().zip(&natural).zip(&broken) {
                match broken {
                    Some(broken) => room.widen(&measured(cell, broken)),
                    None => room.widen(natural),
                }
            }
            // At least as much as rounding may add.
            let same = room.total() + SLOP / 10.0;
            let limit = same.max(share.min(room.total() * (1.0 + WHOLE_GROWTH)));
            for &(_, index) in order.iter().take_while(|(width, _)| *width <= limit) {
                if broken[index].is_none() {
                    continue;
                }
                let mut wider = room.clone();
                wider.widen(&natural[index]);
                if wider.total() <= limit {
                    room = wider;
                    broken[index] = None;
                }
            }
            (broken, room.total())
        };
        let widest = cells.iter().map(|cell| cell.cell.contents.width).fold(0.0, f64::max);
        let em = cells[0].source.context.font_size;
        let tall = |broken: &[Option<MathBox>]| -> f64 { broken.iter().zip(cells).map(|(broken, cell)| broken.as_ref().unwrap_or(&cell.cell.contents).height()).sum() };
        let mut kept: Option<(Vec<Option<MathBox>>, f64)> = None;
        let (mut low, mut high) = GROUP_WIDTHS;
        for _ in 0..GROUP_TRIALS {
            // Without a search, one trial. A formula near the limits needs what is left of them.
            let once = self.searching || self.is_strained();
            if once && kept.is_some() {
                break;
            }
            let level = (low + high) / 2.0;
            let width = if once { share } else { em * level.exp2() };
            // Unbroken, the cells do not fit.
            if width >= widest {
                if once {
                    break;
                }
                high = level;
                continue;
            }
            let searching = std::mem::replace(&mut self.searching, true);
            let broken: Result<Vec<Option<MathBox>>, Error> = cells
                .iter()
                .map(|cell| if cell.cell.contents.width <= width + SLOP { Ok(None) } else { self.broken_cell(cell.source, cell.paragraph, width, cell.align, depth) })
                .collect();
            self.searching = searching;
            match broken.map(settle) {
                Ok((broken, room)) if room <= share + SLOP => {
                    // Less than a line taller is no taller.
                    let height = tall(&broken);
                    if kept.as_ref().is_none_or(|(_, least)| height <= least + em / 2.0) {
                        kept = Some((broken, height));
                    }
                    low = level;
                }
                _ => high = level,
            }
            if once {
                break;
            }
        }
        let kept = kept.map_or_else(|| settle(cells.iter().map(|cell| Some(cell.narrowest.clone())).collect()).0, |(kept, _)| kept);
        Some(kept.into_iter().zip(cells).map(|(broken, cell)| broken.unwrap_or_else(|| cell.cell.contents.clone())).collect())
    }

    /// Narrows the columns of a table wider than the line, and wraps the cells that no longer fit
    /// theirs into stacked rows: a column's width "should be used as the line wrapping width for
    /// linebreaking, and each entry in an mtable is linewrapped as needed" (MathML 3, 3.1.7.1).
    /// Columns narrower than an equal share keep their width and the rest share what is left,
    /// none below its widest unbreakable unit. A cell with a forced break is stacked whatever the
    /// width. `alone` is the width of everything but the columns and the labels. Labels that may
    /// overlap the rows go beside them where the budget has room for the table whole and for them.
    ///
    /// Equations in a table of a set width need no gutter for their labels where these fit in the
    /// space beside them ([`Placement`]). So a row without a label may be as wide as the line.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn wrap_cells(&mut self, grid: &mut Grid, sources: &[Vec<Source>], column_align: &[String], gaps: &[f64], alone: f64, labels: &Labels, scopes: &[String], right_to_left: bool, sizing: &mut Sizing, depth: usize) -> Result<Tracks, Error> {
        let mut fixed = alone + sizing.label_gutter;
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
        let in_groups = |cell: &Cell| scope(scopes, cell.column, cell.column_span) == Scope::Local && !cell.contents.alignment_groups(&cell.group_align, right_to_left).is_empty();
        let has_groups = grid.rows.iter().flatten().any(in_groups);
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
        let gutter = labels.gutter();
        let covers = |engine: &Self, row: usize, index: usize| engine.covers_columns(&sources[row][index]);
        // Labels are outside of lines around or between the rows, which show where the table ends,
        // and outside of any table that the line has room for with its gutter.
        let within = sizing.fills() && !labels.is_empty() && !labels.outlined;
        let mut placement = Placement::Gutter;
        if within && sizing.has_plain_columns() && sizing.authored.unwrap_or(f64::INFINITY) + gutter > budget + SLOP {
            placement = labels.placement(grid.columns, &original, gaps, column_align, right_to_left, |row, index| covers(self, row, index));
        }
        // The least the table can be with its cells whole, the labels in the space beside them.
        let whole = sum(&sizing.minimum(&natural)).max(match placement {
            Placement::Gutter => 0.0,
            Placement::Apart => labels.apart(&natural_rows, |row, index| natural_rows[row][index].contents.width),
            Placement::Together => labels.reaches(grid.columns, &natural_rows, column_align, right_to_left, |row, index| covers(self, row, index)).total(&natural),
        });
        let mut beside = !labels.may_overlap || labels.is_empty();
        if labels.may_overlap {
            let table = sum(&sizing.minimum(&natural)) + fixed;
            let table = if within { table } else { table.max(sizing.requested().unwrap_or(0.0)) };
            if placement != Placement::Gutter {
                beside = whole <= budget + SLOP;
            } else if table + gutter <= budget + SLOP {
                fixed += gutter;
                sizing.label_gutter += gutter;
                beside = true;
            }
            if !beside {
                placement = Placement::Gutter;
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
                    let alignment = align(&grid.rows[row][column]);
                    if let Some(broken) = self.broken_cell(&sources[row][column], paragraphs[row][column].as_ref().unwrap(), 0.0, alignment, depth)? {
                        grid.rows[row][column].contents = broken;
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
        // Wraps each cell wider than its share of `shares`. Cells whose groups line up are wrapped
        // together, to fit with the room they give each other. `limit` is what a cell's row leaves it.
        let wrap_to = |engine: &mut Self, grid: &mut Grid, shares: &[f64], limit: &dyn Fn(usize, &Cell) -> f64| -> Result<(), Error> {
            let mut grouped: BTreeMap<(usize, usize), Vec<(usize, usize)>> = BTreeMap::new();
            for row in 0..grid.rows.len() {
                for column in 0..grid.rows[row].len() {
                    let cell = &grid.rows[row][column];
                    if has_groups && in_groups(cell) {
                        grouped.entry((cell.column, cell.column_span)).or_default().push((row, column));
                        continue;
                    }
                    let share = span_width(cell, shares, gaps).min(limit(row, cell));
                    if cell.contents.width <= share + SLOP {
                        continue;
                    }
                    let alignment = align(cell);
                    if let Some(broken) = engine.broken_cell(&sources[row][column], paragraphs[row][column].as_ref().unwrap(), share, alignment, depth)? {
                        grid.rows[row][column].contents = broken;
                    }
                }
            }
            for places in grouped.values() {
                let cells: Vec<GroupedCell> = places
                    .iter()
                    .map(|&(row, column)| {
                        let cell = &grid.rows[row][column];
                        let narrowest = minimum_rows.as_ref().and_then(|rows| rows[row][column].unaligned.as_ref()).unwrap_or(&cell.contents);
                        GroupedCell { cell, narrowest, source: &sources[row][column], paragraph: paragraphs[row][column].as_ref().unwrap(), align: align(cell) }
                    })
                    .collect();
                let share = span_width(cells[0].cell, shares, gaps);
                if let Some(broken) = engine.wrap_groups(&cells, share, right_to_left, depth) {
                    for (&(row, column), contents) in places.iter().zip(broken) {
                        grid.rows[row][column].contents = contents;
                    }
                }
            }
            Ok(())
        };
        if sizing.is_active() {
            least = sizing.minimum(&least);
            minimum = sum(&least) + without_gutter;
            if least.is_empty() {
                if let Some(desired) = sizing.requested() {
                    width = fixed.max(desired.min(budget));
                    if width > minimum + SLOP {
                        self.loose(width);
                    }
                    self.pass.wrapped.parts[part] = WrapPart { natural: width, width, minimum };
                    self.note(width, minimum, true);
                    return Ok(Tracks { widths: vec![(width - fixed).max(0.0)], minimum, beside, margin: sizing.label_gutter, placement });
                }
            }
            // What the wrapping keeps free for the labels in every row: nothing where the cells keep
            // clear of them one by one, or are whole.
            let mut room_for_all = budget;
            let mut wraps = false;
            match placement {
                Placement::Gutter => {}
                Placement::Apart => {
                    room_for_all = sum(&least).max(labels.apart(&grid.rows, |row, index| cell_minima[row][index]));
                    if !labels.may_overlap {
                        minimum = room_for_all;
                    }
                }
                Placement::Together => {
                    wraps = whole > budget.max(minimum) + SLOP;
                    room_for_all = if wraps { 0.0 } else { whole };
                    if !labels.may_overlap {
                        minimum = minimum.min(whole);
                    }
                }
            }
            if placement != Placement::Gutter {
                sizing.label_gutter = if wraps { gutter } else { 0.0 };
                fixed = alone + sizing.label_gutter;
                room_for_all = room_for_all.max(budget);
            }
            let shares = sizing.allocate(&natural, &least, room_for_all, fixed);
            // The width of a table of this one with its labels, no wider than the room for it.
            let with_labels = |table: f64| if wraps { table + gutter } else { (table + gutter).min(room_for_all.max(table)) };
            let rooms = labels.rooms();
            let total = with_labels(sum(&shares) + alone);
            wrap_to(self, grid, &shares, &|row, cell| if placement == Placement::Apart { total - room(&rooms, row, cell).unwrap_or(0.0) } else { f64::INFINITY })?;
            grid.align_columns(scopes, right_to_left)?;
            let mut measured = grid.widths(sizing.equal, gaps);
            // Spans that overlap in part may add more to a column than its share.
            if let Some(rows) = minimum_rows.filter(|_| sum(&measured) > sum(&shares) + SLOP) {
                grid.rows = rows;
                measured = grid.widths(sizing.equal, gaps);
            }
            let mut tracks: Vec<f64> = shares.iter().zip(&measured).map(|(&a, &b)| a.max(b)).collect();
            if sizing.equal {
                tracks = vec![tracks.iter().copied().fold(0.0, f64::max); tracks.len()];
            }
            let mut margin = if beside { sizing.label_gutter } else { 0.0 };
            let table = sum(&tracks) + alone;
            match placement {
                Placement::Gutter => {}
                Placement::Apart => margin = with_labels(table).max(labels.apart(&grid.rows, |row, index| grid.rows[row][index].contents.width)) - table,
                Placement::Together => {
                    let total = with_labels(table);
                    let widest = sizing.authored.unwrap_or(f64::INFINITY).min(total).max(table);
                    let reaches = labels.reaches(grid.columns, &grid.rows, column_align, right_to_left, |row, index| covers(self, row, index));
                    tracks = reaches.spread(&measured, widest, total);
                    margin = total - alone - sum(&tracks);
                }
            }
            width = sum(&tracks) + alone + margin;
            if width > minimum + SLOP {
                self.loose(width);
            }
            self.pass.wrapped.parts[part] = WrapPart { natural: width.max(sum(&natural) + fixed), width, minimum };
            self.note(width, minimum, true);
            return Ok(Tracks { widths: tracks, minimum, beside, margin, placement });
        }
        let margin = if beside { sizing.label_gutter } else { 0.0 };
        // Nested minima are found even without a finite budget: the containing table needs them.
        let line = self.wrap.line_width;
        if !(line.is_finite() && width > budget.min(line / 2.0)) {
            grid.rows = natural_rows;
            if several || width > minimum + SLOP {
                self.loose(width);
            }
            self.pass.wrapped.parts[part].minimum = minimum;
            return Ok(Tracks { widths: natural, minimum, beside, margin, placement });
        }
        if budget <= minimum + SLOP {
            if let Some(rows) = minimum_rows {
                grid.rows = rows;
                self.pass.wrapped.parts[part].width = minimum;
                self.pass.wrapped.parts[part].minimum = minimum;
                return Ok(Tracks { widths: least, minimum, beside, margin, placement });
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
            wrap_to(self, grid, &shares, &|_, _| f64::INFINITY)?;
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
        Ok(Tracks { widths: grid.widths(sizing.equal, gaps), minimum, beside, margin, placement })
    }
}
