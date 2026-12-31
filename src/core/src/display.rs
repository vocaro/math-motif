//! What a layout draws: the items that a host's renderer draws into its own graphics context.
//!
//! Geometry is in points, y up, relative to each row's baseline origin. Items nest in groups with
//! an offset, as the boxes of a layout nest; [`flatten`] lists them for a renderer, each with the
//! origin it is drawn at.
//!
//! A layout is a [`DisplayList`]: its size, its rows and the faces it draws with. Glyph runs name
//! their face by index into [`DisplayList::fonts`], so a renderer draws with exactly the bytes and
//! variations the core shaped with, fallback faces included. Images are placeholders keyed by
//! the `mglyph` source; the host resolves and draws them.

use std::ops::Range;
use std::sync::Arc;

use crate::color;
use crate::font::Face;
use crate::geometry::{Affine, Path, Point, Rect};

pub(crate) mod at_point;
mod caret;
pub use caret::{Caret, Carets};

pub use at_point::FoundElement;

/// A color with straight (not premultiplied) components from 0 through 1.
#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(C)]
pub struct Color {
    /// The red component.
    pub red: f64,
    /// The green component.
    pub green: f64,
    /// The blue component.
    pub blue: f64,
    /// The opacity: 0 is transparent and 1 is opaque.
    pub alpha: f64,
}

impl Color {
    /// Opaque black.
    pub const BLACK: Color = Color { red: 0.0, green: 0.0, blue: 0.0, alpha: 1.0 };

    const NAMES: [(&'static str, u32); 20] = [
        ("black", 0x000000),
        ("silver", 0xC0C0C0),
        ("gray", 0x808080),
        ("grey", 0x808080),
        ("white", 0xFFFFFF),
        ("maroon", 0x800000),
        ("red", 0xFF0000),
        ("purple", 0x800080),
        ("fuchsia", 0xFF00FF),
        ("magenta", 0xFF00FF),
        ("green", 0x008000),
        ("lime", 0x00FF00),
        ("olive", 0x808000),
        ("yellow", 0xFFFF00),
        ("navy", 0x000080),
        ("blue", 0x0000FF),
        ("teal", 0x008080),
        ("aqua", 0x00FFFF),
        ("cyan", 0x00FFFF),
        ("orange", 0xFFA500),
    ];

    /// The color a MathML attribute names, or `None` when it names none: `#rgb`, `#rgba`,
    /// `#rrggbb`, `#rrggbbaa`, `transparent`, the HTML 4 color keywords, `grey`, `magenta`, `cyan`
    /// and `orange`, and `rgb()` and `rgba()` as CSS Color 4 has them. Case and the white space
    /// around it are ignored. More than 256 bytes name no color.
    pub fn parse(value: &str) -> Option<Color> {
        if value.len() > color::LENGTH {
            return None;
        }
        let text = value.trim().to_ascii_lowercase();
        if text == "transparent" {
            return Some(Color { red: 0.0, green: 0.0, blue: 0.0, alpha: 0.0 });
        }
        if let Some(&(_, rgb)) = Color::NAMES.iter().find(|&&(name, _)| name == text) {
            return Some(Color::rgba(rgb << 8 | 0xFF));
        }
        let Some(digits) = text.strip_prefix('#') else { return color::rgb(&text) };
        if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        let number = u32::from_str_radix(digits, 16).ok()?;
        match digits.len() {
            3 | 4 => {
                let count = digits.len() as u32;
                let mut expanded = 0u32;
                for index in 0..count {
                    let nibble = number >> (4 * (count - 1 - index)) & 0xF;
                    expanded = expanded << 8 | nibble << 4 | nibble;
                }
                Some(Color::rgba(if count == 3 { expanded << 8 | 0xFF } else { expanded }))
            }
            6 => Some(Color::rgba(number << 8 | 0xFF)),
            8 => Some(Color::rgba(number)),
            _ => None,
        }
    }

    fn rgba(value: u32) -> Color {
        let channel = |shift: u32| f64::from(value >> shift & 0xFF) / 255.0;
        Color { red: channel(24), green: channel(16), blue: channel(8), alpha: channel(0) }
    }
}

/// Glyphs of one face at one size and color.
#[derive(Clone, PartialEq, Debug)]
#[non_exhaustive]
pub struct GlyphRun {
    /// Index into the [`DisplayList::fonts`] of the layout the run belongs to.
    pub font: usize,
    /// Points per em.
    pub size: f64,
    /// The glyphs' ids in the face, in the order they are drawn.
    pub glyphs: Vec<u16>,
    /// Each glyph's origin, relative to the run's container.
    pub positions: Vec<Point>,
    /// The color the glyphs are filled with.
    pub color: Color,
    /// Ink bounds, relative to the same origin as the positions.
    pub ink: Rect,
    /// Set where the run is drawn mirrored, each x becoming this less x, as surds, beveled fractions'
    /// slashes and symbols such as ∑ are in right-to-left formulas. Ink is already reflected.
    pub reflection_width: Option<f64>,
    /// A transform applied to each glyph about its origin, for scaled image-like tokens.
    pub glyph_transform: Option<Box<Affine>>,
    /// What each glyph is of, when the layout links characters.
    pub(crate) origins: Option<Arc<Vec<GlyphOrigin>>>,
}

/// What a glyph is drawn for.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum GlyphSource {
    /// These bytes of the text of the element that draws the run.
    Text(u32, u32),
    /// Another element in that one, by its number among those the layout reports: an `mglyph` drawn as
    /// its `alt`.
    Element(usize),
    /// No text of the formula, as the quotation marks of an `ms`.
    Nothing,
}

