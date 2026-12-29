//! Alignment groups in tables (MathML 3, 3.5.5): `maligngroup` divides a cell into groups,
//! `malignmark` or `groupalign` gives each a point, and the groups of a column line up on their
//! points.
//!
//! A cell is first laid out as any row. What alignment needs of it, its groups, marks and the
//! edges of its elements, rides along on the boxes as [`AlignmentEvent`]s in source order. Once
//! the cells have their rows, [`MathBox::aligning`] moves what each group draws.

use std::collections::{BTreeMap, HashMap};

use super::clearance::{background_items, foreground, is_background};
use super::image::Caret;
use super::links::{background_drawer, drawer, drawn_by};
use super::{Context, Engine, Fill, MathBox, items_ink, shown_index};
use crate::display::{Frame, Item, Role};
use crate::geometry::{Point, Rect};
use crate::limits;
use crate::mathml::Node;
use crate::text::ShapedLine;

/// Something alignment looks for, where a box has it. The path of item indices to it tells groups
/// apart even where their positions coincide, as those of empty groups do.
#[derive(Clone, Debug)]
pub(crate) struct AlignmentEvent {
    /// What was found.
    pub kind: AlignmentKind,
    /// Where it is, from the left edge of the box that has the event.
    pub x: f64,
    /// Source order: a group's first mark is its point.
    pub order: usize,
    /// The index of the item it is in among the box's items, then that item's, and so on down.
    pub path: Vec<usize>,
    /// A token's `malignmark` that asks for the right edge of what comes before it.
    pub token_edge_right: bool,
    /// The same for every copy of a mark or number, so that rows built from parts of a formula
    /// can give it back its order. Zero for other events.
    pub identity: usize,
    /// The element beside a mark, whose edge the mark takes wherever line breaking puts it.
    pub target: Option<usize>,
    /// Whether the mark takes the right edge of that element; otherwise its left.
    pub target_edge_right: bool,
}

/// What an [`AlignmentEvent`] found.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum AlignmentKind {
    /// A `maligngroup`, with its own `groupalign`.
    Group(Option<String>),
    /// A `malignmark`.
    Mark,
    /// The decimal point of an `mn`, or its end.
    Number,
    /// An element this wide.
    Extent(f64),
    /// The room a row gives the group it is in, this wide: its elements with the space around them.
    Room(f64),
    /// Part of the element beside a mark, this wide.
    TargetExtent(usize, f64),
    /// The start of another line of a cell that is broken into several.
    Line,
}

impl AlignmentEvent {
    pub(crate) fn new(kind: AlignmentKind, x: f64) -> Self {
        AlignmentEvent { kind, x, order: 0, path: Vec::new(), token_edge_right: false, identity: 0, target: None, target_edge_right: false }
    }

    fn is_group(&self) -> bool {
        matches!(self.kind, AlignmentKind::Group(_))
    }

    pub(crate) fn is_extent(&self) -> bool {
        matches!(self.kind, AlignmentKind::Extent(_))
    }
}

/// One group of a cell, or the part of it on one line of the cell: the ends of its room, which has
/// its elements and the space around them, and its alignment point.
pub(crate) struct AlignmentGroup {
    /// Which of the cell's groups it is.
    pub index: usize,
    /// The path to where it starts.
    path: Vec<usize>,
    /// The path that leads through the boxes the whole group is in, those of its first line too.
    within: Vec<usize>,
    pub start: f64,
    pub end: f64,
    pub point: f64,
}

/// Tells, event by event, which part of a group each is in: a group has a part on every line that
/// something of it is on.
#[derive(Default)]
struct PartCursor {
    parts: usize,
    starts_line: bool,
}

impl PartCursor {
    /// The index of the part `event` is in; `None` before the first group.
    fn part(&mut self, event: &AlignmentEvent) -> Option<usize> {
        match event.kind {
            AlignmentKind::Line => self.starts_line = true,
            AlignmentKind::TargetExtent(..) => {}
            AlignmentKind::Group(_) => {
                self.starts_line = false;
                self.parts += 1;
            }
            _ => {
                if std::mem::take(&mut self.starts_line) && self.parts > 0 {
                    self.parts += 1;
                }
            }
        }
        self.parts.checked_sub(1)
    }
}

