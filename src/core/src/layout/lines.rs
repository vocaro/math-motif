//! What line breaking keeps of a laid-out formula (MathML 3, 3.1.7). A formula is first laid out unbroken, so every operator has its form,
//! spacing and stretched size. Each row keeps its children apart on its box ([`BreakableRow`]),
//! and [`super::paragraph::Paragraph`] flattens rows nested in rows into one sequence of units
//! that never part.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::align::{AlignmentEvent, AlignmentKind, alignment_mark, mark_neighbor, takes_right_edge};
use super::logical::{TextSlice, TextWork};
use super::{Context, Embellishment, Engine, Fill, MathBox, Stretch};
use crate::display::{Color, Item};
use crate::geometry::{Point, Rect};
use crate::error::Error;
use crate::length::{Length, Unit};
use crate::mathml::Node;
use crate::operator::{self, BreakClass, Flags, Form};

/// `linebreak` on an `mo` (MathML 3, 3.2.5.2.2) or an `mspace` (3.2.7.2).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Linebreak {
    /// A line breaks here where the breaking of the whole formula finds it best.
    Auto,
    /// A line always breaks here.
    Newline,
    /// No line breaks here.
    Nobreak,
    /// A better place to break than `auto` makes it.
    Goodbreak,
    /// A worse place to break than `auto` makes it.
    Badbreak,
}

impl Linebreak {
    fn parse(value: &str) -> Option<Linebreak> {
        match value {
            "auto" => Some(Linebreak::Auto),
            // MathML 2's `indentingnewline` now means `newline` (MathML 3, 3.2.7.2).
            "newline" | "indentingnewline" => Some(Linebreak::Newline),
            "nobreak" => Some(Linebreak::Nobreak),
            "goodbreak" => Some(Linebreak::Goodbreak),
            "badbreak" => Some(Linebreak::Badbreak),
            _ => None,
        }
    }
}

/// `linebreakstyle`: where the operator goes that a line breaks at. The operator dictionary sets
/// it, to `after` for its three separators and to `before` for everything else.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum LinebreakStyle {
    /// The operator starts the new line.
    Before,
    /// The operator ends the line that breaks.
    After,
    /// The operator ends the line that breaks and starts the new one.
    Duplicate,
}

impl LinebreakStyle {
    fn parse(value: &str) -> Option<LinebreakStyle> {
        match value {
            "before" => Some(LinebreakStyle::Before),
            "after" => Some(LinebreakStyle::After),
            "duplicate" => Some(LinebreakStyle::Duplicate),
            _ => None,
        }
    }
}

/// `indentalign` (MathML 3, 3.2.5.2.3).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum IndentAlign {
    /// The engine's own alignment and indentation.
    Auto,
    /// The line starts at the left edge.
    Left,
    /// The line is centered.
    Center,
    /// The line ends at the right edge.
    Right,
    /// The line starts at the element that `indenttarget` names by its `id`. Where that element is
    /// on no row above, this is `auto`.
    Id,
}

impl IndentAlign {
    fn parse(value: &str) -> Option<IndentAlign> {
        match value {
            "auto" => Some(IndentAlign::Auto),
            "left" => Some(IndentAlign::Left),
            "center" => Some(IndentAlign::Center),
            "right" => Some(IndentAlign::Right),
            "id" => Some(IndentAlign::Id),
            _ => None,
        }
    }
}

/// A length that may be a share of something known only once lines break: `indentshift="10%"` is
/// of the line's width, `lineleading="150%"` of the font's leading.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(crate) struct LineLength {
    /// The fixed part, in points.
    pub points: f64,
    /// The share of the whole to add to it: 0.1 for `10%`.
    pub fraction: f64,
}

impl LineLength {
    /// The length in points when the whole is `whole` points. A whole that is not finite adds
    /// nothing.
    pub(crate) fn resolve(&self, whole: f64) -> f64 {
        self.points + if whole.is_finite() { self.fraction * whole } else { 0.0 }
    }
}

