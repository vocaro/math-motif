//! Row assembly: the row between two stops of a [`Paragraph`], measured or built. Its units keep
//! their places from the unbroken row, a bracket pair that is whole on the row is sized to it, and
//! each wrapper is built again around the part of it that the row holds.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use super::{Built, Paragraph, SLOP, Span, covering};
use crate::display::{Frame, Role};
use crate::geometry::{Point, Rect};
use crate::layout::align::AlignmentKind;
use crate::layout::lines::FragmentKind;
use crate::layout::links::{drawer, drawn_by};
use crate::layout::{Embellishment, Engine, Links, MathBox, Stretch};
use crate::limits;

/// What a row places, with where along the row and the units it stands for: the first, and the one after
/// the last. The copy of an operator stands for the operator, though that is on the row before.
type Placement = (MathBox, f64, usize, usize);

impl Paragraph {
    /// What a row is when building it would take more than it may: too wide for any line.
    fn overspent() -> Built {
        let width = limits::EXTENT + 1.0;
        Built { content: MathBox::new(width, 0.0, 0.0), left: 0.0, shifts: HashMap::new(), advance: width }
    }

    /// Counts what assembling part of a row takes, and says whether it may be done: `count` parts against the
    /// work on text where the paragraph has some, and otherwise `row_work` against that on rows.
    fn may_take(&self, count: usize, row_work: usize, engine: &mut Engine) -> bool {
        match &self.work {
            Some(work) => work.consume(count),
            None => engine.may_assemble(row_work),
        }
    }

    /// The width of the row between two stops, its box covering its ink, and how far that ink
    /// overhangs its left edge.
    pub(super) fn extent(&self, i: usize, j: usize, engine: &mut Engine) -> (f64, f64) {
        if i == 0 && j == self.last() {
            return self.entire;
        }
        // Wrappers are rebuilt around what the row holds of them, which may change their size, and
        // text is shaped again for each row it is on.
        if !self.fragments.is_empty() || self.contains_text(i, j) {
            let built = self.row(i, j, &HashSet::new(), false, engine);
            return (built.content.width, built.left);
        }
        let (start, end) = (&self.stops[i], &self.stops[j]);
        let content = start.head_advance + self.ends[j] - self.starts[i] + end.tail_advance;
        // The running extremes take in what the stops add, a duplicate where the operator it
        // repeats was and a tail where the next unit is. Those of the row alone do not.
        // A unit whose place one of them takes is not drawn, and has no ink to stand for its.
        let first = start.at + usize::from(start.replaces_first);
        let last = first.max(end.at - usize::from(end.replaces_last));
        let from = match &self.leftmost {
            Some(leftmost) => -leftmost.max(first..last),
            None => self.ink_from[first],
        };
        let to = match &self.rightmost {
            Some(rightmost) => rightmost.max(first..last),
            None => self.ink_to[last],
        };
        let from = if self.leftmost.is_some() || end.replaces_last { from.min(self.ends[j] + end.tail_offset + end.tail_ink) } else { from };
        let to = if self.rightmost.is_some() || start.replaces_first { to.max(self.starts[i] - start.head_advance + start.head_ink) } else { to };
        let left = 0f64.max(self.starts[i] - from - start.head_advance).max(start.head_left);
        let right = 0f64.max(to - self.ends[j] - end.tail_advance).max(end.tail_right);
        ((left + content + right).max(0.0), if self.right_to_left { right } else { left })
    }

    /// The widest stretch between two stops: the narrowest line on which no row overflows.
    pub(crate) fn widest(&self, engine: &mut Engine) -> f64 {
        (0..self.last()).fold(0.0, |widest, index| widest.max(self.extent(index, index + 1, engine).0))
    }

