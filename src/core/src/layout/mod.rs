//! Layout: a MathML tree into nested boxes of positioned glyphs and rules.
//!
//! [`layout()`] lays a formula out as one row, and [`lines()`] breaks it into rows no wider than a
//! line. Both take the tree that `mathml::parse` or `latex::parse` reads, a
//! [`FontStack`] whose first face has an OpenType MATH table, and a [`Style`]. Both return a
//! [`DisplayList`]: the size of the layout, its rows with what each draws, and the faces it draws
//! with. [`DisplayList::draw_commands`] lists what the rows draw with the place of each.
//!
//! Layout covers tokens, rows, fractions, radicals, scripts, under- and overscripts, `mpadded`,
//! `menclose`, `merror`, tables and elementary math, with MathML's inherited attributes, operator forms and spacing,
//! stretching, display-size large operators, images (`mglyph`) and `mathbackground`, and [`lines()`] breaks a formula
//! into rows, wrapping fractions, radicals, enclosures and table cells too wide for the line.
//! The alignment groups of a table's cells line up on their points. Any other element is
//! [`Error::Unsupported`].
//!
//! Lengths are in points, y up, from the left end of a baseline.

mod align;
mod clearance;
mod context;
mod dots;
mod enclose;
mod fraction;
mod image;
mod lines;
mod links;
mod logical;
mod paragraph;
mod row;
mod scripts;
mod slant;
mod stack;
mod stretch;
mod table;
mod token;
mod typeface;
mod wrap;

use std::collections::HashMap;
use std::sync::Arc;

use crate::defaults;

use crate::display::{Color, DisplayList, Frame, GlyphSource, Item, Items, Role, Row};
use crate::error::Error;
use crate::font::{Face, FontStack, MathConstants, MathTable};
use crate::geometry::{Point, Rect};
use crate::limits::{self, Limit, TEXT_LENGTH};
use crate::mathml::Node;
use crate::operator::{Flags, Form};
use crate::semantics::{blank_id, is_silent, shown_index};

pub(crate) use align::{AlignmentEvent, AlignmentKind};
pub(crate) use context::Context;
pub use image::{Image, Images, StretchDirection};
pub(crate) use lines::{BreakPoint, BreakableRow, FenceLayout, FragmentKind, IndentAlign, Words};
pub use paragraph::lines;

/// What the host asks of a formula. Make one with [`Style::new`] and the `with_` functions, or set its
/// fields.
#[derive(Clone, Copy, PartialEq, Debug)]
#[non_exhaustive]
pub struct Style<'a> {
    /// Points; layout keeps it within 1 through 1000.
    pub font_size: f64,
    /// The color of everything that has no `mathcolor` of its own.
    pub color: Color,
    /// Display style for the whole formula, as `display="block"` asks.
    pub display: bool,
    /// Whether scripts take the font's `ssty` script forms, as OpenType intends. A comparison
    /// with a shaper that does not apply them turns them off.
    pub script_forms: bool,
    /// The images `mglyph`s ask for by `src`. One that is not here is its `alt` text.
    pub images: Option<&'a Images>,
    /// Output pixels per point, from 1/64 through 64, to apply the MATH table's Device corrections
    /// at. `None` or any other value ignores them, and a layout fits every resolution.
    pub device_scale: Option<f64>,
    /// How much of what is drawn is linked to the elements of the formula.
    pub links: Links,
    /// The language of the words that Content MathML is drawn with, such as "if": a BCP 47 tag
    /// or a POSIX or ICU identifier, as [`speech::read`](crate::speech::read) takes one. The nearest `xml:lang`
    /// or `lang` in the markup counts before it. `None`, and a language without words, is English.
    pub locale: Option<&'a str>,
}

/// How much of what a layout draws leads back to the formula: to the element that draws it, and to the part
/// of that element's text. What is drawn, and its size, are the same with each.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[non_exhaustive]
pub enum Links {
    /// Nothing. A row reports the elements with an `id` or an `href` alone.
    #[default]
    Off,
    /// Each drawing command leads to its element, and a row reports every element that it places, with
    /// its box, also one that draws nothing.
    Elements,
    /// As [`Elements`](Links::Elements), and the glyphs of each character of a token lead to its place in
    /// the token's text.
    Characters,
}

impl<'a> Style<'a> {
    /// Black text at `font_size` points in inline style, with script forms, no images and no
    /// device corrections.
    pub fn new(font_size: f64) -> Self {
        Style { font_size, color: Color::BLACK, display: false, script_forms: true, images: None, device_scale: None, links: Links::Off, locale: None }
    }

    /// The style with everything that has no `mathcolor` of its own in `color`.
    pub fn with_color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    /// The style in display style, or in inline style.
    pub fn with_display(mut self, display: bool) -> Self {
        self.display = display;
        self
    }

    /// The style with or without the font's script forms.
    pub fn with_script_forms(mut self, script_forms: bool) -> Self {
        self.script_forms = script_forms;
        self
    }

