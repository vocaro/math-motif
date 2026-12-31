//! Laying out, and what there is to draw.

use std::collections::HashMap;
use std::sync::Arc;

use math_motif::c_interface::{ElementBoxes, ItemKind};
use math_motif::display::{Carets, Color, DisplayList, Item, Link, Row, flatten};
use math_motif::font::Face;
use math_motif::geometry::{Affine, Path, PathElement, Point, Rect};
use math_motif::mathml::Node;
use math_motif::layout::{Image, Images, Links, StretchDirection, Style, lines};

use crate::common::{MMLRange, MMLStatus, MMLString, MMLText, clear, finish, free, internal, lend_slice, numbered, slice};
use crate::font::{MMLFace, MMLFonts};
use crate::guard;
use crate::node::{MMLNode, node};
use crate::units;

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct MMLPoint {
    pub x: f64,
    pub y: f64,
}

/// A rectangle from its least corner.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct MMLRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Maps (x, y) to (ax + cy + tx, bx + dy + ty).
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct MMLTransform {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub tx: f64,
    pub ty: f64,
}

/// sRGB components, not premultiplied: from 0 through 1 for a color within sRGB. A style's color
/// is neither checked nor clamped, and commands return its components unchanged, also outside that
/// range. The colors that markup names are within it.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct MMLColor {
    pub red: f64,
    pub green: f64,
    pub blue: f64,
    pub alpha: f64,
}

// Arrays of points are lent as the core has them.
const _: () = assert!(size_of::<MMLPoint>() == size_of::<Point>() && align_of::<MMLPoint>() == align_of::<Point>());

impl From<Point> for MMLPoint {
    fn from(Point { x, y }: Point) -> Self {
        MMLPoint { x, y }
    }
}

impl From<Rect> for MMLRect {
    fn from(Rect { x, y, width, height }: Rect) -> Self {
        MMLRect { x, y, width, height }
    }
}

impl From<Affine> for MMLTransform {
    fn from(Affine { a, b, c, d, tx, ty }: Affine) -> Self {
        MMLTransform { a, b, c, d, tx, ty }
    }
}

impl From<Color> for MMLColor {
    fn from(Color { red, green, blue, alpha }: Color) -> Self {
        MMLColor { red, green, blue, alpha }
    }
}

/// The axis along which an `mo` that is an image stretches.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MMLStretch {
    None,
    Horizontal,
    Vertical,
}

/// What layout needs to know of an `mglyph`'s image, in points. Start from `mml_image`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MMLImage {
    /// The `mglyph`'s `src`, exactly as the markup has it.
    pub source: MMLString,
    pub width: f64,
    pub height: f64,
    /// An `MMLStretch`. Any other number is `MML_STRETCH_NONE`.
    pub stretch: u32,
    /// Added after the image, and where a superscript starts. Ignored, as is the accent's place,
    /// unless it is from zero through the width: NaN for none.
    pub italic_correction: f64,
    /// Where an accent centers over the image, from its left edge.
    pub top_accent_attachment: f64,
}

const NO_IMAGE: MMLImage =
    MMLImage { source: MMLString::EMPTY, width: 0.0, height: 0.0, stretch: MMLStretch::None as u32, italic_correction: f64::NAN, top_accent_attachment: f64::NAN };

/// An image that does not stretch, without corrections.
#[unsafe(no_mangle)]
pub extern "C" fn mml_image(source: MMLString, width: f64, height: f64) -> MMLImage {
    guard!(NO_IMAGE, MMLImage { source, width, height, ..NO_IMAGE })
}

/// What a layout tells of the elements that its drawing is of: the number in `MMLStyle.links`.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MMLLinks {
    /// Where the elements with an `id` or an `href` are, and nothing of the commands.
    Off,
    /// Where every element is, and the element of each command.
    Elements,
    /// Where every element is, and for each glyph the part of an element's text that it draws.
    Characters,
}

numbered!(MMLLinks: Off, Elements, Characters);

