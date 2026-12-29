// The README is the crate's documentation, and its examples are doc tests, which `cargo test` compiles
// and runs, also from the package that crates.io receives: they must not need a file that is not in
// it. They read LaTeX and MathML and measure ink themselves, so they are tested only in a build that
// does all of that.
#![cfg_attr(
    any(not(doctest), all(feature = "latex", feature = "mathml", feature = "outline-ink")),
    doc = include_str!("../README.md")
)]
// Every public item has a doc comment. The gate compiles with warnings as errors, so one without
// fails it.
#![warn(missing_docs)]

mod bidi;
#[doc(hidden)]
pub mod c_interface;
mod color;
mod content;
mod defaults;
pub mod display;
pub mod error;
pub mod font;
pub mod geometry;
mod grapheme;
#[cfg(feature = "internals")]
pub mod internals;
#[cfg(feature = "latex")]
pub mod latex;
pub mod layout;
mod length;
pub mod limits;
pub mod mathml;
mod operator;
pub mod semantics;
pub mod source;
pub mod speech;
mod style;
mod text;
mod variant;

pub use error::Error;
