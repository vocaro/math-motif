//! Math Motif core.

mod bidi;
mod defaults;
pub mod display;
pub mod error;
pub mod font;
pub mod geometry;
mod grapheme;
#[cfg(feature = "latex")]
pub mod latex;
pub mod layout;
pub mod length;
pub mod limits;
pub mod mathml;
pub mod operator;
mod semantics;
pub mod speech;
pub mod text;
pub mod variant;

pub use error::Error;