/// What a host asks of a formula. Start from `mml_style`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MMLStyle {
    /// Points; kept within 1 through 1000.
    pub font_size: f64,
    pub color: MMLColor,
    /// Display style for the whole formula, as `display="block"` asks.
    pub display: bool,
    /// Whether scripts take the font's script forms (OpenType's `ssty`).
    pub script_forms: bool,
    /// Output pixels per point, from 1/64 through 64, to apply the MATH table's Device corrections
    /// at. Any other value, such as 0, ignores them.
    pub device_scale: f64,
    /// The images that `mglyph`s name by `src`. One that is not here is its `alt` text.
    pub images: *const MMLImage,
    pub image_count: usize,
    /// An `MMLLinks`. Any other number is `MML_LINKS_OFF`.
    pub links: u32,
    /// Whether the text ranges of links are in UTF-16 units, and not in bytes of UTF-8.
    pub links_are_utf16: bool,
    /// The language of the words that Content MathML is drawn with, such as "if", as
    /// `mml_node_read` takes one. The nearest `xml:lang` or `lang` in the markup counts before it. Empty,
    /// and a language without words, is English.
    pub locale: MMLString,
}

const NO_STYLE: MMLStyle = MMLStyle {
    font_size: 0.0,
    color: MMLColor { red: 0.0, green: 0.0, blue: 0.0, alpha: 0.0 },
    display: false,
    script_forms: false,
    device_scale: 0.0,
    images: std::ptr::null(),
    image_count: 0,
    links: MMLLinks::Off as u32,
    links_are_utf16: false,
    locale: MMLString::EMPTY,
};

/// Black inline math at `font_size` points, with script forms, without images.
#[unsafe(no_mangle)]
pub extern "C" fn mml_style(font_size: f64) -> MMLStyle {
    guard!(NO_STYLE, {
        let style = Style::new(font_size);
        MMLStyle { font_size, color: style.color.into(), display: style.display, script_forms: style.script_forms, ..NO_STYLE }
    })
}

/// A row, with its commands, its elements and its links.
pub type RowParts = (MMLRow, Vec<MMLCommand>, Vec<MMLElement>, Vec<MMLLink>);

/// A formula laid out in rows, with what to draw for each. It never changes.
pub struct MMLLayout {
    carets: Arc<Carets>,
    metrics: MMLMetrics,
    rows: Vec<RowParts>,
    fonts: Vec<Arc<Face>>,
    /// What the commands and the elements point into.
    drawn: Vec<Row>,
    _paths: Vec<Vec<MMLPathElement>>,
}

/// The size of a layout, from the left end of its first row's baseline.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct MMLMetrics {
    pub width: f64,
    pub ascent: f64,
    /// Down through the last row.
    pub descent: f64,
    /// How far the math axis is above the baseline.
    pub axis_height: f64,
    /// The width of the widest unit that cannot break: the least maximum width at which no row
    /// overflows.
    pub widest_unbreakable_width: f64,
}

/// One row of a layout.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct MMLRow {
    /// The left end of its baseline, from the layout's.
    pub origin: MMLPoint,
    pub width: f64,
    pub ascent: f64,
    pub descent: f64,
}

/// Where a row draws an element with an `id` or an `href`, or with links any element.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MMLElement {
    /// The element's `id`; empty without one.
    pub id: MMLString,
    /// Its `href`, as the markup has it; empty without one.
    pub href: MMLString,
    /// Its box, made larger to cover what it draws, from the left end of the row's baseline.
    pub frame: MMLRect,
    /// Its place in document order, where the root is 0 and every element counts, or -1 without links.
    pub index: i64,
}

/// What a command, or some of its glyphs, is drawn for.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct MMLLink {
    /// The place of the command among the row's.
    pub command: usize,
    /// Which of the command's glyphs, for links of characters. Empty for a whole command.
    pub glyphs: MMLRange,
    /// The element that draws it, by its place in document order, as `MMLElement.index` is.
    pub element: usize,
    /// Whether it is drawn for a part of the element's text, as a rule, a radical sign and the quotation
    /// marks of an `ms` are not. Only links of characters say so.
    pub has_text: bool,
    /// That part, in the unit that `MMLStyle.links_are_utf16` asks for.
    pub text: MMLRange,
    /// Its box, from the left end of the row's baseline.
    pub frame: MMLRect,
}

/// The boxes of the elements of a layout, to look up by a point. It never changes, and does not need the
/// layout that it is made from.
pub struct MMLElementBoxes(ElementBoxes, Arc<Carets>);

