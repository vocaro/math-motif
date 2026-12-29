//! What crosses to the Android package in one array of bytes: a parsed tree and a layout, one call for
//! a formula of any size. This file writes both, and `Tree.kt` and `LayoutBytes.kt` of the package read
//! them. `tests/bytes.rs` holds the writers, and the package's host tests the readers, to the same bytes
//! in `tests/fixtures/android`.
//!
//! An array starts with one byte, the version of its format, which a reader that does not know it
//! refuses. Raise `TREE_FORMAT` or `LAYOUT_FORMAT` with any change to what follows it, and the number of
//! the same name in the package.
//!
//! Numbers are little-endian. A count is 32 bits, signed, and never negative. A string is a count of
//! bytes and then that many of UTF-8. A point is two 64-bit floats, x and y, and a rectangle four: x,
//! y, width and height.
//!
//! A tree is its root element. An element is:
//!
//! - a byte, `OPEN`
//! - its name, a string
//! - a count of attributes, and a name and a value for each, both strings, in the order of the names
//! - its text, a string
//! - where it stands in the text of the token it is a child of, in UTF-16 units: 64 bits, signed, -1 for
//!   nowhere
//! - its children, each an element
//! - a byte, `CLOSE`
//!
//! A layout is:
//!
//! - `MMLMetrics`: width, ascent, descent, axis height and widest unbreakable width, 64-bit floats
//! - a count of faces, and for each the `MMLFace` pointer that the host made it with, in 64 bits
//! - a count of rows, and for each:
//!   - `MMLRow`: its origin, a point, then width, ascent and descent
//!   - a count of commands, and each command
//!   - a count of elements, and for each its id and its href, strings, its frame, a rectangle, and its
//!     place in document order, 64 bits, -1 without links
//!   - a count of links, and for each, all in 32 bits but the last: the place of its command, where its
//!     glyphs start and end, its element, where its text starts and ends, both -1 for none, and its frame, a
//!     rectangle
//!
//! A command is its `MMLCommandKind` in 32 bits, its origin, a point, its color as red, green, blue and
//! alpha, 64-bit floats, and then what its kind has:
//!
//! - glyphs: the number of its face in 32 bits, its size, whether it is reflected in 32 bits, its
//!   reflection width, its transform as a, b, c, d, tx and ty, its ink, a rectangle, a count of glyphs,
//!   each glyph in 32 bits, and then a point for each
//! - a rectangle: the rectangle
//! - a path: whether it is filled in 32 bits, its line width, a count of dashes and each dash, a count
//!   of elements, and for each its `MMLPathVerb` in 32 bits and three points
//! - an image: its source, a string, and its rectangle

use math_motif::mathml::Node;

use crate::common::{MMLString, slice};
use crate::layout::{MMLColor, MMLCommand, MMLCommandKind, MMLLayout, MMLMetrics, MMLPoint, MMLRect, RowParts};
use crate::units;

/// The version of the tree's format: `Tree.FORMAT` in the package.
pub const TREE_FORMAT: u8 = 1;
/// The version of the layout's format: `LayoutBytes.FORMAT` in the package.
pub const LAYOUT_FORMAT: u8 = 2;

const OPEN: u8 = 1;
const CLOSE: u8 = 2;

/// The bytes of one array. It is whole until a count is more than a Java array can have.
struct Writer {
    bytes: Vec<u8>,
    is_whole: bool,
}

impl Writer {
    fn new(format: u8) -> Self {
        Writer { bytes: vec![format], is_whole: true }
    }

    fn byte(&mut self, value: u8) {
        self.bytes.push(value);
    }

    fn count(&mut self, value: usize) {
        let count = i32::try_from(value).unwrap_or_else(|_| {
            self.is_whole = false;
            0
        });
        self.bytes.extend(count.to_le_bytes());
    }

    fn int(&mut self, value: i32) {
        self.bytes.extend(value.to_le_bytes());
    }