    /// The row between two stops: its units where the unbroken row had them, less what came
    /// before, with the fences of pairs it holds whole sized to it and the wrappers it holds part
    /// of rebuilt around that part. `marking` gives the marked elements that break with the row their
    /// boxes on it, which a row that is only measured does without.
    pub(super) fn row(&self, i: usize, j: usize, fences: &HashSet<usize>, marking: bool, engine: &mut Engine) -> Built {
        if !fences.is_empty() && !self.fragments.is_empty() {
            // Padding and annotations change the content's vertical frame. Find that frame without
            // the fences before sizing them.
            let metrics = self.assemble(i, j, &HashSet::new(), None, true, false, engine).content;
            return self.assemble(i, j, fences, Some((metrics.ascent, metrics.descent)), false, marking, engine);
        }
        self.assemble(i, j, fences, None, false, marking, engine)
    }

    /// Each placement's box along the row, made larger to cover what it draws, and whether it draws
    /// anything.
    fn extents(&self, placements: &[Placement]) -> Vec<(Rect, bool)> {
        let extent = |(child, x, ..): &Placement| {
            let rect = Rect::new(*x, -child.descent, child.width, child.height());
            match child.ink() {
                Some(ink) => {
                    let along = if self.right_to_left { child.width - ink.max_x() } else { ink.x };
                    (rect.union(&Rect::new(x + along, ink.y, ink.width, ink.height)), true)
                }
                None => (rect, false),
            }
        };
        placements.iter().map(extent).collect()
    }

    /// The box of `span` around what it has among `placements`, along the row; `None` when it draws
    /// nothing there, unless with `links`.
    fn span_extent(span: &Span, placements: &[Placement], extents: &[(Rect, bool)], links: Links) -> Option<Rect> {
        let mut found: Option<Rect> = None;
        let mut draws = false;
        for ((_, _, first, end), (rect, drawn)) in placements.iter().zip(extents) {
            if span.first <= *first && *end <= span.end {
                found = Some(found.map_or(*rect, |found| found.union(rect)));
                draws |= drawn;
            }
        }
        found.filter(|_| draws || links != Links::Off)
    }