    /// The style with the images that `mglyph`s ask for.
    pub fn with_images(mut self, images: &'a Images) -> Self {
        self.images = Some(images);
        self
    }

    /// The style for `scale` output pixels per point.
    pub fn with_device_scale(mut self, scale: f64) -> Self {
        self.device_scale = Some(scale);
        self
    }

    /// The style with what is drawn linked to the elements of the formula.
    pub fn with_links(mut self, links: Links) -> Self {
        self.links = links;
        self
    }

    /// The style for formulas in the language of `locale`, where their markup does not say another.
    pub fn with_locale(mut self, locale: &'a str) -> Self {
        self.locale = Some(locale);
        self
    }
}

/// An operator's resolved spacing and behavior, after the dictionary and its attributes.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct OperatorProperties {
    /// The form the operator has where it stands.
    pub form: Form,
    /// The space before it, in points.
    pub lspace: f64,
    /// The space after it, in points.
    pub rspace: f64,
    /// `lspace` and `rspace` as they are outside scripts.
    pub full_spacing: (f64, f64),
    /// Its boolean properties, from the dictionary and its attributes.
    pub flags: Flags,
    /// Stretches along the inline axis.
    pub horizontal: bool,
    /// A binary operator by the dictionary, which becomes unary where TeX's rule 5 says so.
    pub binary: bool,
    /// The `mo` says `form="infix"`, which its place in the row then does not change.
    pub marked_infix: bool,
    /// The dictionary's spacing, in eighteenths of an em, before attributes or script level.
    pub dictionary_spacing: (u8, u8),
    /// Whether each space is the `mo`'s own `lspace` or `rspace` attribute.
    pub own_spacing: (bool, bool),
    /// What a line may do at the operator.
    pub break_point: Option<Arc<BreakPoint>>,
    /// The font's own gap between the operator, over or under a base as an accent, and the base's ink.
    pub accent_gap: Option<f64>,
}

/// A laid-out element.
#[derive(Clone, Debug, Default)]
pub(crate) struct MathBox {
    /// The advance, in points.
    pub width: f64,
    /// The height above the baseline, in points.
    pub ascent: f64,
    /// The depth below the baseline, in points, positive downward.
    pub descent: f64,
    /// Typically included in `width`, except for large operator glyphs and assemblies.
    pub italic_correction: f64,
    /// Where an accent centers over this box, from its left edge.
    pub top_accent_attachment: Option<f64>,
    /// Set when the box is an embellished operator: what an enclosing row spaces it by.
    pub(crate) op: Option<OperatorProperties>,
    /// Set when the operator is an invisible times that `linebreakmultchar` shows where a line breaks: the
    /// box with that sign in the operator's place. What is built around the box is built around this too.
    pub(crate) shown: Option<Arc<MathBox>>,
    /// Takes space but draws nothing (`mphantom`).
    pub phantom: bool,
    /// What the box draws, each item from the box's origin.
    pub items: Items,
    /// The ink of phantoms within, which is not drawn but counts where ink is covered, as the
    /// ink they stand in for would.
    pub(crate) hidden_ink: Option<Rect>,
    /// What the phantoms within would draw, each item from the box's origin, for what is beside the box to
    /// keep clear of. It is apart from `items`, so that nothing draws it.
    pub(crate) hidden: Items,
    /// A row's children, apart, for whoever may still break it. Nothing that draws the box uses it.
    pub(crate) row: Option<Arc<BreakableRow>>,
    /// Where the box is a row of one part and no wider, or such rows in one another: how many groups, each at
    /// the origin of the one around it, the part is in. A single glyph is found there, and kerned as it is alone.
    pub(crate) only_part_depth: u32,
    /// A stretched fence's recipe, to size it to the one row its pair ends up on.
    pub(crate) fence_layout: Option<Arc<FenceLayout>>,
    /// An `mtext`'s words, which a row it is in may break between.
    pub(crate) words: Option<Arc<Words>>,
    /// A table's width with its columns as narrow as wrapping makes them.
    pub(crate) table_minimum_width: Option<f64>,
    /// What aligning the groups of a table's cells needs of it, in source order.
    pub(crate) alignment: Vec<AlignmentEvent>,
    /// The marks that take an edge of it, for whoever lays out a row it is broken from.
    pub(crate) alignment_targets: Vec<usize>,
    /// The `id`s within, where an `indenttarget` of the paragraph around it finds them.
    pub(crate) anchors: Option<Arc<Anchors>>,
    /// The `id`s of the box itself, inner first: a `semantics` and its child are one box.
    pub(crate) local_ids: Vec<String>,
    /// The marked elements that are this box, and those within it that no item of it has, each
    /// with its box from this one's origin. They go with the box into whatever it is placed in.
    pub frames: Vec<Frame>,
    /// The elements within that draw nothing and have a box, all with links and the blanks without: no item has
    /// their boxes.
    pub(crate) unseen: Option<Arc<links::Unseen>>,
}