/// What a glyph is of, and its box in the run: as wide as its advance, and covering its ink.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct GlyphOrigin {
    pub source: GlyphSource,
    pub rect: Rect,
}

impl GlyphRun {
    /// `glyphs` of the face at the index `font`, at `size` points per em, each at its place in
    /// `positions`, in `color`, with `ink` for their bounds. The run is neither mirrored nor
    /// transformed.
    pub fn new(font: usize, size: f64, glyphs: Vec<u16>, positions: Vec<Point>, color: Color, ink: Rect) -> Self {
        GlyphRun { font, size, glyphs, positions, color, ink, reflection_width: None, glyph_transform: None, origins: None }
    }

    /// The run drawn mirrored, each x becoming `width` less x. Its ink is to be reflected already.
    pub fn with_reflection_width(mut self, width: f64) -> Self {
        self.reflection_width = Some(width);
        self
    }

    /// The run with `transform` applied to each glyph about its origin.
    pub fn with_glyph_transform(mut self, transform: Affine) -> Self {
        self.glyph_transform = Some(Box::new(transform));
        self
    }

    /// Moves the boxes of the glyphs as `place` does.
    pub(crate) fn place_origins(&mut self, place: impl Fn(Rect) -> Rect) {
        if let Some(origins) = &mut self.origins {
            for origin in Arc::make_mut(origins) {
                origin.rect = place(origin.rect);
            }
        }
    }
}

/// The box of a marked element, one with an `id` or an `href`: its layout box, made larger to cover
/// what it draws. With [`links`](crate::layout::Style::links), every element is marked.
#[derive(Clone, Copy, PartialEq, Debug)]
#[non_exhaustive]
pub struct Frame {
    /// Which of the elements that the layout reports, counted from zero in document order.
    pub element: usize,
    /// The box, relative to the origin of the group or box that holds the frame.
    pub rect: Rect,
    pub(crate) role: Role,
}

/// What a [`Frame`] says of the box that holds it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Role {
    /// The box is the element, and nothing is said of what draws what is in it: without links.
    Marked,
    /// As [`Role::Marked`], for a blank, which has a box though nothing is drawn in it.
    Blank,
    /// The box is the element, which draws what is in the box and in no other element's.
    Whole,
    /// The element is somewhere in the box, and no box is it.
    Part,
    /// The box is a piece of the element, whose own is around all of them on the row.
    Piece,
    /// The element draws what is in the box. The frame is not the element's box.
    Drawer,
}