/// The line-breaking and indentation attributes in effect at an element, read at the `mo` or
/// `mspace` a line breaks at and inherited from `mstyle` and `math` (MathML 3, 3.1.7.1).
/// `linebreak` on an `mstyle` changes the default for everything within it, so
/// `linebreak="nobreak"` there keeps what it holds on one line.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct LineStyle {
    /// `linebreak`.
    pub linebreak: Linebreak,
    /// `None` is the default: before an operator, after a separator.
    pub style: Option<LinebreakStyle>,
    /// `infixlinebreakstyle`, for operators that set no style of their own.
    pub infix_style: Option<LinebreakStyle>,
    /// `linebreakmultchar` when it is visible: what an invisible times becomes where a line breaks at it.
    pub multiplication: Option<String>,
    /// `lineleading`: the gap under a broken line, by default the font's whole `mathLeading`.
    pub leading: LineLength,
    /// `indentalign`.
    pub align: IndentAlign,
    /// `indentalignfirst`; `None` is `indentalign`, its default.
    pub align_first: Option<IndentAlign>,
    /// `indentalignlast`; `None` is `indentalign`, its default.
    pub align_last: Option<IndentAlign>,
    /// `indentshift`; `None` is unset: no shift, and under `indentalign="auto"` the engine's own indentation.
    pub shift: Option<LineLength>,
    /// `indentshiftfirst`; `None` is `indentshift`, its default.
    pub shift_first: Option<LineLength>,
    /// `indentshiftlast`; `None` is `indentshift`, its default.
    pub shift_last: Option<LineLength>,
    /// `indenttarget`: the `id` of the element that `indentalign="id"` aligns to.
    pub target: Option<String>,
}

impl Default for LineStyle {
    fn default() -> Self {
        LineStyle {
            linebreak: Linebreak::Auto,
            style: None,
            infix_style: None,
            multiplication: None,
            leading: LineLength { points: 0.0, fraction: 1.0 },
            align: IndentAlign::Auto,
            align_first: None,
            align_last: None,
            shift: None,
            shift_first: None,
            shift_last: None,
            target: None,
        }
    }
}

const STYLE_ELEMENTS: [&str; 4] = ["math", "mstyle", "mo", "mspace"];
const STYLE_ATTRIBUTES: [&str; 12] = [
    "linebreak",
    "linebreakstyle",
    "infixlinebreakstyle",
    "linebreakmultchar",
    "lineleading",
    "indentalign",
    "indentalignfirst",
    "indentalignlast",
    "indentshift",
    "indentshiftfirst",
    "indentshiftlast",
    "indenttarget",
];

impl LineStyle {
    /// Applies an element's attributes. Lengths resolve against its `em` and `ex`, except shares of
    /// the line's width, which wait for it. A value that does not parse changes nothing.
    fn apply(&mut self, attributes: &BTreeMap<String, String>, em: f64, ex: f64) {
        let text = |name: &str| attributes.get(name).map(|value| value.trim().to_string());
        let keyword = |name: &str| text(name).map(|value| value.to_lowercase());
        let length = |name: &str| -> Option<LineLength> {
            let length = Length::parse(attributes.get(name)?)?;
            match length.unit {
                Unit::Percent | Unit::Multiple => Some(LineLength { points: 0.0, fraction: length.value }),
                _ => length.resolve(em, ex, None, None).map(|points| LineLength { points, fraction: 0.0 }),
            }
        };
        if let Some(value) = keyword("linebreak") {
            self.linebreak = Linebreak::parse(&value).unwrap_or(self.linebreak);
        }
        if let Some(value) = keyword("linebreakstyle") {
            self.style = if value == "infixlinebreakstyle" { None } else { LinebreakStyle::parse(&value).or(self.style) };
        }
        if let Some(value) = keyword("infixlinebreakstyle") {
            self.infix_style = LinebreakStyle::parse(&value).or(self.infix_style);
        }
        if let Some(value) = text("linebreakmultchar") {
            self.multiplication = if value.is_empty() || value == "\u{2062}" { None } else { Some(value) };
        }
        if let Some(value) = length("lineleading") {
            self.leading = value;
        }
        if let Some(value) = keyword("indentalign") {
            self.align = IndentAlign::parse(&value).unwrap_or(self.align);
        }
        if let Some(value) = keyword("indentalignfirst") {
            self.align_first = if value == "indentalign" { None } else { IndentAlign::parse(&value).or(self.align_first) };
        }
        if let Some(value) = keyword("indentalignlast") {
            self.align_last = if value == "indentalign" { None } else { IndentAlign::parse(&value).or(self.align_last) };
        }
        if let Some(value) = length("indentshift") {
            self.shift = Some(value);
        }
        if let Some(value) = keyword("indentshiftfirst") {
            self.shift_first = if value == "indentshift" { None } else { length("indentshiftfirst").or(self.shift_first) };
        }
        if let Some(value) = keyword("indentshiftlast") {
            self.shift_last = if value == "indentshift" { None } else { length("indentshiftlast").or(self.shift_last) };
        }
        if let Some(value) = text("indenttarget") {
            self.target = if value.is_empty() { None } else { Some(value) };
        }
    }
}

