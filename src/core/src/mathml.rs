//! MathML markup as a tree of [`Node`]s, which layout and speech read and which a host can also
//! build itself. The tree is defined in `tree`, apart from the parsers, so that a build that reads
//! no XML has the same one. The XML reader is in `xml`, behind the `mathml` feature.
//!
//! `parse` reads the tree from XML. encoding_rs decodes encodings other than Unicode's, behind
//! the `encodings` feature, or the host does, through `parse_with_decoder`. roxmltree reads the
//! XML; this module keeps the engine's rules on top:
//!
//! - Namespaces are resolved and dropped, so a prefixed `<m:math>` reads as `<math>`, and an
//!   attribute keeps only its local name. Attributes of any namespace but MathML's, XML's and
//!   XLink's are ignored.
//! - Only XML's predefined and numeric character references are known. A document type
//!   declaration is refused, in every encoding, so no entity can expand and nothing external
//!   loads.
//! - Text is kept only in tokens (`mi`, `mn`, `mo`, `mtext`, `ms`), as written: layout normalizes
//!   it. Text inside a token's descendants joins the token's. The elements of Content MathML that
//!   hold text (`ci`, `cn`, `csymbol`, `cs`, `cbytes`) keep their own too, and each of their children
//!   records where in it the child stands.
//! - A token keeps its element children, without their own children. An `mglyph` child stands at
//!   one U+FFFC in the token's text; a U+FFFC typed in the text is dropped, so only markers have
//!   one. An `malignmark` child records where in the text it stands.
//! - At most 4 MiB, 64 levels and 20,000 elements are read.

mod tree;
#[cfg(feature = "mathml")]
mod xml;

#[cfg(not(any(feature = "latex", feature = "mathml")))]
compile_error!("select latex, mathml or both");

pub use tree::{GLYPH_MARKER, Node};
pub(crate) use tree::PRESENTATION;
#[cfg(feature = "mathml")]
pub use xml::{Decoder, parse, parse_with_decoder, parse_with_source};
#[cfg(feature = "mathml")]
pub(crate) use xml::parse_in;
