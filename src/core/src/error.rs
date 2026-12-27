//! Why markup cannot be read or laid out.

use std::fmt;

/// Why a parser or layout refuses markup. Speech refuses nothing: a reading leaves out what is past
/// a bound.
#[derive(Clone, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum Error {
    /// An element the engine does not lay out, or a LaTeX command or construct it does not read,
    /// by its name; callers show `alttext` instead.
    Unsupported(String),
    /// Deeper, larger or longer than the engine's bounds on untrusted input, which
    /// [`limits`](crate::limits) lists.
    LimitExceeded,
    /// Markup the engine cannot read: XML or LaTeX that does not parse, or an element with the
    /// wrong number of children. The text names the fault or the element.
    InvalidMarkup(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Unsupported(name) => write!(f, "unsupported element: {name}"),
            Error::LimitExceeded => write!(f, "the markup exceeds a limit"),
            Error::InvalidMarkup(reason) => write!(f, "invalid markup: {reason}"),
        }
    }
}

impl std::error::Error for Error {}