/// How a cell takes part in its column's alignment, by the `alignmentscope` of its columns.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Scope {
    /// Its groups align with those of its column.
    Local,
    /// Its column has `alignmentscope="false"`: its marks are for the table around this one.
    Inherited,
    /// It spans columns of both kinds, and takes no part in either.
    Mixed,
}

/// The scope of a cell that spans `span` columns from `column`.
pub(crate) fn scope(scopes: &[String], column: usize, span: usize) -> Scope {
    let unscoped = (column..column + span).filter(|&column| scopes.get(column.min(scopes.len().saturating_sub(1))).is_some_and(|value| value == "false")).count();
    match unscoped {
        0 => Scope::Local,
        count if count == span => Scope::Inherited,
        _ => Scope::Mixed,
    }
}

fn mode(value: &str) -> Option<String> {
    let value = value.trim().to_lowercase();
    ["left", "right", "center", "decimalpoint"].contains(&value.as_str()).then_some(value)
}

/// A cell's `groupalign`: a list of alignments, one for each group.
pub(crate) fn group_align(value: &str) -> Vec<String> {
    value.split(|c: char| c.is_whitespace() || c == '{' || c == '}').filter_map(mode).collect()
}

/// A table's or row's `groupalign`: a braced list for each column.
pub(crate) fn column_group_align(value: Option<&String>) -> Vec<Vec<String>> {
    value.map_or_else(Vec::new, |value| value.split('}').map(group_align).filter(|list| !list.is_empty()).collect())
}

/// Whether `node` has a `maligngroup` in it. Without one there is nothing to align.
pub(crate) fn has_groups(node: &Node) -> bool {
    let mut pending = vec![node];
    while let Some(node) = pending.pop() {
        if node.name == "maligngroup" {
            return true;
        }
        pending.extend(&node.children);
    }
    false
}

/// The `malignmark` that `node` is, itself or as the child a `semantics` or `maction` shows.
pub(crate) fn alignment_mark(node: &Node) -> Option<&Node> {
    let mut node = node;
    for _ in 0..limits::DEPTH {
        if node.name == "malignmark" {
            return Some(node);
        }
        node = &node.children[shown_index(node)?];
    }
    None
}

/// Whether a `malignmark` asks for the right edge of what comes before it, rather than the left
/// edge of what follows.
pub(crate) fn takes_right_edge(mark: &Node) -> bool {
    mark.attributes.get("edge").is_some_and(|edge| edge.to_lowercase() == "right")
}

/// The place in a row of the element whose edge a mark at `index` takes.
pub(crate) fn mark_neighbor(index: usize, right: bool, right_to_left: bool, count: usize) -> Option<usize> {
    if right != right_to_left { index.checked_sub(1) } else { Some(index + 1).filter(|&next| next < count) }
}

