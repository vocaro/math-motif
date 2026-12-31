//! What a library says of itself: the interface it has, its version, and what it was built with.

use crate::common::MMLString;
use crate::guard;

/// The number of the interface that this header declares. It differs between any two versions of the
/// interface whose declarations differ, in this header or in math_motif_windows.h.
pub const MML_ABI_VERSION: u32 = 13;

/// One bit each of what `mml_features` returns.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MMLFeature {
    /// `mml_node_parse` reads MathML.
    Mathml = 1,
    /// `mml_node_parse_latex` reads LaTeX math.
    Latex = 2,
    /// The library decodes the legacy encodings that an XML declaration names. Without it, the host
    /// decodes them, in the `decode` that it gives `mml_node_parse_with_decoder`.
    Encodings = 4,
    /// `mml_fonts_new_with_system_fallback` finds the system's fonts.
    SystemFonts = 8,
    /// The library measures glyphs by the outlines in the font. Without it, the host measures every
    /// glyph: `mml_face_new` needs `MMLFontData.ink`.
    OutlineInk = 16,
}

/// The number of the interface that the library has. Compare it with the `MML_ABI_VERSION` that the
/// host was compiled with before any other call, and do not use a library that has another: its
/// structures and functions may differ from the header's.
#[unsafe(no_mangle)]
pub extern "C" fn mml_abi_version() -> u32 {
    guard!(0, MML_ABI_VERSION)
}

/// The library's version, such as "2.0.1". It lasts as long as the library is loaded.
#[unsafe(no_mangle)]
pub extern "C" fn mml_version() -> MMLString {
    guard!(MMLString::EMPTY, MMLString::lend(env!("CARGO_PKG_VERSION")))
}

/// What the library was built with: the sum of its `MMLFeature`s.
#[unsafe(no_mangle)]
pub extern "C" fn mml_features() -> u32 {
    guard!(0, {
        [
            (MMLFeature::Mathml, cfg!(feature = "mathml")),
            (MMLFeature::Latex, cfg!(feature = "latex")),
            (MMLFeature::Encodings, cfg!(all(feature = "encodings", feature = "mathml"))),
            (MMLFeature::SystemFonts, cfg!(feature = "system-fonts")),
            (MMLFeature::OutlineInk, cfg!(feature = "outline-ink")),
        ]
        .into_iter()
        .filter(|&(_, is_built)| is_built)
        .fold(0, |features, (feature, _)| features | feature as u32)
    })
}