    fn flag(&mut self, value: bool) {
        self.count(usize::from(value));
    }

    fn long(&mut self, value: i64) {
        self.bytes.extend(value.to_le_bytes());
    }

    fn float(&mut self, value: f64) {
        self.bytes.extend(value.to_le_bytes());
    }

    fn string(&mut self, text: &[u8]) {
        self.count(text.len());
        if self.is_whole {
            self.bytes.extend(text);
        }
    }

    fn point(&mut self, point: MMLPoint) {
        self.float(point.x);
        self.float(point.y);
    }

    fn rect(&mut self, rect: MMLRect) {
        self.float(rect.x);
        self.float(rect.y);
        self.float(rect.width);
        self.float(rect.height);
    }

    /// An element up to its children, which stands at `offset` in its token's text.
    fn open(&mut self, node: &Node, offset: i64) {
        self.byte(OPEN);
        self.string(node.name.as_bytes());
        self.count(node.attributes.len());
        for (name, value) in &node.attributes {
            self.string(name.as_bytes());
            self.string(value.as_bytes());
        }
        self.string(node.text.as_bytes());
        self.long(offset);
    }

    /// # Safety
    /// `command` must be as a layout has it: its content that of its kind, with what it points to.
    unsafe fn command(&mut self, command: &MMLCommand) {
        self.count(command.kind as usize);
        self.point(command.origin);
        let MMLColor { red, green, blue, alpha } = command.color;
        for component in [red, green, blue, alpha] {
            self.float(component);
        }
        match command.kind {
            MMLCommandKind::Glyphs => {
                let run = unsafe { command.content.glyphs };
                self.count(run.face);
                self.float(run.size);
                self.flag(run.is_reflected);
                self.float(run.reflection_width);
                let transform = run.transform;
                for term in [transform.a, transform.b, transform.c, transform.d, transform.tx, transform.ty] {
                    self.float(term);
                }
                self.rect(run.ink);
                self.count(run.count);
                for &glyph in unsafe { slice(run.glyphs, run.count) } {
                    self.count(usize::from(glyph));
                }
                for &position in unsafe { slice(run.positions, run.count) } {
                    self.point(position);
                }
            }
            MMLCommandKind::Rect => self.rect(unsafe { command.content.rect }),
            MMLCommandKind::Path => {
                let path = unsafe { command.content.path };
                self.flag(path.is_filled);
                self.float(path.line_width);
                self.count(path.dash_count);
                for &dash in unsafe { slice(path.dashes, path.dash_count) } {
                    self.float(dash);
                }
                self.count(path.count);
                for element in unsafe { slice(path.elements, path.count) } {
                    self.count(element.verb as usize);
                    for point in element.points {
                        self.point(point);
                    }
                }
            }
            MMLCommandKind::Image => {
                let image = unsafe { command.content.image };
                self.string(unsafe { text(image.source) });
                self.rect(image.rect);
            }
        }
    }

    /// The array, unless it is more than a Java array can have.
    fn finish(self) -> Option<Vec<u8>> {
        (self.is_whole && i32::try_from(self.bytes.len()).is_ok()).then_some(self.bytes)
    }
}

/// # Safety
/// `string` must be as `MMLString` describes, and outlive `'a`.
unsafe fn text<'a>(string: MMLString) -> &'a [u8] {
    unsafe { slice(string.data.cast(), string.length) }
}

/// A tree in bytes. `None` for one that is more than a Java array can have.
pub fn tree(root: &Node) -> Option<Vec<u8>> {
    let mut writer = Writer::new(TREE_FORMAT);
    // Each element that is open: itself, the index of its text once a child has asked for it, and its
    // children that are still to come. No call is as deep as the tree.
    let mut open = Vec::new();
    writer.open(root, -1);
    open.push((root, None, root.children.iter()));
    while let Some((parent, known, rest)) = open.last_mut() {
        let Some(child) = rest.next() else {
            writer.byte(CLOSE);
            open.pop();
            continue;
        };
        let offset = child.token_text_offset.map_or(-1, |offset| units::units_before(&parent.text, known.get_or_insert_with(|| units::index(&parent.text)), offset) as i64);
        writer.open(child, offset);
        open.push((child, None, child.children.iter()));
    }
    writer.finish()
}