impl Frame {
    /// The frame of `element` where its box is `rect`.
    pub(crate) fn new(element: usize, rect: Rect, role: Role) -> Self {
        Frame { element, rect, role }
    }

    /// Says that `element` draws what is in a box.
    pub(crate) fn drawer(element: usize) -> Self {
        Frame { element, rect: Rect::default(), role: Role::Drawer }
    }
}

/// One drawing operation. Paths and dashes are stroked with round caps and joins.
#[derive(Clone, PartialEq, Debug)]
#[non_exhaustive]
pub enum Item {
    /// Glyphs of one face at one size and color.
    Glyphs(GlyphRun),
    /// A filled rectangle.
    Rect(Rect, Color),
    /// Stroked with `line_width`, or filled when `fill` is set.
    Path {
        /// What is stroked or filled.
        path: Path,
        /// The width of the stroke, in points. A filled path does not use it.
        line_width: f64,
        /// The color of the stroke or the fill.
        color: Color,
        /// Whether the path is filled, not stroked.
        fill: bool,
    },
    /// Stroked in dashes of `lengths`, drawn and skipped in turn. The path is whole and the
    /// renderer dashes it: a dashed path would have as many pieces as its length holds dashes.
    /// A pattern with a length that is not finite and positive is drawn solid.
    Dashes {
        /// What is stroked.
        path: Path,
        /// The width of the stroke, in points.
        line_width: f64,
        /// The color of the stroke.
        color: Color,
        /// The lengths, in points, of a dash, the gap after it, the next dash and so on, repeated
        /// along the path.
        lengths: Vec<f64>,
    },
    /// An `mglyph` image scaled to fill `rect`. `color` fills an image mask, which has no color
    /// of its own.
    Image {
        /// The `src` of the `mglyph`, by which the host finds the image.
        source: String,
        /// Where the image goes.
        rect: Rect,
        /// The color for an image mask.
        color: Color,
    },
    /// Nested items, offset by `at`: a box placed in another. `frames` are the marked elements the
    /// box is, offset as its items are.
    Group {
        /// What the box draws, relative to `at`.
        items: Arc<Vec<Item>>,
        /// The origin of the box, relative to the group's container.
        at: Point,
        /// The marked elements whose box this is, relative to `at`.
        frames: Vec<Frame>,
    },
}

/// What a box draws: a list that the copies of the box, and the groups it is placed in, share until
/// one of them changes it.
#[derive(Clone, Default)]
pub(crate) struct Items(Option<Arc<Vec<Item>>>);

impl Items {
    /// The list as a group has it.
    pub(crate) fn shared(&self) -> Arc<Vec<Item>> {
        self.0.clone().unwrap_or_default()
    }
}

impl From<Vec<Item>> for Items {
    fn from(items: Vec<Item>) -> Self {
        Items(Some(Arc::new(items)))
    }
}

impl From<Arc<Vec<Item>>> for Items {
    fn from(items: Arc<Vec<Item>>) -> Self {
        Items(Some(items))
    }
}

impl std::ops::Deref for Items {
    type Target = Vec<Item>;

    fn deref(&self) -> &Vec<Item> {
        static NONE: Vec<Item> = Vec::new();
        self.0.as_deref().unwrap_or(&NONE)
    }
}

impl std::ops::DerefMut for Items {
    fn deref_mut(&mut self) -> &mut Vec<Item> {
        Arc::make_mut(self.0.get_or_insert_default())
    }
}

impl PartialEq for Items {
    fn eq(&self, other: &Self) -> bool {
        **self == **other
    }
}

impl std::fmt::Debug for Items {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        (**self).fmt(formatter)
    }
}