impl MathBox {
    /// Gives each mark the edge of the element beside it, now that line breaking has placed all the
    /// parts of both. An element broken across lines gives the edge of its part nearest to the mark,
    /// and a mark that a break took from its element goes to the element's line. In a cell without
    /// groups, whose marks are for the table around it, lines do not count.
    pub(crate) fn resolve_alignment_targets(&mut self) {
        let has_groups = self.alignment.iter().any(AlignmentEvent::is_group);
        // The lines each element is on, in order, with its edges there.
        let mut bounds: HashMap<usize, Vec<(usize, f64, f64)>> = HashMap::new();
        let mut line = 0;
        for event in &self.alignment {
            match event.kind {
                AlignmentKind::Line if has_groups => line += 1,
                AlignmentKind::TargetExtent(target, width) => {
                    let known = bounds.entry(target).or_default();
                    match known.last_mut().filter(|known| known.0 == line) {
                        Some(known) => *known = (line, known.1.min(event.x), known.2.max(event.x + width)),
                        None => known.push((line, event.x, event.x + width)),
                    }
                }
                _ => {}
            }
        }
        line = 0;
        // The marks that go to another line: their places, and to which.
        let mut moved: Vec<(usize, usize)> = Vec::new();
        for (index, event) in self.alignment.iter_mut().enumerate() {
            if has_groups && event.kind == AlignmentKind::Line {
                line += 1;
            }
            let Some(known) = event.target.take().and_then(|target| bounds.get(&target)) else { continue };
            let Some(&(nearest, left, right)) = known.iter().min_by_key(|known| known.0.abs_diff(line)) else { continue };
            event.x = if event.target_edge_right { right } else { left };
            if nearest != line {
                moved.push((index, nearest));
            }
        }
        if moved.is_empty() {
            return;
        }
        // At the end of a line above, or at the start of one below.
        let mut lines = vec![Vec::new()];
        let mut ahead: Vec<(usize, AlignmentEvent)> = Vec::new();
        let mut moved = moved.into_iter().peekable();
        for (index, event) in self.alignment.drain(..).enumerate() {
            match moved.next_if(|&(mark, _)| mark == index) {
                Some((_, to)) if to < lines.len() => lines[to].push(event),
                Some((_, to)) => ahead.push((to, event)),
                None if event.kind == AlignmentKind::Line => {
                    let line = lines.len();
                    lines.push(vec![event]);
                    lines[line].extend(ahead.extract_if(.., |(to, _)| *to == line).map(|(_, mark)| mark));
                }
                None => lines.last_mut().unwrap().push(event),
            }
        }
        self.alignment = lines.concat();
    }

    /// Marks the room each group has in this row or line of its cell: from the place of its
    /// `maligngroup` to that of the next, or to the end of the row. What comes before the first
    /// `maligngroup` belongs to the group of the line before, or, at the start of a cell, where it is
    /// only space, to the first.
    pub(crate) fn mark_rooms(&mut self, right_to_left: bool) {
        let (start, end) = if right_to_left { (self.width, 0.0) } else { (0.0, self.width) };
        let places: Vec<f64> = self.alignment.iter().filter(|event| event.is_group()).map(|event| event.x).collect();
        let room = |from: f64, to: f64| AlignmentEvent::new(AlignmentKind::Room((to - from).abs()), from.min(to));
        let mut marked = Vec::with_capacity(self.alignment.len() + places.len() + 1);
        // An empty room says nothing, and would stretch a group from another line to this place.
        let mark = |marked: &mut Vec<AlignmentEvent>, from: f64, to: f64| {
            if from != to {
                marked.push(room(from, to));
            }
        };
        mark(&mut marked, start, places.first().copied().unwrap_or(end));
        let mut next = places.iter().skip(1).copied().chain([end]);
        for event in self.alignment.drain(..) {
            let place = event.is_group().then_some(event.x);
            marked.push(event);
            if let Some(place) = place {
                mark(&mut marked, place, next.next().unwrap());
            }
        }
        self.alignment = marked;
    }

    /// The edges of what it holds: its elements' and its ink's.
    pub(crate) fn alignment_edges(&self) -> (f64, f64) {
        let mut edges: Option<(f64, f64)> = None;
        for event in &self.alignment {
            if let AlignmentKind::Extent(width) = event.kind {
                let known = edges.unwrap_or((f64::INFINITY, f64::NEG_INFINITY));
                edges = Some((known.0.min(event.x), known.1.max(event.x + width)));
            }
        }
        match (edges, self.spacing_ink()) {
            (Some((left, right)), Some(ink)) => (left.min(ink.x), right.max(ink.max_x())),
            (Some(edges), None) => edges,
            (None, Some(ink)) => (ink.x, ink.max_x()),
            (None, None) => (0.0, self.width),
        }
    }