/// What line breaking knows about one `mo`, `mspace` or space in an `mtext`.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct BreakPoint {
    /// How willingly a line breaks here.
    pub kind: BreakClass,
    /// Its `linebreak`.
    pub linebreak: Linebreak,
    /// Where it goes when a line breaks at it.
    pub position: LinebreakStyle,
    /// Whether it is U+2062 INVISIBLE TIMES, which `linebreakmultchar` may show where a line breaks.
    pub invisible_times: bool,
    /// An operator that holds what follows it (an opening fence, a sign, a large operator): no
    /// line breaks after it.
    pub opens: bool,
    /// An operator that holds what precedes it (a closing fence, a factorial): no line breaks
    /// before it.
    pub closes: bool,
    /// The line-breaking and indentation attributes in effect at it.
    pub style: Arc<LineStyle>,
}

impl BreakPoint {
    pub(crate) fn new(kind: BreakClass, linebreak: Linebreak, style: Arc<LineStyle>) -> Self {
        BreakPoint { kind, linebreak, position: LinebreakStyle::Before, invisible_times: false, opens: false, closes: false, style }
    }

    /// An `mo` drawn as `text`, where `style` is in effect. Its class is its dictionary entry's,
    /// and so is what it is: a "+" that is a sign has the prefix entry and no class, and a "(" in
    /// the middle of a row, formally infix, is still an opening fence. A line breaks before an
    /// operator, as "+ c" starts a line in print, but after a separator.
    pub(crate) fn operator(text: &str, entry: operator::Entry, form: Form, flags: Flags, style: &Arc<LineStyle>) -> Self {
        let separator = flags.contains(Flags::SEPARATOR);
        let fence = flags.contains(Flags::FENCE);
        let listed = operator::listed_form(text, form).unwrap_or(form);
        let kind = if separator && entry.break_class == BreakClass::None {
            BreakClass::Separator
        } else if fence {
            BreakClass::None
        } else {
            entry.break_class
        };
        let position = style.style.unwrap_or(if separator { LinebreakStyle::After } else { style.infix_style.unwrap_or(LinebreakStyle::Before) });
        BreakPoint {
            kind,
            linebreak: style.linebreak,
            position,
            invisible_times: text == "\u{2062}",
            opens: listed == Form::Prefix || fence && form == Form::Prefix,
            closes: listed == Form::Postfix || fence && form == Form::Postfix,
            style: style.clone(),
        }
    }
}

/// One child of a [`BreakableRow`], with its place in the row.
#[derive(Clone, Debug)]
pub(crate) struct RowChild {
    /// The child as laid out.
    pub content: MathBox,
    /// Distance along the row's progression, after the leading space. Right to left, the child's
    /// physical left edge is the row's width less `x` and its own width.
    pub x: f64,
    /// What a line may do at the child, when it is an operator or a space.
    pub point: Option<Arc<BreakPoint>>,
    /// A binary operator that is a sign here (TeX's rule 5): no line breaks before a sign.
    pub unary: bool,
    /// Held to the child before it, as a script is to its base: no line breaks between them.
    pub attached: bool,
    /// The element's `id`, which an `indenttarget` may name.
    pub id: Option<String>,
    /// What the space before a word draws, and where from the word's start: only while the row also
    /// has the word before it.
    pub space: Option<Arc<(MathBox, f64)>>,
    /// The text the word is, when the words of one line must be shaped together.
    pub(crate) slice: Option<TextSlice>,
}

