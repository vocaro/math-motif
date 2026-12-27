//! Parts of the engine for the crate's own tests, which are a crate of their own and see only what is
//! public. They are here only with the `internals` feature, which the tests turn on. Nothing here is
//! part of the crate's API: any version may change or remove it.

/// What a font's MATH table and its variation data say.
pub mod font {
    pub use crate::font::constants::MathConstants;
    pub use crate::font::table::{GlyphConstruction, MathKernCorner, MathTable, Part, Variant};
    pub use crate::font::variation::{VariationStore, normalized_coordinates};
}

/// MathML's lengths.
pub mod length {
    pub use crate::length::{Content, Length, Unit, flag};
}

/// The operator dictionary.
pub mod operator {
    pub use crate::operator::{BreakClass, Entry, Flags, Form, UNKNOWN, entries, entry, is_horizontal, listed_form};
}

/// Text shaped into positioned glyphs.
pub mod text {
    pub use crate::text::{BaseDirection, ShapedLine, ShapedRun, shape};
}

/// The values of `mathvariant`.
pub mod variant {
    pub use crate::variant::Variant;
}