    #[allow(clippy::too_many_arguments)]
    fn assemble(&self, i: usize, j: usize, fences: &HashSet<usize>, metrics: Option<(f64, f64)>, metric_only: bool, marking: bool, engine: &mut Engine) -> Built {
        if i == 0 && j == self.last() && !metric_only {
            return Built { content: self.unbroken.clone(), left: self.entire.1, shifts: HashMap::new(), advance: self.unbroken_advance };
        }
        let rtl = self.right_to_left;
        let (start, end) = (&self.stops[i], &self.stops[j]);
        let shift = start.head_advance - self.starts[i];
        let mut width = start.head_advance + self.ends[j] - self.starts[i] + end.tail_advance;
        let (first, last) = (start.at, end.at);
        if !self.may_take(last - first, 16 * (last - first), engine) {
            return Self::overspent();
        }
        let heads = start.insert.map_or(&[][..], |insert| &self.inserts[insert].0);
        let tail = end.insert.and_then(|insert| self.inserts[insert].1.clone());
        // Like the row's original stretch pass, fences do not set the size they stretch to.
        let mut ascent = f64::NEG_INFINITY;
        let mut descent = f64::NEG_INFINITY;
        let replaced = |index: usize| index == first && start.replaces_first || index + 1 == last && end.replaces_last;
        for (index, unit) in self.units.iter().enumerate().take(last).skip(first) {
            if unit.content.fence_layout.is_none() && !replaced(index) {
                ascent = ascent.max(unit.content.ascent);
                descent = descent.max(unit.content.descent);
            }
        }
        for insert in heads.iter().map(|head| &head.content).chain(&tail) {
            ascent = ascent.max(insert.ascent);
            descent = descent.max(insert.descent);
        }
        if ascent == f64::NEG_INFINITY {
            ascent = 0.0;
        }
        if descent == f64::NEG_INFINITY {
            descent = 0.0;
        }
        if let Some((known_ascent, known_descent)) = metrics {
            ascent = known_ascent;
            descent = known_descent;
        }
        // Each placement with the units it stands for.
        let mut placements: Vec<Placement> = Vec::new();
        placements.extend(heads.iter().map(|head| (head.content.clone(), head.x, head.unit, head.unit + 1)));
        // The first unit with anything on the row, a copy included.
        let earliest = heads.first().map_or(first, |head| head.unit);
        let mut delta = 0.0;
        let mut shifts = HashMap::new();
        // A word as it is on this row: a mark in the space beside it moves to its edge when a break
        // takes the space.
        let word = |index: usize| {
            let unit = &self.units[index];
            let mut child = unit.content.clone();
            if unit.text.is_some() {
                let before = index > first && self.units[index - 1].text == unit.text;
                let after = index + 1 < last && self.units[index + 1].text == unit.text;
                let width = child.width;
                for event in child.alignment.iter_mut().filter(|event| event.kind == AlignmentKind::Mark) {
                    if !before {
                        event.x = event.x.max(0.0);
                    }
                    if !after {
                        event.x = event.x.min(width);
                    }
                }
            }
            child
        };
        // The background of the space beside a word, when the word before it is on the row too.
        let space = |index: usize| {
            let unit = &self.units[index];
            let (mut gap, x) = unit.space.as_deref().filter(|_| index > first)?.clone();
            gap.phantom = unit.content.phantom;
            gap.frames = drawn_by(drawer(&unit.content.frames));
            gap.alignment_targets = unit.content.alignment_targets.clone();
            Some((gap, x))
        };
        let mut next = first;
        while next < last {
            let index = next;
            let unit = &self.units[index];
            next += 1;
            if replaced(index) {
                shifts.insert(index, delta);
                continue;
            }
            if let Some(slice) = &unit.slice {
                // The words of one text on this row, shaped together.
                while next < last && self.units[next].slice.as_ref().is_some_and(|other| Arc::ptr_eq(&other.source, &slice.source)) {
                    next += 1;
                }
                let end = &self.units[next - 1];
                let range = slice.range.start..end.slice.as_ref().map_or(slice.range.end, |slice| slice.range.end);
                let mut text = engine.slice_box(&slice.source, range);
                text.phantom = unit.content.phantom;
                text.frames = drawn_by(drawer(&unit.content.frames));
                text.alignment_targets = unit.content.alignment_targets.clone();
                let after = delta + text.width - (end.x + end.content.width - unit.x);
                for index in index..next {
                    shifts.insert(index, if rtl { after } else { delta });
                }
                placements.push((text, unit.x + shift + delta, index, next));
                delta = after;
                continue;
            }
            if rtl && unit.text.is_some() {
                // The words of left-to-right text keep their order in a right-to-left row.
                while next < last && self.units[next].text == unit.text {
                    next += 1;
                }
                let end = &self.units[next - 1];
                let mut text = MathBox::new(end.x + end.content.width - unit.x, 0.0, 0.0);
                for index in index..next {
                    let part = word(index);
                    if let Some((gap, x)) = space(index) {
                        text.add(&gap, Point::new(self.units[index].x - unit.x + x, 0.0));
                    }
                    text.add(&part, Point::new(self.units[index].x - unit.x, 0.0));
                    text.ascent = text.ascent.max(part.ascent);
                    text.descent = text.descent.max(part.descent);
                    shifts.insert(index, delta);
                }
                placements.push((text, unit.x + shift + delta, index, next));
                continue;
            }
            shifts.insert(index, delta);
            let mut child = word(index);
            if fences.contains(&index) {
                if let Some(mut resized) = child.fence_layout.as_ref().and_then(|layout| engine.fence(layout, ascent, descent)) {
                    if resized.width <= child.width
                        && resized.height() <= child.height()
                        && [resized.width, resized.ascent, resized.descent].iter().all(|value| value.is_finite() && value.abs() <= limits::EXTENT)
                    {
                        resized.phantom = unit.content.phantom;
                        if resized.phantom {
                            resized.forget_elements();
                        }
                        resized.alignment_targets = unit.content.alignment_targets.clone();
                        let originals = unit.content.alignment.iter().filter(|event| event.identity != 0);
                        for (event, original) in resized.alignment.iter_mut().filter(|event| event.identity != 0).zip(originals) {
                            event.identity = original.identity;
                            event.order = original.order;
                        }
                        child = resized;
                    }
                }
            }
            if metric_only && child.fence_layout.is_some() {
                child = MathBox::new(child.width, f64::NEG_INFINITY, f64::NEG_INFINITY);
            }
            let x = unit.x + shift + delta;
            if let Some((gap, offset)) = space(index) {
                placements.push((gap, x + offset, index, index + 1));
            }
            delta += child.width - unit.content.width;
            placements.push((child, x, index, index + 1));
            if rtl {
                shifts.insert(index, delta);
            }
        }
        if let Some(tail) = tail {
            placements.push((tail, self.ends[j] + shift + delta + end.tail_offset, last - 1, last));
        }
        width += delta;
        let marking = marking && !metric_only && (!self.spans.is_empty() || self.fragments.iter().any(|range| !range.marks.is_empty()));
        // The spans whose boxes are in a wrapper already.
        let mut wrapped = vec![false; if marking { self.spans.len() } else { 0 }];
        for range in self.fragments.iter().filter(|range| range.first < last && range.end > earliest) {
            let inside: Vec<usize> = (0..placements.len()).filter(|&k| placements[k].2 >= range.first && placements[k].3 <= range.end).collect();
            // What is in the wrapper is placed in it, and again when it is built.
            if !self.may_take(placements.len(), placements.len() + 32 * inside.len(), engine) {
                return Self::overspent();
            }
            let (Some(&initial), Some(&last_inside)) = (inside.first(), inside.last()) else { continue };
            let from = placements[initial].1;
            let to = inside.iter().map(|&k| placements[k].1 + placements[k].0.width).fold(from, f64::max);
            let mut content = MathBox::new((to - from).max(0.0), f64::NEG_INFINITY, f64::NEG_INFINITY);
            for &k in &inside {
                let (child, x, ..) = &placements[k];
                let left = if rtl { content.width - (x - from) - child.width } else { x - from };
                content.add(child, Point::new(left, 0.0));
                content.ascent = content.ascent.max(child.ascent);
                content.descent = content.descent.max(child.descent);
            }
            if marking {
                // The marked rows within the wrapper have their boxes in it.
                let held = &placements[initial..=last_inside];
                let extents = self.extents(held);
                for (index, span) in self.spans.iter().enumerate() {
                    if wrapped[index] || span.level <= range.level || span.first < range.first || span.end > range.end {
                        continue;
                    }
                    wrapped[index] = true;
                    let Some(rect) = Self::span_extent(span, held, &extents, engine.links) else { continue };
                    let left = if rtl { content.width - (rect.max_x() - from) } else { rect.x - from };
                    let rect = Rect::new(left, rect.y, rect.width, rect.height);
                    content.frames.extend(span.elements.iter().map(|&(element, role)| Frame::new(element, rect, if role == Role::Piece { role } else { Role::Part })));
                }
            }
            if content.ascent == f64::NEG_INFINITY {
                content.ascent = 0.0;
            }
            if content.descent == f64::NEG_INFINITY {
                content.descent = 0.0;
            }
            let fragment = &range.fragment;
            let leading = if first <= range.first { fragment.leading } else { 0.0 };
            let trailing = if last >= range.end { fragment.trailing } else { 0.0 };
            // What is over or under a base is said of the base, and not of an operator repeated after it.
            let annotates_copy = range.end <= first && matches!(fragment.kind, FragmentKind::UnderOver(_));
            let mut rebuilt = if annotates_copy { content.clone() } else { engine.rebuild_fragment(fragment, content.clone()) };
            for id in &range.ids {
                rebuilt.retain_anchor(id, Point::new(0.0, 0.0));
            }
            rebuilt.phantom = rebuilt.phantom || range.phantom;
            if range.phantom {
                rebuilt.forget_elements();
            }
            if marking {
                rebuilt.mark(range.marks.iter().copied());
            }
            let adjustment = rebuilt.width - (content.width + leading + trailing);
            let offset = engine.fragment_offset(fragment, &content, &rebuilt);
            placements.splice(initial..=last_inside, [(rebuilt, from - leading, earliest.max(range.first), last.min(range.end))]);
            for placement in &mut placements[initial + 1..] {
                placement.1 += adjustment;
            }
            for unit in first.max(range.first)..last {
                *shifts.entry(unit).or_insert(0.0) += if unit >= range.end { adjustment } else { offset - leading };
            }
            width += adjustment;
        }
        let mut result = MathBox::new(width, f64::NEG_INFINITY, f64::NEG_INFINITY);
        if marking {
            let extents = self.extents(&placements);
            for (span, _) in self.spans.iter().zip(&wrapped).filter(|(_, wrapped)| !**wrapped) {
                let Some(rect) = Self::span_extent(span, &placements, &extents, engine.links) else { continue };
                let rect = Rect::new(if rtl { width - rect.max_x() } else { rect.x }, rect.y, rect.width, rect.height);
                result.frames.extend(span.elements.iter().map(|&(element, role)| Frame::new(element, rect, if role == Role::Piece { role } else { Role::Part })));
            }
        }
        let mut ink: Option<Rect> = None;
        for (child, x, ..) in &placements {
            result.add(child, Point::new(if rtl { width - x - child.width } else { *x }, 0.0));
            result.ascent = result.ascent.max(child.ascent);
            result.descent = result.descent.max(child.descent);
            if let Some(bounds) = self.progression_ink(child) {
                let bounds = bounds.offset(*x, 0.0);
                ink = Some(ink.map_or(bounds, |ink| ink.union(&bounds)));
            }
        }
        if result.ascent == f64::NEG_INFINITY {
            result.ascent = 0.0;
        }
        if result.descent == f64::NEG_INFINITY {
            result.descent = 0.0;
        }
        if metric_only {
            return Built { content: result, left: 0.0, shifts, advance: width };
        }
        for event in &mut result.alignment {
            if let Some(&order) = self.alignment_orders.get(&event.identity) {
                event.order = order;
            }
        }
        if !result.alignment.is_empty() {
            result.mark_rooms(rtl);
        }
        let physical = ink.map(|ink| if rtl { Rect::new(width - ink.max_x(), ink.y, ink.width, ink.height) } else { ink });
        let (covered, left) = covering(&result, physical);
        // Unusual variants may widen the ink despite smaller advances. The chosen rows must still
        // fit the widths used to choose them; the original fences stay in that case.
        if !fences.is_empty() && covered.width > self.extent(i, j, engine).0 + SLOP {
            return self.row(i, j, &HashSet::new(), marking, engine);
        }
        Built { content: covered, left, shifts, advance: width }
    }
}

impl Engine<'_> {
    /// A stretched fence laid out again at another size, or `None` when it fails. The engine's
    /// element and text counts are left as they were.
    pub(crate) fn fence(&mut self, layout: &crate::layout::lines::FenceLayout, ascent: f64, descent: f64) -> Option<MathBox> {
        let embellishment = Embellishment { form: layout.form, stretch: Some(Stretch::Vertical { ascent, descent }), scripted: false };
        let parts = (&layout.wrap_parts, &layout.wrap_overrides, layout.line_width, layout.wrap_width);
        self.apart(Some(parts), |engine| engine.layout(&layout.node, &layout.context, embellishment, 0).ok())
    }
}