impl RowChild {
    pub(crate) fn new(content: MathBox, x: f64) -> Self {
        RowChild { content, x, point: None, unary: false, attached: false, id: None, space: None, slice: None }
    }
}

/// What a row keeps on its box so that a line can break inside it: its children, apart, each
/// with its place in the row.
#[derive(Clone, Debug)]
pub(crate) struct BreakableRow {
    /// The children, in the order the row progresses.
    pub children: Vec<RowChild>,
    /// Whether the row progresses right to left.
    pub right_to_left: bool,
    /// The width of the unbroken row.
    pub width: f64,
    /// By child index, the child with a sign in place of the invisible times that is its operator, where
    /// `linebreakmultchar` asks for one.
    pub visible: BTreeMap<usize, MathBox>,
    /// Whether the row is an `mtext`'s words.
    pub text: bool,
    /// What building lines of those words may still spend.
    pub(crate) work: Option<Arc<TextWork>>,
    /// How many items the row's box drew when it was built. A drawing added later (a background)
    /// makes the box one unit.
    pub item_count: usize,
    /// An embellished operator: breaking at it is no deeper than breaking at a bare `mo`.
    pub operator: bool,
    /// Whether a `linebreak="newline"` is somewhere in the row: it then breaks whatever the width.
    pub forced: bool,
    /// Whether the row is more than one thing, itself or the one row it wraps.
    pub several: bool,
    /// The font size at the row, in points.
    pub font_size: f64,
    /// Whether the row is in display style.
    pub display: bool,
    /// The line-breaking and indentation attributes in effect at the row.
    pub style: Arc<LineStyle>,
    /// A wrapper's recipe: the row is its content, rebuilt around each part on a row of its own.
    pub fragment: Option<Arc<RowFragment>>,
}

/// How a wrapper that decorates or moves its content (a background, `mpadded`, `merror`, an
/// under- or overscript on a row) is built again around the part of its content on one row.
#[derive(Clone, Debug)]
pub(crate) struct RowFragment {
    /// The wrapper's room before its content in the unbroken row.
    pub leading: f64,
    /// The wrapper's room after its content in the unbroken row.
    pub trailing: f64,
    /// Which wrapper it is, with what building it again needs.
    pub kind: FragmentKind,
}

/// The wrappers a row may break inside.
#[derive(Clone, Debug)]
pub(crate) enum FragmentKind {
    /// A `mathbackground`.
    Background(Fill),
    /// An `mpadded`.
    Padded {
        /// The `mpadded` element, for its attributes.
        node: Node,
        /// The context it was laid out in.
        context: Context,
    },
    /// An `merror`'s frame.
    Error {
        /// The width of the frame's line.
        stroke: f64,
        /// The room between the content and the outside of the frame, on each side.
        pad: f64,
    },
    /// An under- or overscript on a row: the annotations as laid out, those that stretch laid out
    /// again to each part's width.
    UnderOver(Box<UnderOverParts>),
}

/// The physical side on which `align` sets the base and its under- and overscripts flush, in either
/// direction. They are centered without one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum FlushSide {
    /// `align="left"`.
    Left,
    /// `align="right"`.
    Right,
}

impl FlushSide {
    /// `align`'s side; `center`, the default, and an invalid value have none.
    pub(crate) fn of(node: &Node) -> Option<Self> {
        match node.attributes.get("align").map(|value| value.trim().to_ascii_lowercase()).as_deref() {
            Some("left") => Some(Self::Left),
            Some("right") => Some(Self::Right),
            _ => None,
        }
    }