/// A layout in bytes: its size, the pointer of each of its `faces`, and its rows, each with what to draw
/// for it, where its elements are and its links. `None` for one that is more than a Java array can have.
///
/// # Safety
/// The commands and the elements must be as a layout has them, with what they point to.
pub unsafe fn layout_of(metrics: MMLMetrics, faces: &[i64], rows: &[RowParts]) -> Option<Vec<u8>> {
    let mut writer = Writer::new(LAYOUT_FORMAT);
    for length in [metrics.width, metrics.ascent, metrics.descent, metrics.axis_height, metrics.widest_unbreakable_width] {
        writer.float(length);
    }
    writer.count(faces.len());
    for &face in faces {
        writer.long(face);
    }
    writer.count(rows.len());
    for (row, commands, elements, links) in rows {
        writer.point(row.origin);
        for length in [row.width, row.ascent, row.descent] {
            writer.float(length);
        }
        writer.count(commands.len());
        for command in commands {
            unsafe { writer.command(command) };
        }
        writer.count(elements.len());
        for element in elements {
            writer.string(unsafe { text(element.id) });
            writer.string(unsafe { text(element.href) });
            writer.rect(element.frame);
            writer.long(element.index);
        }
        writer.count(links.len());
        for link in links {
            for number in [link.command, link.glyphs.start, link.glyphs.end, link.element] {
                writer.count(number);
            }
            if link.has_text {
                writer.count(link.text.start);
                writer.count(link.text.end);
            } else {
                writer.int(-1);
                writer.int(-1);
            }
            writer.rect(link.frame);
        }
    }
    writer.finish()
}

/// `layout` in bytes, as [`layout_of`] writes one.
pub fn layout(layout: &MMLLayout) -> Option<Vec<u8>> {
    let (metrics, faces, rows) = layout.parts();
    let faces: Vec<i64> = faces.iter().map(|face| std::sync::Arc::as_ptr(face) as usize as i64).collect();
    unsafe { layout_of(metrics, &faces, rows) }
}

/// The functions that only the Android library has, for its JNI layer, which declares them: no header does.
/// A build with the test hooks has them too, for the panic tests of the Android package on the host's JVM.
#[cfg(any(target_os = "android", feature = "test-hooks"))]
mod jni {
    use std::ffi::c_void;

    use crate::guard;
    use crate::layout::MMLLayout;
    use crate::node::{MMLNode, node};

    type Take = Option<unsafe extern "C" fn(context: *mut c_void, bytes: *const u8, length: usize)>;

    /// Calls `take` once with `bytes`, which last until it returns. False, and no call, without them.
    ///
    /// # Safety
    /// `take` must be NULL or a function that may be called with `context`.
    unsafe fn hand(bytes: Option<Vec<u8>>, context: *mut c_void, take: Take) -> bool {
        let (Some(bytes), Some(take)) = (bytes, take) else { return false };
        unsafe { take(context, bytes.as_ptr(), bytes.len()) };
        true
    }

    /// Calls `take` once with the tree at `node` in bytes, which last until it returns. False, and no
    /// call, without a node and for a tree that is more than a Java array can have.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn mml_tree_bytes(node: *const MMLNode, context: *mut c_void, take: Take) -> bool {
        guard!(false, unsafe { hand(self::node(node).and_then(super::tree), context, take) })
    }

    /// Calls `take` once with `layout` in bytes, which last until it returns. False, and no call,
    /// without a layout and for one that is more than a Java array can have.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn mml_layout_bytes(layout: *const MMLLayout, context: *mut c_void, take: Take) -> bool {
        guard!(false, unsafe { hand(layout.as_ref().and_then(super::layout), context, take) })
    }
}
