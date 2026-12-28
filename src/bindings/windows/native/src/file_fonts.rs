//! The fonts of a system without DirectWrite: one font file, which the core reads itself, and nothing to fall
//! back to. The tests of the C++ and C# packages lay out with them.

use math_motif_c::font::{MMLFontData, MMLVariation, mml_face_new, mml_face_release, mml_fonts_new};

use crate::font_cache::MMLWFonts;

/// There is no way to find an installed font here.
pub(crate) fn installed_fonts(_name: &str, _variations: &[MMLVariation]) -> Option<MMLWFonts> {
    None
}

/// Fonts of the face at `index` of the font file at `path`, if it is one.
pub(crate) fn file_fonts(path: &str, index: u32, variations: &[MMLVariation]) -> Option<MMLWFonts> {
    let bytes = std::fs::read(path).ok()?;
    unsafe {
        // Without a release function the core copies the bytes.
        let data = MMLFontData { bytes: bytes.as_ptr(), length: bytes.len(), release: None, ink: None, outline: None, context: std::ptr::null_mut() };
        let face = mml_face_new(data, index, variations.as_ptr(), variations.len());
        let fonts = mml_fonts_new(&face, 1, std::ptr::null());
        // The fonts have a reference of their own.
        mml_face_release(face);
        (!fonts.is_null()).then_some(MMLWFonts { fonts })
    }
}
