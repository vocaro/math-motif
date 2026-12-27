//! What only the C interface to this crate, `src/capi` in the repository, needs of it. It is no part of
//! the crate's API: any version may change or remove it.

use crate::Error;
use crate::display::Item;

/// An [`Error`] whose cases another crate can match without a wildcard, so that the C interface does
/// not compile until it has a status for each.
pub enum Fault {
    /// [`Error::Unsupported`].
    Unsupported(String),
    /// [`Error::LimitExceeded`].
    LimitExceeded,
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
            Error::LimitExceeded => Fault::LimitExceeded,
            Error::InvalidMarkup(reason) => Fault::InvalidMarkup(reason),
            Error::FontUnavailable => Fault::FontUnavailable,
            Error::Internal => Fault::Internal,
            Error::ParserUnavailable(format) => Fault::ParserUnavailable(format),
        }
    }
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