/// An element at a point of a layout, or near it.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct MMLFoundElement {
    /// The row that has the box that was found.
    pub row: usize,
    /// Its place among that row's elements, those of `mml_layout_elements`.
    pub place: usize,
    /// How far the point is from the box: 0 in it and on its edges.
    pub distance: f64,
}

/// Glyphs of one face at one size.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MMLGlyphs {
    /// For `mml_layout_face`.
    pub face: usize,
    /// Points per em.
    pub size: f64,
    pub glyphs: *const u16,
    /// Each glyph's origin, from the command's.
    pub positions: *const MMLPoint,
    pub count: usize,
    /// Whether to draw the run mirrored, each x becoming `reflection_width` - x.
    pub is_reflected: bool,
    pub reflection_width: f64,
    /// Applied to each glyph about its own origin; the identity for most runs.
    pub transform: MMLTransform,
    /// What the glyphs cover as drawn, reflected where the run is, from the command's origin. Empty
    /// without ink, as for a space.
    pub ink: MMLRect,
}

/// What an element of a path does: the number in `MMLPathElement.verb`.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MMLPathVerb {
    /// To `points[0]`.
    Move,
    /// To `points[0]`.
    Line,
    /// A quadratic Bézier by `points[0]` to `points[1]`.
    Quad,
    /// A cubic Bézier by `points[0]` and `points[1]` to `points[2]`.
    Curve,
    /// Back to where the last move went.
    Close,
}

numbered!(MMLPathVerb: Move, Line, Quad, Curve, Close);

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct MMLPathElement {
    /// An `MMLPathVerb`. The paths of a layout have no other number here.
    pub verb: u32,
    /// Those the verb does not name are zero.
    pub points: [MMLPoint; 3],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MMLPath {
    pub elements: *const MMLPathElement,
    pub count: usize,
    /// Whether to fill the path, by the nonzero rule, rather than stroke it.
    pub is_filled: bool,
    /// For strokes, which have round caps and joins.
    pub line_width: f64,
    /// Lengths to stroke and skip in turn; none for a solid line.
    pub dashes: *const f64,
    pub dash_count: usize,
}

/// An image to scale to `rect`. The command's color fills an image that is a mask.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MMLImagePlace {
    /// The `mglyph`'s `src`.
    pub source: MMLString,
    pub rect: MMLRect,
}

/// Which member of `MMLContent` a command has.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MMLCommandKind {
    Glyphs,
    /// A rectangle to fill.
    Rect,
    Path,
    Image,
}

/// What to draw: the member that the command's `kind` names.
#[repr(C)]
#[derive(Clone, Copy)]
pub union MMLContent {
    pub glyphs: MMLGlyphs,
    pub rect: MMLRect,
    pub path: MMLPath,
    pub image: MMLImagePlace,
}

/// One thing to draw.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MMLCommand {
    /// What the coordinates in `content` are from, itself from the left end of the row's baseline.
    pub origin: MMLPoint,
    pub color: MMLColor,
    pub kind: MMLCommandKind,
    pub content: MMLContent,
}

/// Lays out a formula, usually a `math` element, and breaks it into rows no wider than
/// `maximum_width` (INFINITY for no limit), the first no wider than `first_row_maximum_width` (NaN
/// for the same). On success `*result` is a layout to free with `mml_layout_free`; otherwise it is
/// NULL, and `*detail`, unless `detail` is NULL, may be a text to free with `mml_text_free`. Without
/// `fonts`, which `mml_fonts_new` does not return for a face that is no font, the status is
/// `MML_STATUS_FONT_UNAVAILABLE`, whatever the formula is.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_layout_new(
    node: *const MMLNode,
    fonts: *const MMLFonts,
    style: *const MMLStyle,
    maximum_width: f64,
    first_row_maximum_width: f64,
    result: *mut *mut MMLLayout,
    detail: *mut *mut MMLText,
) -> MMLStatus {
    guard!(unsafe { internal(result, detail) }, {
        let (Some(root), Some(style)) = (unsafe { self::node(node) }, unsafe { style.as_ref() }) else {
            unsafe { clear(result, detail) };
            return MMLStatus::InvalidArgument;
        };
        let Some(fonts) = (unsafe { fonts.as_ref() }) else {
            unsafe { clear(result, detail) };
            return if result.is_null() { MMLStatus::InvalidArgument } else { MMLStatus::FontUnavailable };
        };
        unsafe {
            finish(result, detail, || {
                let images: Images = slice(style.images, style.image_count).iter().map(|image| (image.source.text().into_owned(), core_image(image))).collect();
                let MMLColor { red, green, blue, alpha } = style.color;
                let is_utf16 = style.links_are_utf16 && MMLLinks::numbered(style.links) == Some(MMLLinks::Characters);
                let locale = style.locale.text();
                let style = Style::new(style.font_size)
                    .with_color(Color { red, green, blue, alpha })
                    .with_display(style.display)
                    .with_script_forms(style.script_forms)
                    .with_images(&images)
                    .with_device_scale(style.device_scale)
                    .with_links(match MMLLinks::numbered(style.links) {
                        Some(MMLLinks::Elements) => Links::Elements,
                        Some(MMLLinks::Characters) => Links::Characters,
                        Some(MMLLinks::Off) | None => Links::Off,
                    })
                    .with_locale(&locale);
                let first = (!first_row_maximum_width.is_nan()).then_some(first_row_maximum_width);
                lines(root, &fonts.0, &style, maximum_width, first).map(|layout| MMLLayout::new(layout, root, is_utf16, style.links == Links::Characters))
            })
        }
    })
}