    /// The groups of a cell whose `groupalign` is `inherited`, each with its edges and its point
    /// (MathML 3, 3.5.5.10): on every line of the cell that a group is on, the part of it there. A
    /// cell with content before its first group has none.
    ///
    /// Each part has a point of its own, so that a group's lines align with each other as they do
    /// with those of other cells. A `malignmark` is on one line only: what the group has before that
    /// line ends at the mark's place, and what it has after starts there.
    pub(crate) fn alignment_groups(&self, inherited: &[String], right_to_left: bool) -> Vec<AlignmentGroup> {
        if self.alignment.iter().find(|event| event.is_group() || event.is_extent()).is_none_or(|event| !event.is_group()) {
            return Vec::new();
        }
        #[derive(Default)]
        struct Found {
            mark: Option<(f64, usize)>,
            number: Option<(f64, usize)>,
            edges: Option<(f64, f64)>,
            room: Option<(f64, f64)>,
            continues: bool,
        }
        let first = |known: &mut Option<(f64, usize)>, event: &AlignmentEvent| {
            if known.is_none_or(|known| event.order < known.1) {
                *known = Some((event.x, event.order));
            }
        };
        let widen = |known: &mut Option<(f64, f64)>, event: &AlignmentEvent, width: f64| {
            let (left, right) = known.unwrap_or((f64::INFINITY, f64::NEG_INFINITY));
            *known = Some((left.min(event.x), right.max(event.x + width)));
        };
        let mut modes: Vec<String> = Vec::new();
        let mut parts: Vec<(AlignmentGroup, Found)> = Vec::new();
        // Space before the first group is part of its room.
        let mut before = Found::default();
        let mut cursor = PartCursor::default();
        for event in &self.alignment {
            let part = cursor.part(event);
            if let AlignmentKind::Group(own) = &event.kind {
                let fallback = inherited.get(modes.len().min(inherited.len().saturating_sub(1))).map_or("left", String::as_str);
                modes.push(own.as_deref().and_then(mode).unwrap_or_else(|| fallback.to_string()));
            }
            if part.is_some_and(|part| part == parts.len()) {
                let group = AlignmentGroup { index: modes.len() - 1, path: event.path.clone(), within: event.path.clone(), start: event.x, end: event.x, point: event.x };
                parts.push((group, Found { room: before.room.take(), continues: !event.is_group(), ..Found::default() }));
            }
            let found = match part {
                Some(part) => &mut parts[part].1,
                None => &mut before,
            };
            match &event.kind {
                AlignmentKind::Mark => first(&mut found.mark, event),
                AlignmentKind::Number => first(&mut found.number, event),
                AlignmentKind::Extent(width) => {
                    let leads = found.continues && found.edges.is_none();
                    widen(&mut found.edges, event, *width);
                    if let Some(part) = part.filter(|_| leads) {
                        // A box begun after the group did does not hold all of it.
                        let depth = parts[..part].iter().rev().find(|(_, found)| !found.continues).map_or(0, |(group, _)| group.path.len());
                        parts[part].0.within = event.path[..event.path.len().min(depth)].to_vec();
                    }
                }
                AlignmentKind::Room(width) => widen(&mut found.room, event, *width),
                AlignmentKind::Group(_) | AlignmentKind::Line | AlignmentKind::TargetExtent(..) => {}
            }
        }
        // The part each group's first mark is in.
        let mut marked: Vec<Option<(usize, usize)>> = vec![None; modes.len()];
        for (part, (group, found)) in parts.iter().enumerate() {
            let known = &mut marked[group.index];
            if let Some((_, order)) = found.mark.filter(|mark| known.is_none_or(|known| mark.1 < known.1)) {
                *known = Some((part, order));
            }
        }
        let close = |(part, (mut group, found)): (usize, (AlignmentGroup, Found))| {
            let (left, right) = found.edges.unwrap_or((group.start, group.start));
            let point = match (marked[group.index], modes[group.index].as_str()) {
                (Some((line, _)), _) if part == line => found.mark.map_or(left, |mark| mark.0),
                (Some((line, _)), _) => if (part < line) == right_to_left { left } else { right },
                (None, "right") => right,
                (None, "center") => (left + right) / 2.0,
                (None, "decimalpoint") => found.number.map_or(right, |number| number.0),
                _ => left,
            };
            // A mark with nothing beside it marks an empty element where it is.
            let (from, to) = found.room.unwrap_or((point, point));
            group.start = left.min(point).min(from);
            group.end = right.max(point).max(to);
            group.point = point;
            group
        };
        parts.into_iter().enumerate().map(close).collect()
    }