/// An element where a row has it: a marked one, with an `id` or an `href`, or any with
/// [`links`](crate::layout::Style::links).
#[derive(Clone, PartialEq, Debug)]
#[non_exhaustive]
pub struct PlacedElement {
    /// Which element of the tree it is, with [`links`](crate::layout::Style::links): every element
    /// counts, in document order, and the root is 0. `None` without them.
    pub index: Option<usize>,
    /// Its `id`, unless it has none or an empty one.
    pub id: Option<String>,
    /// Its `href`, likewise.
    pub href: Option<String>,
    /// Its box from the left end of the row's baseline, y up: its layout box, made larger to cover
    /// what it draws.
    pub frame: Rect,
    /// Which element it is among those of the layout, with links or without: greater for one later in the
    /// document, and the same for each box of one.
    pub(crate) order: usize,
}

/// What draws a drawing command, or some of its glyphs (see [`links`](crate::layout::Style::links)).
#[derive(Clone, PartialEq, Debug)]
#[non_exhaustive]
pub struct Link {
    /// Which of the row's [`draw_commands`](Row::draw_commands).
    pub command: usize,
    /// Which glyphs of a run, for links of characters; empty for the whole of a command.
    pub glyphs: Range<usize>,
    /// The element that draws it, counted as [`PlacedElement::index`] is. A fraction's bar is the
    /// fraction's, and the brackets of an `mfenced` are the `mfenced`'s.
    pub element: usize,
    /// The part of the element's text that it is, in bytes, for links of characters. `None` for what
    /// is not drawn from the element's text, such as a rule or the quotation marks of an `ms`.
    pub text: Option<Range<usize>>,
    /// Its box from the left end of the row's baseline, y up: the ink, and for characters their
    /// advance too.
    pub frame: Rect,
}

/// One row of a layout: a whole formula, or one line of a broken one. It covers its ink, so that a
/// host may clip to it.
#[derive(Clone, PartialEq, Debug, Default)]
#[non_exhaustive]
pub struct Row {
    /// The left end of the row's baseline, from the layout's origin.
    pub origin: Point,
    /// How wide the row is.
    pub width: f64,
    /// How far the row reaches above its baseline.
    pub ascent: f64,
    /// How far the row reaches below its baseline, positive downward.
    pub descent: f64,
    /// What the row draws, relative to its origin. Copies of the row share it.
    pub items: Arc<Vec<Item>>,
    /// The marked elements the row draws, those with an `id` or an `href`, in document order: one
    /// drawn twice, as an operator repeated where a line breaks is, is here twice. With
    /// [`links`](crate::layout::Style::links), all the elements the row places.
    pub elements: Vec<PlacedElement>,
    /// What each drawing command is of, in drawing order. Empty unless the style asks for
    /// [`links`](crate::layout::Style::links).
    pub links: Vec<Link>,
}

impl Drop for Row {
    /// Releases the groups without a call for each level.
    fn drop(&mut self) {
        let mut pending = vec![std::mem::take(&mut self.items)];
        while let Some(items) = pending.pop() {
            // Items that something else still has are not released.
            for item in Arc::into_inner(items).into_iter().flatten() {
                if let Item::Group { items, .. } = item { pending.push(items); }
            }
        }
    }
}

/// A laid-out formula, ready to draw. Its origin is the left end of its first row's baseline.
#[derive(Clone, Default)]
#[non_exhaustive]
pub struct DisplayList {
    /// How far the rows together reach right of the origin.
    pub width: f64,
    /// How far they reach above the first row's baseline.
    pub ascent: f64,
    /// How far they reach below the first row's baseline, positive downward.
    pub descent: f64,
    /// How far the math axis is above the baseline.
    pub axis_height: f64,
    /// The width of the widest unit that cannot break: the narrowest maximum width at which no
    /// row overflows.
    pub widest_unbreakable_width: f64,
    /// The rows, from the top down.
    pub rows: Vec<Row>,
    /// The faces that the glyph runs of the rows index.
    pub fonts: Vec<Arc<Face>>,
}

/// One item with its absolute origin, in drawing order.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct DrawCommand<'a> {
    /// What to draw: never a group.
    pub item: &'a Item,
    /// Where the item's own coordinates start from.
    pub origin: Point,
}