    /// The room before a base `base` wide in an under- or overscript `width` wide, in the order
    /// rows progress: from the right in a right-to-left formula.
    pub(crate) fn leading(flush: Option<Self>, width: f64, base: f64, context: &Context) -> f64 {
        match flush {
            None => (width - base) / 2.0,
            Some(side) if (side == Self::Right) != context.right_to_left => width - base,
            Some(_) => 0.0,
        }
    }
}

/// What an under- or overscript keeps to rebuild itself around part of its base. Each array has the
/// base first, then the underscript, then the overscript.
#[derive(Clone, Debug)]
pub(crate) struct UnderOverParts {
    /// The elements; `None` for a script the element does not have.
    pub nodes: [Option<Node>; 3],
    /// The context each is laid out in.
    pub contexts: [Context; 3],
    /// Each as laid out for the whole base.
    pub boxes: [Option<MathBox>; 3],
    /// Whether each stretches to the width of the others.
    pub stretchy: [bool; 3],
    /// The context of the element itself.
    pub context: Context,
    /// The properties of the operator at the core of the base.
    pub core_flags: Flags,
    /// Whether the overscript is an accent.
    pub accent: bool,
    /// Whether the underscript is an accent.
    pub accent_under: bool,
    /// The side `align` sets the three flush on; `None` centers them.
    pub flush: Option<FlushSide>,
}

impl BreakableRow {
    pub(crate) fn new(children: Vec<RowChild>, item_count: usize, width: f64, context: &Context) -> Self {
        let forced = children.iter().any(|child| {
            child.point.as_ref().is_some_and(|point| point.linebreak == Linebreak::Newline) || child.content.row.as_ref().is_some_and(|row| row.forced)
        });
        let several = children.len() > 1 || children.first().and_then(|child| child.content.row.as_ref()).is_some_and(|row| row.several);
        BreakableRow {
            children,
            right_to_left: context.right_to_left,
            width,
            visible: BTreeMap::new(),
            text: false,
            work: None,
            item_count,
            operator: false,
            forced,
            several,
            font_size: context.font_size,
            display: context.display,
            style: context.lines.clone(),
            fragment: None,
        }
    }
}

/// How to lay a stretched fence out again at another size: when a bracket pair ends up on one
/// row, it covers that row rather than the whole formula.
#[derive(Clone, Debug)]
pub(crate) struct FenceLayout {
    /// The fence's element.
    pub node: Node,
    /// The context it was laid out in.
    pub context: Context,
    /// The form its place in its row gave it, if it gave one.
    pub form: Option<Form>,
    /// The parts that wrapped while the fence was laid out, by their index among those of the
    /// layout pass, so that it wraps again as it did.
    pub wrap_parts: std::ops::Range<usize>,
    /// The budgets that single parts had in place of `wrap_width`, by the same index.
    pub wrap_overrides: std::collections::HashMap<usize, f64>,
    /// The width lines broke to.
    pub line_width: f64,
    /// The width a part wrapped its content to stay within.
    pub wrap_width: f64,
}

/// An `mtext`'s words, parted at U+0020 spaces: each word's box and where it
/// starts. Spaces at the text's edges stay with the words beside them.
#[derive(Clone, Debug)]
pub(crate) struct Words {
    /// The words, in the order of the text.
    pub words: Vec<Word>,
    /// The token's line style: `linebreak` there may keep it whole.
    pub style: Arc<LineStyle>,
    /// How many items the token's box drew: a background added later makes it one unit.
    pub item_count: usize,
    pub(crate) work: Arc<TextWork>,
}

/// One word of an `mtext`.
#[derive(Clone, Debug)]
pub(crate) struct Word {
    /// The word as shaped.
    pub content: MathBox,
    /// From the start of the text.
    pub x: f64,
    /// What the space before it draws, when it is on an `mglyph`'s `mathbackground`, and where from
    /// the word's start.
    pub space: Option<Arc<(MathBox, f64)>>,
    /// The text it is, when the words of one line must be shaped together.
    pub(crate) slice: Option<TextSlice>,
}

