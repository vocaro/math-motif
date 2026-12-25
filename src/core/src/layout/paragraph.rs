//! Breaking a formula into rows, ported from the Swift engine's `Paragraph`.
//!
//! The spine of a formula is its row and every row laid out directly as its child: an `mrow`,
//! `mstyle` or `mfenced`, through `semantics` and `maction`, the words of an `mtext`, and the
//! base of `msub`, `msup`, `msubsup` and `mmultiscripts` when it is a row, with its scripts held
//! to it. Everything else is one unit that never parts. A bracket pair split across rows keeps
//! one size; one that stays on a row shrinks to that row once the breaks are chosen. Operator
//! spacing and the chosen breaks stay fixed.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use super::align::AlignmentKind;
use super::lines::{BreakPoint, BreakableRow, RowFragment, IndentAlign, LineLength, LineStyle, Linebreak, LinebreakStyle};
use super::logical::{TextSlice, TextWork};
use super::{Embellishment, Engine, MathBox, Stretch};
use crate::display;
use crate::geometry::{Point, Rect};
use crate::limits;
use crate::operator::{BreakClass, Flags};

/// Floating-point slack when a width is compared with a limit: a formula fits the width it measured.
pub(crate) const SLOP: f64 = 0.001;
/// How many stops back from the farthest a row can reach are tried as its end. Fuller rows cost
/// less, so the best is among the nearest, and the search stays linear in the formula however
/// wide the line.
const WINDOW: usize = 48;
// Costs, in the units of a break's penalty. A row costs its break, how empty it is left (the
// square of the unused share of the line, as TeX's badness grows) and a little for being a row.
// So a relation is the place to break unless it leaves its row some 70% empty where a sum would
// fill it, and likewise a sum before a product, and an outer level before an inner.
const EMPTINESS: f64 = 60.0;
const ROW_COST: f64 = 10.0;
const NESTING: f64 = 25.0;
const OVERFLOW: f64 = 1_000_000.0;

/// A unit that never parts, where the unbroken row has it.
#[derive(Clone)]
struct Unit {
    content: MathBox,
    /// Progression coordinate in the unbroken row; ink uses the same coordinates.
    x: f64,
    ink: Option<Rect>,
    /// Held to the unit before it: no row starts here.
    attached: bool,
    /// The `mtext` it is a word of, as the first unit of its words.
    text: Option<usize>,
    /// What the space before it draws, as [`RowChild::space`](super::RowChild::space).
    space: Option<Arc<(MathBox, f64)>>,
    /// The text it is, as [`RowChild::slice`](super::RowChild::slice).
    slice: Option<TextSlice>,
}

/// A place a row may end. The row after it starts with unit `at`.
#[derive(Clone)]
struct Stop {
    at: usize,
    penalty: f64,
    forced: bool,
    /// The `mo`, `mspace` or space there: its attributes indent the row after it.
    point: Arc<BreakPoint>,
    /// What the stop adds to the rows it parts, as an index into `inserts`: at the start of the row
    /// after it a head, `head_advance` wide to the unit that follows and overhanging its left edge
    /// by `head_left`; at the end of the row before it a tail, `tail_offset` after the last unit,
    /// ending `tail_advance` after it and overhanging that by `tail_right`. The other edge of each
    /// one's ink, from its own origin, is `head_ink` and `tail_ink`.
    insert: Option<usize>,
    /// The unit a head repeats, or shows in another form.
    head_unit: Option<usize>,
    head_advance: f64,
    head_left: f64,
    head_ink: f64,
    tail_offset: f64,
    tail_advance: f64,
    tail_right: f64,
    tail_ink: f64,
}

impl Stop {
    fn new(at: usize, point: Arc<BreakPoint>) -> Self {
        Stop {
            at,
            penalty: 0.0,
            forced: false,
            point,
            insert: None,
            head_unit: None,
            head_advance: 0.0,
            head_left: 0.0,
            head_ink: f64::NEG_INFINITY,
            tail_offset: 0.0,
            tail_advance: 0.0,
            tail_right: 0.0,
            tail_ink: f64::INFINITY,
        }
    }
}

/// One row of a broken formula, covering its ink.
#[derive(Clone, Debug)]
pub(crate) struct Row {
    pub content: MathBox,
    pub x: f64,
    /// The `lineleading` under it.
    pub leading: LineLength,
}

/// A source element's left edge, kept apart from its first unit: a wrapper can start before that
/// unit, before an operator's leading space.
#[derive(Clone)]
struct Anchor {
    unit: usize,
    x: f64,
    /// Above the baseline, in a unit whose own lines or scripts place it.
    y: f64,
    trims_leading: bool,
    end_unit: Option<usize>,
}

/// A unit a line may break at, as `flatten` finds it.
struct Break {
    unit: usize,
    point: Arc<BreakPoint>,
    depth: usize,
    unary: bool,
    visible: Option<MathBox>,
}

/// The greatest of any stretch of a sequence, found in constant time: a table whose every level
/// holds the greatest of each stretch twice as long as those of the level before.
struct Maxima {
    levels: Vec<Vec<f64>>,
}

impl Maxima {
    fn new(values: Vec<f64>) -> Self {
        let count = values.len();
        let mut levels = vec![values];
        let mut span = 1;
        while span * 2 <= count {
            let below = &levels[levels.len() - 1];
            let next = (0..=count - span * 2).map(|index| below[index].max(below[index + span])).collect();
            levels.push(next);
            span *= 2;
        }
        Maxima { levels }
    }

    /// The greatest of the values in `range`; of none, minus infinity.
    fn max(&self, range: std::ops::Range<usize>) -> f64 {
        if range.is_empty() {
            return f64::NEG_INFINITY;
        }
        let level = (usize::BITS - 1 - range.len().leading_zeros()) as usize;
        self.levels[level][range.start].max(self.levels[level][range.end - (1 << level)])
    }
}

/// Whether no value is less than the one before it; a unit without ink has none.
fn rises(values: &[f64]) -> bool {
    let mut last = f64::NEG_INFINITY;
    for &value in values.iter().filter(|value| value.is_finite()) {
        if value < last {
            return false;
        }
        last = value;
    }
    true
}

/// The fence a child of a row is, when it is one.
fn fence(content: &MathBox) -> Option<&Arc<BreakPoint>> {
    let op = content.op.as_ref()?;
    if op.flags.contains(Flags::FENCE) { op.break_point.as_ref() } else { None }
}

/// Whether `row` is a bracket pair and what it holds, as the row of an `mfenced` is.
fn is_pair(row: &BreakableRow) -> bool {
    let children = &row.children;
    if children.len() < 2
        || !fence(&children[0].content).is_some_and(|point| point.opens)
        || !fence(&children[children.len() - 1].content).is_some_and(|point| point.closes)
    {
        return false;
    }
    let mut open = 1;
    for child in &children[1..children.len() - 1] {
        let Some(fence) = fence(&child.content) else { continue };
        if fence.closes {
            open -= 1;
        }
        // Closed before the end: two pairs side by side, or more.
        if open <= 0 {
            return false;
        }
        if fence.opens {
            open += 1;
        }
    }
    open == 1
}

/// What breaking at `point` costs: relations before sums before products, a visible operator
/// before an invisible one, and more for each level of nesting. Never negative, so that no break
/// pays for itself and a formula that fits stays whole.
fn penalty(point: &BreakPoint, depth: usize) -> f64 {
    let mut value = match point.kind {
        BreakClass::Relation => 0.0,
        BreakClass::Separator => 10.0,
        BreakClass::Space => 20.0,
        BreakClass::Additive => 30.0,
        BreakClass::Multiplicative if point.invisible_times => 70.0,
        BreakClass::Multiplicative | BreakClass::None | BreakClass::Glue => 60.0,
    };
    value += NESTING * depth.min(8) as f64;
    match point.linebreak {
        Linebreak::Goodbreak => value -= 40.0,
        Linebreak::Badbreak => value += 100.0,
        _ => {}
    }
    value.max(0.0)
}

/// `content` in a box that covers its ink, as every row does so that a host may clip to it, and
/// how far the ink overhung its left edge.
fn covering(content: &MathBox, ink: Option<Rect>) -> (MathBox, f64) {
    let ink = ink.unwrap_or_default();
    let left = (-ink.x).max(0.0);
    let mut result = MathBox::new(
        0f64.max(content.width + left).max(ink.max_x() + left),
        0f64.max(content.ascent).max(ink.max_y()),
        0f64.max(content.descent).max(-ink.y),
    );
    result.add(content, Point::new(left, 0.0));
    (result, left)
}

