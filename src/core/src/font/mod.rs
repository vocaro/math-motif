//! Math fonts: the OpenType MATH table and the variation data its values may reference.

pub mod constants;
pub mod face;
pub mod fallback;
pub mod table;
pub mod variation;

pub use constants::MathConstants;
pub use face::{Bounds, Face, FontBytes, MeasureInk, ReadOutline};
#[cfg(feature = "system-fonts")]
pub use fallback::SystemFonts;
pub use fallback::{Fallback, FontStack};
pub use table::{GlyphConstruction, MathKernCorner, MathTable, Part, Variant};
pub use variation::{VariationStore, normalized_coordinates};