    /// Gives `result` what the phantoms within hide, each item moved with the group nearest to its middle.
    fn align_hidden(&self, groups: &[AlignmentGroup], shifts: &[f64], result: &mut MathBox) {
        let mut places: Vec<(f64, f64, f64)> = groups.iter().zip(shifts).map(|(group, &shift)| (group.start, group.end, shift)).collect();
        places.sort_by(|a, b| a.0.total_cmp(&b.0));
        let shift = |x: f64| {
            let after = places.partition_point(|place| place.0 <= x);
            let distance = |place: &&(f64, f64, f64)| (place.0 - x).max(x - place.1).max(0.0);
            places[after.saturating_sub(1)..places.len().min(after + 1)].iter().min_by(|a, b| distance(a).total_cmp(&distance(b))).map_or(0.0, |place| place.2)
        };
        let mut pending: Vec<(&[Item], Point)> = vec![(&self.hidden, Point::default())];
        if self.phantom {
            pending.push((&self.items, Point::default()));
        }
        while let Some((items, origin)) = pending.pop() {
            for item in foreground(items) {
                if let Item::Group { items, at, .. } = item {
                    pending.push((items, Point::new(origin.x + at.x, origin.y + at.y)));
                } else if let Some(ink) = items_ink(std::slice::from_ref(item)) {
                    let at = Point::new(origin.x + shift(origin.x + ink.x + ink.width / 2.0), origin.y);
                    result.hidden.push(Item::Group { items: std::sync::Arc::new(vec![item.clone()]), at, frames: Vec::new() });
                }
            }
        }
    }