/// An active row while flattening.
struct Frame {
    row: Arc<BreakableRow>,
    x: f64,
    depth: usize,
    unary: bool,
    attached: bool,
    level: usize,
    phantom: bool,
    ids: Vec<String>,
    first_unit: usize,
    index: usize,
    fences: usize,
    /// The alignment marks that take an edge of it.
    targets: Vec<usize>,
    /// The marked elements its box is.
    marks: Vec<usize>,
}

/// The units a wrapper holds, which its recipe rebuilds around those on each row: collected
/// inner first, so that nested wrappers are rebuilt inside out.
struct FragmentRange {
    first: usize,
    end: usize,
    fragment: Arc<RowFragment>,
    phantom: bool,
    /// The wrapper's own `id`s.
    ids: Vec<String>,
    /// The marked elements the wrapper is, and how deep its row is in the rows around it.
    marks: Vec<usize>,
    level: usize,
}

/// The units of marked elements whose row breaks with the rows around it. Such an element has no
/// box of its own left: on each row, its box is around the units it has there, as its background
/// would be.
struct Span {
    first: usize,
    end: usize,
    /// How deep its row is in the rows around it.
    level: usize,
    elements: Vec<usize>,
}

/// What a row places, with where along the row and the units it stands for. A head stands for the
/// first unit of its row, and names the unit it repeats.
type Placement = (MathBox, f64, usize, usize, Option<usize>);

/// A row as built between two stops: its box, covering its ink, how far that ink overhangs its
/// left edge, the shift of each unit from where the unbroken row had it, and its advance.
struct Built {
    content: MathBox,
    left: f64,
    shifts: HashMap<usize, f64>,
    advance: f64,
}

/// A row flattened for breaking: the units that never part, in order, and the stops between them
/// where a row may end.
pub(crate) struct Paragraph {
    units: Vec<Unit>,
    fragments: Vec<FragmentRange>,
    spans: Vec<Span>,
    /// The start, every place a row may end, and the end.
    stops: Vec<Stop>,
    /// A duplicated operator, or an invisible times made visible, for the stops that have one.
    inserts: Vec<(Option<MathBox>, Option<MathBox>)>,
    ids: HashMap<String, Anchor>,
    /// Duplicate IDs are ambiguous: no target is chosen for them.
    duplicate_ids: HashSet<String>,
    /// Matching fence units, including pairs written flat among other children.
    pairs: Vec<(usize, usize)>,
    forced: bool,
    /// The attributes the formula starts with, those of the row its first unit is in.
    lead: Arc<BreakPoint>,
    /// By stop: where a row starting there begins and one ending there ends in the unbroken row.
    starts: Vec<f64>,
    ends: Vec<f64>,
    /// By unit boundary: the leftmost ink from there on and the rightmost before it.
    ink_from: Vec<f64>,
    ink_to: Vec<f64>,
    /// Where the ends of the stops, the right edges of the units' ink or its left edges (negated)
    /// do not rise from one to the next, as after a negative space, these find the greatest
    /// within a row instead.
    farthest: Option<Maxima>,
    rightmost: Option<Maxima>,
    leftmost: Option<Maxima>,
    /// The unbroken row, covering its ink: the one row when nothing breaks.
    unbroken: MathBox,
    right_to_left: bool,
    unbroken_advance: f64,
    /// By unit boundary, how many units before it are words whose lines are measured as they are
    /// drawn, and what that may still spend.
    texts: Vec<usize>,
    work: Option<Arc<TextWork>>,
    /// Its width, and how far its ink overhangs its left edge.
    entire: (f64, f64),
    /// The source order of each alignment mark, by its identity.
    alignment_orders: HashMap<usize, usize>,
    /// The font size and style of the row that breaks.
    pub em: f64,
    pub display: bool,
}

impl Paragraph {
    pub(crate) fn new(content: MathBox, font_size: f64) -> Self {
        let right_to_left = content.row.as_ref().is_some_and(|row| row.right_to_left);
        let (unbroken, left) = covering(&content, content.spacing_ink());
        let lead = Arc::new(BreakPoint::new(BreakClass::None, Linebreak::Auto, Arc::new(LineStyle::default())));
        let mut paragraph = Paragraph {
            units: Vec::new(),
            fragments: Vec::new(),
            spans: Vec::new(),
            stops: Vec::new(),
            inserts: Vec::new(),
            ids: HashMap::new(),
            duplicate_ids: HashSet::new(),
            pairs: Vec::new(),
            forced: false,
            lead,
            starts: Vec::new(),
            ends: Vec::new(),
            ink_from: Vec::new(),
            ink_to: Vec::new(),
            farthest: None,
            rightmost: None,
            leftmost: None,
            entire: (unbroken.width, left),
            alignment_orders: content.alignment.iter().filter(|event| event.identity != 0).map(|event| (event.identity, event.order)).collect(),
            unbroken,
            right_to_left,
            unbroken_advance: content.width,
            texts: vec![0],
            work: None,
            em: font_size,
            display: false,
        };
        match &content.row {
            Some(row) if row.item_count == content.items.len() => {
                paragraph.em = row.font_size;
                paragraph.display = row.display;
                // The marked elements the whole is break with it, as any row within it does.
                let marks = if content.phantom { Vec::new() } else { content.frames.iter().map(|frame| frame.element).collect() };
                let breaks = paragraph.flatten(row.clone(), content.phantom, content.alignment_targets.clone(), marks);
                if !paragraph.units.is_empty() {
                    paragraph.add_stops(breaks);
                }
            }
            _ => {}
        }
        if paragraph.units.is_empty() {
            let ink = paragraph.progression_ink(&content);
            paragraph.units.push(Unit { content: content.clone(), x: 0.0, ink, attached: false, text: None, space: None, slice: None });
        }
        for unit in &paragraph.units {
            let counts = unit.slice.is_some() || right_to_left && unit.text.is_some();
            paragraph.texts.push(paragraph.texts[paragraph.texts.len() - 1] + usize::from(counts));
        }
        let mut opened = Vec::new();
        for (index, unit) in paragraph.units.iter().enumerate() {
            let Some(point) = fence(&unit.content) else { continue };
            if point.closes {
                if let Some(start) = opened.pop() {
                    paragraph.pairs.push((start, index));
                }
            }
            if point.opens {
                opened.push(index);
            }
        }
        let count = paragraph.units.len();
        let mut stops = vec![Stop::new(0, paragraph.lead.clone())];
        stops.append(&mut paragraph.stops);
        stops.push(Stop::new(count, paragraph.lead.clone()));
        paragraph.stops = stops;
        let units = &paragraph.units;
        let lefts: Vec<f64> = units.iter().map(|unit| unit.ink.map_or(f64::INFINITY, |ink| unit.x + ink.x)).collect();
        let rights: Vec<f64> = units.iter().map(|unit| unit.ink.map_or(f64::NEG_INFINITY, |ink| unit.x + ink.max_x())).collect();
        let mut ink_from = vec![f64::INFINITY; count + 1];
        let mut ink_to = vec![f64::NEG_INFINITY; count + 1];
        for index in 0..count {
            ink_to[index + 1] = ink_to[index].max(rights[index]);
        }
        for index in (0..count).rev() {
            ink_from[index] = ink_from[index + 1].min(lefts[index]);
        }
        // The formula's own edges stay where the unbroken row has them. A row made by a break
        // starts at its first unit and ends with its last, without the space the operator there
        // had outside.
        let starts: Vec<f64> = paragraph.stops.iter().map(|stop| if stop.at == 0 { 0.0 } else { units[stop.at.min(count - 1)].x }).collect();
        let ends: Vec<f64> = paragraph
            .stops
            .iter()
            .map(|stop| {
                if stop.at == count {
                    content.width
                } else if stop.at == 0 {
                    0.0
                } else {
                    units[stop.at - 1].x + units[stop.at - 1].content.width
                }
            })
            .collect();
        if !rises(&ends) {
            paragraph.farthest = Some(Maxima::new(ends.clone()));
        }
        if !rises(&rights) {
            paragraph.rightmost = Some(Maxima::new(rights));
        }
        if !rises(&lefts) {
            paragraph.leftmost = Some(Maxima::new(lefts.iter().map(|value| -value).collect()));
        }
        paragraph.starts = starts;
        paragraph.ends = ends;
        paragraph.ink_from = ink_from;
        paragraph.ink_to = ink_to;
        paragraph
    }