/// The row that a host gets for `content`, a box that covers its ink, with its baseline's left end at
/// `origin` and what it draws of the elements `marked`.
pub(crate) fn finished_row(origin: Point, content: &MathBox, marked: &[defaults::Marked], links: Links) -> Row {
    let MathBox { width, ascent, descent, ref items, .. } = *content;
    let (elements, links) = links::report(content, marked, links);
    Row { origin, width, ascent, descent, items: items.shared(), elements, links }
}

/// Elements' `id`s, each with its element's origin, and those of the boxes placed within. Boxes
/// share them, so that nesting copies none.
#[derive(Clone, Debug, Default)]
pub(crate) struct Anchors {
    ids: Vec<(String, Point)>,
    within: Vec<(Arc<Anchors>, Point)>,
}

impl Anchors {
    /// Calls `visit` with each `id` and its place.
    pub(crate) fn each(&self, visit: &mut impl FnMut(&String, Point)) {
        let mut pending = vec![(self, Point::new(0.0, 0.0))];
        while let Some((anchors, origin)) = pending.pop() {
            for (id, at) in &anchors.ids {
                visit(id, Point::new(origin.x + at.x, origin.y + at.y));
            }
            pending.extend(anchors.within.iter().map(|(inner, at)| (&**inner, Point::new(origin.x + at.x, origin.y + at.y))));
        }
    }
}

impl MathBox {
    /// A box of this size that draws nothing.
    pub fn new(width: f64, ascent: f64, descent: f64) -> Self {
        MathBox { width, ascent, descent, ..MathBox::default() }
    }

    /// The ascent and the descent together.
    pub fn height(&self) -> f64 {
        self.ascent + self.descent
    }

    /// Places `child`'s drawing at `at`; a phantom child draws nothing.
    pub fn add(&mut self, child: &MathBox, at: Point) {
        if let Some(anchors) = &child.anchors {
            Arc::make_mut(self.anchors.get_or_insert_default()).within.push((anchors.clone(), at));
        }
        self.keep_unseen(child, at);
        let index = self.items.len();
        let draws = child.draws();
        for event in &child.alignment {
            let mut event = event.clone();
            event.x += at.x;
            // What is not drawn has no items to lead to: the next item is at its place.
            if draws { event.path.insert(0, index) } else { event.path = vec![index] }
            self.alignment.push(event);
        }
        if !child.alignment_targets.is_empty() {
            let (left, right) = child.alignment_edges();
            for &target in &child.alignment_targets {
                let kind = AlignmentKind::TargetExtent(target, right - left);
                self.alignment.push(AlignmentEvent { path: vec![index], ..AlignmentEvent::new(kind, at.x + left) });
            }
        }
        let hidden = if child.phantom { child.spacing_ink() } else { child.hidden_ink };
        if let Some(hidden) = hidden {
            let hidden = hidden.offset(at.x, at.y);
            self.hidden_ink = Some(self.hidden_ink.map_or(hidden, |ink| ink.union(&hidden)));
        }
        // The lists are shared, so that phantoms in one another copy nothing.
        for list in [Some(&child.hidden), child.phantom.then_some(&child.items)].into_iter().flatten().filter(|list| !list.is_empty()) {
            self.hidden.push(Item::Group { items: list.shared(), at, frames: Vec::new() });
        }
        if !draws {
            return;
        }
        self.items.push(Item::Group { items: child.items.shared(), at, frames: child.frames.clone() });
    }

    /// Whether anything in the box is drawn.
    fn draws(&self) -> bool {
        !self.phantom && !self.items.is_empty()
    }

    /// The box made larger to cover what it draws: what a marked element reports. `None` when it
    /// draws nothing.
    pub(crate) fn frame(&self) -> Option<Rect> {
        let ink = self.ink()?;
        Some(Rect::new(0.0, -self.descent, self.width, self.height()).union(&ink))
    }

    /// Notes that the box is the marked elements `elements`. With links, they have it also when it draws
    /// nothing, and so does a blank without them.
    pub(crate) fn mark(&mut self, elements: impl IntoIterator<Item = (usize, Role)>) {
        let mut elements = elements.into_iter().peekable();
        let Some(&(_, role)) = elements.peek() else { return };
        let empty = || (role != Role::Marked).then(|| Rect::new(0.0, -self.descent, self.width, self.height()));
        if let Some(rect) = self.frame().or_else(empty) {
            self.frames.extend(elements.map(|(element, role)| Frame::new(element, rect, role)));
        }
    }

    /// Keeps the place of an element's `id`.
    pub(crate) fn retain_anchor(&mut self, id: &str, at: Point) {
        if !id.is_empty() {
            Arc::make_mut(self.anchors.get_or_insert_default()).ids.push((id.to_string(), at));
        }
    }

