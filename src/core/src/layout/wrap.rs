//! Wrapping: a fraction's parts, a radicand or an enclosure's content too wide for the line is
//! broken into stacked rows inside it. MathML 3 (3.1.7.1) requires no breaks inside these and
//! allows them, forced ones too.
//!
//! The width they wrap to is a budget the whole formula's fitting sets (`lines`): first the line,
//! then narrower where what stands beside them still overflows, and each part on its own when
//! a shared budget cannot choose which should wrap.

use std::collections::HashMap;

use super::align::{AlignmentEvent, AlignmentKind};
use super::lines::IndentAlign;
use super::paragraph::{Paragraph, SLOP};
use super::{Embellishment, Engine, MathBox, Pass};
use crate::error::Error;
use crate::mathml::Node;

/// Retries of independent wrapping budgets for the parts of one formula.
const PART_TRIALS: usize = 12;

/// One part that wraps, in the order layout meets them: its width unwrapped and as laid out, and
/// the least it can be, each with what its parent adds beside it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct WrapPart {
    pub natural: f64,
    pub width: f64,
    pub minimum: f64,
}

/// The budgets wrapping is given, which [`Engine::fitted`] sets for each pass, and what its passes
/// find between them. What one pass finds is its [`Wrapped`].
#[derive(Clone, Debug)]
pub(crate) struct WrapState {
    /// The width lines break to, and the width a part wraps its content to stay within.
    pub line_width: f64,
    pub wrap_width: f64,
    /// Budgets of single parts, by their index in the pass's [`Wrapped::parts`], in place of
    /// `wrap_width`.
    pub overrides: HashMap<usize, f64>,
    /// Whether anything that wraps is wider than the least it can be, in any pass.
    pub may_narrow: bool,
}

impl Default for WrapState {
    fn default() -> Self {
        WrapState { line_width: f64::INFINITY, wrap_width: f64::INFINITY, overrides: HashMap::new(), may_narrow: false }
    }
}

/// What wrapping found in one layout pass.
#[derive(Clone, Debug, Default)]
pub(crate) struct Wrapped {
    pub parts: Vec<WrapPart>,
    /// The widest part that could be narrower still and is most of the line: its width, the least
    /// it can be, and whether it is a table.
    pub narrowable: Option<(f64, f64, bool)>,
    /// The widest thing that wraps and is wider than the least it can be: no wrap width beyond it
    /// changes anything.
    pub loosest: f64,
}