fn core_image(image: &MMLImage) -> Image {
    let present = |value: f64| (!value.is_nan()).then_some(value);
    let mut result = Image::new(image.width, image.height);
    result.stretch_direction = match image.stretch {
        direction if direction == MMLStretch::Horizontal as u32 => Some(StretchDirection::Horizontal),
        direction if direction == MMLStretch::Vertical as u32 => Some(StretchDirection::Vertical),
        _ => None,
    };
    result.italic_correction = present(image.italic_correction);
    result.top_accent_attachment = present(image.top_accent_attachment);
    result
}

/// The part `range` of the text of `element`, in UTF-16 units with the `texts` of the elements. `known` has
/// the index of each text that was asked for.
fn text_range(range: &std::ops::Range<usize>, element: usize, texts: Option<&HashMap<usize, &str>>, known: &mut HashMap<usize, Vec<(usize, usize)>>) -> MMLRange {
    let Some(text) = texts.and_then(|texts| texts.get(&element)) else { return range.clone().into() };
    let known = known.entry(element).or_insert_with(|| units::index(text));
    MMLRange { start: units::units_before(text, known, range.start), end: units::units_before(text, known, range.end) }
}

impl MMLLayout {
    /// Character links supply the caret positions. Both use the units requested by the host.
    fn new(layout: DisplayList, root: &Node, is_utf16: bool, characters: bool) -> Self {
        let texts = is_utf16.then(|| math_motif::c_interface::texts(root));
        let mut known = HashMap::new();
        let metrics = MMLMetrics {
            width: layout.width,
            ascent: layout.ascent,
            descent: layout.descent,
            axis_height: layout.axis_height,
            widest_unbreakable_width: layout.widest_unbreakable_width,
        };
        let text = |text: &Option<String>| text.as_deref().map_or(MMLString::EMPTY, MMLString::lend);
        let mut paths = Vec::new();
        let rows = layout.rows.iter().map(|drawn| {
            let row = MMLRow { origin: drawn.origin.into(), width: drawn.width, ascent: drawn.ascent, descent: drawn.descent };
            let elements = drawn.elements.iter().map(|element| MMLElement { id: text(&element.id), href: text(&element.href), frame: element.frame.into(), index: element.index.map_or(-1, |index| index as i64) }).collect();
            let link = |link: &Link| MMLLink {
                command: link.command,
                glyphs: link.glyphs.clone().into(),
                element: link.element,
                has_text: link.text.is_some(),
                text: link.text.as_ref().map_or(MMLRange::EMPTY, |range| text_range(range, link.element, texts.as_ref(), &mut known)),
                frame: link.frame.into(),
            };
            let links = drawn.links.iter().map(link).collect();
            (row, commands(&drawn.items, &mut paths), elements, links)
        });
        let rows = rows.collect();
        // Moving the rows and the paths leaves what they hold where it is.
        let mut carets = if characters { layout.carets(root) } else { Carets::default() };
        if is_utf16 {
            math_motif::c_interface::map_caret_offsets(&mut carets, |element, offset| text_range(&(offset..offset), element, texts.as_ref(), &mut known).start);
        }
        MMLLayout { carets: Arc::new(carets), metrics, rows, fonts: layout.fonts, drawn: layout.rows, _paths: paths }
    }

