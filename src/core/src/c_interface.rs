//! What only the C interface to this crate, `src/capi` in the repository, needs of it. It is no part of
//! the crate's API: any version may change or remove it.

use crate::Error;
#[cfg(any(feature = "rust-xml", feature = "native-xml"))]
use crate::mathml::Decoder;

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

/// The text of a document's bytes, for a host that has an XML parser of its own, with the host's
/// decoder as [`parse_with_decoder`](crate::mathml::parse_with_decoder) takes it.
#[cfg(any(feature = "rust-xml", feature = "native-xml"))]
pub fn decode_markup(bytes: &[u8], decoder: Decoder) -> Result<String, Error> {
    crate::mathml::decode_markup(bytes, decoder)
}
