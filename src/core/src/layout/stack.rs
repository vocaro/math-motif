//! Elementary math (MathML 3, 3.6): `mstack` and `mlongdiv` with their `msgroup`, `msrow`,
//! `mscarries`, `mscarry` and `msline` children, ported from the Swift engine's
//! `ElementaryMath.swift` and `StackAlignment.swift`.
//!
//! MathML Core leaves these out, so the rules are MathML 3's, with the Swift engine's choices
//! where it says nothing: the leading between rows, the room `charspacing`'s keywords give a
//! carry, and the drawing of each division notation.
//!
//! Columns, operators, carries and frame sides always progress left to right, even in a
//! right-to-left context (3.6, 3.6.4, 3.6.5). The inherited direction applies inside tokens and
//! carries; it never changes their columns, compass points or places.

use std::collections::BTreeMap;

use crate::grapheme::graphemes;

use super::image::paired_text;
use super::token::{normalized, unmarked};
use super::{Context, Embellishment, Engine, MathBox, background};
use crate::defaults;
use crate::display::{self, Color, Item};
use crate::error::Error;
use crate::font::MathConstants;
use crate::geometry::{Path, Point, Rect};
use crate::limits;
use crate::mathml::{GLYPH_MARKER, Node};
use crate::text::BaseDirection;

/// How far down a stack's children count. The Swift engine reaches them through several frames,
/// and bounds its stack use by depth: the same formulas are refused here.
const STACK_DEPTH: usize = 2;

fn keyword(node: &Node, name: &str) -> Option<String> {
    node.attributes.get(name).map(|value| value.trim().to_lowercase())
}

/// An attribute that counts columns (`position`, `shift`, `length`), bounded so that sums of them
/// cannot overflow. [`Engine::arrange`] bounds what a stack may span.
pub(crate) fn columns(node: &Node, name: &str) -> i64 {
    node.attributes.get(name).and_then(|value| value.trim().parse::<i64>().ok()).unwrap_or(0).clamp(-(1 << 31), 1 << 31)
}

/// An element's `decimalpoint` (3.3.4.2), when it names a character.
pub(crate) fn decimal_point(node: &Node) -> Option<&str> {
    node.attributes.get("decimalpoint").map(|value| value.trim()).filter(|value| !value.is_empty())
}

/// Whether a cell's text is the decimal point: the `decimalpoint` in effect, else "." (the
/// default) or U+066B, which is nothing but a decimal separator.
pub(crate) fn is_decimal_point(text: &str, point: Option<&str>) -> bool {
    point.map_or(text == "." || text == "\u{66B}", |point| text == point)
}

/// Where a carry goes around the character it annotates (3.6.5.2): a compass point.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CarryLocation {
    W,
    NW,
    N,
    NE,
    E,
    SE,
    S,
    SW,
}

impl CarryLocation {
    pub(crate) fn of(node: &Node) -> Option<CarryLocation> {
        Some(match keyword(node, "location")?.as_str() {
            "w" => CarryLocation::W,
            "nw" => CarryLocation::NW,
            "n" => CarryLocation::N,
            "ne" => CarryLocation::NE,
            "e" => CarryLocation::E,
            "se" => CarryLocation::SE,
            "s" => CarryLocation::S,
            "sw" => CarryLocation::SW,
            _ => return None,
        })
    }
}

/// How the character under a carry is struck out (3.6.5.2). Several may be drawn at once.
#[derive(Clone, Copy, PartialEq, Default)]
pub(crate) struct Crossout {
    pub(crate) up: bool,
    pub(crate) down: bool,
    pub(crate) vertical: bool,
    pub(crate) horizontal: bool,
}

impl Crossout {
    /// `None` without the attribute, so an `mscarry` takes its `mscarries`' value. `none` and
    /// unknown values add nothing.
    pub(crate) fn of(node: &Node) -> Option<Crossout> {
        let mut result = Crossout::default();
        for value in node.attributes.get("crossout")?.split_whitespace() {
            match value.to_lowercase().as_str() {
                "updiagonalstrike" => result.up = true,
                "downdiagonalstrike" => result.down = true,
                "verticalstrike" => result.vertical = true,
                "horizontalstrike" => result.horizontal = true,
                _ => {}
            }
        }
        Some(result)
    }

    fn is_empty(&self) -> bool {
        *self == Crossout::default()
    }
}

#[derive(Clone)]
struct Carry {
    content: MathBox,
    location: CarryLocation,
    crossout: Crossout,
    /// Its `mathcolor`, which also draws its crossout.
    color: Color,
    /// The marked element its `mscarries` is, whose box is around its carries wherever they go.
    owner: Option<usize>,
}

#[derive(Clone, Copy, PartialEq)]
enum LineKind {
    Digits,
    Carries,
    Rule,
}

/// One line of a stack, top to bottom: a row of digits, a row of carries, or a rule.
struct StackLine {
    kind: LineKind,
    /// The font size its strut, leading and strokes scale with.
    em: f64,
    /// A rule's color.
    color: Color,
    /// The column of its first cell, counted rightwards from the stack's alignment column, and how
    /// many columns it spans. A rule across the whole stack spans none of its own.
    start: i64,
    count: i64,
    /// What stands on the line's baseline in each column: digits, or the carries that go above the
    /// line below. `None` is an empty column.
    cells: Vec<Option<MathBox>>,
    /// Which cells are characters of a number. They size their columns.
    digits: Vec<bool>,
    /// A carries line's carries by column, before `arrange` decides which stay on the line.
    carries: Vec<Option<Carry>>,
    /// Carries of the line above that go beside or below this line's characters or strike them
    /// out, with their columns.
    attached: Vec<(i64, Carry)>,
    /// A carries line that another annotates takes room even when it draws nothing (3.6.5.1).
    annotated: bool,
    /// `mathbackground` of the row, its `mstyle`s and its numbers, by range of cells. A rule has no
    /// cells, and its own is behind the whole of it.
    backgrounds: Vec<(usize, usize, Color)>,
    /// `mathbackground` of each `msgroup` whose first line this is, outermost first, with the
    /// number of lines in the group.
    groups: Vec<(usize, Color)>,
    /// The marked elements that are the row, an `mstyle` or a number of it, or its carries, by range
    /// of cells, and the one a rule is. None of them has a box of its own.
    marks: Vec<(usize, usize, usize)>,
    /// The marked `msgroup`s whose first line this is, with the number of lines in each.
    group_marks: Vec<(usize, usize)>,
    /// A rule's thickness, and how far it runs past its columns.
    thickness: f64,
    overhang: (f64, f64),
    /// A division's bar. The rest of the frame meets it where the columns end, so it keeps to them
    /// where an `msline` across the stack follows a sign that overflows them.
    frame: bool,
}

impl StackLine {
    fn new(kind: LineKind, em: f64, color: Color) -> Self {
        StackLine {
            kind,
            em,
            color,
            start: 0,
            count: 0,
            cells: Vec::new(),
            digits: Vec::new(),
            carries: Vec::new(),
            attached: Vec::new(),
            annotated: false,
            backgrounds: Vec::new(),
            groups: Vec::new(),
            marks: Vec::new(),
            group_marks: Vec::new(),
            thickness: 0.0,
            overhang: (0.0, 0.0),
            frame: false,
        }
    }

    /// The offsets of its first and last cells that hold something.
    fn ends(&self) -> Option<(usize, usize)> {
        Some((self.cells.iter().position(Option::is_some)?, self.cells.iter().rposition(Option::is_some)?))
    }
}

/// `stackalign` (3.6.1.2): what each line of a stack lines up by, its physical sides whatever the
/// direction. Column zero is the alignment column, and columns count up to the right.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StackAlignment {
    Left,
    Center,
    Right,
    DecimalPoint,
}

impl StackAlignment {
    pub(crate) fn of(node: &Node) -> Self {
        match keyword(node, "stackalign").as_deref() {
            Some("left") => Self::Left,
            Some("center") => Self::Center,
            Some("right") => Self::Right,
            _ => Self::DecimalPoint,
        }
    }

