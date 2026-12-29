//! Fonts: a [`Face`] is one, loaded from bytes that the host supplies, and a [`FontStack`] the faces a
//! formula is laid out with. The first face's OpenType MATH table says how.

pub(crate) mod constants;
mod face;
mod fallback;
pub(crate) mod named;
pub(crate) mod table;
mod tag;
pub(crate) mod variation;

pub(crate) use constants::MathConstants;
pub use face::{Bounds, Face, FontBytes, MeasureInk, ReadOutline};
#[cfg(feature = "system-fonts")]
pub use fallback::SystemFonts;
pub use fallback::{Fallback, FontStack};
pub(crate) use table::{GlyphConstruction, MathKernCorner, MathTable, Variant};
pub use tag::Tag;
