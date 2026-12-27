//! What breaking a formula gives: its rows stacked one under another, as [`Line`]s, from which the
//! rows a host gets and a part wrapped inside a formula are built.

use super::Row;
use crate::geometry::Point;
use crate::layout::{Engine, MathBox};

/// One row of a formula.
pub(crate) struct Line {
    /// The left end of the row's baseline from the first row's, y up.
    pub origin: Point,
    /// The row's box, covering its ink.
    pub content: MathBox,
}

impl Engine<'_> {
    /// The font's ascent, descent and `mathLeading` at `em`, from which rows are stacked.
    pub(crate) fn stack_metrics(&self, em: f64) -> (f64, f64, f64) {
        let (ascent, descent) = self.fonts.primary.vertical_metrics();
        let leading = self.fonts.constants_at(em).math_leading;
        (ascent / self.fonts.units_per_em * em, descent / self.fonts.units_per_em * em, leading * em)
    }

    /// Rows one under another like lines of text. Each counts as at least a strut of the font's
    /// ascent and descent, so rows of plain symbols keep one baseline distance, and a taller row
    /// pushes its neighbors away. Between them goes the MATH table's `mathLeading`, scaled by
    /// `lineleading`. Origins have y up.
    pub(crate) fn stack(&self, rows: Vec<Row>, em: f64) -> Vec<Line> {
        let (ascent, descent, leading) = self.stack_metrics(em);
        let mut y = 0.0;
        let mut result: Vec<Line> = Vec::with_capacity(rows.len());
        for (index, row) in rows.iter().enumerate() {
            if index > 0 {
                let above = &rows[index - 1];
                y += 0f64.max(above.content.descent.max(descent) + above.leading.resolve(leading) + row.content.ascent.max(ascent));
            }
            result.push(Line { origin: Point::new(row.x, 0.0 - y), content: row.content.clone() });
        }
        result
    }
}