    /// The column a line of `count` cells starts in (`stackalign`): flush left or right of the
    /// alignment column, with its middle cell (the one right of the middle of an even count)
    /// there, or with its decimal point there. `position` then moves it that many columns towards
    /// the tens (3.6.3.2). `point` is the cell holding the point, or the one after the first number
    /// when the point is implied; a line with neither ends at the point.
    pub(crate) fn first_column(self, count: i64, point: Option<usize>, position: i64) -> i64 {
        let anchor = match self {
            Self::Left => 0,
            Self::Center => count / 2,
            Self::Right => count,
            Self::DecimalPoint => point.map_or(count, |point| point as i64),
        };
        -anchor - position
    }
}

/// What an `mstack` or `mlongdiv` settles for all its lines (3.6.1.2).
struct StackStyle {
    align: StackAlignment,
    /// Where a cell narrower than its column goes: 0 left, 0.5 center, 1 right (`charalign`).
    char_align: f64,
    /// The space between columns (`charspacing`), and whether it grows to fit the widest carry.
    gap: f64,
    fits_carries: bool,
    decimal_point: Option<String>,
    /// The width of a column that holds no character: a "0"'s.
    zero_width: f64,
    /// The height of the digits in ems. Every row is at least this tall, so rows are evenly spaced.
    digit_ascent: f64,
}

/// A line's extent, measured down from the top of the stack, and that of the columns its cells are
/// in (the stack's when it has none).
#[derive(Clone, Copy)]
struct Band {
    top: f64,
    baseline: f64,
    bottom: f64,
    left: f64,
    right: f64,
}

impl Band {
    fn moved(self, offset: f64) -> Band {
        Band { top: self.top + offset, baseline: self.baseline + offset, bottom: self.bottom + offset, ..self }
    }
}

/// A laid-out stack. `content` has its origin at the stack's top-left corner, so it is at or below
/// y = 0; [`Engine::aligned_stack`] then gives it a baseline.
#[derive(Default)]
struct Stack {
    content: MathBox,
    width: f64,
    height: f64,
    /// One for each line.
    bands: Vec<Band>,
    /// Those of the rows `align` counts: rows of digits and each `msline`, but no carries, which go
    /// with the row after them, and no division's bar.
    rows: Vec<Band>,
    /// The first row of digits.
    first_digits: Option<Band>,
    /// The top bar's item, so a division can lengthen it when its side moves clear of work.
    frame: Option<usize>,
    /// What each line draws, top to bottom: the rectangle around its characters and the carries
    /// beside them, or its rule, with y down from the top of the stack. A line that draws nothing
    /// has none, and neither has the division's own bar, which its sides meet. A band will not do
    /// to tell what is drawn over what: it has the line's leading.
    drawn: Vec<Rect>,
}

impl Stack {
    /// Keeps a division's bar attached to the frame as the frame moves away from the work.
    fn extend_bar(&mut self, left: f64, right: f64) {
        if let Some(Item::Rect(rect, _)) = self.frame.and_then(|frame| self.content.items.get_mut(frame)) {
            rect.x -= left;
            rect.width += left + right;
        }
    }
}

/// Whether a box holds anything, shown or hidden by a phantom.
fn holds(content: &MathBox) -> bool {
    !content.items.is_empty() || content.hidden_ink.is_some()
}

/// Puts `color` behind all of a carry.
fn paint(content: &mut MathBox, color: Color) {
    if content.width > 0.0 {
        super::lines::background(content, color);
    }
}

/// `longdivstyle` (3.6.2.2): where the divisor and the result go around the dividend.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LongDivision {
    LeftTop,
    StackedRightRight,
    MediumStackedRightRight,
    ShortStackedRightRight,
    RightTop,
    LeftSlashRight,
    LeftParenRight,
    ColonRightEqualsRight,
    StackedLeftLeft,
    StackedLeftLineTop,
}

impl LongDivision {
    /// An unknown value is ignored, as the specification allows. Its list of notations also calls
    /// the medium one "mediumrightright".
    pub(crate) fn of(node: &Node) -> Self {
        match keyword(node, "longdivstyle").as_deref() {
            Some("stackedrightright") => Self::StackedRightRight,
            Some("mediumstackedrightright" | "mediumrightright") => Self::MediumStackedRightRight,
            Some("shortstackedrightright") => Self::ShortStackedRightRight,
            Some("righttop") => Self::RightTop,
            Some("left/\\right") => Self::LeftSlashRight,
            Some("left)(right") => Self::LeftParenRight,
            Some(":right=right") => Self::ColonRightEqualsRight,
            Some("stackedleftleft") => Self::StackedLeftLeft,
            Some("stackedleftlinetop") => Self::StackedLeftLineTop,
            _ => Self::LeftTop,
        }
    }

    /// The result is a row of the dividend's stack, above it, so their digits share columns.
    pub(crate) fn has_result_on_top(self) -> bool {
        matches!(self, Self::LeftTop | Self::RightTop | Self::StackedLeftLineTop)
    }
}

/// What a division draws around the dividend's stack, with y down from the top of that stack.
struct Frame {
    content: MathBox,
    /// The rectangles of what has been placed, as [`Stack::drawn`].
    placed: Vec<Rect>,
    top: f64,
    bottom: f64,
    right: f64,
    rule: f64,
    color: Color,
}

impl Frame {
    fn place(&mut self, part: Option<&Stack>, x: f64, y: f64) {
        let Some(part) = part else { return };
        self.content.add(&part.content, Point::new(x, -y));
        self.placed.extend(part.drawn.iter().map(|rect| rect.offset(x, y)));
        self.top = self.top.min(y);
        self.bottom = self.bottom.max(y + part.height);
        self.right = self.right.max(x + part.width);
    }

    fn horizontal(&mut self, start: f64, end: f64, y: f64) {
        self.content.items.push(Item::Rect(Rect::new(start, -y - self.rule, end - start, self.rule), self.color));
        self.placed.push(Rect::new(start, y, end - start, self.rule));
        self.bottom = self.bottom.max(y + self.rule);
        self.right = self.right.max(end);
    }

    fn vertical(&mut self, x: f64, start: f64, end: f64) {
        self.content.items.push(Item::Rect(Rect::new(x, -end, self.rule, end - start), self.color));
        self.placed.push(Rect::new(x, start, self.rule, end - start));
        self.top = self.top.min(start);
        self.bottom = self.bottom.max(end);
        self.right = self.right.max(x + self.rule);
    }

    /// How far what has been placed has to move away from the dividend, right or (`leftwards`)
    /// left, to be drawn over nothing of the dividend's stack, which starts at `left`. A divisor or
    /// a result that stands against the dividend's own digits has beside it whatever work reaches
    /// past them: the first row of 1 ÷ 8, "10", and a result that follows the "1". What is drawn
    /// over no line stays where it is. Else all of it goes, as one piece so that a frame keeps what
    /// it frames, to stand `gap` past the far end of each line it is drawn over, as it stood past
    /// the dividend; and from there the same again, since it may now be over a line that it fell
    /// short of.
    fn clearance(&self, stack: &Stack, left: f64, leftwards: bool, gap: f64) -> f64 {
        // A rectangle's ends along the way the piece moves: the one it comes to first, and the other.
        let ends = |rect: &Rect| if leftwards { (-rect.max_x(), -rect.x) } else { (rect.x, rect.max_x()) };
        let Some(edge) = self.placed.iter().map(|rect| ends(rect).0).reduce(f64::min) else { return 0.0 };
        // For each part and each line at its height: the distances between which the part is drawn
        // over the line, and the distance that takes the piece past it. The lines are in order, top
        // to bottom, and none is at the height of another, so the pairs take little more than a pass.
        let mut met: Vec<(f64, f64, f64)> = Vec::new();
        for part in &self.placed {
            let first = stack.drawn.partition_point(|line| line.max_y() <= part.y);
            let own = ends(part);
            for line in stack.drawn[first..].iter().take_while(|line| line.y < part.max_y()) {
                let other = ends(&line.offset(left, 0.0));
                met.push((other.0 - own.1, other.1 - own.0, other.1 + gap - edge));
            }
        }
        met.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut distance, mut next) = (0.0, 0);
        loop {
            let mut past: f64 = distance;
            while next < met.len() && met[next].0 < distance {
                if met[next].1 > distance {
                    past = past.max(met[next].2);
                }
                next += 1;
            }
            if past <= distance {
                return distance;
            }
            distance = past;
        }
    }

    /// Moves what follows the dividend right to clear the work, and returns how far.
    fn clear(&mut self, stack: &Stack, left: f64, gap: f64) -> f64 {
        let distance = self.clearance(stack, left, false, gap);
        if distance > 0.0 {
            let piece = std::mem::take(&mut self.content);
            self.content.add(&piece, Point::new(distance, 0.0));
            self.right += distance;
        }
        distance
    }
}