    /// The box with what each group draws moved by its shift, in a box `width` wide. What belongs to
    /// a group is told by its place in the source rather than by where it is: fractions and scripts
    /// overhang, and groups on different lines of a cell share positions. `sections` are the room
    /// each group has in its column, which a background around whole groups covers. A marked element
    /// keeps its box around what it draws: each end moves with the group of what it draws there.
    pub(crate) fn aligning(&self, groups: &[AlignmentGroup], shifts: &[f64], width: f64, right_to_left: bool, sections: &[(f64, f64)]) -> MathBox {
        let mut result = MathBox::new(width, self.ascent, self.descent);
        // What a phantom hides has no items to tell its group by: its edges move with the groups
        // they are nearest to.
        let nearest = |x: f64| {
            let distance = |group: &AlignmentGroup| (group.start - x).max(x - group.end).max(0.0);
            (0..groups.len()).min_by(|&a, &b| distance(&groups[a]).total_cmp(&distance(&groups[b]))).map_or(0.0, |index| shifts[index])
        };
        let broken = self.alignment.iter().any(|event| event.kind == AlignmentKind::Line);
        result.hidden_ink = if self.phantom { self.spacing_ink() } else { self.hidden_ink }.map(|ink| {
            // The lines of a broken cell move apart: what is hidden may be on any that reach it.
            let reached = |(group, shift): (&AlignmentGroup, &f64)| {
                let (left, right) = (ink.x.max(group.start), ink.max_x().min(group.end));
                (left <= right).then_some((left + shift, right + shift))
            };
            let union = |a: (f64, f64), b: (f64, f64)| (a.0.min(b.0), a.1.max(b.1));
            if let Some((left, right)) = groups.iter().zip(shifts).filter_map(reached).reduce(union).filter(|_| broken) {
                return Rect::new(left, ink.y, right - left, ink.height);
            }
            let (left, right) = (ink.x + nearest(ink.x), ink.max_x() + nearest(ink.max_x()));
            Rect::new(left.min(right), ink.y, (right - left).abs(), ink.height)
        });
        self.align_hidden(groups, shifts, &mut result);
        if self.phantom {
            return result;
        }
        // The first and last group under each box, for backgrounds that hold several.
        let mut ranges: HashMap<&[usize], (usize, usize)> = HashMap::new();
        for (index, group) in groups.iter().enumerate() {
            for length in 0..group.within.len() {
                ranges.entry(&group.within[..length]).or_insert((index, index)).1 = index;
            }
        }
        // Groups on different lines of a cell may overlap, and moving a background's ends with its
        // first and last group would then count blank space twice. Measure what it holds instead.
        #[derive(Clone, Copy)]
        struct Bounds {
            old: (f64, f64),
            new: (f64, f64),
        }
        let mut bounds: HashMap<&[usize], Bounds> = HashMap::new();
        let overlaps = broken || groups.windows(2).any(|pair| if right_to_left { pair[0].start < pair[1].end } else { pair[0].end > pair[1].start });
        if overlaps {
            let mut cursor = PartCursor::default();
            for event in &self.alignment {
                let (Some(current), AlignmentKind::Extent(size)) = (cursor.part(event), &event.kind) else { continue };
                let (left, right) = (event.x, event.x + size);
                let shift = shifts[current];
                for length in 0..event.path.len() {
                    let prefix = &event.path[..length];
                    if !ranges.contains_key(prefix) {
                        continue;
                    }
                    let known = bounds.entry(prefix).or_insert(Bounds { old: (left, right), new: (left + shift, right + shift) });
                    known.old = (known.old.0.min(left), known.old.1.max(right));
                    known.new = (known.new.0.min(left + shift), known.new.1.max(right + shift));
                }
            }
        }
        let mut group = 0;
        // One cursor for each box around the one being read, which keeps source order without
        // recursion; `path` is the active one's.
        // Each has the element that draws what is in it, which goes with what is moved.
        let mut pending: Vec<(&[Item], Point, usize, Option<usize>)> = vec![(&self.items, Point::new(0.0, 0.0), 0, drawer(&self.frames))];
        let mut path: Vec<usize> = Vec::new();
        // The marked elements among the boxes being read: how deep each is, its frames and where they
        // are from, and the shifts of the first and the last thing it draws.
        let mut marked: Vec<(usize, &[Frame], Point, Option<(f64, f64)>)> = Vec::new();
        while let Some((items, origin, index, by)) = pending.last_mut() {
            let Some(item) = items.get(*index) else {
                if marked.last().is_some_and(|open| open.0 == pending.len()) {
                    let (_, frames, origin, found) = marked.pop().unwrap();
                    let (first, last) = found.unwrap_or((shifts[group], shifts[group]));
                    let (left, right) = if right_to_left { (last, first) } else { (first, last) };
                    for frame in frames {
                        let rect = frame.rect.offset(origin.x, origin.y);
                        let (from, to) = (rect.x + left, rect.max_x() + right);
                        let role = if frame.role == Role::Whole { Role::Part } else { frame.role };
                        if role != Role::Drawer {
                            result.frames.push(Frame::new(frame.element, Rect::new(from.min(to), rect.y, (to - from).abs(), rect.height), role));
                        }
                    }
                }
                pending.pop();
                path.pop();
                continue;
            };
            let (origin, here, by) = (*origin, *index, *by);
            *index += 1;
            path.push(here);
            while group + 1 < groups.len() && groups[group + 1].path <= path {
                group += 1;
            }
            if let Item::Group { items, at, frames } = item {
                let origin = Point::new(origin.x + at.x, origin.y + at.y);
                pending.push((items, origin, 0, drawer(frames).or(by)));
                if !frames.is_empty() {
                    marked.push((pending.len(), frames, origin, None));
                }
                continue;
            }
            path.pop();
            // Only rows hold groups, and the only rectangles of a row are its backgrounds.
            let (Item::Rect(rect, color), Some(&(first, last))) = (item, ranges.get(path.as_slice())) else {
                let shift = shifts[group];
                for open in &mut marked {
                    open.3 = Some((open.3.map_or(shift, |found| found.0), shift));
                }
                let moved = match item {
                    Item::Rect(rect, color) if is_background(items, here) => background_items(*rect, Fill { color: *color, drawer: background_drawer(items, here) }).to_vec(),
                    _ => vec![item.clone()],
                };
                result.items.push(Item::Group { items: std::sync::Arc::new(moved), at: Point::new(origin.x + shift, origin.y), frames: drawn_by(by) });
                continue;
            };
            // A background around several groups grows with them.
            let (mut left, mut right) = (0.0, width);
            let within = |index: usize| groups[index].start >= origin.x && groups[index].end <= origin.x + rect.width;
            if !path.is_empty() {
                let (from, to) = if right_to_left { (last, first) } else { (first, last) };
                left = origin.x + shifts[from];
                right = left + (rect.width + shifts[to] - shifts[from]).max(0.0);
                if let Some(bounds) = bounds.get(path.as_slice()) {
                    left = bounds.new.0 - (bounds.old.0 - origin.x).max(0.0);
                    right = bounds.new.1 + (origin.x + rect.width - bounds.old.1).max(0.0);
                    // A whole group also has the blank room of its section.
                    for index in first..=last {
                        if within(index) {
                            left = left.min(sections[index].0);
                            right = right.max(sections[index].1);
                        }
                    }
                }
            }
            // Right to left, aligning at the left can leave blank room at the right edge without
            // moving either end.
            if right_to_left {
                if within(first) {
                    right = right.max(sections[first].1);
                }
                if within(last) {
                    left = left.min(sections[last].0);
                }
            }
            let fill = Fill { color: *color, drawer: background_drawer(items, here) };
            let moved = Rect::new(0.0, rect.y, (right - left).max(0.0), rect.height);
            result.items.push(Item::Group { items: std::sync::Arc::new(background_items(moved, fill).to_vec()), at: Point::new(left, origin.y), frames: drawn_by(by) });
        }
        // The cell itself is the whole of the new box.
        result.mark(self.frames.iter().filter(|frame| frame.role != Role::Part).map(|frame| (frame.element, frame.role)));
        if let Some(unseen) = &self.unseen {
            let mut frames = unseen.frames();
            for frame in &mut frames {
                frame.rect.x += nearest(frame.rect.x);
            }
            result.unseen = Some(std::sync::Arc::new(frames.into()));
        }
        result
    }
}

