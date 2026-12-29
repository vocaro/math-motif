//! What the tests of the library share: markup parsed and laid out through the functions that the C++ and C#
//! packages call.

use std::path::PathBuf;

use math_motif_windows::common::{MMLStatus, MMLString, MMLText, mml_text_free, mml_text_string};
use math_motif_windows::font_cache::{MMLWFonts, mmlw_fonts_core, mmlw_fonts_new_from_file};
use math_motif_windows::layout::{MMLImage, MMLLayout, MMLMetrics, mml_layout_metrics, mml_layout_new, mml_style};
use math_motif_windows::node::{MMLNode, mml_node_free};
use math_motif_windows::parse::mmlw_node_parse;

pub fn string(text: &str) -> MMLString {
    MMLString { data: text.as_ptr().cast(), length: text.len() }
}

pub fn text(string: MMLString) -> String {
    if string.data.is_null() { String::new() } else { String::from_utf8(unsafe { std::slice::from_raw_parts(string.data.cast(), string.length) }.to_vec()).unwrap() }
}

pub fn font_file(name: &str) -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../../tests/fixtures/fonts").join(name);
    root.to_str().unwrap().to_string()
}

/// Ahem: every glyph is a square an em wide, from 0.2 em below the baseline to 0.8 em above.
pub fn ahem() -> *mut MMLWFonts {
    let fonts = unsafe { mmlw_fonts_new_from_file(string(&font_file("Ahem.ttf")), 0, std::ptr::null(), 0) };
    assert!(!fonts.is_null());
    fonts
}

pub fn parse(markup: &[u8]) -> Result<*mut MMLNode, (MMLStatus, String)> {
    let (mut node, mut detail): (*mut MMLNode, *mut MMLText) = (std::ptr::null_mut(), std::ptr::null_mut());
    let status = unsafe { mmlw_node_parse(markup.as_ptr(), markup.len(), &mut node, &mut detail) };
    let reason = text(unsafe { mml_text_string(detail) });
    unsafe { mml_text_free(detail) };
    if node.is_null() { Err((status, reason)) } else { Ok(node) }
}

/// A formula laid out at 20 units, with its size.
pub fn layout(markup: &str, fonts: *const MMLWFonts, images: &[MMLImage]) -> (*mut MMLLayout, MMLMetrics) {
    let node = parse(markup.as_bytes()).unwrap();
    let mut style = mml_style(20.0);
    style.images = images.as_ptr();
    style.image_count = images.len();
    let mut layout = std::ptr::null_mut();
    let status = unsafe { mml_layout_new(node, mmlw_fonts_core(fonts), &style, f64::INFINITY, f64::NAN, &mut layout, std::ptr::null_mut()) };
    unsafe { mml_node_free(node) };
    assert_eq!(status, MMLStatus::Ok, "{markup}");
    (layout, unsafe { mml_layout_metrics(layout) })
}
