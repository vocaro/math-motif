//! Why markup cannot be read or laid out.

use std::fmt;

use crate::limits::Limit;

/// Why there is no tree, face or layout. The first three cases are about the markup, and the others
/// are not: the markup may be laid out once the font, the library or its build is another. Speech
/// refuses nothing: a reading leaves out what is past a bound.
#[derive(Clone, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum Error {
    /// An element the engine does not lay out, or a LaTeX command or construct it does not read,
    /// by its name; callers show `alttext` instead.
    Unsupported(String),
    /// Deeper, larger or longer than one of the engine's bounds on untrusted input, and which: the
    /// first that the markup was found to be past.
    LimitExceeded(Limit),
    /// Markup the engine cannot read: XML or LaTeX that does not parse, or an element with the
    /// wrong number of children. The text names the fault or the element.
    InvalidMarkup(String),
    /// A font that cannot be used: bytes that are no font, a collection without a face at the index,
    /// a font whose `head` table has 0 units per em, or one that needs a host's measure of ink and
    /// has none. [`Face::new`](crate::font::Face::new) and its like return it.
    FontUnavailable,
    /// A defect of the library, which is not the fault of the markup or of the font. This crate's
    /// functions panic for one; the C interface catches the panic and answers with this case's status.
    Internal,
    /// The library was built without the parser for this input, which the text names: "MathML" or
    /// "LaTeX". The C interface answers it, where the functions that parse are in every build; in
    /// this crate a build without a parser has no function for it.
    ParserUnavailable(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Unsupported(name) => write!(f, "unsupported element: {name}"),
            Error::LimitExceeded(limit) => write!(f, "the markup exceeds a limit: {}", limit.name()),
            Error::InvalidMarkup(reason) => write!(f, "invalid markup: {reason}"),
            Error::FontUnavailable => write!(f, "the font cannot be used"),
            Error::Internal => write!(f, "a defect in the library"),
            Error::ParserUnavailable(format) => write!(f, "the library was built without the {format} parser"),
        }
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_interface::Fault;

    #[test]
    fn an_error_says_what_was_at_fault() {
        assert_eq!(Error::FontUnavailable.to_string(), "the font cannot be used");
        assert_eq!(Error::LimitExceeded(Limit::MarkupBytes).to_string(), "the markup exceeds a limit: markup-bytes");
        assert_eq!(Error::Internal.to_string(), "a defect in the library");
        assert_eq!(Error::ParserUnavailable("LaTeX".into()).to_string(), "the library was built without the LaTeX parser");
    }

    #[test]
    fn the_c_interface_has_each_case_as_it_is() {
        assert!(matches!(Fault::from(Error::Unsupported("video".into())), Fault::Unsupported(name) if name == "video"));
        assert!(matches!(Fault::from(Error::LimitExceeded(Limit::TextWork)), Fault::LimitExceeded(Limit::TextWork)));
        assert!(matches!(Fault::from(Error::InvalidMarkup("XML".into())), Fault::InvalidMarkup(reason) if reason == "XML"));
        assert!(matches!(Fault::from(Error::FontUnavailable), Fault::FontUnavailable));
        assert!(matches!(Fault::from(Error::Internal), Fault::Internal));
        assert!(matches!(Fault::from(Error::ParserUnavailable("MathML".into())), Fault::ParserUnavailable(format) if format == "MathML"));
    }
}