    /// Ink in progression coordinates, whatever the direction of the glyphs.
    fn progression_ink(&self, content: &MathBox) -> Option<Rect> {
        content.spacing_ink().map(|ink| {
            if self.right_to_left { Rect::new(content.width - ink.max_x(), ink.y, ink.width, ink.height) } else { ink }
        })
    }

    fn anchor(&mut self, id: Option<&String>, unit: usize, at: Point, trims_leading: bool) {
        let Some(id) = id.filter(|id| !id.is_empty()) else { return };
        if self.duplicate_ids.contains(id) {
            return;
        }
        if self.ids.remove(id).is_some() {
            self.duplicate_ids.insert(id.clone());
        } else {
            self.ids.insert(id.clone(), Anchor { unit, x: at.x, y: at.y, trims_leading, end_unit: None });
        }
    }

    /// The `id`s a unit has placed, its lines broken and its scripts raised; false when it has none.
    fn placed_anchors(&mut self, content: &MathBox, unit: usize, x: f64) -> bool {
        let Some(anchors) = &content.anchors else { return false };
        let right_to_left = self.right_to_left;
        anchors.each(&mut |id, at| {
            let along = if right_to_left { content.width - at.x } else { at.x };
            self.anchor(Some(id), unit, Point::new(x + along, at.y), false);
        });
        true
    }

    /// An opaque row (a background or a phantom's) still has placed children: their anchors are
    /// kept without breaks inside it.
    fn anchors(&mut self, row: &Arc<BreakableRow>, unit: usize, x: f64, level: usize) {
        let mut pending = vec![(row.clone(), x, level)];
        while let Some((row, x, level)) = pending.pop() {
            if level >= limits::DEPTH {
                continue;
            }
            for child in &row.children {
                let physical = if row.right_to_left { row.width - child.x - child.content.width } else { child.x };
                let child_x = x + if self.right_to_left { row.width - physical - child.content.width } else { physical };
                let edge = child_x + if self.right_to_left { child.content.width } else { 0.0 };
                self.anchor(child.id.as_ref(), unit, Point::new(edge, 0.0), false);
                if let Some(inner) = &child.content.row {
                    pending.push((inner.clone(), child_x, level + 1));
                }
            }
        }
    }

    /// Rows nested in `row` become its units in turn. `depth` counts what a break there is nested
    /// in: rows, and bracket pairs. A pair is one level however it is written: its fences flat in
    /// a row among other things or in a row of their own, and what they hold in a row or not.
    fn flatten(&mut self, row: Arc<BreakableRow>, phantom: bool, targets: Vec<usize>, marks: Vec<usize>) -> Vec<Break> {
        let mut breaks = Vec::new();
        let mut pending = vec![Frame { row, x: 0.0, depth: 0, unary: false, attached: false, level: 0, phantom, ids: Vec::new(), first_unit: 0, index: 0, fences: 0, targets, marks }];
        while let Some(last) = pending.len().checked_sub(1) {
            if pending[last].index >= pending[last].row.children.len() {
                let frame = pending.pop().unwrap();
                if self.units.len() > frame.first_unit {
                    if let Some(fragment) = &frame.row.fragment {
                        self.fragments.push(FragmentRange {
                            first: frame.first_unit,
                            end: self.units.len(),
                            fragment: fragment.clone(),
                            phantom: frame.phantom,
                            ids: frame.ids.clone(),
                            marks: frame.marks.clone(),
                            level: frame.level,
                        });
                    } else if !frame.marks.is_empty() {
                        self.spans.push(Span { first: frame.first_unit, end: self.units.len(), level: frame.level, elements: frame.marks.clone() });
                    }
                }
                for id in &frame.ids {
                    let end = self.units.len().checked_sub(1);
                    if let Some(found) = self.ids.get_mut(id) {
                        found.end_unit = end;
                    }
                }
                continue;
            }
            let row = pending[last].row.clone();
            let index = pending[last].index;
            let (frame_x, frame_depth, frame_unary, frame_attached, level, frame_phantom) = {
                let frame = &pending[last];
                (frame.x, frame.depth, frame.unary, frame.attached, frame.level, frame.phantom)
            };
            pending[last].index += 1;
            let child = &row.children[index];
            // What holds a row to its neighbor holds the row's first unit.
            let attached = child.attached || index == 0 && frame_attached;
            let child_fence = fence(&child.content).cloned();
            if child_fence.as_ref().is_some_and(|point| point.closes) {
                pending[last].fences = pending[last].fences.saturating_sub(1);
            }
            let fences = pending[last].fences;
            // This opening affects the caller's next child, not this one.
            if child_fence.as_ref().is_some_and(|point| point.opens) {
                pending[last].fences += 1;
            }
            let first_unit = self.units.len();
            let child_x = frame_x + child.x;
            let inner = child.content.row.as_ref().filter(|inner| {
                inner.right_to_left == row.right_to_left && inner.item_count == child.content.items.len() && !inner.children.is_empty() && level < limits::DEPTH
            });
            let edge = child_x + if self.right_to_left { child.content.width } else { 0.0 };
            if let Some(inner) = inner {
                let ids = if child.content.local_ids.is_empty() { child.id.iter().cloned().collect() } else { child.content.local_ids.clone() };
                for id in &ids {
                    self.anchor(Some(id), first_unit, Point::new(edge, 0.0), true);
                }
                let held = index > 0
                    && index + 1 < row.children.len()
                    && fence(&row.children[index - 1].content).is_some_and(|point| point.opens)
                    && fence(&row.children[index + 1].content).is_some_and(|point| point.closes);
                let deeper = if inner.operator || row.children.len() == 1 || held || is_pair(inner) { 0 } else { 1 };
                pending.push(Frame {
                    row: inner.clone(),
                    x: child_x,
                    depth: frame_depth + fences + deeper,
                    unary: frame_unary || child.unary,
                    attached,
                    level: level + 1,
                    phantom: frame_phantom || child.content.phantom,
                    ids,
                    first_unit,
                    index: 0,
                    fences: 0,
                    targets: pending[last].targets.iter().chain(&child.content.alignment_targets).copied().collect(),
                    // What a phantom holds is not drawn.
                    marks: if frame_phantom || child.content.phantom { Vec::new() } else { child.content.frames.iter().map(|frame| frame.element).collect() },
                });
            } else {
                let mut content = child.content.clone();
                content.phantom = content.phantom || frame_phantom;
                // A space that is only a place to break has no edge in the element it is in.
                if child.point.is_none() || content.width != 0.0 || content.height() != 0.0 || !content.alignment.is_empty() {
                    content.alignment_targets.extend(&pending[last].targets);
                }
                let mut visible = row.visible.get(&index).cloned();
                if let Some(visible) = visible.as_mut() {
                    visible.alignment_targets = content.alignment_targets.clone();
                }
                if content.phantom {
                    if let Some(visible) = visible.as_mut() {
                        visible.phantom = true;
                    }
                }
                if !self.placed_anchors(&child.content, first_unit, child_x) {
                    self.anchor(child.id.as_ref(), first_unit, Point::new(edge, 0.0), false);
                    if let Some(inner) = &child.content.row {
                        self.anchors(inner, first_unit, child_x, level + 1);
                    }
                }
                if let Some(point) = &child.point {
                    breaks.push(Break { unit: self.units.len(), point: point.clone(), depth: frame_depth + fences, unary: frame_unary || child.unary, visible });
                }
                if self.units.is_empty() {
                    self.lead = Arc::new(BreakPoint::new(BreakClass::None, Linebreak::Auto, row.style.clone()));
                }
                let ink = self.progression_ink(&content);
                let text = row.text.then_some(pending[last].first_unit);
                self.units.push(Unit { content, x: child_x, ink, attached, text, space: child.space.clone(), slice: child.slice.clone() });
                if self.work.is_none() && (child.slice.is_some() || self.right_to_left) {
                    self.work = row.work.clone();
                }
            }
        }
        breaks
    }