impl Engine<'_> {
    /// An `mstack` or `mlongdiv`, as one box. One of their children met outside them is laid out as
    /// a stack of its own, as an `mtr` is outside a table.
    pub(crate) fn elementary_math(&mut self, node: &Node, context: &Context, depth: usize) -> Result<MathBox, Error> {
        match node.name.as_str() {
            "mstack" => {}
            "mlongdiv" => return self.long_division(node, context, depth),
            _ => {
                // `layout` has applied the element's own size and level, which are relative, and
                // paints its background over the whole box.
                let mut child = node.clone();
                // And it is that box, so it is marked there.
                for name in ["mathbackground", "mathsize", "fontsize", "scriptlevel", defaults::ELEMENT] {
                    child.attributes.remove(name);
                }
                if child.name == "mscarry" {
                    child = Node::new("mscarries").with_children(vec![child]);
                }
                return self.elementary_math(&Node::new("mstack").with_children(vec![child]), context, depth);
            }
        }
        let style = self.stack_style(node, context);
        let mut lines = Vec::new();
        self.collect(&node.children, 0, 0, &style, context, depth + STACK_DEPTH, &mut lines)?;
        let stack = self.arrange(lines, &style)?;
        Ok(self.aligned_stack(&stack.content, stack.width, stack.height, &stack.rows, node, context))
    }

    /// Counts an element that is walked without `layout` (a group, a row, a rule or a `none`)
    /// against the node and depth limits.
    fn visit(&mut self, depth: usize) -> Result<(), Error> {
        if depth >= limits::DEPTH { Err(Error::LimitExceeded) } else { self.count_nodes(1) }
    }

    /// A MATH constant in points at `size`.
    pub(crate) fn constant_at(&self, value: impl Fn(&MathConstants) -> f64, size: f64) -> f64 {
        value(&self.table.as_ref().map_or(MathConstants::FALLBACK, |table| table.constants_at(size))) * size
    }

    /// The attributes of the stack itself. `decimalpoint` is `mstyle`'s to set (3.3.4.2), so it
    /// comes down the context; one on the stack, or on an `mstyle` in a row, takes its place.
    fn stack_style(&mut self, node: &Node, context: &Context) -> StackStyle {
        let em = context.font_size;
        let zero = self.text_box("0", context).0.width;
        // `charspacing`'s keywords are the Swift engine's: digits that touch, a tenth or a quarter
        // of an em apart, each widened by what the widest carry needs. A length is used as is.
        let fixed = |value: &String| self.length(Some(value), context, Some(zero)).map(|length| length.max(0.0));
        let (gap, fits_carries) = match keyword(node, "charspacing") {
            None => (0.1 * em, true),
            Some(value) => match value.as_str() {
                "medium" => (0.1 * em, true),
                "tight" => (0.0, true),
                "loose" => (0.25 * em, true),
                _ => fixed(&value).map_or((0.1 * em, true), |gap| (gap, false)),
            },
        };
        StackStyle {
            align: StackAlignment::of(node),
            char_align: match keyword(node, "charalign").as_deref() {
                Some("left") => 0.0,
                Some("center") => 0.5,
                _ => 1.0,
            },
            gap,
            fits_carries,
            decimal_point: decimal_point(node).map(str::to_string).or_else(|| context.decimal_point.clone()),
            zero_width: zero,
            digit_ascent: self.text_box("0123456789", context).0.ascent / em,
        }
    }

    /// Appends the lines of a stack's or a group's `children`, top to bottom (3.6.1.1). They start
    /// at `position`, and each child after the first is `shift` columns further than the one
    /// before, whatever it is (3.6.3.2). Anything but a group, a row, carries or a rule is a row of
    /// its own.
    #[allow(clippy::too_many_arguments)]
    fn collect(&mut self, children: &[Node], position: i64, shift: i64, style: &StackStyle, context: &Context, depth: usize, lines: &mut Vec<StackLine>) -> Result<(), Error> {
        for (index, child) in children.iter().enumerate() {
            let position = position + index as i64 * shift;
            let own = position + columns(child, "position");
            match child.name.as_str() {
                "msgroup" => {
                    self.visit(depth)?;
                    let start = lines.len();
                    let inner = self.inherit(child, context);
                    self.collect(&child.children, own, columns(child, "shift"), style, &inner, depth + 1, lines)?;
                    // A group draws nothing of its own, so its background is that of its lines together.
                    if let Some(color) = background(child).filter(|_| lines.len() > start) {
                        let count = lines.len() - start;
                        lines[start].groups.insert(0, (count, color));
                    }
                    if let Some(element) = self.element(child).filter(|_| lines.len() > start) {
                        let count = lines.len() - start;
                        lines[start].group_marks.push((count, element));
                    }
                }
                "msrow" => {
                    self.visit(depth)?;
                    let inner = self.inherit(child, context);
                    let mut line = self.digit_row(&child.children, own, style, &inner, depth + 1)?;
                    if let Some(color) = background(child) {
                        line.backgrounds.insert(0, (0, line.cells.len(), color));
                    }
                    line.marks.extend(self.element(child).map(|element| (0, line.cells.len(), element)));
                    lines.push(line);
                }
                "mscarries" => lines.push(self.carries_row(child, own, style, context, depth)?),
                "msline" => lines.push(self.stack_rule(child, own, style, context, depth)?),
                _ => lines.push(self.digit_row(std::slice::from_ref(child), position, style, context, depth)?),
            }
        }
        Ok(())
    }

    /// A row of digits (3.6.4): each character of an `mn` takes a column, any other element takes
    /// one, `none` leaves one empty, and an `mstyle` only styles its children, which are the row's.
    fn digit_row(&mut self, children: &[Node], position: i64, style: &StackStyle, context: &Context, depth: usize) -> Result<StackLine, Error> {
        let mut line = StackLine::new(LineKind::Digits, context.font_size, context.color);
        let mut point = None;
        self.append_cells(children, context, style.decimal_point.as_deref(), depth, &mut line, &mut point)?;
        line.count = line.cells.len() as i64;
        // Without a point, one is implied after the row's first number (3.6.1.2): here its first run
        // of digits, so a number written as one `mn` a digit aligns like any other.
        if point.is_none() {
            point = line.digits.iter().position(|&digit| digit).map(|start| start + line.digits[start..].iter().take_while(|&&digit| digit).count());
        }
        line.start = style.align.first_column(line.count, point, position);
        Ok(line)
    }

    fn append_cells(&mut self, children: &[Node], context: &Context, separator: Option<&str>, depth: usize, line: &mut StackLine, point: &mut Option<usize>) -> Result<(), Error> {
        for child in children {
            let first = line.cells.len();
            let mut color = background(child);
            match child.name.as_str() {
                "mstyle" => {
                    self.visit(depth)?;
                    let own = decimal_point(child);
                    let inner = self.inherit(child, context);
                    self.append_cells(&child.children, &inner, own.or(separator), depth + 1, line, point)?;
                }
                "none" => {
                    self.visit(depth)?;
                    line.cells.push(None);
                    line.digits.push(false);
                }
                "mn" => {
                    // These children are walked without `layout`: a `malignmark` draws nothing.
                    for _ in &child.children {
                        self.visit(depth + 1)?;
                    }
                    let (text, glyphs) = paired_text(child, true);
                    let mut glyphs = glyphs.into_iter();
                    if text.is_empty() {
                        self.visit(depth)?;
                    }
                    let mut cell = Node::new("mn");
                    cell.attributes = child.attributes.clone();
                    cell.attributes.remove("mathbackground");
                    cell.attributes.remove("background");
                    let inner = self.inherit(&cell, context);
                    for character in graphemes(&text) {
                        self.visit(depth)?;
                        // An `mglyph` takes one column, its whole `alt` too, and is no decimal point.
                        let glyph = if character == GLYPH_MARKER.encode_utf8(&mut [0; 4]) { glyphs.next() } else { None };
                        cell.children = glyph.into_iter().cloned().collect();
                        // A space in a number (between groups of three, say) sizes an empty column.
                        let content = if character == " " {
                            MathBox::new(self.text_box(character, &inner).0.width, 0.0, 0.0)
                        } else {
                            cell.text = character.to_string();
                            self.token(&cell, &inner, false)?
                        };
                        if glyph.is_none() && point.is_none() && is_decimal_point(character, separator) {
                            *point = Some(line.cells.len());
                        }
                        line.cells.push(Some(content));
                        line.digits.push(true);
                    }
                }
                _ => {
                    // The element paints its own background.
                    color = None;
                    let content = self.layout(child, context, Embellishment::NONE, depth)?;
                    line.cells.push(Some(content));
                    line.digits.push(false);
                    if point.is_none() && child.is_token() && is_decimal_point(normalized(&unmarked(&child.text), true).trim_matches(' '), separator) {
                        *point = Some(first);
                    }
                }
            }
            if let Some(color) = color.filter(|_| first < line.cells.len()) {
                line.backgrounds.push((first, line.cells.len(), color));
            }
            // Any other element is laid out, and has its own box.
            if matches!(child.name.as_str(), "mstyle" | "mn") {
                line.marks.extend(self.element(child).map(|element| (first, line.cells.len(), element)));
            }
        }
        Ok(())
    }

    /// An `mscarries` (3.6.5): its children are not in display style, a script level down, at 0.6 of
    /// the size unless a `scriptsizemultiplier` is set on it or inherited. Each child but `none` is
    /// a carry, and an `mscarry` may give its own `location` and `crossout` (3.6.6).
    fn carries_row(&mut self, node: &Node, position: i64, style: &StackStyle, outer: &Context, depth: usize) -> Result<StackLine, Error> {
        self.visit(depth)?;
        let mut context = self.inherit(node, outer);
        context.display = false;
        let multiplier = node.attributes.get("scriptsizemultiplier").and_then(|value| value.trim().parse::<f64>().ok());
        context.size_multiplier = multiplier.filter(|&value| value > 0.1 && value <= 10.0).or(context.size_multiplier).or(Some(0.6));
        let level = context.script_level + 1;
        self.set_script_level(&mut context, level);
        let location = CarryLocation::of(node).unwrap_or(CarryLocation::N);
        let crossout = Crossout::of(node).unwrap_or_default();
        let owner = self.element(node);
        let mut line = StackLine::new(LineKind::Carries, context.font_size, context.color);
        for child in &node.children {
            let carry = match child.name.as_str() {
                "none" => {
                    self.visit(depth + 1)?;
                    None
                }
                "mscarry" => {
                    self.visit(depth + 1)?;
                    let inner = self.inherit(child, &context);
                    let mut content = match child.children.as_slice() {
                        [only] => self.layout(only, &inner, Embellishment::NONE, depth + 2)?,
                        children => self.layout(&Node::new("mrow").with_children(children.to_vec()), &inner, Embellishment::NONE, depth + 1)?,
                    };
                    if let Some(color) = background(child) {
                        paint(&mut content, color);
                    }
                    self.mark(&mut content, child);
                    Some(Carry { content, location: CarryLocation::of(child).unwrap_or(location), crossout: Crossout::of(child).unwrap_or(crossout), color: inner.color, owner })
                }
                _ => Some(Carry { content: self.layout(child, &context, Embellishment::NONE, depth + 1)?, location, crossout, color: context.color, owner }),
            };
            line.carries.push(carry);
        }
        line.count = line.carries.len() as i64;
        line.start = style.align.first_column(line.count, None, position);
        if let Some(color) = background(node) {
            line.backgrounds.push((0, line.carries.len(), color));
        }
        line.marks.extend(owner.map(|element| (0, line.carries.len(), element)));
        Ok(line)
    }

    /// An `msline` (3.6.7): `length` columns, placed as a number of that many digits would be, or
    /// the whole width of the stack when 0. Thickness keywords are `mfrac`'s.
    fn stack_rule(&mut self, node: &Node, position: i64, style: &StackStyle, outer: &Context, depth: usize) -> Result<StackLine, Error> {
        self.visit(depth)?;
        let context = self.inherit(node, outer);
        let standard = self.constant(|c| c.fraction_rule_thickness, &context);
        let mut line = StackLine::new(LineKind::Rule, context.font_size, context.color);
        line.thickness = match keyword(node, "mslinethickness") {
            None => standard,
            Some(value) => match value.as_str() {
                "medium" => standard,
                "thin" => standard / 2.0,
                "thick" => standard * 2.0,
                _ => self.length(Some(&value), &context, Some(standard)).unwrap_or(standard).max(0.0).min(context.font_size),
            },
        };
        line.count = columns(node, "length").max(0);
        line.start = style.align.first_column(line.count, None, position);
        let overhang = |name: &str| self.length(node.attributes.get(name), &context, Some(style.zero_width)).unwrap_or(0.0);
        line.overhang = (overhang("leftoverhang"), overhang("rightoverhang"));
        if let Some(color) = background(node) {
            line.backgrounds.push((0, 0, color));
        }
        line.marks.extend(self.element(node).map(|element| (0, 0, element)));
        Ok(line)
    }

    /// Places `lines` in a grid of columns (3.6.1.1). A column is as wide as its widest digit, or as
    /// a "0" when it is empty; carries have no width, so the grid does not grow for them, though
    /// `charspacing`'s keywords space the columns to fit them. Rows are a strut high with leading
    /// above and below, so they are evenly spaced and a rule between two adds only its thickness.
    fn arrange(&mut self, mut lines: Vec<StackLine>, style: &StackStyle) -> Result<Stack, Error> {
        // Carries annotate the line after them (3.6.5.1). Those that go above it stay on their own
        // line; the others, and every crossout, go with the line they annotate. With no row to
        // annotate (a rule follows, or nothing) they all stay, as a row of small digits.
        for index in 0..lines.len() {
            if lines[index].kind != LineKind::Carries {
                continue;
            }
            let (before, after) = lines.split_at_mut(index + 1);
            let line = &mut before[index];
            let mut below = after.first_mut().filter(|below| below.kind != LineKind::Rule);
            if let Some(below) = below.as_mut().filter(|below| below.kind == LineKind::Carries) {
                below.annotated = true;
            }
            for (offset, carry) in std::mem::take(&mut line.carries).into_iter().enumerate() {
                let above = carry.as_ref().is_some_and(|carry| below.is_none() || carry.location == CarryLocation::N);
                line.cells.push(carry.as_ref().filter(|_| above).map(|carry| carry.content.clone()));
                let (Some(mut carry), Some(below)) = (carry, below.as_mut()) else { continue };
                if above && carry.crossout.is_empty() {
                    continue;
                }
                // A carry that leaves its line takes the background of its `mscarries` with it.
                if let Some(&(_, _, color)) = line.backgrounds.first().filter(|_| !above) {
                    paint(&mut carry.content, color);
                }
                below.attached.push((line.start + offset as i64, carry));
            }
        }
        // The columns any line reaches. `position`, `shift` and `length` cost an author nothing, so a
        // stack may span no more columns than a formula may have nodes, and each column beyond its
        // cells, which are nodes already, counts as one: or every stack of a formula could span that
        // many, 200 million columns for 20,000 nodes.
        let spanning = || lines.iter().filter(|line| line.count > 0);
        let first = spanning().map(|line| line.start).min().unwrap_or(0);
        let columns = spanning().map(|line| line.start + line.count - first).max().unwrap_or(0);
        if columns > limits::NODES as i64 {
            return Err(Error::LimitExceeded);
        }
        let columns = columns as usize;
        self.count_nodes(columns.saturating_sub(lines.iter().map(|line| line.cells.len()).sum()))?;
        // The index of a column of the stack.
        let at = |column: i64| (column - first) as usize;
        // Digits size their columns. Anything else (an operator, say) sizes only a column that holds
        // no digit, and elsewhere overflows, so a sign beside one number leaves no gap in another.
        let mut widths = vec![0.0f64; columns];
        let mut has_digits = vec![false; columns];
        for sizing in [true, false] {
            for line in lines.iter().filter(|line| line.kind == LineKind::Digits) {
                for (offset, cell) in line.cells.iter().enumerate().filter(|&(offset, _)| line.digits[offset] == sizing) {
                    let column = at(line.start) + offset;
                    if let Some(cell) = cell.as_ref().filter(|_| sizing || !has_digits[column]) {
                        widths[column] = widths[column].max(cell.width);
                    }
                }
            }
            if sizing {
                has_digits = widths.iter().map(|&width| width > 0.0).collect();
            }
        }
        for width in widths.iter_mut().filter(|width| **width <= 0.0) {
            *width = style.zero_width;
        }
        let mut gap = style.gap;
        if style.fits_carries {
            // A carry above or below a column may be as wide as the column and the gap; one beside a
            // character needs the whole gap.
            let mut widest = 0.0f64;
            for line in &lines {
                for (offset, cell) in line.cells.iter().enumerate().filter(|_| line.kind == LineKind::Carries) {
                    if let Some(cell) = cell {
                        widest = widest.max(cell.width - widths[at(line.start) + offset]);
                    }
                }
                for (column, carry) in line.attached.iter().filter(|(_, carry)| carry.location != CarryLocation::N) {
                    widest = widest.max(carry.content.width - if carry.location == CarryLocation::S { widths[at(*column)] } else { 0.0 });
                }
            }
            gap += widest;
        }
        let mut lefts = vec![0.0f64; columns];
        for column in 1..columns {
            lefts[column] = lefts[column - 1] + widths[column - 1] + gap;
        }
        let width = if columns > 0 { lefts[columns - 1] + widths[columns - 1] } else { 0.0 };

        // Where each cell starts, from the last line up. A carry is centered over the character under
        // it. A digit goes where `charalign` says, and so does what is too wide for its column,
        // overflowing on the other side (3.6.1.2), except at an end of a row, where it overflows away
        // from the row: a leading sign to the left, a trailing one to the right.
        let mut origins: Vec<Vec<f64>> = vec![Vec::new(); lines.len()];
        // The character a line has in `column`, and where it starts.
        fn character<'a>(line: Option<&'a StackLine>, origins: &[f64], column: i64) -> Option<(f64, &'a MathBox)> {
            let line = line?;
            let offset = usize::try_from(column - line.start).ok()?;
            let content = line.cells.get(offset)?.as_ref().filter(|content| holds(content))?;
            Some((origins[offset], content))
        }
        for index in (0..lines.len()).rev() {
            let line = &lines[index];
            let ends = line.ends();
            let placed = line.cells.iter().enumerate().map(|(offset, content)| {
                let column = at(line.start) + offset;
                let Some(content) = content else { return lefts[column] };
                if line.kind == LineKind::Carries {
                    let below = origins.get(index + 1).and_then(|origins| character(lines.get(index + 1), origins, line.start + offset as i64));
                    return match below {
                        Some((x, below)) => x + (below.width - content.width) / 2.0,
                        None => lefts[column] + (widths[column] - content.width) / 2.0,
                    };
                }
                let align = match ends {
                    Some((leading, trailing)) if content.width > widths[column] && leading != trailing && offset == leading => 1.0,
                    Some((leading, trailing)) if content.width > widths[column] && leading != trailing && offset == trailing => 0.0,
                    _ => style.char_align,
                };
                lefts[column] + (widths[column] - content.width) * align
            });
            origins[index] = placed.collect();
        }
        // Where a carry attached to line `index` goes around the character in `column`, from the left
        // end of the line's baseline: beside it at mid-height (w, e), raised or lowered as a script
        // would be (nw, ne, sw, se), or centered under it (s).
        let carry_origin = |carry: &Carry, index: usize, column: i64| {
            let (em, content) = (lines[index].em, &carry.content);
            let (left, width, ascent, descent) = match character(Some(&lines[index]), &origins[index], column) {
                Some((x, target)) => (x, target.width, target.ascent, target.descent),
                None => (lefts[at(column)], widths[at(column)], style.digit_ascent * em, 0.0),
            };
            let x = match carry.location {
                CarryLocation::NW | CarryLocation::W | CarryLocation::SW => left - content.width,
                CarryLocation::NE | CarryLocation::E | CarryLocation::SE => left + width,
                CarryLocation::N | CarryLocation::S => left + (width - content.width) / 2.0,
            };
            let y = match carry.location {
                CarryLocation::NW | CarryLocation::NE => self.constant_at(|c| c.superscript_shift_up, em),
                CarryLocation::SW | CarryLocation::SE => -self.constant_at(|c| c.subscript_shift_down, em),
                CarryLocation::W | CarryLocation::E => (ascent - descent) / 2.0 - (content.ascent - content.descent) / 2.0,
                CarryLocation::S => -(descent.max(0.0) + 0.1 * em + content.ascent),
                CarryLocation::N => 0.0,
            };
            Point::new(x, y)
        };

        let mut stack = Stack { width, ..Stack::default() };
        let mut y = 0.0;
        let mut under_carries = false;
        for (index, line) in lines.iter().enumerate() {
            let (mut ascent, mut descent) = (0.0f64, 0.0f64);
            if line.kind == LineKind::Rule {
                // Two rules in a row are a double rule, not a thick one.
                if index > 0 && lines[index - 1].kind == LineKind::Rule {
                    y += (2.0 * line.thickness).max(0.1 * line.em);
                }
                descent = line.thickness;
            } else if line.kind == LineKind::Digits || line.annotated || line.cells.iter().flatten().any(holds) {
                ascent = style.digit_ascent * line.em;
                for cell in line.cells.iter().flatten() {
                    ascent = ascent.max(cell.ascent);
                    descent = descent.max(cell.descent);
                }
                for (column, carry) in line.attached.iter().filter(|(_, carry)| carry.location != CarryLocation::N) {
                    let at = carry_origin(carry, index, *column);
                    ascent = ascent.max(at.y + carry.content.ascent);
                    descent = descent.max(carry.content.descent - at.y);
                }
                // Digits get a fifth of an em above (half that under their carries) and stand a quarter
                // of an em above the next line, which clears a comma. Carries sit on the line they
                // annotate.
                ascent += if under_carries { 0.1 } else { 0.2 } * line.em;
                if line.kind == LineKind::Digits {
                    descent = (0.25 * line.em).max(descent + 0.1 * line.em);
                }
            }
            under_carries = line.kind == LineKind::Carries && ascent > 0.0;
            let mut band = Band { top: y, baseline: y + ascent, bottom: y + ascent + descent, left: 0.0, right: width };
            if let Some((leading, trailing)) = line.ends() {
                band.left = lefts[at(line.start) + leading];
                band.right = lefts[at(line.start) + trailing] + widths[at(line.start) + trailing];
            }
            stack.bands.push(band);
            if line.kind == LineKind::Digits {
                stack.first_digits.get_or_insert(band);
            }
            if line.kind != LineKind::Carries && !line.frame {
                stack.rows.push(band);
            }
            y = band.bottom;
        }
        stack.height = y;

        // The ends of `count` columns from the one at `start`.
        let column_ends = |start: usize, count: usize| (lefts[start], lefts[start + count - 1] + widths[start + count - 1]);
        // How far the cells `from..to` of line `index` reach: the ends of their columns, or of a cell
        // that overflows them. A background is behind all of what it is the background of.
        let cell_ends = |from: usize, to: usize, index: usize| {
            let line = &lines[index];
            let (mut left, mut right) = column_ends(at(line.start) + from, to - from);
            for offset in from..to {
                if let Some(cell) = &line.cells[offset] {
                    left = left.min(origins[index][offset]);
                    right = right.max(origins[index][offset] + cell.width);
                }
            }
            (left, right)
        };
        // A rule with no length spans the stack (3.6.7.2), which is as wide as its rows of digits are:
        // the columns, and as far past the first and the last as a sign overflows them, or the rule
        // under a sum would stop short of its sign. Carries have no width (3.6.1.1).
        let mut reach = (0.0f64, width);
        for (index, line) in lines.iter().enumerate().filter(|(_, line)| line.kind == LineKind::Digits && !line.cells.is_empty()) {
            let (left, right) = cell_ends(0, line.cells.len(), index);
            reach = (reach.0.min(left), reach.1.max(right));
        }
        // The ends of a rule. An overhang is how far it runs past the leftmost or the rightmost column
        // it spans (3.6.7.2), not past a sign that overflows that column. A rule across the stack
        // reaches such a sign as well, so it ends at whichever of the two is further out.
        let rule_ends = |line: &StackLine| {
            let (mut left, mut right) = if line.count > 0 { column_ends(at(line.start), line.count as usize) } else { (0.0, width) };
            left -= line.overhang.0;
            right += line.overhang.1;
            if line.count == 0 && !line.frame {
                // Without a sign to reach, the rule keeps to its overhang, which may shorten it.
                if reach.0 < 0.0 {
                    left = left.min(reach.0);
                }
                if reach.1 > width {
                    right = right.max(reach.1);
                }
            }
            (left, right)
        };
        // The box of the group of `count` lines from line `index`: from the top of its first line to
        // the bottom of its last, and as far each way as any of them reaches, which for a row counts
        // the carries of the group that stand beside its characters.
        let group_box = |index: usize, count: usize, bands: &[Band]| {
            let (mut left, mut right) = (f64::INFINITY, f64::NEG_INFINITY);
            for member in index..index + count {
                let inner = &lines[member];
                if inner.kind == LineKind::Rule || !inner.cells.is_empty() {
                    let span = if inner.kind == LineKind::Rule { rule_ends(inner) } else { cell_ends(0, inner.cells.len(), member) };
                    if span.0 < span.1 {
                        left = left.min(span.0);
                        right = right.max(span.1);
                    }
                }
                for (column, carry) in inner.attached.iter().filter(|(_, carry)| member > index && carry.location != CarryLocation::N && carry.content.width > 0.0) {
                    let x = carry_origin(carry, member, *column).x;
                    left = left.min(x);
                    right = right.max(x + carry.content.width);
                }
            }
            let (top, bottom) = (bands[index].top, bands[index + count - 1].bottom);
            (left < right && top < bottom).then(|| Rect::new(left, -bottom, right - left, bottom - top))
        };
        // What each line draws, for the boxes of the marked elements that have none of their own: its
        // cells and its rule, the carries beside its characters, and those by the marked `mscarries`
        // they are of.
        let marking = self.marking && lines.iter().any(|line| !line.marks.is_empty() || !line.group_marks.is_empty());
        let mut cell_inks: Vec<Vec<Option<Rect>>> = vec![Vec::new(); if marking { lines.len() } else { 0 }];
        let mut line_inks: Vec<Option<Rect>> = vec![None; cell_inks.len()];
        let mut carry_inks: Vec<Option<Rect>> = vec![None; cell_inks.len()];
        let mut owned: BTreeMap<usize, Rect> = BTreeMap::new();
        let join = |found: &mut Option<Rect>, rect: Option<Rect>| {
            if let Some(rect) = rect {
                *found = Some(found.map_or(rect, |found| found.union(&rect)));
            }
        };
        // A box placed at `x` on the baseline that is `baseline` below the stack's top, made larger to
        // cover what it draws; `None` when it draws nothing.
        let placed_ink = |content: &MathBox, x: f64, baseline: f64| {
            content.frame().map(|frame| frame.offset(x, -baseline))
        };
        let (mut backgrounds, mut groups) = (Vec::new(), Vec::new());
        for (index, line) in lines.iter().enumerate() {
            let band = stack.bands[index];
            // A group's background goes behind those of its lines.
            for &(count, color) in &line.groups {
                if let Some(rect) = group_box(index, count, &stack.bands) {
                    groups.push(Item::Rect(rect, color));
                }
            }
            if line.kind == LineKind::Rule {
                let (left, right) = rule_ends(line);
                if left < right && line.thickness > 0.0 {
                    let rect = Rect::new(left, -band.bottom, right - left, line.thickness);
                    backgrounds.extend(line.backgrounds.iter().map(|&(_, _, color)| Item::Rect(rect, color)));
                    if line.frame {
                        stack.frame = Some(stack.content.items.len());
                    } else {
                        stack.drawn.push(Rect::new(left, band.top, right - left, line.thickness));
                    }
                    stack.content.items.push(Item::Rect(rect, line.color));
                    if marking {
                        line_inks[index] = Some(rect);
                    }
                }
                continue;
            }
            // A row of carries that all stand beside the characters under them has no height to fill.
            for &(from, to, color) in line.backgrounds.iter().filter(|&&(from, to, _)| from < to && band.top < band.bottom) {
                let (left, right) = cell_ends(from, to, index);
                backgrounds.push(Item::Rect(Rect::new(left, -band.bottom, right - left, band.bottom - band.top), color));
            }
            let mut drawn: Option<Rect> = None;
            // Draws a character or a carry of the line, `raise` above its baseline.
            let mut draw = |stack: &mut Stack, content: &MathBox, x: f64, raise: f64| {
                if !holds(content) {
                    return;
                }
                stack.content.add(content, Point::new(x, raise - band.baseline));
                let rect = Rect::new(x, band.baseline - raise - content.ascent, content.width, content.height());
                drawn = Some(drawn.map_or(rect, |drawn| drawn.union(&rect)));
            };
            for (cell, &x) in line.cells.iter().zip(&origins[index]) {
                if let Some(cell) = cell {
                    draw(&mut stack, cell, x, 0.0);
                }
                if marking {
                    let ink = cell.as_ref().and_then(|cell| placed_ink(cell, x, band.baseline));
                    join(&mut line_inks[index], ink);
                    cell_inks[index].push(ink);
                }
            }
            for (column, carry) in &line.attached {
                if carry.location != CarryLocation::N {
                    let at = carry_origin(carry, index, *column);
                    draw(&mut stack, &carry.content, at.x, at.y);
                    if let Some(ink) = marking.then(|| placed_ink(&carry.content, at.x, band.baseline - at.y)).flatten() {
                        join(&mut carry_inks[index], Some(ink));
                        if let Some(owner) = carry.owner {
                            owned.entry(owner).and_modify(|found| *found = found.union(&ink)).or_insert(ink);
                        }
                    }
                }
                // A crossout strikes the character under the carry, a little past its corners.
                let Some((x, target)) = character(Some(line), &origins[index], *column).filter(|_| !carry.crossout.is_empty()) else { continue };
                let pad = 0.08 * line.em;
                let (left, right) = (x - pad, x + target.width + pad);
                let (low, high) = (-band.baseline - target.descent - pad, -band.baseline + target.ascent + pad);
                let (middle_x, middle_y) = ((left + right) / 2.0, (low + high) / 2.0);
                let mut path = Path::new();
                for (struck, from, to) in [
                    (carry.crossout.up, (left, low), (right, high)),
                    (carry.crossout.down, (left, high), (right, low)),
                    (carry.crossout.vertical, (middle_x, low), (middle_x, high)),
                    (carry.crossout.horizontal, (left, middle_y), (right, middle_y)),
                ] {
                    if struck {
                        path.move_to(Point::new(from.0, from.1));
                        path.line_to(Point::new(to.0, to.1));
                    }
                }
                stack.content.items.push(Item::Path { path, line_width: self.strike_thickness(line.em), color: carry.color, fill: false });
            }
            stack.drawn.extend(drawn);
        }
        for (index, line) in lines.iter().enumerate().filter(|_| marking) {
            let band = stack.bands[index];
            for &(from, to, element) in &line.marks {
                if line.kind == LineKind::Rule {
                    stack.content.frames.extend(line_inks[index].map(|rect| display::Frame { element, rect }));
                    continue;
                }
                // The cells' part of the line, as a background has it, once one of them draws.
                let mut ink = owned.remove(&element);
                let drawn = cell_inks[index].get(from..to).unwrap_or_default().iter().flatten().copied().reduce(|found, rect| found.union(&rect));
                if let Some(drawn) = drawn {
                    let (left, right) = cell_ends(from, to, index);
                    join(&mut ink, Some(drawn.union(&Rect::new(left, -band.bottom, right - left, band.bottom - band.top))));
                }
                stack.content.frames.extend(ink.map(|rect| display::Frame { element, rect }));
            }
            for &(count, element) in &line.group_marks {
                let mut ink = None;
                for member in index..index + count {
                    join(&mut ink, line_inks[member]);
                    join(&mut ink, carry_inks[member].filter(|_| member > index));
                }
                // A group that draws nothing has no box.
                if let Some(ink) = ink {
                    let rect = group_box(index, count, &stack.bands).map_or(ink, |rect| rect.union(&ink));
                    stack.content.frames.push(display::Frame { element, rect });
                }
            }
        }
        let behind = groups.len() + backgrounds.len();
        stack.content.items.splice(0..0, groups.into_iter().chain(backgrounds));
        stack.frame = stack.frame.map(|frame| frame + behind);
        Ok(stack)
    }

    /// The finished box: `content`, whose origin is its top-left corner, with the baseline that
    /// `align` asks for (3.6.1.2). The values are `mtable`'s: `top`, `bottom`, `center` or
    /// `baseline` (the default; both put the middle on the baseline) and `axis`, each for the whole
    /// stack or for the row whose number follows, counted from the bottom when it is negative. A
    /// row's axis is as far above its baseline as the surrounding one's, so `axis` with a row is
    /// `baseline` with it. A number that names no row is ignored, as `mtable` ignores one.
    ///
    /// Whether an `msline` is a row the specification does not say: the children of a stack
    /// "represent rows", and an `msline` "a line separating rows". It counts here, as W3C's test
    /// suite has it, where `baseline 2` and `baseline -4` name one row of a stack of two numbers and
    /// three lines.
    ///
    /// The specification leaves what overflows a column out of the stack's size (3.6.1.1). A host
    /// clips to the formula's box, so this box grows to cover it.
    fn aligned_stack(&self, content: &MathBox, width: f64, height: f64, rows: &[Band], node: &Node, context: &Context) -> MathBox {
        let align = node.attributes.get("align").map_or_else(String::new, |value| value.to_lowercase());
        let mut parts = align.split_whitespace();
        let alignment = parts.next().unwrap_or("baseline");
        let row = parts.next().and_then(|number| number.parse::<i64>().ok()).and_then(|number| {
            let index = if number > 0 { number - 1 } else { number.checked_add(rows.len() as i64)? };
            rows.get(usize::try_from(index).ok()?).filter(|_| number != 0)
        });
        let ascent = match (row, alignment) {
            (Some(row), "top") => row.top,
            (Some(row), "bottom") => row.bottom,
            (Some(row), "center") => (row.top + row.bottom) / 2.0,
            (Some(row), _) => row.baseline,
            (None, "top") => 0.0,
            (None, "bottom") => height,
            (None, "axis") => height / 2.0 + self.constant(|c| c.axis_height, context),
            (None, _) => height / 2.0,
        };
        let ink = content.ink().map_or_else(Rect::default, |ink| ink.offset(0.0, ascent));
        let left = (-ink.x).max(0.0);
        let mut result = MathBox::new((width + left).max(ink.max_x() + left), ascent.max(ink.max_y()), (height - ascent).max(-ink.y));
        result.add(content, Point::new(left, ascent));
        result
    }

    /// The divisor or the result as a stack of its own; `None` for `none`.
    fn division_part(&mut self, child: &Node, style: &StackStyle, context: &Context, depth: usize) -> Result<Option<Stack>, Error> {
        if child.name == "none" {
            self.visit(depth + 1)?;
            return Ok(None);
        }
        let mut lines = Vec::new();
        self.collect(std::slice::from_ref(child), 0, 0, style, context, depth + STACK_DEPTH, &mut lines)?;
        self.arrange(lines, style).map(Some)
    }

    /// `mlongdiv` (3.6.2): a divisor and a result around the stack of the dividend and the work
    /// under it. Where the result goes above the dividend it is a row of that stack, so their digits
    /// share columns; elsewhere it and the divisor are stacks of their own, level with the dividend
    /// or stacked beside it. The specification names ten notations and shows one figure of each
    /// (3.6.8.3); the proportions here are the Swift engine's, and so is moving a divisor or a
    /// result that would be drawn over the work, which 3.6.2.1 leaves open.
    fn long_division(&mut self, node: &Node, context: &Context, depth: usize) -> Result<MathBox, Error> {
        if node.children.len() < 2 {
            return Err(Error::InvalidMarkup(node.name.clone()));
        }
        let style = self.stack_style(node, context);
        let form = LongDivision::of(node);
        let (em, color) = (context.font_size, context.color);
        let rule = self.constant(|c| c.fraction_rule_thickness, context);
        let pad = 0.2 * em;
        let divisor = self.division_part(&node.children[0], &style, context, depth)?;
        let (divisor_width, divisor_height) = divisor.as_ref().map_or((0.0, 0.0), |part| (part.width, part.height));
        let mut result = None;
        let mut lines = Vec::new();
        // Above the dividend, the result is the first of the stack's rows, and the bar under it is a
        // rule of the stack that runs on to meet the rest of the frame.
        let mut bar = None;
        let mut left = 0.0;
        if form.has_result_on_top() {
            if node.children[1].name != "none" {
                self.collect(&node.children[1..2], 0, 0, &style, context, depth + STACK_DEPTH, &mut lines)?;
            }
            if lines.is_empty() {
                self.visit(depth + 1)?;
            }
            let mut line = StackLine::new(LineKind::Rule, em, color);
            line.thickness = rule;
            line.frame = true;
            match form {
                LongDivision::LeftTop => {
                    left = if divisor.is_some() { divisor_width + 0.1 * em } else { 0.0 } + 0.3 * em + rule;
                    line.overhang.0 = 0.3 * em + rule;
                }
                LongDivision::StackedLeftLineTop => {
                    left = pad + divisor_width + pad + rule + pad;
                    line.overhang.0 = rule + pad;
                }
                _ => line.overhang.1 = 2.0 * pad + rule + pad + divisor_width + pad,
            }
            bar = Some(lines.len());
            lines.push(line);
        } else {
            result = self.division_part(&node.children[1], &style, context, depth)?;
        }
        self.collect(&node.children[2..], 0, 0, &style, context, depth + STACK_DEPTH, &mut lines)?;
        // The dividend is the first row of digits. Without one, an empty row keeps the frame.
        let work = bar.map_or(0, |bar| bar + 1);
        let dividend = match lines[work..].iter().position(|line| line.kind == LineKind::Digits) {
            Some(index) => work + index,
            None => {
                lines.push(StackLine::new(LineKind::Digits, em, color));
                lines.len() - 1
            }
        };
        let mut stack = self.arrange(lines, &style)?;
        let row = stack.bands[dividend];
        let bar_top = bar.map_or(0.0, |bar| stack.bands[bar].top);
        let (result_width, result_height) = result.as_ref().map_or((0.0, 0.0), |part| (part.width, part.height));

        // Everything is placed y down from the top of the dividend's stack, then moved so that the top
        // of the whole is at 0.
        let mut frame = Frame { content: MathBox::default(), placed: Vec::new(), top: 0.0, bottom: stack.height, right: 0.0, rule, color };
        // What precedes the dividend once something that follows it may move.
        let mut before = MathBox::default();
        // The top of a part whose first row shares the dividend's baseline.
        let level = |part: &Option<Stack>| row.baseline - part.as_ref().map_or(0.0, |part| part.first_digits.map_or(part.height, |row| row.baseline));
        let divisor_top = level(&divisor);
        // The line under the divisor: below the dividend's row, and below the divisor.
        let under = row.bottom.max(divisor_top + divisor_height);
        match form {
            LongDivision::LeftTop => {
                // divisor ) dividend, under a bar that carries the result.
                frame.place(divisor.as_ref(), 0.0, divisor_top);
                let (x, bar_y) = (left - 0.3 * em - rule / 2.0, bar_top + rule / 2.0);
                let mut path = Path::new();
                path.move_to(Point::new(x, -bar_y));
                path.quad_to(Point::new(x + 0.35 * em, -(bar_y + row.bottom) / 2.0), Point::new(x, -row.bottom));
                let bounds = path.bounds().unwrap_or_default();
                frame.placed.push(Rect::new(bounds.x - rule / 2.0, -bounds.max_y() - rule / 2.0, bounds.width + rule, bounds.height + rule));
                frame.content.items.push(Item::Path { path, line_width: rule, color, fill: false });
                frame.bottom = frame.bottom.max(row.bottom + rule / 2.0);
                let distance = frame.clearance(&stack, left, true, 0.3 * em);
                left += distance;
                stack.extend_bar(distance, 0.0);
            }
            LongDivision::StackedLeftLineTop => {
                // The divisor, underlined, left of a bar that turns down into a line before the
                // dividend; the result above the bar.
                let x = left - pad - rule;
                frame.place(divisor.as_ref(), pad, divisor_top);
                frame.horizontal(0.0, x + rule, under);
                frame.vertical(x, bar_top, under + rule);
                let distance = frame.clearance(&stack, left, true, pad);
                left += distance;
                stack.extend_bar(distance, 0.0);
            }
            LongDivision::RightTop => {
                // The result over a bar; under it the dividend, then the divisor in a corner of the bar,
                // a line before it and a line below it.
                let x = stack.width + 2.0 * pad;
                frame.place(divisor.as_ref(), x + rule + pad, divisor_top);
                frame.vertical(x, bar_top, under + rule);
                frame.horizontal(x, x + rule + pad + divisor_width + pad, under);
                let distance = frame.clear(&stack, left, 2.0 * pad);
                stack.extend_bar(0.0, distance);
            }
            LongDivision::StackedRightRight | LongDivision::MediumStackedRightRight | LongDivision::ShortStackedRightRight => {
                // The dividend, a vertical line, then the divisor over a line over the result. The
                // vertical line runs the height of the work, of the divisor and result, or of the
                // divisor alone, which then stands right after the dividend with the work free to run on
                // under it, or after the work beside it where that reaches past the dividend.
                let x = if form == LongDivision::ShortStackedRightRight { row.right } else { stack.width } + pad;
                frame.place(divisor.as_ref(), x + rule + pad, divisor_top);
                frame.horizontal(x, x + rule + pad + divisor_width.max(result_width) + pad, under);
                frame.place(result.as_ref(), x + rule + pad, under + rule);
                let result_bottom = under + rule + result_height;
                match form {
                    LongDivision::StackedRightRight => frame.vertical(x, divisor_top.min(0.0), stack.height.max(result_bottom)),
                    LongDivision::MediumStackedRightRight => frame.vertical(x, row.top.min(divisor_top), result_bottom),
                    _ => frame.vertical(x, row.top.min(divisor_top), under + rule),
                }
                frame.clear(&stack, left, pad);
            }
            LongDivision::StackedLeftLeft => {
                // The same, mirrored: divisor over result, flush against the line, then the dividend.
                let x = pad + divisor_width.max(result_width) + pad;
                left = x + rule + pad;
                frame.place(divisor.as_ref(), x - pad - divisor_width, divisor_top);
                frame.horizontal(0.0, x, under);
                frame.place(result.as_ref(), x - pad - result_width, under + rule);
                frame.vertical(x, divisor_top.min(0.0), stack.height.max(under + rule + result_height));
                left += frame.clearance(&stack, left, true, pad);
            }
            LongDivision::LeftSlashRight | LongDivision::LeftParenRight | LongDivision::ColonRightEqualsRight => {
                // One line: divisor / dividend \ result, divisor ) dividend ( result, or
                // dividend : divisor = result. The signs go around the dividend's own digits, and the
                // work hangs under it, wherever it reaches. That is under everything on the line unless a
                // divisor or a result is taller than a row: then what is on its side of the dividend
                // moves away from it to clear the work.
                let space = 0.25 * em;
                let mut sign_context = context.clone();
                // Separators belong to this physical frame, not to a bidirectional operand.
                sign_context.direction = BaseDirection::LeftToRight;
                let mut sign = |frame: &mut Frame, text: &str, x: f64| {
                    let glyph = self.text_box(text, &sign_context).0;
                    frame.content.add(&glyph, Point::new(x, -row.baseline));
                    frame.placed.push(Rect::new(x, row.baseline - glyph.ascent, glyph.width, glyph.height()));
                    frame.top = frame.top.min(row.baseline - glyph.ascent);
                    frame.bottom = frame.bottom.max(row.baseline + glyph.descent);
                    x + glyph.width + space
                };
                let side = |frame: &mut Frame, part: &Option<Stack>, x: f64| {
                    frame.place(part.as_ref(), x, level(part));
                    part.as_ref().map_or(x, |part| x + part.width + space)
                };
                let mut x;
                if form == LongDivision::ColonRightEqualsRight {
                    x = sign(&mut frame, ":", row.right + space);
                    x = side(&mut frame, &divisor, x);
                    x = sign(&mut frame, "=", x);
                    x = side(&mut frame, &result, x);
                } else {
                    let (open, close) = if form == LongDivision::LeftSlashRight { ("/", "\\") } else { (")", "(") };
                    x = side(&mut frame, &divisor, 0.0);
                    x = sign(&mut frame, open, x);
                    // What precedes the dividend stays where it is, and its stack starts further right.
                    left = x - row.left;
                    let distance = frame.clearance(&stack, left, true, space);
                    left += distance;
                    x += row.right - row.left + space + distance;
                    // From here on, what is placed follows the dividend.
                    before = std::mem::take(&mut frame.content);
                    frame.placed.clear();
                    x = sign(&mut frame, close, x);
                    x = side(&mut frame, &result, x);
                }
                frame.right = frame.right.max(x - space);
                frame.clear(&stack, left, space);
            }
        }
        // Work that reaches left of the dividend, under the divisor, may start before it.
        let shift = (-left).max(0.0);
        let mut content = MathBox::default();
        content.add(&before, Point::new(shift, frame.top));
        content.add(&frame.content, Point::new(shift, frame.top));
        content.add(&stack.content, Point::new(left + shift, frame.top));
        let rows: Vec<Band> = stack.rows.iter().map(|row| row.moved(-frame.top)).collect();
        Ok(self.aligned_stack(&content, frame.right.max(left + stack.width) + shift, frame.bottom - frame.top, &rows, node, context))
    }
}
