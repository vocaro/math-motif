//! Fonts the tests take from the system: from macOS's font folder, or from the folder that
//! MATHML_FONT_DIRECTORY names, where other systems put copies of them (see
//! `scripts/fetch-test-fonts.sh`). A test whose font is missing returns early, unless the font's
//! file name is in MATHML_REQUIRE_FONTS, separated by spaces: then it fails.

#![allow(dead_code)]

use std::path::PathBuf;

const SYSTEM_DIRECTORY: &str = "/System/Library/Fonts";

/// The system font at `relative` to macOS's font folder, as `Supplemental/STIXTwoMath.otf`, or
/// the file of that name in MATHML_FONT_DIRECTORY when that is set; `None` if it is not there.
pub fn system_font(relative: &str) -> Option<PathBuf> {
    let name = relative.rsplit('/').next().unwrap_or(relative);
    let path = match std::env::var_os("MATHML_FONT_DIRECTORY") {
        Some(directory) => PathBuf::from(directory).join(name),
        None => PathBuf::from(SYSTEM_DIRECTORY).join(relative),
    };
    if path.is_file() {
        return Some(path);
    }
    let required = std::env::var("MATHML_REQUIRE_FONTS").unwrap_or_default();
    assert!(!required.split_whitespace().any(|font| font == name), "{name} is required but is not at {}", path.display());
    None
}

/// The bytes of the system font at `relative`, as `system_font` finds it.
pub fn read_system_font(relative: &str) -> Option<Vec<u8>> {
    std::fs::read(system_font(relative)?).ok()
}