    /// Its size, its faces in the order of their numbers, and its rows.
    pub(crate) fn parts(&self) -> (MMLMetrics, &[Arc<Face>], &[RowParts]) {
        (self.metrics, &self.fonts, &self.rows)
    }
}

/// `items` without their groups, pointing into them and into what is added to `paths`.
fn commands(items: &[Item], paths: &mut Vec<Vec<MMLPathElement>>) -> Vec<MMLCommand> {
    let mut drawn = Vec::new();
    flatten(items, Point::default(), &mut drawn);
    let mut path = |path: &math_motif::geometry::Path, line_width: f64, is_filled: bool, dashes: &[f64]| {
        let elements: Vec<MMLPathElement> = path.elements.iter().map(path_element).collect();
        let content = MMLPath { elements: elements.as_ptr(), count: elements.len(), is_filled, line_width, dashes: dashes.as_ptr(), dash_count: dashes.len() };
        paths.push(elements);
        (MMLCommandKind::Path, MMLContent { path: content })
    };
    drawn
        .into_iter()
        .filter_map(|command| {
            // The match below needs a wildcard, since a later version of the core can add an item. This
            // one has none, so a new item does not compile here until it has a command of its own.
            match ItemKind::from(command.item) {
                ItemKind::Glyphs | ItemKind::Rect | ItemKind::Path | ItemKind::Dashes | ItemKind::Image | ItemKind::Group => {}
            }
            let (color, (kind, content)) = match command.item {
                Item::Glyphs(run) => {
                    let glyphs = MMLGlyphs {
                        face: run.font,
                        size: run.size,
                        glyphs: run.glyphs.as_ptr(),
                        positions: run.positions.as_ptr().cast(),
                        count: run.glyphs.len().min(run.positions.len()),
                        is_reflected: run.reflection_width.is_some(),
                        reflection_width: run.reflection_width.unwrap_or(0.0),
                        transform: run.glyph_transform.as_deref().copied().unwrap_or(Affine::IDENTITY).into(),
                        ink: run.ink.into(),
                    };
                    (run.color, (MMLCommandKind::Glyphs, MMLContent { glyphs }))
                }
                Item::Rect(rect, color) => (*color, (MMLCommandKind::Rect, MMLContent { rect: (*rect).into() })),
                Item::Path { path: shape, line_width, color, fill } => (*color, path(shape, *line_width, *fill, &[])),
                Item::Dashes { path: shape, line_width, color, lengths } => {
                    let is_pattern = lengths.iter().all(|length| length.is_finite() && *length > 0.0);
                    (*color, path(shape, *line_width, false, if is_pattern { lengths } else { &[] }))
                }
                Item::Image { source, rect, color } => (*color, (MMLCommandKind::Image, MMLContent { image: MMLImagePlace { source: MMLString::lend(source), rect: (*rect).into() } })),
                _ => return None,
            };
            Some(MMLCommand { origin: command.origin.into(), color: color.into(), kind, content })
        })
        .collect()
}

fn path_element(element: &PathElement) -> MMLPathElement {
    let zero = Point::default();
    let (verb, points) = match *element {
        PathElement::MoveTo(p) => (MMLPathVerb::Move, [p, zero, zero]),
        PathElement::LineTo(p) => (MMLPathVerb::Line, [p, zero, zero]),
        PathElement::QuadTo(c, p) => (MMLPathVerb::Quad, [c, p, zero]),
        PathElement::CurveTo(c0, c1, p) => (MMLPathVerb::Curve, [c0, c1, p]),
        PathElement::Close => (MMLPathVerb::Close, [zero; 3]),
    };
    MMLPathElement { verb: verb as u32, points: points.map(MMLPoint::from) }
}