impl Engine<'_> {
    /// The line-breaking attributes of `node` join the context its content inherits, on the
    /// elements that may carry them.
    pub(crate) fn inherit_line_style(&self, node: &Node, context: &mut Context) {
        if !STYLE_ELEMENTS.contains(&node.name.as_str()) || !node.attributes.keys().any(|name| STYLE_ATTRIBUTES.contains(&name.as_str())) {
            return;
        }
        let ex = self.x_height(context);
        Arc::make_mut(&mut context.lines).apply(&node.attributes, context.font_size, ex);
    }

    /// The structure a row leaves on its box: each child with its place, what a line may do at
    /// it, and for an `mtext` its words.
    pub(crate) fn breakable_row(
        &mut self,
        children: &[Node],
        boxes: &[MathBox],
        offsets: &[f64],
        unary: &[bool],
        result: &MathBox,
        context: &Context,
    ) -> BreakableRow {
        let mut items = Vec::with_capacity(children.len());
        let mut visible = BTreeMap::new();
        // Line breaking may move a mark from the element whose edge it takes: both remember it.
        let mut targets: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        let mut mark_targets: BTreeMap<usize, usize> = BTreeMap::new();
        if context.track_alignment {
            for (index, child) in children.iter().enumerate() {
                let Some(mark) = alignment_mark(child) else { continue };
                if let Some(neighbor) = mark_neighbor(index, takes_right_edge(mark), context.right_to_left, children.len()) {
                    let target = self.next_alignment_order();
                    targets.entry(neighbor).or_default().push(target);
                    mark_targets.insert(index, target);
                }
            }
        }
        let placed_marks: std::collections::HashMap<usize, f64> =
            if mark_targets.is_empty() { Default::default() } else { result.alignment.iter().filter(|event| event.identity != 0).map(|event| (event.identity, event.x)).collect() };
        for (index, child) in children.iter().enumerate() {
            let mut content = boxes[index].clone();
            if let Some(shown) = content.shown.take() {
                visible.insert(index, Arc::unwrap_or_clone(shown));
            }
            let point = content.op.as_ref().and_then(|op| op.break_point.clone());
            let mut item = RowChild { content, x: offsets[index], point, unary: unary[index], attached: false, id: child.attributes.get("id").cloned(), space: None, slice: None };
            item.content.alignment_targets.extend(targets.remove(&index).unwrap_or_default());
            if let Some(mark) = alignment_mark(child).filter(|_| context.track_alignment) {
                // The row put the mark at its neighbor's edge. Keep it there, not at its empty box.
                let left = if context.right_to_left { result.width - offsets[index] - item.content.width } else { offsets[index] };
                for event in item.content.alignment.iter_mut().filter(|event| event.identity != 0) {
                    if let Some(placed) = placed_marks.get(&event.identity) {
                        event.x = placed - left;
                        event.target = mark_targets.get(&index).copied();
                        event.target_edge_right = takes_right_edge(mark);
                    }
                }
            }
            match child.name.as_str() {
                "mspace" => {
                    item.point = self.space_break(child, context);
                    // A space that is only a place to break moves to the new row, and is no part of
                    // the group before it.
                    if item.point.is_some() && item.content.width == 0.0 && item.content.ascent == 0.0 && item.content.descent == 0.0 {
                        item.content.alignment.retain(|event| !event.is_extent());
                    }
                }
                "mtext" => {
                    if item.content.row.is_none() {
                        if let Some(words) = item.content.words.clone() {
                            item.content.row = words_row(&item.content, &words, context).map(Arc::new);
                        }
                    }
                }
                _ => {}
            }
            items.push(item);
        }
        let mut row = BreakableRow::new(items, result.items.len(), result.width, context);
        row.visible = visible;
        row.operator = result.op.is_some();
        row
    }

    /// `node`, an `mo` laid out as `operator`, as the sign that `linebreakmultchar` shows in its place where
    /// a line breaks; `None` unless it is an invisible times with one.
    pub(crate) fn shown_sign(&mut self, node: &Node, operator: &MathBox, context: &Context) -> Result<Option<Arc<MathBox>>, Error> {
        let Some(point) = operator.op.as_ref().and_then(|op| op.break_point.as_ref()).filter(|point| point.invisible_times) else { return Ok(None) };
        let Some(text) = &point.style.multiplication else { return Ok(None) };
        self.count_nodes(1)?;
        Ok(Some(Arc::new(self.operator(&shown_operator(node, text), context, Embellishment::form(Form::Infix))?)))
    }

    /// An `mspace` is a place to break when its `linebreak` says so and it has no size: the
    /// attribute "should be ignored if any dimensional attribute is set" (MathML 3, 3.2.7.2).
    fn space_break(&self, node: &Node, context: &Context) -> Option<Arc<BreakPoint>> {
        if ["width", "height", "depth"].iter().any(|name| node.attributes.contains_key(*name)) {
            return None;
        }
        let style = self.inherit(node, context).lines;
        if matches!(style.linebreak, Linebreak::Auto | Linebreak::Nobreak) {
            return None;
        }
        Some(Arc::new(BreakPoint::new(BreakClass::None, style.linebreak, style)))
    }
}