    /// The stops, from the units a line may break at. A forced break (`linebreak="newline"`) is
    /// always one. Any other must be allowed where it falls: at an operator the dictionary ranks
    /// (so not a prefix or postfix one) that is not a sign, not just after an opening fence or
    /// another prefix operator, not just before a closing fence or a postfix operator, and never
    /// beside a function application.
    fn add_stops(&mut self, breaks: Vec<Break>) {
        let unary: HashSet<usize> = breaks.iter().filter(|item| item.unary).map(|item| item.unit).collect();
        let point_of = |unit: &Unit| unit.content.op.as_ref().and_then(|op| op.break_point.clone());
        for item in breaks {
            let Break { unit: index, point, depth, unary: is_unary, visible } = item;
            if point.linebreak == Linebreak::Nobreak {
                continue;
            }
            let forced = point.linebreak == Linebreak::Newline;
            let at = if point.position == LinebreakStyle::Before { index } else { index + 1 };
            // A break that would leave an empty row, before the first unit or after the last, is
            // none, and nor is one between a base and its script.
            if at == 0 || at >= self.units.len() || self.units[at].attached {
                continue;
            }
            if !forced {
                if !(point.linebreak == Linebreak::Goodbreak || (point.kind != BreakClass::None && point.kind != BreakClass::Glue && !is_unary)) {
                    continue;
                }
                if at - 1 != index {
                    if let Some(before) = point_of(&self.units[at - 1]) {
                        if before.opens || unary.contains(&(at - 1)) || before.kind == BreakClass::Glue {
                            continue;
                        }
                    }
                }
                if at != index {
                    if let Some(after) = point_of(&self.units[at]) {
                        if after.closes || after.kind == BreakClass::Glue {
                            continue;
                        }
                    }
                }
            }
            let mut stop = Stop { penalty: if forced { 0.0 } else { penalty(&point, depth) }, forced, ..Stop::new(at, point.clone()) };
            // `linebreakstyle="duplicate"` repeats the operator at the start of the new row, and
            // `linebreakmultchar` shows an invisible times wherever the style puts the operator.
            let mut head = if point.position == LinebreakStyle::After {
                None
            } else {
                visible.clone().or_else(|| (point.position == LinebreakStyle::Duplicate).then(|| self.units[index].content.clone()))
            };
            let tail = if point.position == LinebreakStyle::Before { None } else { visible.clone() };
            if let Some(head) = &head {
                stop.head_unit = Some(index);
                stop.head_advance = match &visible {
                    Some(shown) => shown.width + shown.op.as_ref().map_or(0.0, |op| op.rspace),
                    None => self.units[at].x - self.units[index].x,
                };
                let ink = self.progression_ink(head);
                stop.head_left = (-ink.map_or(0.0, |ink| ink.x)).max(0.0);
                stop.head_ink = ink.map_or(f64::NEG_INFINITY, |ink| ink.max_x());
            }
            if let Some(tail) = &tail {
                let ink = self.progression_ink(tail);
                stop.tail_offset = tail.op.as_ref().map_or(0.0, |op| op.lspace);
                stop.tail_advance = stop.tail_offset + tail.width;
                stop.tail_right = (ink.map_or(0.0, |ink| ink.max_x()) - tail.width).max(0.0);
                stop.tail_ink = ink.map_or(f64::INFINITY, |ink| ink.x);
            }
            self.forced = self.forced || forced;
            let last = match self.stops.last() {
                Some(last) if last.at == at => last.clone(),
                _ => {
                    if head.is_some() || tail.is_some() {
                        stop.insert = Some(self.inserts.len());
                        self.inserts.push((head, tail));
                    }
                    self.stops.push(stop);
                    continue;
                }
            };
            // An operator that breaks after it and the next that breaks before it share a stop: a
            // line that breaks there breaks at both. The better of the two says what the break
            // costs and how the row after it is placed, and each still adds to the rows what it
            // adds wherever a line breaks at it.
            let mut shared = if !last.forced && (forced || stop.penalty < last.penalty) { stop.clone() } else { last.clone() };
            let first = last.insert.map(|insert| self.inserts[insert].clone());
            shared.tail_offset = last.tail_offset;
            shared.tail_advance = last.tail_advance;
            shared.tail_right = last.tail_right;
            shared.tail_ink = last.tail_ink;
            shared.head_advance = last.head_advance + stop.head_advance;
            shared.head_unit = last.head_unit.or(stop.head_unit);
            let repeated = first.as_ref().and_then(|first| first.0.clone());
            if let (Some(repeated), Some(shown)) = (&repeated, &head) {
                let mut both = MathBox::new(last.head_advance + shown.width, repeated.ascent.max(shown.ascent), repeated.descent.max(shown.descent));
                both.add(repeated, Point::new(if self.right_to_left { shown.width } else { 0.0 }, 0.0));
                both.add(shown, Point::new(if self.right_to_left { 0.0 } else { last.head_advance }, 0.0));
                head = Some(both);
            } else {
                head = repeated.or(head);
            }
            let ink = head.as_ref().and_then(|head| self.progression_ink(head));
            shared.head_left = (-ink.map_or(0.0, |ink| ink.x)).max(0.0);
            shared.head_ink = ink.map_or(f64::NEG_INFINITY, |ink| ink.max_x());
            shared.insert = last.insert;
            if let Some(insert) = last.insert {
                self.inserts[insert] = (head, first.and_then(|first| first.1));
            } else if head.is_some() {
                shared.insert = Some(self.inserts.len());
                self.inserts.push((head, None));
            }
            let end = self.stops.len() - 1;
            self.stops[end] = shared;
        }
    }

    /// Whether the row between two stops has words whose width is known only once it is built.
    fn contains_text(&self, i: usize, j: usize) -> bool {
        self.texts[self.stops[i].at] != self.texts[self.stops[j].at]
    }

    /// Whether building rows took more than it may.
    fn is_exhausted(&self) -> bool {
        self.work.as_ref().is_some_and(|work| work.is_exhausted())
    }

    /// What a row is when building it would take more than it may: too wide for any line.
    fn overspent() -> Built {
        let width = limits::EXTENT + 1.0;
        Built { content: MathBox::new(width, 0.0, 0.0), left: 0.0, shifts: HashMap::new(), advance: width }
    }

    fn last(&self) -> usize {
        self.stops.len() - 1
    }

    /// The width of the row between two stops, its box covering its ink, and how far that ink
    /// overhangs its left edge.
    fn extent(&self, i: usize, j: usize, engine: &mut Engine) -> (f64, f64) {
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
        let (first, last) = (start.at, end.at);
        let from = match &self.leftmost {
            Some(leftmost) => (-leftmost.max(first..last)).min(self.ends[j] + end.tail_offset + end.tail_ink),
            None => self.ink_from[first],
        };
        let to = match &self.rightmost {
            Some(rightmost) => rightmost.max(first..last).max(self.starts[i] - start.head_advance + start.head_ink),
            None => self.ink_to[last],
        };
        let left = 0f64.max(self.starts[i] - from - start.head_advance).max(start.head_left);
        let right = 0f64.max(to - self.ends[j] - end.tail_advance).max(end.tail_right);
        ((left + content + right).max(0.0), if self.right_to_left { right } else { left })
    }

    /// The widest stretch between two stops: the narrowest line on which no row overflows.
    pub(crate) fn widest(&self, engine: &mut Engine) -> f64 {
        (0..self.last()).fold(0.0, |widest, index| widest.max(self.extent(index, index + 1, engine).0))
    }

    /// Whether the formula may break anywhere: it has a stop other than its start and end.
    pub(crate) fn breaks(&self) -> bool {
        self.stops.len() > 2
    }