    /// The union of everything drawn, from the origin; `None` when nothing is.
    pub fn ink(&self) -> Option<Rect> {
        if self.phantom { None } else { items_ink(&self.items) }
    }

    /// What the parts beside the box keep clear of, but for the backgrounds in it: what it draws, and what
    /// the phantoms in it would.
    pub(crate) fn clearance_items(&self) -> [&[Item]; 2] {
        [&self.items, &self.hidden]
    }

    /// Makes a phantom a box that draws nothing yet and still hides what the phantom did.
    fn conceal(&mut self) {
        self.hidden_ink = self.spacing_ink();
        self.phantom = false;
        let items = std::mem::take(&mut self.items);
        if self.hidden.is_empty() {
            self.hidden = items;
        } else if !items.is_empty() {
            let group = |items: &Items| Item::Group { items: items.shared(), at: Point::default(), frames: Vec::new() };
            self.hidden = vec![group(&self.hidden), group(&items)].into();
            self.only_part_depth += 1;
        }
    }

    /// The ink, with that of phantoms: what spacing and coverage go by.
    pub fn spacing_ink(&self) -> Option<Rect> {
        match (items_ink(&self.items), self.hidden_ink) {
            (Some(ink), Some(hidden)) => Some(ink.union(&hidden)),
            (ink, hidden) => ink.or(hidden),
        }
    }

    /// The box made larger to cover its ink, as every row of a formula is so that a host may clip
    /// to it, with the content moved right by however far its ink overhung the left edge.
    pub fn covering_ink(self) -> MathBox {
        let ink = self.spacing_ink().unwrap_or_default();
        let left = (-ink.x).max(0.0);
        let mut result = MathBox::new(
            0f64.max(self.width + left).max(ink.max_x() + left),
            0f64.max(self.ascent).max(ink.max_y()),
            0f64.max(self.descent).max(-ink.y),
        );
        result.add(&self, Point::new(left, 0.0));
        result
    }

    /// `self` moved up by `dy`.
    fn shifted(self, dy: f64) -> MathBox {
        if dy == 0.0 {
            return self;
        }
        let mut result = MathBox::new(self.width, self.ascent + dy, self.descent - dy);
        result.italic_correction = self.italic_correction;
        result.top_accent_attachment = self.top_accent_attachment;
        result.op = self.op.clone();
        result.phantom = self.phantom;
        result.add(&self, Point::new(0.0, dy));
        result
    }
}

/// The union of what `items` draw, from their origin.
fn items_ink(items: &[Item]) -> Option<Rect> {
    let mut ink: Option<Rect> = None;
    // Most calls are for one item and have no group to come back to, so nothing is allocated for them.
    let mut pending: Vec<(&[Item], Point)> = Vec::new();
    let mut next = Some((items, Point::new(0.0, 0.0)));
    while let Some((items, origin)) = next {
        for item in items {
            let rect = match item {
                // A run with no ink, such as a space, has an empty rectangle.
                Item::Glyphs(run) if run.ink.width == 0.0 && run.ink.height == 0.0 => continue,
                Item::Glyphs(run) => run.ink,
                Item::Rect(rect, _) => *rect,
                Item::Image { rect, .. } => *rect,
                Item::Path { path, line_width, .. } | Item::Dashes { path, line_width, .. } => match path.bounds() {
                    Some(bounds) => Rect::new(bounds.x - line_width / 2.0, bounds.y - line_width / 2.0, bounds.width + line_width, bounds.height + line_width),
                    None => continue,
                },
                Item::Group { items, at, .. } => {
                    pending.push((items, Point::new(origin.x + at.x, origin.y + at.y)));
                    continue;
                }
            };
            let rect = rect.offset(origin.x, origin.y);
            ink = Some(ink.map_or(rect, |ink| ink.union(&rect)));
        }
        next = pending.pop();
    }
    ink
}

/// Lays out a formula as one row with `fonts`, whose primary face is the math font. Nothing breaks it,
/// a `linebreak="newline"` neither, so its widest unbreakable width is its own.
pub fn layout<'a>(root: &Node, fonts: &'a FontStack, style: &Style<'a>) -> Result<DisplayList, Error> {
    // The boxes of the layout are released here too, one in another.
    limits::with_stack(|| one_row(root, fonts, style))
}

fn one_row<'a>(root: &Node, fonts: &'a FontStack, style: &Style<'a>) -> Result<DisplayList, Error> {
    let resolved = defaults::resolve_marking(root, style.links != Links::Off, style.locale);
    if let Some(limit) = resolved.exceeded {
        return Err(Error::LimitExceeded(limit));
    }
    let root = &*resolved.root;
    let mut engine = Engine::new(fonts, style, root);
    engine.marking = !resolved.marked.is_empty();
    let context = engine.root_context(root, style);
    let root = engine.layout(root, &context, Embellishment::NONE, 0)?.covering_ink();
    if let Some(limit) = engine.exhausted() {
        return Err(Error::LimitExceeded(limit));
    }
    let row = finished_row(Point::default(), &root, &resolved.marked, style.links);
    let axis_height = engine.axis_height(context.font_size);
    Ok(DisplayList {
        width: row.width,
        ascent: row.ascent,
        descent: row.descent,
        axis_height,
        widest_unbreakable_width: row.width,
        rows: vec![row],
        fonts: engine.fonts.faces,
    })
}