/// `operator`, an invisible times, as the sign `text`: the same element, so drawn in its style. Its spaces
/// are not the sign's, since they were set for an operator that is not seen.
fn shown_operator(operator: &Node, text: &str) -> Node {
    let mut shown = Node::new("mo").with_text(text);
    shown.attributes = operator.attributes.clone();
    // Nor is its text the sign.
    for name in ["lspace", "rspace", crate::defaults::TEXT] {
        shown.attributes.remove(name);
    }
    shown
}

/// An `mtext`'s words as a row a line may break in, at the spaces between them.
pub(crate) fn words_row(content: &MathBox, words: &Words, context: &Context) -> Option<BreakableRow> {
    if words.style.linebreak == Linebreak::Nobreak || words.words.len() < 2 {
        return None;
    }
    let point = Arc::new(BreakPoint::new(BreakClass::Space, Linebreak::Auto, words.style.clone()));
    let mut children: Vec<RowChild> = words
        .words
        .iter()
        .enumerate()
        .map(|(index, word)| RowChild { point: (index > 0).then(|| point.clone()), space: word.space.clone(), slice: word.slice.clone(), ..RowChild::new(word.content.clone(), word.x) })
        .collect();
    // Words shaped apart already have their extents and their mark.
    if context.track_alignment && children.iter().all(|child| child.slice.is_none()) {
        for child in &mut children {
            let word = &mut child.content;
            let ink = word.spacing_ink().unwrap_or_default();
            let (left, right) = (ink.x.min(0.0), ink.max_x().max(word.width));
            word.alignment.push(AlignmentEvent::new(AlignmentKind::Extent(right - left), left));
        }
        if let Some(mark) = content.alignment.iter().find(|event| event.kind == AlignmentKind::Mark) {
            let index = if mark.token_edge_right {
                children.iter().rposition(|child| child.x < mark.x).unwrap_or(0)
            } else {
                children.iter().position(|child| child.x + child.content.width > mark.x).unwrap_or(children.len() - 1)
            };
            // Where it is in the space beside the word, while its row keeps that space.
            let event = AlignmentEvent { x: mark.x - children[index].x, path: Vec::new(), ..mark.clone() };
            children[index].content.alignment.push(event);
        }
    }
    let mut row = BreakableRow::new(children, words.item_count, content.width, context);
    row.style = words.style.clone();
    row.text = true;
    row.work = Some(words.work.clone());
    Some(row)
}

