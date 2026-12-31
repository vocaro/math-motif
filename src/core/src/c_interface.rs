//! What only the C interface to this crate, `src/capi` in the repository, needs of it. It is no part of
//! the crate's API: any version may change or remove it.

use crate::Error;
use crate::display::Item;
use crate::limits::Limit;
use crate::mathml::Node;
use crate::source::{SourceError, SourceMap};

/// The boxes of a layout's elements, for a host that keeps those and not the layout.
pub use crate::display::at_point::ElementBoxes;
/// Which face of a font family a name stands for, for a platform that lists its fonts itself.
pub use crate::font::named::{FaceStyle, is_same_name, plainest, styled};

/// Every [`Limit`], for the test that has the bindings know each by its name. A case added after the last
/// one does not compile until it is here.
pub const LIMITS: [Limit; Limit::MarkupBytes as usize + 1] = [
    Limit::Depth,
    Limit::Nodes,
    Limit::MarkupNodes,
    Limit::ElementAttributes,
    Limit::Attributes,
    Limit::NamespaceWork,
    Limit::RepeatedNodes,
    Limit::TextLength,
    Limit::TableWork,
    Limit::TextWork,
    Limit::Extent,
    Limit::MarkupBytes,
];

/// An [`Error`] whose cases another crate can match without a wildcard, so that the C interface does
/// not compile until it has a status for each.
pub enum Fault {
    /// [`Error::Unsupported`].
    Unsupported(String),
    /// [`Error::LimitExceeded`].
    LimitExceeded(Limit),
    /// [`Error::InvalidMarkup`].
    InvalidMarkup(String),
    /// [`Error::FontUnavailable`].
    FontUnavailable,
    /// [`Error::Internal`].
    Internal,
    /// [`Error::ParserUnavailable`].
    ParserUnavailable(String),
}

impl From<Error> for Fault {
    fn from(error: Error) -> Self {
        match error {
            Error::Unsupported(name) => Fault::Unsupported(name),
            Error::LimitExceeded(limit) => Fault::LimitExceeded(limit),
            Error::InvalidMarkup(reason) => Fault::InvalidMarkup(reason),
            Error::FontUnavailable => Fault::FontUnavailable,
            Error::Internal => Fault::Internal,
            Error::ParserUnavailable(format) => Fault::ParserUnavailable(format),
        }
    }
}

/// `mathml::parse_with_source`, with places in UTF-16 units where `utf16` says so.
///
/// # Errors
///
/// As that function.
#[cfg(feature = "mathml")]
pub fn parse_mathml(bytes: &[u8], decoder: crate::mathml::Decoder, utf16: bool) -> Result<(Node, SourceMap), SourceError> {
    crate::mathml::parse_in(bytes, decoder, utf16)
}

/// `latex::parse_with_source`, with places in UTF-16 units where `utf16` says so.
///
/// # Errors
///
/// As that function.
#[cfg(feature = "latex")]
pub fn parse_latex(bytes: &[u8], utf16: bool) -> Result<(Node, SourceMap), SourceError> {
    crate::latex::parse_in(bytes, utf16)
}

/// The error of a build without the parser named `name`.
pub fn without_parser(name: &str) -> SourceError {
    SourceError::new(Error::ParserUnavailable(name.into()), None)
}

/// The attribute with an element's place in document order, for a tree that has not all of a host's
/// elements: the count goes on from it.
pub const INDEX: &str = crate::defaults::INDEX;

/// The text of each element that has some, by the place that a [`Link`](crate::display::Link) has for it.
pub fn texts(root: &Node) -> std::collections::HashMap<usize, &str> {
    crate::defaults::texts(root)
}

/// Which case an [`Item`] is, in a type another crate can match without a wildcard, so that the C
/// interface does not compile until it has decided what to do with each.
pub enum ItemKind {
    /// [`Item::Glyphs`].
    Glyphs,
    /// [`Item::Rect`].
    Rect,
    /// [`Item::Path`].
    Path,
    /// [`Item::Dashes`].
    Dashes,
    /// [`Item::Image`].
    Image,
    /// [`Item::Group`].
    Group,
}

impl From<&Item> for ItemKind {
    fn from(item: &Item) -> Self {
        match item {
            Item::Glyphs(..) => ItemKind::Glyphs,
            Item::Rect(..) => ItemKind::Rect,
            Item::Path { .. } => ItemKind::Path,
            Item::Dashes { .. } => ItemKind::Dashes,
            Item::Image { .. } => ItemKind::Image,
            Item::Group { .. } => ItemKind::Group,
        }
    }
}

/// Translate the core's byte offsets to the units of the calling binding.
pub fn map_caret_offsets(map: &mut crate::display::Carets, mut convert: impl FnMut(usize, usize) -> usize) {
    for stop in &mut map.stops {
        stop.offset = convert(stop.element, stop.offset);
    }
}