/// What an element learns from where it sits: an embellished operator its form, from its place in
/// a row, and the size to stretch to, and an enclosure whether it has scripts.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Embellishment {
    pub form: Option<Form>,
    pub stretch: Option<Stretch>,
    /// Whether scripts are attached to it.
    pub scripted: bool,
}

/// The size a stretchy operator covers.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Stretch {
    /// These extents around the baseline: fences, bars, vertical arrows.
    Vertical { ascent: f64, descent: f64 },
    /// This width: an arrow under or over its labels.
    Horizontal { width: f64 },
    /// No more than this width: arrows, bars, braces and accents over or under a base.
    Over { width: f64 },
}

impl Embellishment {
    pub const NONE: Embellishment = Embellishment { form: None, stretch: None, scripted: false };

    pub fn form(form: Form) -> Self {
        Embellishment { form: Some(form), ..Self::NONE }
    }

    /// For the core of scripts, limits, a fraction or a sized `mpadded`: its space goes around the whole of them (MathML 3,
    /// 3.2.5.7.5), so a row that is the core leaves the space to the row the whole is in.
    pub fn within(self) -> Self {
        Embellishment { form: Some(self.form.unwrap_or(Form::Infix)), scripted: false, ..self }
    }
}

/// The fonts of a formula: the stack its text is shaped with, the math font and what its MATH table
/// says, and the faces it has drawn with. None of it is one pass's: a glyph run of any pass names
/// its face by its place in `faces`.
pub(crate) struct Fonts<'a> {
    stack: &'a FontStack,
    /// The math font, which is the stack's first face.
    primary: Arc<Face>,
    table: Option<Arc<MathTable>>,
    /// The constants without device corrections, for script sizes.
    constants: MathConstants,
    units_per_em: f64,
    /// The faces glyph runs use, in the order they were first used.
    faces: Vec<Arc<Face>>,
    /// Whether script levels shape with `ssty`.
    script_forms: bool,
    /// The fonts text and `mglyph`s have asked for by name, bold and italic.
    named_faces: HashMap<(String, bool, bool), Option<Arc<Face>>>,
}

impl<'a> Fonts<'a> {
    fn new(stack: &'a FontStack, style: &Style) -> Self {
        let primary = stack.primary().clone();
        let table = primary.shared_math_table(style.device_scale);
        let constants = table.as_ref().map_or(MathConstants::FALLBACK, |table| *table.constants());
        let units_per_em = primary.units_per_em();
        Fonts { stack, primary, table, constants, units_per_em, faces: Vec::new(), script_forms: style.script_forms, named_faces: HashMap::new() }
    }

    /// The MATH constants at `size` points, with the device corrections of that size.
    fn constants_at(&self, size: f64) -> MathConstants {
        self.table.as_ref().map_or(MathConstants::FALLBACK, |table| table.constants_at(size))
    }
}

/// What one layout pass over the formula counts, keeps and finds. A pass starts with
/// `Pass::default()`, so whatever is here starts again with it, and a layout apart from the pass
/// runs in [`Pass::apart`]. What outlasts a pass is the [`Engine`]'s own.
#[derive(Default)]
pub(crate) struct Pass {
    /// The elements counted against [`limits::NODES`].
    nodes: usize,
    /// UTF-16 units of token text, counted against [`limits::TEXT_LENGTH`].
    text_length: usize,
    /// What tables have taken of [`limits::TABLE_WORK`].
    table_work: usize,
    /// What the pass has spent on breaking text into lines. The words it lays out share it, so a
    /// paragraph kept from an earlier pass has that pass's.
    text_work: Arc<logical::TextWork>,
    measured_tables: table::MeasuredTables,
    /// What wrapping found.
    wrapped: wrap::Wrapped,
}

impl Pass {
    /// The pass that a layout apart from this one runs in, until [`Engine::apart`] puts this one
    /// back. It counts on from this pass's counts, so that the limits hold for the two together.
    /// What it spends on breaking text is work done wherever it is done, so it shares this pass's
    /// and that stays spent. It has no tables measured. It has what wrapping found, unless it is
    /// `rewrapping`: then it numbers its parts from zero.
    ///
    /// Each field is named, so that a new one says what a layout apart starts with.
    fn apart(&self, rewrapping: bool) -> Pass {
        Pass {
            nodes: self.nodes,
            text_length: self.text_length,
            table_work: self.table_work,
            text_work: self.text_work.clone(),
            measured_tables: Default::default(),
            wrapped: if rewrapping { Default::default() } else { self.wrapped.clone() },
        }
    }
}