impl DisplayList {
    /// Every item other than groups, with the absolute origin it is drawn at, in order. Rows are
    /// placed at their origins plus `baseline_origin`. Nesting is walked without recursion.
    pub fn draw_commands(&self, baseline_origin: Point) -> Vec<DrawCommand<'_>> {
        let mut commands = Vec::new();
        for row in &self.rows {
            let origin = Point::new(baseline_origin.x + row.origin.x, baseline_origin.y + row.origin.y);
            flatten(&row.items, origin, &mut commands);
        }
        commands
    }
}

impl Row {
    /// The ascent and the descent together.
    pub fn height(&self) -> f64 {
        self.ascent + self.descent
    }

    /// This row's items with absolute origins, the row's baseline at `baseline_origin`.
    pub fn draw_commands(&self, baseline_origin: Point) -> Vec<DrawCommand<'_>> {
        let mut commands = Vec::new();
        flatten(&self.items, baseline_origin, &mut commands);
        commands
    }
}

/// Adds every item but groups to `commands`, in drawing order, for items placed at `origin`.
pub fn flatten<'a>(items: &'a [Item], origin: Point, commands: &mut Vec<DrawCommand<'a>>) {
    let mut stack: Vec<(std::slice::Iter<'a, Item>, Point)> = vec![(items.iter(), origin)];
    while let Some((iter, origin)) = stack.last_mut() {
        let origin = *origin;
        match iter.next() {
            None => {
                stack.pop();
            }
            Some(Item::Group { items, at, .. }) => {
                stack.push((items.iter(), Point::new(origin.x + at.x, origin.y + at.y)));
            }
            Some(item) => commands.push(DrawCommand { item, origin }),
        }
    }
}

/// Adds the frames of every group in `items` to `found`, each where it is for items placed at
/// `origin`, in drawing order.
pub(crate) fn frames(items: &[Item], origin: Point, found: &mut Vec<Frame>) {
    let mut stack: Vec<(std::slice::Iter<'_, Item>, Point)> = vec![(items.iter(), origin)];
    while let Some((iter, origin)) = stack.last_mut() {
        let origin = *origin;
        match iter.next() {
            None => {
                stack.pop();
            }
            Some(Item::Group { items, at, frames }) => {
                let origin = Point::new(origin.x + at.x, origin.y + at.y);
                found.extend(frames.iter().map(|frame| Frame { rect: frame.rect.offset(origin.x, origin.y), ..*frame }));
                stack.push((items.iter(), origin));
            }
            Some(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_are_shared_until_one_changes() {
        let rect = Item::Rect(Rect::new(0.0, 0.0, 1.0, 1.0), Color::BLACK);
        let mut items = Items::default();
        assert_eq!((items.len(), &items), (0, &Items::from(Vec::new())));
        items.push(rect.clone());
        let (placed, mut copy) = (items.shared(), items.clone());
        assert!(Arc::ptr_eq(&placed, &copy.shared()));
        copy.push(rect);
        assert_eq!((items.len(), placed.len(), copy.len()), (1, 1, 2));
        copy.pop();
        assert_eq!(copy, items);
    }

    #[test]
    fn frames_are_found_where_their_groups_are_placed() {
        let frame = |element: usize, x: f64| Frame::new(element, Rect::new(x, 0.0, 1.0, 1.0), Role::Whole);
        let inner = Item::Group { items: Arc::new(Vec::new()), at: Point::new(5.0, 6.0), frames: vec![frame(2, 0.0)] };
        let outer = Item::Group { items: Arc::new(vec![inner.clone(), inner]), at: Point::new(1.0, 1.0), frames: vec![frame(1, 0.0), frame(0, 3.0)] };
        let mut found = Vec::new();
        frames(&[outer], Point::new(10.0, 20.0), &mut found);
        let at = |element: usize, x: f64, y: f64| Frame::new(element, Rect::new(x, y, 1.0, 1.0), Role::Whole);
        assert_eq!(found, [at(1, 11.0, 21.0), at(0, 14.0, 21.0), at(2, 16.0, 27.0), at(2, 16.0, 27.0)]);
    }
}