impl Engine<'_> {
    /// Gives `result`, a wrapper around `content`, a row of that content alone, so that a line may
    /// break inside it: the wrapper is then built again around each part. An embellished operator
    /// and content that is no row stay whole.
    pub(crate) fn retain_fragments(&self, result: &mut MathBox, content: &MathBox, leading: f64, context: &Context, kind: FragmentKind) {
        if content.row.is_none() || content.op.is_some() {
            // The row only keeps the places of its children: no count of items makes it break.
            if let Some(row) = result.row.as_mut() {
                Arc::make_mut(row).item_count = usize::MAX;
            }
            return;
        }
        let fragment = RowFragment { leading, trailing: result.width - leading - content.width, kind };
        let mut row = BreakableRow::new(vec![RowChild::new(content.clone(), leading)], result.items.len(), result.width, context);
        row.fragment = Some(Arc::new(fragment));
        result.row = Some(Arc::new(row));
    }

    /// The wrapper of `fragment` around `content`, part of what it wrapped. One that cannot be
    /// built is wider than any line.
    pub(crate) fn rebuild_fragment(&mut self, fragment: &RowFragment, content: MathBox) -> MathBox {
        match &fragment.kind {
            FragmentKind::Background(fill) => {
                let mut result = content;
                background(&mut result, *fill);
                result
            }
            FragmentKind::Padded { node, context } => self.padded_fragment(&content, node, context),
            FragmentKind::Error { stroke, pad } => error_fragment(&content, *stroke, *pad),
            FragmentKind::UnderOver(parts) => {
                let mut boxes = parts.boxes.clone();
                boxes[0] = Some(content.clone());
                let mut failed = false;
                for index in 1..3 {
                    let (true, Some(node)) = (parts.stretchy[index], &parts.nodes[index]) else { continue };
                    // Scripts are postfix, as when they were first laid out.
                    let stretch = Embellishment { form: Some(Form::Postfix), stretch: Some(Stretch::Over { width: content.width }), scripted: false };
                    match self.apart(None, |engine| engine.layout(node, &parts.contexts[index], stretch, 1)) {
                        Ok(annotation) => boxes[index] = Some(annotation),
                        Err(error) => {
                            failed = true;
                            if let crate::Error::LimitExceeded(limit) = error { self.unbuilt = Some(limit); }
                        }
                    }
                }
                if failed {
                    return MathBox::new(crate::limits::EXTENT + 1.0, 0.0, 0.0);
                }
                self.assemble_under_over(boxes, &parts.context, parts.core_flags, parts.stretchy, parts.accent, parts.accent_under, parts.flush)
            }
        }
    }

    /// Where the content of a rebuilt wrapper starts within it.
    pub(crate) fn fragment_offset(&self, fragment: &RowFragment, content: &MathBox, rebuilt: &MathBox) -> f64 {
        match &fragment.kind {
            FragmentKind::Background(_) => fragment.leading,
            FragmentKind::Error { pad, .. } => *pad,
            FragmentKind::Padded { node, context } => {
                let Some(length) = node.attributes.get("lspace").and_then(|value| Length::parse(value)) else { return 0.0 };
                let dimensions = crate::length::Content { width: content.width, height: content.ascent, depth: content.descent };
                length.resolve(context.font_size, self.x_height(context), Some(content.width), Some(dimensions)).unwrap_or(0.0)
            }
            FragmentKind::UnderOver(parts) => FlushSide::leading(parts.flush, rebuilt.width, content.width, &parts.context),
        }
    }
}

/// A `mathbackground` behind everything `content` draws.
pub(crate) fn background(content: &mut MathBox, fill: Fill) {
    let rect = Rect::new(0.0, -content.descent, content.width, content.height());
    let items = super::clearance::background_items(rect, fill);
    let count = items.len();
    content.items.splice(0..0, items);
    for event in &mut content.alignment {
        if let Some(first) = event.path.first_mut() {
            *first += count;
        }
    }
}

/// What `merror` frames its content in.
const ERROR_RED: Color = Color { red: 0.85, green: 0.0, blue: 0.0, alpha: 1.0 };

/// `merror`'s red frame around `content`.
pub(crate) fn error_fragment(content: &MathBox, stroke: f64, pad: f64) -> MathBox {
    let mut result = MathBox::new(content.width + 2.0 * pad, content.ascent + pad, content.descent + pad);
    result.add(content, Point::new(pad, 0.0));
    let frame = Rect::new(stroke / 2.0, -result.descent + stroke / 2.0, result.width - stroke, result.height() - stroke);
    let mut path = crate::geometry::Path::new();
    path.add_rect(frame);
    result.items.push(Item::Path { path, line_width: stroke, color: ERROR_RED, fill: false });
    result
}
