//! Insertion points and the portions of the formula between them.
use super::DisplayList;
use crate::defaults::Counter;
use crate::geometry::{Point, Rect};
use crate::mathml::Node;
use std::collections::{BTreeMap, HashMap};

/// One visual position in reading order, in the coordinates of the first baseline, y up.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Caret {
    /// Index of the element in document order.
    pub element: usize,
    /// UTF-8 byte boundary in a number or text. For an atomic token, zero before and its length after.
    pub offset: usize,
    /// The layout row, starting at zero.
    pub row: usize,
    /// A vertical line of zero width, from its bottom to its top.
    pub line: Rect,
}

/// Caret stops and the highlights between them for a layout with character links.
#[derive(Default, Clone)]
pub struct Carets {
    pub(crate) stops: Vec<Caret>,
    // Entry i covers the move from stop i to i + 1. Crossing rows or tokens selects no ink.
    spans: Vec<Option<Rect>>,
}

impl DisplayList {
    /// Use the same tree as the layout and [character links](crate::layout::Links::Characters).
    /// Stops follow tree order, then text order, including in right-to-left math.
    pub fn carets(&self, root: &Node) -> Carets {
        let mut result = Carets::default();
        let mut boxes = HashMap::<usize, Vec<_>>::new();
        let mut clusters = HashMap::new();
        for (row, line) in self.rows.iter().enumerate() {
            for element in &line.elements {
                if let Some(index) = element.index {
                    boxes.entry(index).or_default().push((row, element.frame.offset(line.origin.x, line.origin.y)));
                }
            }
            for link in &line.links {
                if let Some(range) = &link.text {
                    let parts = clusters.entry((link.element, row)).or_insert_with(BTreeMap::new);
                    let rect = link.frame.offset(line.origin.x, line.origin.y);
                    parts.entry(range.start).and_modify(|r: &mut Rect| *r = r.union(&rect)).or_insert(rect);
                }
            }
        }
        let mut counter = Counter::default();
        let mut pending = vec![(root, false)];
        while let Some((node, inherited)) = pending.pop() {
            let index = counter.index(node);
            let rtl = node.attributes.get("dir").map_or(inherited, |dir| dir == "rtl");
            pending.extend(node.children.iter().rev().map(|child| (child, rtl)));
            let Some(places) = boxes.get(&index) else { continue };
            if !node.children.is_empty() && !node.is_token() { continue }
            let divides = matches!(node.name.as_str(), "mn" | "mtext");
            let mut start = 0;
            for (place, &(row, rect)) in places.iter().enumerate() {
                // Both sides of a line break name the same insertion boundary. A discarded
                // space belongs to the preceding row.
                let end = places.get(place + 1).and_then(|&(next, _)| {
                    clusters.get(&(index, next))?.keys().next().copied()
                }).unwrap_or(node.text.len());
                // A number inside RTL math can still run left to right. Use the painted
                // order when distinct cluster centers establish a direction.
                let parts = clusters.get(&(index, row));
                let rtl = parts.and_then(|parts| {
                    let (_, first) = parts.first_key_value()?;
                    let (_, last) = parts.last_key_value()?;
                    (first.x != last.x).then_some(first.x > last.x)
                }).unwrap_or(rtl);
                let mut bounds = vec![(start, if rtl { rect.max_x() } else { rect.x })];
                if let Some(parts) = parts.filter(|_| divides) {
                    for ((_, left), (&offset, right)) in parts.iter().zip(parts.iter().skip(1)) {
                        if offset <= start || offset >= end { continue }
                        let x = if rtl { (left.x + right.max_x()) / 2.0 } else { (left.max_x() + right.x) / 2.0 };
                        bounds.push((offset, x.clamp(rect.x, rect.max_x())));
                    }
                }
                if start != end || node.name == "mglyph" {
                    bounds.push((end, if rtl { rect.x } else { rect.max_x() }));
                }
                start = end;
                // An empty slot has no ink. Give the host a visible insertion line.
                let rect = if rect.height == 0.0 {
                    let line = &self.rows[row];
                    let height = line.ascent + line.descent;
                    Rect::new(rect.x, rect.y - height / 2.0, rect.width, height)
                } else { rect };
                let mut previous: Option<f64> = None;
                for (offset, x) in bounds {
                    if !result.stops.is_empty() {
                        result.spans.push(previous.map(|last| Rect::new(last.min(x), rect.y, (last - x).abs(), rect.height)));
                    }
                    result.stops.push(Caret { element: index, offset, row, line: Rect::new(x, rect.y, 0.0, rect.height) });
                    previous = Some(x);
                }
            }
        }
        result
    }
}

impl Carets {
    /// Indexed in reading order. Increment or decrement the index to step through the layout.
    pub fn stops(&self) -> &[Caret] {
        &self.stops
    }

    /// Index of the nearest vertical line. At equal distances prefer the smaller x, or larger
    /// with `prefer_right`. For coincident lines prefer the first in reading order, or the last.
    pub fn nearest(&self, point: Point, prefer_right: bool) -> Option<usize> {
        if !point.x.is_finite() || !point.y.is_finite() { return None }
        let distance = |line: Rect| (point.x - line.x).hypot(point.y - point.y.clamp(line.y, line.max_y()));
        self.stops.iter().enumerate().min_by(|(i, a), (j, b)| {
            // Where scripts share part of a line with their base, favor the line
            // whose center the point is nearer before applying the horizontal bias.
            let center = |line: Rect| (point.y - (line.y + line.height / 2.0)).abs();
            let order = a.line.x.total_cmp(&b.line.x).then(i.cmp(j));
            distance(a.line).total_cmp(&distance(b.line))
                .then_with(|| center(a.line).total_cmp(&center(b.line)))
                .then(if prefer_right { order.reverse() } else { order })
        }).map(|(i, _)| i)
    }

    /// Boxes between two stop indices, in either direction. Invalid or collapsed ranges are empty.
    pub fn selection(&self, anchor: usize, focus: usize) -> Vec<Rect> {
        if anchor.max(focus) >= self.stops.len() { return Vec::new() }
        let mut boxes: Vec<Rect> = Vec::new();
        for rect in self.spans[anchor.min(focus)..anchor.max(focus)].iter().flatten() {
            if let Some(last) = boxes.last_mut() {
                if last.y == rect.y && last.height == rect.height && last.max_x() >= rect.x && rect.max_x() >= last.x {
                    *last = last.union(rect);
                    continue;
                }
            }
            boxes.push(*rect);
        }
        boxes
    }
}
