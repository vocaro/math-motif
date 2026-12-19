//! Why markup cannot be laid out, as the Swift engine's `MathLayoutError` says.

use std::fmt;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Error {
    /// An element the engine does not lay out; callers show `alttext` instead.
    Unsupported(String),
    /// Deeper, larger or longer than the engine's bounds on untrusted input.
    LimitExceeded,
    /// Markup that is not MathML the engine can read: an element with the wrong number of
    /// children, or XML that does not parse.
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
