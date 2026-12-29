//! The Math Motif core as Windows apps load it: one library with the C interface (`src/capi`) and,
//! beside it, what Windows does in the core's place. DirectWrite finds the math font and the fonts
//! to fall back to, Windows decodes markup in encodings that are not Unicode's, and Direct2D draws.
//! `include/math_motif_windows.h` is generated from these files and documents them;
//! `tests/header.rs` keeps it current.
//!
//! On other systems the library has the C interface and the functions of `font_cache.rs` and `parse.rs`, with a
//! font file in place of DirectWrite's fonts and only the core's own tables to decode with. The tests of the C++
//! and C# packages in `src/bindings/windows/` run on it, so they call what a Windows app calls.
#![allow(clippy::missing_safety_doc)]

// The interface's functions are this library's too.
pub use math_motif_c::*;

#[cfg(target_os = "windows")]
mod code_pages;
#[cfg(not(target_os = "windows"))]
#[path = "no_code_pages.rs"]
mod code_pages;
#[cfg(target_os = "windows")]
pub mod draw;
pub mod font_cache;
#[cfg(target_os = "windows")]
mod fonts;
#[cfg(not(target_os = "windows"))]
#[path = "file_fonts.rs"]
mod fonts;
pub mod parse;