/// The reverse of [`path_element`], for an element that a host wrote: false, and nothing added, where its
/// verb is none.
pub(crate) fn add_path_element(path: &mut Path, element: &MMLPathElement) -> bool {
    let [a, b, c] = element.points.map(|point| Point::new(point.x, point.y));
    match MMLPathVerb::numbered(element.verb) {
        Some(MMLPathVerb::Move) => path.move_to(a),
        Some(MMLPathVerb::Line) => path.line_to(a),
        Some(MMLPathVerb::Quad) => path.quad_to(a, b),
        Some(MMLPathVerb::Curve) => path.curve_to(a, b, c),
        Some(MMLPathVerb::Close) => path.close(),
        None => return false,
    }
    true
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_layout_free(layout: *mut MMLLayout) {
    guard!((), unsafe { free(layout) })
}

const NO_METRICS: MMLMetrics = MMLMetrics { width: 0.0, ascent: 0.0, descent: 0.0, axis_height: 0.0, widest_unbreakable_width: 0.0 };
const NO_ROW: MMLRow = MMLRow { origin: MMLPoint { x: 0.0, y: 0.0 }, width: 0.0, ascent: 0.0, descent: 0.0 };

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_layout_metrics(layout: *const MMLLayout) -> MMLMetrics {
    guard!(NO_METRICS, unsafe { layout.as_ref() }.map_or(NO_METRICS, |layout| layout.metrics))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_layout_row_count(layout: *const MMLLayout) -> usize {
    guard!(0, unsafe { layout.as_ref() }.map_or(0, |layout| layout.rows.len()))
}

/// The row at `index`, zero past the last.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_layout_row(layout: *const MMLLayout, index: usize) -> MMLRow {
    guard!(NO_ROW, unsafe { layout.as_ref() }.and_then(|layout| layout.rows.get(index)).map_or(NO_ROW, |(row, ..)| *row))
}

/// What to draw for the row at `index`, in order, and in `*count` how many there are.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_layout_commands(layout: *const MMLLayout, index: usize, count: *mut usize) -> *const MMLCommand {
    guard!(unsafe { lend_slice(&[], count) }, {
        let commands = unsafe { layout.as_ref() }.and_then(|layout| layout.rows.get(index)).map_or(&[][..], |(_, commands, ..)| commands);
        unsafe { lend_slice(commands, count) }
    })
}

/// Where the row at `index` draws the marked elements, those with an `id` or an `href`, in document
/// order, and in `*count` how many places there are. An element has a place on each line it is on:
/// each row it breaks over, and each line it is on of a part that wraps, as a numerator may. One
/// that is drawn twice, as an operator repeated where a line breaks is, has both places, and one
/// that the row does not draw has none. With links, every element has its places, and one that has a
/// box and draws nothing has that box.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_layout_elements(layout: *const MMLLayout, index: usize, count: *mut usize) -> *const MMLElement {
    guard!(unsafe { lend_slice(&[], count) }, {
        let elements = unsafe { layout.as_ref() }.and_then(|layout| layout.rows.get(index)).map_or(&[][..], |(_, _, elements, _)| elements);
        unsafe { lend_slice(elements, count) }
    })
}

/// A caret in reading order, relative to the first baseline, y up. The offset counts bytes
/// unless the layout requests UTF-16. The line has zero width.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MMLCaret {
    pub element: usize,
    pub offset: usize,
    pub row: usize,
    pub line: MMLRect,
}

/// Character links provide the stops. Returns their count and writes up to capacity stops.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_carets(boxes: *const MMLElementBoxes, output: *mut MMLCaret, capacity: usize) -> usize {
    guard!(0, {
        let Some(boxes) = (unsafe { boxes.as_ref() }) else { return 0 };
        let stops = boxes.1.stops();
        if !output.is_null() {
            for (i, stop) in stops.iter().take(capacity).enumerate() {
                let value = MMLCaret { element: stop.element, offset: stop.offset, row: stop.row, line: stop.line.into() };
                unsafe { output.add(i).write(value) };
            }
        }
        stops.len()
    })
}

/// The nearest caret index, or SIZE_MAX for no stops or a nonfinite point. Ties favor
/// the left edge by default and the right edge with prefer_right.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_nearest_caret(boxes: *const MMLElementBoxes, point: MMLPoint, prefer_right: bool) -> usize {
    guard!(usize::MAX, {
        unsafe { boxes.as_ref() }.and_then(|boxes| boxes.1.nearest(Point::new(point.x, point.y), prefer_right)).unwrap_or(usize::MAX)
    })
}

