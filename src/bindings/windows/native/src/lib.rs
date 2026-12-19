//! The MathML Motif core as Windows apps load it: one library with the C interface (`src/capi`) and,
//! beside it, what Windows does in the core's place. DirectWrite finds the math font and the fonts
//! to fall back to, Windows decodes markup in encodings that are not Unicode's, and Direct2D draws.
//! `include/mathml_motif_windows.h` is generated from these files and documents them;
//! `tests/header.rs` keeps it current.
//!
//! On other systems the library is the C interface alone, which the tests of the C++ and C# packages
//! in `src/bindings/windows/` run on.
#![allow(clippy::missing_safety_doc)]

// The interface's functions are this library's too.
pub use mathml_motif_c::*;

#[cfg(target_os = "windows")]
pub mod draw;
#[cfg(target_os = "windows")]
pub mod fonts;
#[cfg(target_os = "windows")]
pub mod parse;