/// Lays a formula out, in as many passes as fitting it to a line takes. Its own fields outlast a
/// pass; `pass` has what does not.
pub(crate) struct Engine<'a> {
    fonts: Fonts<'a>,
    images: Option<&'a Images>,
    /// What the rows of the formula are.
    rows: row::Rows<'a>,
    /// The texts any pass has broken into lines, and the parts of them it has shaped.
    text_cache: logical::TextCache,
    /// The last alignment mark's place in source order, and its identity. A layout apart from the
    /// pass counts on from it, and so does the next pass: a mark laid out again comes after every
    /// other.
    alignment_sequence: usize,
    /// Whether the formula has marked elements, whose boxes are kept.
    pub(crate) marking: bool,
    pub(crate) links: Links,
    /// With links, what the characters of the text that is being shaped are of.
    text_sources: Option<Arc<links::TextSources>>,
    /// Those of the next token's text, for one that is part of an element's.
    part_sources: Option<Vec<GlyphSource>>,
    /// The widths things wrap to, and what the passes given them find between them.
    wrap: wrap::WrapState,
    /// How many layouts apart from the formula's are under way, one in another.
    apart: usize,
    /// The elements that those have laid out, counted against [`limits::REPEATED_NODES`].
    repeated: usize,
    /// What rows without text have taken of [`limits::ROW_WORK`].
    row_work: usize,
    /// Whether a table is trying widths for cells with alignment groups, which the tables in those
    /// cells then do not.
    searching: bool,
    /// The bound that a wrapper could not be built again within, which made it wider than any line.
    unbuilt: Option<Limit>,
    /// The pass under way.
    pass: Pass,
}

impl<'a> Engine<'a> {
    fn new(fonts: &'a FontStack, style: &Style<'a>, root: &'a Node) -> Self {
        Engine {
            fonts: Fonts::new(fonts, style),
            images: style.images,
            rows: row::Rows::new(root),
            text_cache: Default::default(),
            alignment_sequence: 0,
            marking: false,
            links: style.links,
            text_sources: None,
            part_sources: None,
            wrap: wrap::WrapState::default(),
            apart: 0,
            repeated: 0,
            row_work: 0,
            searching: false,
            unbuilt: None,
            pass: Pass::default(),
        }
    }

    /// The index of `face` among the faces glyph runs use.
    fn face_index(&mut self, face: &Arc<Face>) -> usize {
        match self.fonts.faces.iter().position(|known| Arc::ptr_eq(known, face)) {
            Some(index) => index,
            None => {
                self.fonts.faces.push(face.clone());
                self.fonts.faces.len() - 1
            }
        }
    }

    /// Design units of the math font in points at `size`.
    fn points(&self, design_units: f64, size: f64) -> f64 {
        design_units * size / self.fonts.units_per_em
    }

    /// A MATH constant in points at the context's size.
    fn constant(&self, value: impl Fn(&MathConstants) -> f64, context: &Context) -> f64 {
        let constants = self.fonts.constants_at(context.font_size);
        value(&constants) * context.font_size
    }

    /// How far the math axis is above the baseline, in points at `size`.
    fn axis_height(&self, size: f64) -> f64 {
        self.fonts.constants_at(size).axis_height * size
    }

    fn count_nodes(&mut self, count: usize) -> Result<(), Error> {
        self.pass.nodes += count;
        if self.apart > 0 { self.repeated = self.repeated.saturating_add(count); }
        if self.pass.nodes > limits::NODES {
            Err(Error::LimitExceeded(Limit::Nodes))
        } else if self.repeated > limits::REPEATED_NODES {
            Err(Error::LimitExceeded(Limit::RepeatedNodes))
        } else {
            Ok(())
        }
    }

    /// The bound on work that the formula has gone past, if any. A layout apart that is refused can be
    /// done without, so what comes of the pass does not say so.
    pub(crate) fn exhausted(&self) -> Option<Limit> {
        if self.pass.text_work.is_exhausted() || self.row_work > limits::ROW_WORK {
            Some(Limit::TextWork)
        } else {
            (self.repeated > limits::REPEATED_NODES).then_some(Limit::RepeatedNodes)
        }
    }

    /// Counts `count` parts of a row without text against [`limits::ROW_WORK`], and says whether the row may
    /// be assembled.
    pub(crate) fn may_assemble(&mut self, count: usize) -> bool {
        self.row_work = self.row_work.saturating_add(count);
        self.row_work <= limits::ROW_WORK
    }

    /// Whether rows have taken so much of that work that fewer should be tried: a quarter.
    pub(crate) fn is_assembling_much(&self) -> bool {
        self.row_work > limits::ROW_WORK / 4
    }

    /// Whether the formula has taken so much of the work it may that what can be done without
    /// should be: a quarter.
    fn is_strained(&self) -> bool {
        self.pass.text_work.is_strained() || self.repeated > limits::REPEATED_NODES / 4
    }