/// Elements whose groups are their cell's.
const GROUP_CONTAINERS: [&str; 8] = ["math", "mrow", "mstyle", "mtd", "mphantom", "mfenced", "maction", "semantics"];

/// Elements whose numbers stand on their cell's baseline, so that `decimalpoint` finds them.
const NUMBER_CONTAINERS: [&str; 19] = [
    "math",
    "mrow",
    "mstyle",
    "mtd",
    "mpadded",
    "mphantom",
    "menclose",
    "mfenced",
    "msqrt",
    "msub",
    "msup",
    "msubsup",
    "munder",
    "mover",
    "munderover",
    "mmultiscripts",
    "mroot",
    "semantics",
    "maction",
];

impl Engine<'_> {
    pub(crate) fn next_alignment_order(&mut self) -> usize {
        self.alignment_sequence += 1;
        self.alignment_sequence
    }

    /// The place of a `maligngroup` or a `malignmark` in a row.
    pub(crate) fn alignment_element(&mut self, node: &Node, context: &Context) -> MathBox {
        let mut result = MathBox::default();
        if context.track_alignment {
            let group = node.name == "maligngroup";
            let order = self.next_alignment_order();
            let kind = if group { AlignmentKind::Group(node.attributes.get("groupalign").cloned()) } else { AlignmentKind::Mark };
            result.alignment.push(AlignmentEvent { order, identity: if group { 0 } else { order }, ..AlignmentEvent::new(kind, 0.0) });
        }
        result
    }

    /// Gives a cell's marks and numbers orders after every other's, in the order they had: a cell
    /// laid out again takes its place among the cells that were not.
    pub(crate) fn restamp_alignment(&mut self, content: &mut MathBox) {
        let mut marks: Vec<&mut AlignmentEvent> = content.alignment.iter_mut().filter(|event| event.identity != 0).collect();
        marks.sort_by_key(|event| event.order);
        for event in marks {
            event.order = self.next_alignment_order();
        }
    }

    /// Stretchy children are laid out after their siblings. Puts a row's marks back in the order of
    /// its children, each child's keeping their own: a base's come before its scripts'.
    pub(crate) fn order_alignment(&mut self, children: &[MathBox], result: &mut MathBox) {
        if result.alignment.is_empty() {
            return;
        }
        let mut orders = HashMap::new();
        for child in children {
            let mut marks: Vec<usize> = child.alignment.iter().filter(|event| event.identity != 0).map(|event| event.order).collect();
            marks.sort_unstable();
            for order in marks {
                orders.insert(order, self.next_alignment_order());
            }
        }
        for event in result.alignment.iter_mut().filter(|event| event.identity != 0) {
            if let Some(&order) = orders.get(&event.order) {
                event.order = order;
            }
        }
    }

    /// Leaves on a laid-out element what the elements around it need: the groups and numbers that
    /// are theirs too, its marks, and its edges in place of its children's.
    pub(crate) fn finish_alignment(&self, result: &mut MathBox, node: &Node, outer: &Context, context: &Context) {
        if !context.track_alignment {
            result.alignment.clear();
            return;
        }
        // The lines within an element are not those of its cell.
        result.alignment.retain(|event| event.kind != AlignmentKind::Line);
        let name = node.name.as_str();
        if matches!(name, "maligngroup" | "malignmark") {
            return;
        }
        // A row of the other direction is one element of the group around it.
        let changes_direction = matches!(name, "mrow" | "mstyle") && context.right_to_left != outer.right_to_left;
        if changes_direction {
            result.alignment.clear();
        }
        if !GROUP_CONTAINERS.contains(&name) {
            result.alignment.retain(|event| !event.is_group());
        }
        if name != "mn" && !NUMBER_CONTAINERS.contains(&name) {
            result.alignment.retain(|event| event.kind != AlignmentKind::Number);
        }
        if result.alignment.iter().any(AlignmentEvent::is_group) {
            return;
        }
        let mut edges = result.alignment_edges();
        if matches!(name, "mn" | "mspace" | "mtext") || changes_direction {
            edges = (edges.0.min(0.0), edges.1.max(result.width));
        }
        result.alignment.retain(|event| !matches!(event.kind, AlignmentKind::Extent(_) | AlignmentKind::Room(_)));
        result.alignment.push(AlignmentEvent::new(AlignmentKind::Extent(edges.1 - edges.0), edges.0));
    }

    /// Marks a token where its `malignmark` is, `mark` characters into `text`, and an `mn` at its
    /// decimal point. `text` is the token's as drawn. `caret` places its characters where it has
    /// attachments.
    pub(crate) fn token_alignment(&mut self, result: &mut MathBox, node: &Node, text: &str, mark: usize, caret: Option<&Caret>, context: &Context) {
        let marked = node.children.iter().find(|child| child.name == "malignmark");
        if !context.track_alignment || node.name != "mn" && marked.is_none() {
            return;
        }
        let line = if caret.is_none() { self.shaped(text, &[], context) } else { ShapedLine::default() };
        // A single-character operator may have been stretched since it was shaped.
        let single = node.name == "mo" && text.chars().count() == 1;
        let width = result.width;
        let edge = |index: usize| {
            if let Some(caret) = caret {
                return caret(index);
            }
            let place = line.caret(text.char_indices().nth(index).map_or(text.len(), |(offset, _)| offset), text.len());
            match single {
                false => place,
                true if line.width > 0.0 => place / line.width * width,
                true => 0.0,
            }
        };
        if let Some(marked) = marked {
            let order = self.next_alignment_order();
            let token_edge_right = takes_right_edge(marked);
            result.alignment.push(AlignmentEvent { order, identity: order, token_edge_right, ..AlignmentEvent::new(AlignmentKind::Mark, edge(mark)) });
        }
        if node.name == "mn" && context.alignment_baseline {
            let before = text.find(context.decimal_point.as_deref().unwrap_or(".")).map_or(text, |offset| &text[..offset]);
            let order = self.next_alignment_order();
            result.alignment.push(AlignmentEvent { order, identity: order, ..AlignmentEvent::new(AlignmentKind::Number, edge(before.chars().count())) });
        }
    }
}

/// The groups of one column of a table, by the column and the columns its cells span.
pub(crate) type Columns = BTreeMap<(usize, usize), Vec<(usize, usize, Vec<AlignmentGroup>)>>;