    /// The row between two stops: its units where the unbroken row had them, less what came
    /// before, with the fences of pairs it holds whole sized to it and the wrappers it holds part
    /// of rebuilt around that part. `marking` gives the marked elements that break with the row their
    /// boxes on it, which a row that is only measured does without.
    fn row(&self, i: usize, j: usize, fences: &HashSet<usize>, marking: bool, engine: &mut Engine) -> Built {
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
    /// nothing there.
    fn span_extent(span: &Span, placements: &[Placement], extents: &[(Rect, bool)]) -> Option<Rect> {
        let mut found: Option<Rect> = None;
        let mut draws = false;
        for ((_, _, first, end, repeats), (rect, drawn)) in placements.iter().zip(extents) {
            // A repeated operator is in what the operator is in.
            let within = match repeats {
                Some(unit) => span.first <= *unit && *unit < span.end,
                None => span.first <= *first && *end <= span.end,
            };
            if within {
                found = Some(found.map_or(*rect, |found| found.union(rect)));
                draws |= drawn;
            }
        }
        found.filter(|_| draws)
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
        if self.work.as_ref().is_some_and(|work| !work.consume(last - first)) {
            return Self::overspent();
        }
        let head = start.insert.and_then(|insert| self.inserts[insert].0.clone());
        let tail = end.insert.and_then(|insert| self.inserts[insert].1.clone());
        // Like the row's original stretch pass, fences do not set the size they stretch to.
        let mut ascent = f64::NEG_INFINITY;
        let mut descent = f64::NEG_INFINITY;
        for unit in &self.units[first..last] {
            if unit.content.fence_layout.is_none() {
                ascent = ascent.max(unit.content.ascent);
                descent = descent.max(unit.content.descent);
            }
        }
        for insert in [&head, &tail].into_iter().flatten() {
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
        if let Some(head) = head {
            placements.push((head, 0.0, first, first + 1, start.head_unit));
        }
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
            gap.alignment_targets = unit.content.alignment_targets.clone();
            Some((gap, x))
        };
        let mut next = first;
        while next < last {
            let index = next;
            let unit = &self.units[index];
            next += 1;
            if let Some(slice) = &unit.slice {
                // The words of one text on this row, shaped together.
                while next < last && self.units[next].slice.as_ref().is_some_and(|other| Arc::ptr_eq(&other.source, &slice.source)) {
                    next += 1;
                }
                let end = &self.units[next - 1];
                let range = slice.range.start..end.slice.as_ref().map_or(slice.range.end, |slice| slice.range.end);
                let mut text = engine.slice_box(&slice.source, range);
                text.phantom = unit.content.phantom;
                text.alignment_targets = unit.content.alignment_targets.clone();
                let after = delta + text.width - (end.x + end.content.width - unit.x);
                for index in index..next {
                    shifts.insert(index, if rtl { after } else { delta });
                }
                placements.push((text, unit.x + shift + delta, index, next, None));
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
                placements.push((text, unit.x + shift + delta, index, next, None));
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
                placements.push((gap, x + offset, index, index + 1, None));
            }
            delta += child.width - unit.content.width;
            placements.push((child, x, index, index + 1, None));
            if rtl {
                shifts.insert(index, delta);
            }
        }
        if let Some(tail) = tail {
            placements.push((tail, self.ends[j] + shift + delta + end.tail_offset, last - 1, last, None));
        }
        width += delta;
        let marking = marking && !metric_only && (!self.spans.is_empty() || self.fragments.iter().any(|range| !range.marks.is_empty()));
        // The spans whose boxes are in a wrapper already.
        let mut wrapped = vec![false; if marking { self.spans.len() } else { 0 }];
        for range in self.fragments.iter().filter(|range| range.first < last && range.end > first) {
            if self.work.as_ref().is_some_and(|work| !work.consume(placements.len())) {
                return Self::overspent();
            }
            let inside: Vec<usize> = (0..placements.len()).filter(|&k| placements[k].2 >= range.first && placements[k].3 <= range.end).collect();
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
                    let Some(rect) = Self::span_extent(span, held, &extents) else { continue };
                    let left = if rtl { content.width - (rect.max_x() - from) } else { rect.x - from };
                    let rect = Rect::new(left, rect.y, rect.width, rect.height);
                    content.frames.extend(span.elements.iter().map(|&element| display::Frame { element, rect }));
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
            let mut rebuilt = engine.rebuild_fragment(fragment, content.clone());
            for id in &range.ids {
                rebuilt.retain_anchor(id, Point::new(0.0, 0.0));
            }
            rebuilt.phantom = rebuilt.phantom || range.phantom;
            if marking {
                rebuilt.mark(range.marks.iter().copied());
            }
            let adjustment = rebuilt.width - (content.width + leading + trailing);
            let offset = engine.fragment_offset(fragment, &content, &rebuilt);
            placements.splice(initial..=last_inside, [(rebuilt, from - leading, first.max(range.first), last.min(range.end), None)]);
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
                let Some(rect) = Self::span_extent(span, &placements, &extents) else { continue };
                let rect = Rect::new(if rtl { width - rect.max_x() } else { rect.x }, rect.y, rect.width, rect.height);
                result.frames.extend(span.elements.iter().map(|&element| display::Frame { element, rect }));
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

    /// Breaks the row into rows no wider than `limit`, the first no wider than `first`, and places
    /// each by the indentation attributes of the stop before it.
    ///
    /// The breaks are those of least total cost: every forced break, and between them the cheapest
    /// stops that leave no row too wide. A row is too wide only when it is a single stretch between
    /// two stops that is wider than the line; it then gives up its indentation and overflows.
    /// `auto` is what `indentalign="auto"` means here: the alignment, and the indentation of rows
    /// after the first. `stack` has the font's ascent, descent and leading, with which an
    /// `indenttarget` is found only on a row above.
    pub(crate) fn rows(&self, limit: f64, first: f64, auto: (IndentAlign, f64), stack: Option<(f64, f64, f64)>, engine: &mut Engine) -> Vec<Row> {
        let mut search = Search::new(self, limit, first, auto, false);
        search.choose(engine);
        search.build(stack, engine)
    }

    /// As `rows`, but centered and right-aligned rows align within the widest row rather than the
    /// line, as a part that wraps inside a fraction or an enclosure does.
    pub(crate) fn rows_tight(&self, limit: f64, first: f64, auto: (IndentAlign, f64), stack: Option<(f64, f64, f64)>, engine: &mut Engine) -> Vec<Row> {
        let mut search = Search::new(self, limit, first, auto, true);
        search.choose(engine);
        search.build(stack, engine)
    }

    /// Whether a table is one of its units.
    pub(crate) fn has_table(&self) -> bool {
        self.units.iter().any(|unit| unit.content.table_minimum_width.is_some())
    }

    /// The paragraph of `content` with the tables among its units as narrow as they can be, to
    /// measure a cell's least width. Only rows are rebuilt, keeping operator spacing, attachments
    /// and break points; other wrappers keep their width, as in ordinary breaking.
    pub(crate) fn minimum_tables(content: &MathBox) -> Paragraph {
        struct Frame {
            result: MathBox,
            row: Arc<BreakableRow>,
            children: Vec<super::lines::RowChild>,
            index: usize,
            lost: f64,
        }
        let mut pending: Vec<Frame> = Vec::new();
        let mut current = content.clone();
        loop {
            if let Some(minimum) = current.table_minimum_width {
                current = MathBox::new(minimum, 0.0, 0.0);
            } else if let Some(row) = current.row.clone().filter(|row| row.item_count == current.items.len()) {
                let mut result = current.clone();
                result.items.clear();
                result.hidden_ink = None;
                result.alignment.clear();
                result.anchors = None;
                if let Some(first) = row.children.first() {
                    let next = first.content.clone();
                    pending.push(Frame { result, children: row.children.clone(), row, index: 0, lost: 0.0 });
                    current = next;
                    continue;
                }
                let mut replaced = (*row).clone();
                replaced.item_count = 0;
                replaced.width = result.width;
                result.row = Some(Arc::new(replaced));
                current = result;
            }
            while let Some(mut frame) = pending.pop() {
                let index = frame.index;
                let original = frame.children[index].content.width;
                frame.children[index].x -= frame.lost;
                frame.lost += original - current.width;
                if !frame.row.right_to_left {
                    frame.result.add(&current, Point::new(frame.children[index].x, 0.0));
                }
                frame.children[index].content = current;
                frame.index += 1;
                if frame.index < frame.children.len() {
                    current = frame.children[frame.index].content.clone();
                    pending.push(frame);
                    break;
                }
                frame.result.width -= frame.lost;
                if frame.row.right_to_left {
                    frame.result.items.clear();
                    frame.result.hidden_ink = None;
                    frame.result.alignment.clear();
                    let width = frame.result.width;
                    for child in &frame.children {
                        frame.result.add(&child.content, Point::new(width - child.x - child.content.width, 0.0));
                    }
                }
                let mut replaced = (*frame.row).clone();
                replaced.children = frame.children;
                replaced.item_count = frame.result.items.len();
                replaced.width = frame.result.width;
                frame.result.row = Some(Arc::new(replaced));
                current = frame.result;
            }
            if pending.is_empty() {
                return Paragraph::new(current, 0.0);
            }
        }
    }

    /// Its width, covering its ink, and how far that ink overhangs its left edge.
    pub(crate) fn entire(&self) -> (f64, f64) {
        self.entire
    }
}

/// The search for the best breaks, and the placement of the rows they make.
struct Search<'p> {
    p: &'p Paragraph,
    limit: f64,
    first: f64,
    auto: (IndentAlign, f64),
    /// Centered and right-aligned rows align within the widest row, not the line.
    tight: bool,
    best: Vec<f64>,
    previous: Vec<usize>,
    /// Of the row that ends at each stop on the best way there: its left edge and ink overhang.
    origins: Vec<f64>,
    lefts: Vec<f64>,
    advances: Vec<f64>,
    targets: Vec<Option<f64>>,
    output_baselines: Option<(Vec<f64>, Vec<f64>)>,
    unit_shifts: HashMap<usize, f64>,
    /// By the stop a row ends at, where it drew each `id`.
    placed: HashMap<usize, HashMap<String, Point>>,
    /// Binary lifting over the settled predecessor path: at most log2 of the stops' count probes
    /// to find the row an `indenttarget` is on.
    ancestors: Vec<Vec<usize>>,
}

impl<'p> Search<'p> {
    fn new(p: &'p Paragraph, limit: f64, first: f64, auto: (IndentAlign, f64), tight: bool) -> Self {
        let count = p.stops.len();
        let levels = if p.ids.is_empty() { 0 } else { ((usize::BITS - count.leading_zeros()) as usize).max(1) };
        Search {
            p,
            limit,
            first,
            auto,
            tight,
            best: vec![f64::INFINITY; count],
            previous: vec![0; count],
            origins: vec![0.0; count],
            lefts: vec![0.0; count],
            advances: vec![0.0; count],
            targets: vec![None; count],
            output_baselines: None,
            unit_shifts: HashMap::new(),
            placed: HashMap::new(),
            ancestors: vec![vec![0; count]; levels],
        }
    }

    fn room(&self, i: usize) -> f64 {
        if i == 0 { self.first } else { self.limit }
    }

    fn index_ancestors(&mut self, end: usize) {
        if self.ancestors.is_empty() {
            return;
        }
        self.ancestors[0][end] = self.previous[end];
        for level in 1..self.ancestors.len() {
            let above = self.ancestors[level - 1][end];
            self.ancestors[level][end] = self.ancestors[level - 1][above];
        }
    }

    /// Where the element an `indenttarget` names has its left edge, when it is on a row above the
    /// one that starts at stop `i`. The rows above are those of the best way to `i`, which is
    /// settled by the time rows from `i` are tried.
    fn target(&mut self, i: usize, id: Option<&String>) -> Option<f64> {
        let p = self.p;
        let id = id?;
        let anchor = p.ids.get(id)?;
        if anchor.unit >= p.stops[i].at {
            return None;
        }
        if let Some(known) = self.targets[i] {
            return Some(known);
        }
        let mut end = i;
        for level in (0..self.ancestors.len()).rev() {
            let above = self.ancestors[level][end];
            if p.stops[above].at > anchor.unit {
                end = above;
            }
        }
        let start = self.previous[end];
        let placed = self.placed.get(&end).and_then(|placed| placed.get(id)).copied();
        // Source order alone never makes a target eligible on a lower or equal output baseline.
        if let Some((earlier, receiving)) = &self.output_baselines {
            if earlier[end] + placed.map_or(anchor.y, |at| at.y) <= receiving[i] + SLOP {
                return None;
            }
        }
        let edge = self.origins[end] + placed.map_or_else(|| self.anchor_edge(anchor, start, end), |at| at.x);
        self.targets[i] = Some(edge);
        Some(edge)
    }

    /// An anchor's left edge in the row from stop `start` to `end`, from the row's left edge.
    fn anchor_edge(&self, anchor: &Anchor, start: usize, end: usize) -> f64 {
        let p = self.p;
        let rtl = p.right_to_left;
        // A wrapper beginning at a broken line loses its first operator's leading space with that
        // line. Its first fragment starts at the placed unit, not in spent space.
        let x = if !anchor.trims_leading {
            anchor.x
        } else if rtl {
            anchor.x.min(p.ends[end])
        } else if start > 0 && anchor.unit == p.stops[start].at {
            anchor.x.max(p.starts[start])
        } else {
            anchor.x
        };
        let edge_unit = if rtl { anchor.end_unit.unwrap_or(anchor.unit).min(p.stops[end].at - 1) } else { anchor.unit };
        let progression = p.stops[start].head_advance + x - p.starts[start] + self.unit_shifts.get(&edge_unit).copied().unwrap_or(0.0);
        self.lefts[end] + if rtl { self.advances[end] - progression } else { progression }
    }

    /// Where the row from stop `i` to `j` goes (MathML 3, 3.2.5.2.3): its left edge, how much of
    /// the line its indentation takes, and the alignment still to apply once the rows are known.
    fn place(&mut self, i: usize, j: usize, size: (f64, f64), room: f64) -> (f64, f64, IndentAlign) {
        // A row is placed by the attributes of the stop it starts at: those on an operator "control
        // linebreaking and indentation of the following line" (MathML 3, 3.1.7.1). The first row
        // has those the formula starts with, unless the stop it ends at gives it its own.
        let p = self.p;
        let (from, to) = (p.stops[i].point.style.clone(), p.stops[j].point.style.clone());
        let mut align = from.align;
        let mut shift = from.shift;
        if i == 0 {
            align = to.align_first.or(from.align_first).unwrap_or(align);
            shift = to.shift_first.or(from.shift_first).or(shift);
        } else if j == p.last() {
            align = from.align_last.unwrap_or(align);
            shift = from.shift_last.or(shift);
        }
        let mut x = shift.map_or(0.0, |shift| shift.resolve(room));
        if align == IndentAlign::Id {
            // An element that is not on a row above makes this `auto` (MathML 3, 3.2.5.2.3).
            match self.target(i, from.target.as_ref()) {
                Some(edge) => {
                    x += edge - size.1;
                    align = IndentAlign::Left;
                }
                None => align = IndentAlign::Auto,
            }
        }
        if align == IndentAlign::Auto {
            if shift.is_none() && i > 0 {
                x = self.auto.1;
            }
            align = self.auto.0;
        }
        if align != IndentAlign::Center && align != IndentAlign::Right {
            return (x.max(0.0), x.max(0.0), IndentAlign::Left);
        }
        // What a shift takes from the line: all of it on the right, and as much again on the left
        // of a centered row.
        let indent = if align == IndentAlign::Center { 2.0 * x.abs() } else { (-x).max(0.0) };
        if !room.is_finite() || self.tight {
            return (x, indent, align);
        }
        x += if align == IndentAlign::Center { (room - size.0) / 2.0 } else { room - size.0 };
        (x.min(room - size.0).max(0.0), indent, IndentAlign::Left)
    }

    /// Tries the row from stop `i` to `j` as the way to `j`; false when it does not fit.
    fn reach(&mut self, j: usize, i: usize, engine: &mut Engine) -> bool {
        let p = self.p;
        let room = self.room(i);
        let size = p.extent(i, j, engine);
        let (mut x, mut indent, _) = self.place(i, j, size, room);
        if indent + size.0 > room + SLOP {
            // Only a stretch that cannot break may be too wide. It gives up its indentation first.
            if j != i + 1 {
                return false;
            }
            indent = indent.min(room - size.0).max(0.0);
            x = x.min(room - size.0).max(0.0);
        }
        let mut cost = self.best[i] + ROW_COST;
        let over = indent + size.0 - room;
        if over > SLOP {
            cost += OVERFLOW + over;
        } else if j != p.last() && !p.stops[j].forced {
            // The last row, and one the author ended, may be as short as it is.
            cost += p.stops[j].penalty;
            if room.is_finite() && room > 0.0 {
                let unused = (room - indent - size.0).max(0.0) / room;
                cost += EMPTINESS * unused * unused;
            }
        }
        if cost < self.best[j] {
            self.best[j] = cost;
            self.previous[j] = i;
            self.origins[j] = x;
            self.lefts[j] = size.1;
            if p.right_to_left {
                self.advances[j] = p.stops[i].head_advance + p.ends[j] - p.starts[i] + p.stops[j].tail_advance;
            }
        }
        true
    }

    /// Finds the best breaks.
    fn choose(&mut self, engine: &mut Engine) {
        let p = self.p;
        let last = p.last();
        self.best[0] = 0.0;
        let whole = self.place(0, last, p.entire, self.first);
        if !p.forced && whole.1 + p.entire.0 <= self.first + SLOP {
            // Everything fits and nothing is forced: no search.
            self.previous[last] = 0;
            self.origins[last] = whole.0;
            if p.right_to_left {
                self.advances[last] = p.unbroken_advance;
            }
            return;
        }
        // The next forced break after each stop: no row runs past it.
        let mut forced = vec![last; p.stops.len()];
        for index in (0..last).rev() {
            forced[index] = if p.stops[index + 1].forced { index + 1 } else { forced[index + 1] };
        }
        for i in 0..last {
            if !self.best[i].is_finite() {
                continue;
            }
            self.index_ancestors(i);
            // The farthest stop the row from here can reach, its tail aside: the last before its
            // advance or ink has run past the line.
            let room = self.room(i);
            let start = &p.stops[i];
            let (mut low, mut high) = (i, forced[i]);
            while low < high {
                let middle = (low + high).div_ceil(2);
                let end = p.farthest.as_ref().map_or(p.ends[middle], |farthest| farthest.max(i + 1..middle + 1));
                let (first_unit, end_unit) = (start.at, p.stops[middle].at);
                let from = p.leftmost.as_ref().map_or(p.ink_from[first_unit], |leftmost| -leftmost.max(first_unit..end_unit));
                let to = p.rightmost.as_ref().map_or(p.ink_to[end_unit], |rightmost| rightmost.max(first_unit..end_unit));
                let left = 0f64.max(p.starts[i] - from - start.head_advance).max(start.head_left);
                let right = end.max(to).max(p.starts[i] - start.head_advance + start.head_ink);
                let measured = if p.contains_text(i, middle) { p.extent(i, middle, engine).0 } else { start.head_advance + right - p.starts[i] + left };
                if measured <= room + SLOP {
                    low = middle;
                } else {
                    high = middle - 1;
                }
            }
            let mut reached = false;
            let floor = i.max(low.saturating_sub(WINDOW));
            for j in (floor + 1..=low).rev() {
                if self.reach(j, i, engine) {
                    reached = true;
                }
            }
            // Nothing fits: the row holds one stretch and overflows.
            if !reached {
                self.reach(i + 1, i, engine);
            }
        }
    }

    /// The rows of the chosen breaks, each placed.
    fn build(&mut self, stack: Option<(f64, f64, f64)>, engine: &mut Engine) -> Vec<Row> {
        let p = self.p;
        let last = p.last();
        let mut ending = vec![last];
        while let Some(&end) = ending.last() {
            if end == 0 || ending.len() > p.stops.len() {
                break;
            }
            ending.push(self.previous[end]);
        }
        ending.reverse();
        // A pair crossing a chosen break keeps both its fences as they are.
        let mut output = vec![0; p.units.len()];
        for (index, pair) in ending.windows(2).enumerate() {
            for unit in &mut output[p.stops[pair[0]].at..p.stops[pair[1]].at] {
                *unit = index;
            }
        }
        let mut fences = HashSet::new();
        for &(open, close) in &p.pairs {
            if output[open] == output[close] {
                for unit in [open, close] {
                    if p.units[unit].content.fence_layout.is_some() {
                        fences.insert(unit);
                    }
                }
            }
        }
        for &end in &ending[1..] {
            self.index_ancestors(end);
        }
        self.targets.iter_mut().for_each(|target| *target = None);
        let mut rows: Vec<Row> = Vec::new();
        let mut pending = Vec::new();
        for pair in ending.windows(2) {
            let (i, j) = (pair[0], pair[1]);
            let Built { content, left, shifts, advance } = p.row(i, j, &fences, engine.marking, engine);
            self.unit_shifts.extend(shifts);
            let room = self.room(i);
            let (mut x, indent, align) = self.place(i, j, (content.width, left), room);
            if indent + content.width > room + SLOP {
                x = x.min(room - content.width).max(0.0);
            }
            self.origins[j] = x;
            self.lefts[j] = left;
            if p.right_to_left {
                self.advances[j] = advance;
            }
            if let Some(anchors) = &content.anchors {
                let placed = self.placed.entry(j).or_default();
                anchors.each(&mut |id, at| {
                    placed.entry(id.clone()).or_insert(at);
                });
            }
            rows.push(Row { content, x, leading: p.stops[j].point.style.leading });
            pending.push(align);
        }
        // Centered and right-aligned rows with no line to align within: within the widest row.
        if pending.iter().any(|&align| align != IndentAlign::Left) {
            let frame = rows
                .iter()
                .zip(&pending)
                .fold(0f64, |frame, (row, &align)| frame.max(if align == IndentAlign::Left { row.x } else { 0.0 } + row.content.width));
            for (row, &align) in rows.iter_mut().zip(&pending) {
                if align != IndentAlign::Left {
                    let free = frame - row.content.width;
                    row.x = (row.x + if align == IndentAlign::Center { free / 2.0 } else { free }).min(free).max(0.0);
                }
            }
        }
        // That alignment moved the anchors: find the targets once more in source order, with every
        // earlier row where it now is.
        self.targets.iter_mut().for_each(|target| *target = None);
        if let Some((ascent, descent, leading)) = stack {
            let mut earlier = vec![0.0; p.stops.len()];
            let mut receiving = earlier.clone();
            let mut y = 0.0;
            for (index, pair) in ending.windows(2).enumerate() {
                if index > 0 {
                    let above = &rows[index - 1];
                    y -= 0f64.max(above.content.descent.max(descent) + above.leading.resolve(leading) + rows[index].content.ascent.max(ascent));
                }
                receiving[pair[0]] = y;
                earlier[pair[1]] = y;
            }
            self.output_baselines = Some((earlier, receiving));
        }
        for (index, pair) in ending.windows(2).enumerate() {
            let (i, j) = (pair[0], pair[1]);
            let size = (rows[index].content.width, self.lefts[j]);
            let room = self.room(i);
            let (x, indent, align) = self.place(i, j, size, room);
            if align == IndentAlign::Left {
                rows[index].x = if indent + size.0 > room + SLOP { x.min(room - size.0).max(0.0) } else { x };
            }
            self.origins[j] = rows[index].x;
        }
        // Each `id` once, where its row has it, with those of wrappers that no longer have a box.
        // Duplicates stay ambiguous for a paragraph these rows are one unit of.
        for row in &mut rows {
            row.content.anchors = None;
        }
        for (id, anchor) in &p.ids {
            let index = output[anchor.unit];
            let (i, j) = (ending[index], ending[index + 1]);
            let at = self.placed.get(&j).and_then(|placed| placed.get(id)).copied();
            rows[index].content.retain_anchor(id, at.unwrap_or_else(|| Point::new(self.anchor_edge(anchor, i, j), anchor.y)));
        }
        for id in p.duplicate_ids.iter().flat_map(|id| [id, id]) {
            rows[0].content.retain_anchor(id, Point::new(0.0, 0.0));
        }
        rows
    }
}

/// A broken formula's rows, each covering its ink, with its baseline's left end relative to the
/// first row's (y up).
pub struct Lines {
    pub rows: Vec<Line>,
    pub width: f64,
    pub ascent: f64,
    pub descent: f64,
    /// The width of the widest unit that cannot break: the narrowest maximum width at which no
    /// row overflows.
    pub widest_unbreakable: f64,
    /// How far the math axis is above the baseline.
    pub axis_height: f64,
    /// The faces glyph runs index.
    pub fonts: Vec<Arc<crate::font::Face>>,
}

/// One row of a formula.
pub struct Line {
    /// The left end of the row's baseline from the first row's, y up.
    pub origin: Point,
    /// The row's box, covering its ink.
    pub content: MathBox,
    /// The marked elements the row draws, those with an `id` or an `href`, in document order: one
    /// drawn twice, as an operator repeated where a line breaks is, is here twice.
    pub elements: Vec<super::PlacedElement>,
}

impl Engine<'_> {
    /// A stretched fence laid out again at another size, or `None` when it fails. The engine's
    /// element and text counts are left as they were.
    pub(crate) fn fence(&mut self, layout: &super::lines::FenceLayout, ascent: f64, descent: f64) -> Option<MathBox> {
        let embellishment = Embellishment { form: layout.form, stretch: Some(Stretch::Vertical { ascent, descent }), scripted: false };
        let parts = (&layout.wrap_parts, &layout.wrap_overrides, layout.line_width, layout.wrap_width);
        self.apart(Some(parts), |engine| engine.layout(&layout.node, &layout.context, embellishment, 0).ok())
    }

    /// The font's ascent, descent and `mathLeading` at `em`, from which rows are stacked.
    pub(crate) fn stack_metrics(&self, em: f64) -> (f64, f64, f64) {
        let (ascent, descent) = self.primary.vertical_metrics();
        let leading = self.table.as_ref().map_or(crate::font::MathConstants::FALLBACK, |table| table.constants_at(em)).math_leading;
        (ascent / self.units_per_em * em, descent / self.units_per_em * em, leading * em)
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
            result.push(Line { origin: Point::new(row.x, 0.0 - y), content: row.content.clone(), elements: Vec::new() });
        }
        result
    }