    fn count_text(&mut self, text: &str) -> Result<(), Error> {
        self.pass.text_length += text.encode_utf16().count();
        if self.pass.text_length > TEXT_LENGTH { Err(Error::LimitExceeded(Limit::TextLength)) } else { Ok(()) }
    }

    pub(crate) fn layout(&mut self, node: &Node, outer: &Context, embellishment: Embellishment, depth: usize) -> Result<MathBox, Error> {
        if depth >= limits::DEPTH {
            return Err(Error::LimitExceeded(Limit::Depth));
        }
        limits::with_stack(|| self.layout_node(node, outer, embellishment, depth))
    }

    fn layout_node(&mut self, node: &Node, outer: &Context, embellishment: Embellishment, depth: usize) -> Result<MathBox, Error> {
        self.count_nodes(1)?;
        let context = self.inherit(node, outer);
        // The wrapping parts this node lays out, which a stretched fence lays out again.
        let wrap_start = self.pass.wrapped.parts.len();
        let result = match node.name.as_str() {
            "math" | "mrow" | "mstyle" | "mtd" | "mfenced" => self.row(&node.children, &context, embellishment, depth)?,
            "mphantom" => {
                let mut row = self.row(&node.children, &context, embellishment, depth)?;
                row.phantom = true;
                // Nothing in it is drawn.
                row.forget_elements();
                if let Some(shown) = row.shown.as_mut().map(Arc::make_mut) {
                    shown.phantom = true;
                    shown.forget_elements();
                }
                row
            }
            "semantics" | "maction" => {
                if node.name == "semantics" {
                    // The annotations before the child, or all of them when there is none.
                    self.count_nodes(shown_index(node).unwrap_or(node.children.len()))?;
                }
                match shown_index(node) {
                    Some(index) => self.layout(&node.children[index], &context, embellishment, depth + 1)?,
                    None => MathBox::default(),
                }
            }
            "mfrac" => self.fraction(node, &context, embellishment, depth)?,
            "msqrt" => self.square_root(node, &context, depth)?,
            "mroot" => self.root(node, &context, depth)?,
            "msub" | "msup" | "msubsup" | "mmultiscripts" => self.scripts(node, &context, embellishment, depth)?,
            "munder" | "mover" | "munderover" => self.under_over(node, &context, embellishment, depth)?,
            "mpadded" => self.padded(node, &context, embellishment, depth)?,
            "menclose" => self.enclose(node, &context, embellishment.scripted, depth)?,
            "merror" => self.error_box(node, &context, depth)?,
            "mtable" => self.table(node, &context, depth)?,
            // A row outside a table is a table of one row.
            "mtr" | "mlabeledtr" => self.table(node, outer, depth)?,
            "mstack" | "mlongdiv" | "msgroup" | "msrow" | "mscarries" | "mscarry" | "msline" => self.elementary_math(node, &context, depth)?,
            "mi" | "mn" | "mtext" | "ms" => self.token(node, &context, true)?,
            // One outside a token is the `mtext` it would now be in (MathML 2 had it among the tokens).
            // That is no element of the formula, and hands no style of the `mglyph`'s down.
            "mglyph" => {
                let mut glyph = node.clone();
                glyph.attributes.remove(defaults::ELEMENT);
                let mut result = self.token(&Node::new("mtext").with_children(vec![glyph]), outer, false)?;
                self.mark(&mut result, node);
                return Ok(result);
            }
            "mo" => {
                let mut result = self.operator(node, &context, embellishment)?;
                result.shown = self.shown_sign(node, &result, &context)?;
                result
            }
            "mspace" => MathBox::new(
                self.length(node.attributes.get("width"), &context, None).unwrap_or(0.0),
                self.length(node.attributes.get("height"), &context, None).unwrap_or(0.0),
                self.length(node.attributes.get("depth"), &context, None).unwrap_or(0.0),
            ),
            "maligngroup" | "malignmark" => self.alignment_element(node, &context),
            name if is_silent(name) => MathBox::default(),
            name => return Err(Error::Unsupported(name.to_string())),
        };
        let shown = result.shown.clone();
        let mut result = self.finished(result, node, outer, &context, embellishment, wrap_start);
        result.shown = shown.map(|shown| Arc::new(self.finished(Arc::unwrap_or_clone(shown), node, outer, &context, embellishment, wrap_start)));
        Ok(result)
    }