impl Engine<'_> {
    /// The budget of the next part to wrap.
    pub(crate) fn next_wrap_width(&self) -> f64 {
        self.wrap.overrides.get(&self.pass.wrapped.parts.len()).copied().unwrap_or(self.wrap.wrap_width)
    }

    /// Starts another pass, to lay the same formula out once more: nothing the last pass counted,
    /// kept or found is left.
    pub(crate) fn restart(&mut self) {
        self.pass = Pass::default();
    }

    /// Runs `body` as a layout apart from the formula's, in [`Pass::apart`]: what it counts, and
    /// what wrapping finds in it, are not the formula's. `parts` are the wrapping parts `body` lays
    /// out again, whose budgets it keeps.
    pub(crate) fn apart<T>(&mut self, parts: Option<(&std::ops::Range<usize>, &HashMap<usize, f64>, f64, f64)>, body: impl FnOnce(&mut Self) -> T) -> T {
        let apart = self.pass.apart(parts.is_some());
        let pass = std::mem::replace(&mut self.pass, apart);
        let wrap = self.wrap.clone();
        if let Some((range, overrides, line_width, wrap_width)) = parts {
            // A fresh start, whose part indices start at zero where the formula's were the whole
            // formula's: it keeps the budgets that made the parts what they are.
            self.wrap = WrapState {
                line_width,
                wrap_width,
                overrides: range.clone().filter_map(|part| overrides.get(&part).map(|&width| (part - range.start, width))).collect(),
                ..WrapState::default()
            };
        }
        self.apart += 1;
        let result = body(self);
        self.apart -= 1;
        self.pass = pass;
        self.wrap = wrap;
        result
    }

    /// Counts something that wraps and is `width` wide, which is more than the least it can be.
    pub(crate) fn loose(&mut self, width: f64) {
        self.wrap.may_narrow = true;
        self.pass.wrapped.loosest = self.pass.wrapped.loosest.max(width);
    }

    /// Counts something wrapped as what `lines` may narrow further: the widest that is most of the line.
    pub(crate) fn note(&mut self, width: f64, minimum: f64, table: bool) {
        let line = self.wrap.line_width;
        if !line.is_finite() || width <= line / 2.0 || width <= minimum + SLOP || width <= self.pass.wrapped.narrowable.map_or(0.0, |known| known.0) {
            return;
        }
        self.pass.wrapped.narrowable = Some((width, minimum, table));
    }

    /// A row broken to `width` and stacked into one box on its first row's baseline; `None` when
    /// it stays one row. Centered and right-aligned rows align within the widest row.
    pub(crate) fn wrapped_paragraph(&mut self, paragraph: &Paragraph, width: f64, align: IndentAlign) -> Option<MathBox> {
        let rows = paragraph.rows_tight(width, width, (align, 0.0), Some(self.stack_metrics(paragraph.em)), self);
        if rows.len() < 2 {
            return None;
        }
        let mut result = MathBox::new(0.0, rows[0].content.ascent, 0.0);
        for (index, line) in self.stack(rows, paragraph.em).into_iter().enumerate() {
            // Alignment groups go on from line to line, and align on each.
            if index > 0 && !line.content.alignment.is_empty() {
                result.alignment.push(AlignmentEvent { path: vec![result.items.len()], ..AlignmentEvent::new(AlignmentKind::Line, 0.0) });
            }
            result.add(&line.content, line.origin);
            result.width = result.width.max(line.origin.x + line.content.width);
            result.descent = result.descent.max(line.content.descent - line.origin.y);
        }
        Some(result)
    }

    /// The part of a fraction, a radicand or an enclosure's content, wrapped into stacked rows when,
    /// with the `fixed` width its parent adds, it is wider than the line; `None` when it stays as
    /// it is.
    pub(crate) fn wrapped(&mut self, content: &MathBox, fixed: f64, align: IndentAlign) -> Option<MathBox> {
        let part = self.pass.wrapped.parts.len();
        let budget = self.next_wrap_width();
        let whole = content.width + fixed;
        self.pass.wrapped.parts.push(WrapPart { natural: whole, width: whole, minimum: whole });
        let forced = content.row.as_ref().is_some_and(|row| row.forced);
        let line = self.wrap.line_width;
        if !(forced || line.is_finite() && whole > budget.min(line / 2.0)) {
            // Left whole: a row of more than one thing might wrap in a narrower line.
            if content.row.as_ref().is_some_and(|row| row.several) {
                self.loose(whole);
                let widest = Paragraph::new(content.clone(), 0.0).widest(self);
                self.pass.wrapped.parts[part].minimum = widest.min(content.width) + fixed;
            }
            return None;
        }
        let paragraph = Paragraph::new(content.clone(), 0.0);
        let least = paragraph.widest(self).min(content.width);
        let mut result = self.wrapped_paragraph(&paragraph, least.max(budget - fixed), align);
        // Negative spacing may make a broken row wider than the whole row: automatic wrapping
        // keeps the narrower. A forced break still stacks.
        if !forced && result.as_ref().is_some_and(|stacked| stacked.width >= content.width) {
            result = None;
        }
        if let Some(stacked) = result.as_mut() {
            stacked.op = content.op.clone();
        }
        let width = result.as_ref().unwrap_or(content).width + fixed;
        self.pass.wrapped.parts[part].width = width;
        self.pass.wrapped.parts[part].minimum = least + fixed;
        if width > least + fixed + SLOP {
            self.loose(width);
        }
        self.note(width, least + fixed, false);
        result
    }

    /// One layout pass of the whole formula, its parts wrapping to `wrap`.
    fn pass(&mut self, root: &Node, style: &super::Style, wrap: f64, passes: &mut usize) -> Result<Paragraph, Error> {
        *passes += 1;
        self.restart();
        self.wrap.wrap_width = wrap;
        let context = self.root_context(root, style);
        let content = self.layout(root, &context, Embellishment::NONE, 0)?;
        if let Some(limit) = self.exhausted() {
            return Err(Error::LimitExceeded(limit));
        }
        Ok(Paragraph::new(content, context.font_size))
    }

    /// The wrap width that made the pass just made what it is: `wrap`, or the width of the widest
    /// thing in it that wraps when that is less, since any wrap width beyond that leaves it whole.
    fn reach(&self, wrap: f64) -> f64 {
        if self.pass.wrapped.loosest > 0.0 { wrap.min(self.pass.wrapped.loosest) } else { wrap }
    }

    /// Lays the formula out to fit rows `limit` wide, the first `first`: with a shared budget
    /// first, then each wrapping part with its own.
    pub(crate) fn fitted(&mut self, root: &Node, style: &super::Style, limit: f64, first: f64, passes: &mut usize) -> Result<Paragraph, Error> {
        self.wrap.overrides.clear();
        self.wrap.may_narrow = false;
        self.wrap.line_width = limit;
        self.wrap.wrap_width = limit;
        let mut paragraph = self.pass(root, style, limit, passes)?;
        // The wrap width of the layout that is kept and its widest stretch, and those of the
        // layout wrapped least far beyond it in which a row overflowed.
        let mut kept = (self.reach(limit), paragraph.widest(self));
        let mut over: Option<(f64, f64)> = None;
        // A part wraps to fit the line, but takes no account of what stands beside it. So it
        // narrows further, as far as the stretch it cannot break from needs. A table that is most
        // of its row narrows to keep the row whole instead. Fences may widen as what they hold
        // grows taller, so a third pass settles what the second left over.
        for _ in 0..2 {
            let (true, Some((width, minimum, table))) = (limit.is_finite(), self.pass.wrapped.narrowable) else { break };
            let whole = paragraph.entire().0;
            let keeps_one_row = table && whole - width <= first / 2.0 && width - (whole - first) >= minimum;
            let excess = if keeps_one_row { whole - first } else { kept.1 - limit };
            let narrowed = width - excess;
            if !(excess > SLOP && narrowed > 0.0 && narrowed < kept.0) {
                break;
            }
            let narrower = self.pass(root, style, narrowed, passes)?;
            let widest = narrower.widest(self);
            // No better: it was not what was too wide.
            if !(if keeps_one_row { narrower.entire().0 < whole } else { widest < kept.1 }) {
                break;
            }
            over = if keeps_one_row || kept.1 <= limit + SLOP { None } else { Some(kept) };
            paragraph = narrower;
            kept = (self.reach(narrowed), widest);
        }
        // Those passes narrow by the widest part alone. Two parts side by side, each half the
        // line, both stay whole when the excess is more than either can lose: try wrapping fully.
        if limit.is_finite() && self.wrap.may_narrow && kept.0 > 0.0 && kept.1 > limit + SLOP {
            let narrowest = self.pass(root, style, 0.0, passes)?;
            let widest = narrowest.widest(self);
            if widest <= limit + SLOP || widest < kept.1 {
                over = Some(kept);
                paragraph = narrowest;
                kept = (0.0, widest);
            }
        }
        // A layout that fits where one wrapped less far overflowed may have wrapped much further
        // than the line asked. The wrap width is raised again, twice, and a layout that fits kept:
        // first to where a stretch growing evenly between the two would fill the line, and when
        // that overflows, half way.
        if let (Some(mut over), true) = (over, limit.is_finite()) {
            let mut missed = false;
            for _ in 0..2 {
                if !(kept.1 < limit * 7.0 / 8.0 && over.1 > kept.1) {
                    break;
                }
                let even = kept.0 + (limit - kept.1) * (over.0 - kept.0) / (over.1 - kept.1);
                let wrap = if missed { (kept.0 + over.0) / 2.0 } else { even };
                if !(wrap > kept.0 + 1.0 && wrap < over.0) {
                    break;
                }
                let between = self.pass(root, style, wrap, passes)?;
                let widest = between.widest(self);
                if widest <= limit + SLOP {
                    paragraph = between;
                    kept = (self.reach(wrap), widest);
                } else {
                    over = (self.reach(wrap), widest);
                    missed = true;
                }
            }
        }
        // A shared budget cannot choose which part should wrap: a taller radical can widen its sign
        // or a fence around it. Each part is tried on its own, and a strict improvement kept.
        if limit.is_finite() && kept.1 > limit + SLOP && self.wrap.may_narrow {
            self.pass(root, style, kept.0, passes)?;
            let mut budgets: HashMap<usize, f64> = HashMap::new();
            let mut trials = 0;
            let mut best = paragraph.widest(self);
            for _ in 0..2 {
                let parts = self.pass.wrapped.parts.clone();
                let mut changed = false;
                for (index, part) in parts.iter().enumerate().filter(|(_, part)| part.natural > part.minimum + SLOP) {
                    for budget in [0.0, part.natural] {
                        if trials >= PART_TRIALS {
                            break;
                        }
                        if budget == budgets.get(&index).copied().unwrap_or(kept.0) {
                            continue;
                        }
                        trials += 1;
                        self.wrap.overrides = budgets.clone();
                        self.wrap.overrides.insert(index, budget);
                        let candidate = self.pass(root, style, kept.0, passes)?;
                        let widest = candidate.widest(self);
                        if widest < best - SLOP {
                            paragraph = candidate;
                            best = widest;
                            kept.1 = widest;
                            budgets.insert(index, budget);
                            changed = true;
                        }
                    }
                }
                self.wrap.overrides = budgets.clone();
                self.pass(root, style, kept.0, passes)?;
                if !changed || trials >= PART_TRIALS {
                    break;
                }
            }
        }
        Ok(paragraph)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    /// A layout apart counts on from its pass, and what it spends on text the pass has spent: the
    /// limits hold for the two together. Only one that wraps again starts without what wrapping found.
    #[test]
    fn a_layout_apart_counts_on_from_its_pass() {
        let mut pass = Pass::default();
        (pass.nodes, pass.text_length, pass.table_work) = (3, 5, 7);
        pass.wrapped = Wrapped { parts: vec![WrapPart { natural: 9.0, width: 9.0, minimum: 4.0 }], narrowable: Some((9.0, 4.0, false)), loosest: 9.0 };
        for rewrapping in [false, true] {
            let apart = pass.apart(rewrapping);
            assert_eq!((apart.nodes, apart.text_length, apart.table_work), (3, 5, 7));
            assert!(Arc::ptr_eq(&apart.text_work, &pass.text_work));
            let found = (apart.wrapped.parts.len(), apart.wrapped.narrowable.is_some(), apart.wrapped.loosest);
            assert_eq!(found, if rewrapping { (0, false, 0.0) } else { (1, true, 9.0) });
        }
    }
}