    /// The rows `paragraph` breaks into, stacked, and the extents of them all.
    fn measured(&mut self, paragraph: &Paragraph, limit: f64, first: f64) -> Result<(Vec<Line>, f64, f64, f64), crate::Error> {
        let auto = (IndentAlign::Left, if paragraph.display { paragraph.em } else { 0.0 });
        let rows = paragraph.rows(limit, first, auto, Some(self.stack_metrics(paragraph.em)), self);
        if paragraph.is_exhausted() {
            return Err(crate::Error::LimitExceeded);
        }
        let lines = self.stack(rows, paragraph.em);
        let (mut width, mut ascent, mut descent) = (0f64, 0f64, 0f64);
        for line in &lines {
            width = width.max(line.origin.x + line.content.width);
            ascent = ascent.max(line.origin.y + line.content.ascent);
            descent = descent.max(line.content.descent - line.origin.y);
        }
        if ![width, ascent, descent].iter().all(|value| value.is_finite() && *value <= limits::EXTENT) {
            return Err(crate::Error::LimitExceeded);
        }
        Ok((lines, width, ascent, descent))
    }

    /// MathML 3, 2.2.1 and 2.1.5.2: a top-level `math`'s `maxwidth`, with the host's available
    /// width the reference for percentages and unitless multiples.
    fn math_maximum_width(&self, root: &crate::mathml::Node, style: &super::Style, available: f64) -> Option<f64> {
        use crate::length::{Length, Unit};
        if root.name != "math" {
            return None;
        }
        let length = Length::parse(root.attributes.get("maxwidth")?)?;
        if !length.value.is_finite() || length.value < 0.0 {
            return None;
        }
        let context = self.inherit(root, &self.root_context(root, style));
        let width = match length.unit {
            Unit::Points => length.value,
            Unit::Em => length.value * context.font_size,
            Unit::Ex => length.value * self.x_height(&context),
            // Zero is independent of an unknown reference, as for other length attributes.
            Unit::Percent | Unit::Multiple if length.value == 0.0 => 0.0,
            Unit::Percent | Unit::Multiple if available.is_finite() => length.value * available,
            _ => return None,
        };
        (width.is_finite() && width >= 0.0).then_some(width)
    }
}