    /// The box of `node` from that of its content: with its background, and with what the elements around
    /// it need to know of it. The wrapping parts laid out for it start with `wrap_start`.
    fn finished(&mut self, mut result: MathBox, node: &Node, outer: &Context, context: &Context, embellishment: Embellishment, wrap_start: usize) -> MathBox {
        // A row of the other direction is one unit of the row around it, its own breaks, forced
        // or for the line, resolved first.
        if node.name != "math" && context.right_to_left != outer.right_to_left && result.row.is_some() {
            if let Some(stacked) = self.wrapped(&result, 0.0, IndentAlign::Left) {
                result = stacked;
            }
            result.row = None;
        }
        self.finish_alignment(&mut result, node, outer, context);
        if let (Some(op), Some(Stretch::Vertical { .. })) = (&result.op, embellishment.stretch) {
            if op.flags.contains(Flags::FENCE) && self.is_stretchy(node, embellishment.form, false) {
                result.fence_layout = Some(Arc::new(FenceLayout {
                    node: node.clone(),
                    context: outer.clone(),
                    form: embellishment.form,
                    wrap_parts: wrap_start..self.pass.wrapped.parts.len(),
                    wrap_overrides: self.wrap.overrides.clone(),
                    line_width: self.wrap.line_width,
                    wrap_width: self.wrap.wrap_width,
                }));
            }
        }
        // A table draws the backgrounds of its rows.
        if !matches!(node.name.as_str(), "maligngroup" | "malignmark" | "mtr" | "mlabeledtr") {
            if let Some(fill) = self.fill(node) {
                // A token's words are exposed before the background makes it one unit.
                if node.name == "mtext" && result.row.is_none() {
                    if let Some(words) = result.words.clone() {
                        let mut word_context = context.clone();
                        word_context.right_to_left = outer.right_to_left;
                        result.row = lines::words_row(&result, &words, &word_context).map(Arc::new);
                    }
                }
                let content = result.clone();
                if result.phantom {
                    // The background shows; what the phantom holds does not.
                    result.conceal();
                    for event in &mut result.alignment {
                        event.path = vec![0];
                    }
                }
                lines::background(&mut result, fill);
                // The background follows its content onto each row.
                self.retain_fragments(&mut result, &content, 0.0, context, FragmentKind::Background(fill));
            }
        }
        // The parts of these do not share the indentation of the paragraph around them.
        if ["mfrac", "msqrt", "mroot", "mtable", "mtr", "mlabeledtr", "mtd", "munder", "mover", "munderover", "mstack", "mlongdiv"].contains(&node.name.as_str()) {
            result.anchors = None;
        }
        if let Some(id) = node.attributes.get("id").filter(|id| !id.is_empty()) {
            result.retain_anchor(id, Point::new(0.0, 0.0));
            result.local_ids.push(id.clone());
        }
        // A table gives its rows their boxes.
        if !matches!(node.name.as_str(), "mtr" | "mlabeledtr") {
            self.mark(&mut result, node);
        }
        result
    }

    /// The marked elements `node` is, by their numbers in document order, and with links those it is a
    /// piece of.
    pub(crate) fn elements<'n>(&self, node: &'n Node) -> impl Iterator<Item = (usize, Role)> + use<'n> {
        let node = Some(node).filter(|_| self.marking);
        let role = match self.links {
            Links::Off if node.is_some_and(|node| blank_id(node).is_some()) => Role::Blank,
            Links::Off => Role::Marked,
            _ => Role::Whole,
        };
        let numbers = |name| node.into_iter().flat_map(move |node| defaults::numbers(node, name));
        numbers(defaults::ELEMENT).map(move |element| (element, role)).chain(numbers(defaults::PIECE).map(|element| (element, Role::Piece)))
    }

    /// With links, the element that draws what is drawn for `node`: itself, or the one that `node` is made
    /// for.
    pub(crate) fn drawer(&self, node: &Node) -> Option<usize> {
        if self.links == Links::Off {
            return None;
        }
        defaults::numbers(node, defaults::ELEMENT).next().or_else(|| defaults::numbers(node, defaults::DRAWER).next())
    }

    /// What fills the box of `node`, if it has a [`background`].
    pub(crate) fn fill(&self, node: &Node) -> Option<Fill> {
        background(node).map(|color| Fill { color, drawer: self.drawer(node) })
    }

    /// Notes that `result` is `node`, when that is a marked element and draws something.
    pub(crate) fn mark(&self, result: &mut MathBox, node: &Node) {
        if !self.marking {
            return;
        }
        result.mark(self.elements(node));
        if self.links != Links::Off && !node.attributes.contains_key(defaults::ELEMENT) {
            result.frames.extend(self.drawer(node).map(Frame::drawer));
        }
    }
}

/// A `mathbackground`: its color, and with links the element that has it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Fill {
    pub color: Color,
    pub drawer: Option<usize>,
}

/// The color an element's box is filled with: its `mathbackground`, or on a token without one its
/// deprecated `background` (MathML 3, 3.2.2.1).
pub(crate) fn background(node: &Node) -> Option<Color> {
    let takes_deprecated = node.is_token() || node.name == "mspace";
    let value = node.attributes.get("mathbackground").or_else(|| node.attributes.get("background").filter(|_| takes_deprecated));
    value.and_then(|value| Color::parse(value))
}