/// Number of selection rectangles between two caret indices. Writes up to capacity rectangles.
/// A missing layout or an invalid index gives zero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_selection_rects(boxes: *const MMLElementBoxes, anchor: usize, focus: usize, output: *mut MMLRect, capacity: usize) -> usize {
    guard!(0, {
        let Some(boxes) = (unsafe { boxes.as_ref() }) else { return 0 };
        let rects = boxes.1.selection(anchor, focus);
        if !output.is_null() {
            for (i, rect) in rects.iter().take(capacity).enumerate() {
                unsafe { output.add(i).write((*rect).into()) };
            }
        }
        rects.len()
    })
}

/// The boxes that `mml_layout_elements` has of every row, for `mml_element_boxes_at`, to free with
/// `mml_element_boxes_free`. NULL where there is none: without links, for a formula of which no element has
/// an `id` or an `href`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_layout_element_boxes(layout: *const MMLLayout) -> *mut MMLElementBoxes {
    guard!(std::ptr::null_mut(), {
        let Some(layout) = (unsafe { layout.as_ref() }) else { return std::ptr::null_mut() };
        let boxes = Some(ElementBoxes::new(&layout.drawn));
        boxes.filter(|boxes| !boxes.is_empty()).map_or(std::ptr::null_mut(), |boxes| Box::into_raw(Box::new(MMLElementBoxes(boxes, layout.carets.clone()))))
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_element_boxes_free(boxes: *mut MMLElementBoxes) {
    guard!((), unsafe { free(boxes) })
}

/// The elements no farther than `distance` from `point`, which is from the left end of the first row's
/// baseline, y up. Writes the first `capacity` of them to `found`, and returns how many there are: never
/// more than the layout has boxes.
///
/// The closest is first, and of those that are as close the one later in the document, so that an element
/// is before those that hold it. One with several boxes, as one that breaks over rows has, is there once,
/// with its closest. There are none for a point that is not finite, a distance that is negative or not a
/// number, and `boxes` that are NULL. An infinite distance finds every element.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_element_boxes_at(
    boxes: *const MMLElementBoxes,
    point: MMLPoint,
    distance: f64,
    found: *mut MMLFoundElement,
    capacity: usize,
) -> usize {
    guard!(0, {
        let at = unsafe { boxes.as_ref() }.map(|boxes| boxes.0.at(Point::new(point.x, point.y), distance)).unwrap_or_default();
        if !found.is_null() {
            for (index, element) in at.iter().take(capacity).enumerate() {
                let element = MMLFoundElement { row: element.row, place: element.place, distance: element.distance };
                unsafe { found.add(index).write(element) };
            }
        }
        at.len()
    })
}

/// What the commands of the row at `index` are drawn for, in their order, and in `*count` how many links
/// there are: none without `MMLStyle.links`, one for each command with `MML_LINKS_ELEMENTS`, and with
/// `MML_LINKS_CHARACTERS` one for each run of glyphs that draw one character, or characters that share
/// glyphs, and one for each command without glyphs.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_layout_links(layout: *const MMLLayout, index: usize, count: *mut usize) -> *const MMLLink {
    guard!(unsafe { lend_slice(&[], count) }, {
        let links = unsafe { layout.as_ref() }.and_then(|layout| layout.rows.get(index)).map_or(&[][..], |(_, _, _, links)| links);
        unsafe { lend_slice(links, count) }
    })
}

/// How many faces the layout's glyphs are of.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_layout_face_count(layout: *const MMLLayout) -> usize {
    guard!(0, unsafe { layout.as_ref() }.map_or(0, |layout| layout.fonts.len()))
}

/// The face that `MMLGlyphs.face` numbers, NULL past the last: the very one the host made, where it
/// did. It belongs to the layout, unless retained.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_layout_face(layout: *const MMLLayout, index: usize) -> *const MMLFace {
    guard!(std::ptr::null(), unsafe { layout.as_ref() }.and_then(|layout| layout.fonts.get(index)).map_or(std::ptr::null(), |face| Arc::as_ptr(face).cast()))
}

// What an object of the interface is made of, each of which several threads read at once: a layout, a
// tree, fonts and a catalog.
const fn shared<T: Send + Sync>() {}
const _: () = shared::<(Vec<Row>, ElementBoxes, Vec<Arc<Face>>, math_motif::mathml::Node, math_motif::font::FontStack, math_motif::speech::Catalog)>();