/// Lays out a formula and breaks it into rows no wider than `maximum_width`, the first no wider
/// than `first_row_maximum_width`, the space left on the text line where an inline formula
/// starts. Lines break where the markup forces them (`linebreak="newline"`, whatever the width)
/// and otherwise at operators, at relations sooner than sums and at sums sooner than products
/// (MathML 3, 3.1.7). Only a unit that cannot break makes a row wider. A top-level `math`'s
/// `maxwidth` can narrow either width, never widen it.
pub fn lines<'a>(
    root: &crate::mathml::Node,
    fonts: &'a crate::font::FontStack,
    style: &super::Style<'a>,
    maximum_width: f64,
    first_row_maximum_width: Option<f64>,
) -> Result<Lines, crate::Error> {
    limits::with_stack(|| broken_lines(root, fonts, style, maximum_width, first_row_maximum_width))
}

fn broken_lines<'a>(
    root: &crate::mathml::Node,
    fonts: &'a crate::font::FontStack,
    style: &super::Style<'a>,
    maximum_width: f64,
    first_row_maximum_width: Option<f64>,
) -> Result<Lines, crate::Error> {
    // A line wider than any formula may be is no limit.
    let bound = |width: f64| if width.is_nan() || width > limits::EXTENT { f64::INFINITY } else { width.max(0.0) };
    let host_limit = bound(maximum_width);
    let host_first = first_row_maximum_width.map_or(host_limit, |width| if width.is_nan() { host_limit } else { bound(width) });
    let resolved = crate::defaults::resolve_marking(root);
    if resolved.truncated {
        return Err(crate::Error::LimitExceeded);
    }
    let root = &*resolved.root;
    let mut engine = Engine::new(fonts, style, root);
    engine.marking = !resolved.marked.is_empty();
    let authored = engine.math_maximum_width(root, style, host_limit).map_or(f64::INFINITY, bound);
    let (limit, first) = (host_limit.min(authored), host_first.min(authored));
    let mut passes = 0;
    let paragraph = engine.fitted(root, style, limit, first, &mut passes)?;
    let mut needed = paragraph.widest(&mut engine);
    // Before the search below, so that a formula that takes too much work is refused at once.
    let (mut rows, width, ascent, descent) = engine.measured(&paragraph, limit, first)?;
    for row in &mut rows {
        row.elements = super::placed_elements(&row.content, &resolved.marked);
    }
    // The width of a stretch in this layout need not reproduce the same layout: wrapping changes
    // height, ink and negative spacing, and indentation and a duplicated operator widen rows. Find
    // the narrowest width that fits by laying the formula out at it.
    if (!engine.wrap.parts.is_empty() || paragraph.breaks()) && needed > 0.0 {
        let excess = |engine: &mut Engine, passes: &mut usize, width: f64| -> Result<f64, crate::Error> {
            let measured = engine.fitted(root, style, width, width, passes).and_then(|candidate| engine.measured(&candidate, width, width));
            match measured {
                Ok((_, measured, _, _)) => Ok((measured - width).max(0.0)),
                Err(crate::Error::LimitExceeded) => Ok(f64::INFINITY),
                Err(error) => Err(error),
            }
        };
        let (mut low, mut high) = (needed, needed);
        let mut over = excess(&mut engine, &mut passes, high)?;
        if over > SLOP {
            for _ in 0..8 {
                if over <= SLOP || !over.is_finite() || high >= limits::EXTENT {
                    break;
                }
                high = limits::EXTENT.min(high + over.max(SLOP * 2.0));
                over = excess(&mut engine, &mut passes, high)?;
            }
            if limit.is_finite() && needed < limit && (limit < high || over > SLOP) {
                let input = excess(&mut engine, &mut passes, limit)?;
                if input <= SLOP {
                    high = limit;
                    over = input;
                }
            }
            if over > SLOP {
                // Forced rows and negative spacing can reach beyond the natural entire row.
                let natural = engine.fitted(root, style, f64::INFINITY, f64::INFINITY, &mut passes)?;
                let rows = natural.rows(f64::INFINITY, f64::INFINITY, (IndentAlign::Left, 0.0), None, &mut engine);
                let reach = rows.iter().fold(0f64, |reach, row| reach.max(row.x + row.content.width));
                high = limits::EXTENT.min(high.max(natural.entire.0).max(natural.widest(&mut engine)).max(reach));
                over = excess(&mut engine, &mut passes, high)?;
            }
            if over > SLOP && high < limits::EXTENT {
                high = limits::EXTENT;
                over = excess(&mut engine, &mut passes, high)?;
            }
            if over > SLOP {
                return Err(crate::Error::LimitExceeded);
            }
            for _ in 0..40 {
                if high - low <= SLOP {
                    break;
                }
                let middle = (low + high) / 2.0;
                if excess(&mut engine, &mut passes, middle)? <= SLOP {
                    high = middle;
                } else {
                    low = middle;
                }
            }
            needed = high;
        }
    }
    let font_size = engine.root_context(root, style).font_size;
    let axis_height = engine.table.as_ref().map_or(crate::font::MathConstants::FALLBACK, |table| table.constants_at(font_size)).axis_height * font_size;
    Ok(Lines { rows, width, ascent, descent, widest_unbreakable: needed, axis_height, fonts: engine.faces })
}
