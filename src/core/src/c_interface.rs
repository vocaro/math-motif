//! What only the C interface to this crate, `src/capi` in the repository, needs of it. It is no part of
//! the crate's API: any version may change or remove it.

use crate::Error;

/// An [`Error`] whose cases another crate can match without a wildcard, so that the C interface does
/// not compile until it has a status for each.
pub enum Fault {
    /// [`Error::Unsupported`].
    Unsupported(String),
    /// [`Error::LimitExceeded`].
    LimitExceeded,
    /// [`Error::InvalidMarkup`].
    InvalidMarkup(String),
}

impl From<Error> for Fault {
    fn from(error: Error) -> Self {
        match error {
            Error::Unsupported(name) => Fault::Unsupported(name),
            Error::LimitExceeded => Fault::LimitExceeded,
            Error::InvalidMarkup(reason) => Fault::InvalidMarkup(reason),
        }
    }
}
