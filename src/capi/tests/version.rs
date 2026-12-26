//! What the library says of itself, against what it does.

use std::ptr::{null, null_mut};

use math_motif_c::common::{MMLStatus, MMLText, mml_text_free};
use math_motif_c::font::*;
use math_motif_c::node::{MMLNode, mml_node_free, mml_node_parse, mml_node_parse_latex};
use math_motif_c::version::*;

#[path = "../../core/tests/common/mod.rs"]
mod common;

type Parse = unsafe extern "C" fn(*const u8, usize, *mut *mut MMLNode, *mut *mut MMLText) -> MMLStatus;

fn has(feature: MMLFeature) -> bool {
    mml_features() & feature as u32 != 0
}

fn reads(parse: Parse, input: &[u8]) -> bool {
    let (mut node, mut detail) = (null_mut(), null_mut());
    let status = unsafe { parse(input.as_ptr(), input.len(), &mut node, &mut detail) };
    unsafe {
        mml_node_free(node);
        mml_text_free(detail);
    }
    status == MMLStatus::Ok
}

#[test]
fn the_library_names_its_interface_and_version() {
    assert_eq!(mml_abi_version(), MML_ABI_VERSION);
    let version = mml_version();
    let version = unsafe { std::slice::from_raw_parts(version.data.cast::<u8>(), version.length) };
    assert_eq!(version, env!("CARGO_PKG_VERSION").as_bytes());
}

#[test]
fn the_parsers_are_those_the_features_name() {
    assert_eq!(reads(mml_node_parse, b"<math><mi>x</mi></math>"), has(MMLFeature::Mathml));
    assert_eq!(reads(mml_node_parse_latex, b"x"), has(MMLFeature::Latex));
    let legacy = b"<?xml version='1.0' encoding='windows-1252'?><math><mi>\xE9</mi></math>";
    assert_eq!(reads(mml_node_parse, legacy), has(MMLFeature::Mathml) && has(MMLFeature::Encodings));
}

#[test]
fn the_font_services_are_those_the_features_name() {
    let bytes = std::fs::read(common::repository().join("tests/fixtures/ExternalFixtures/fonts/MathMLBidiTest.ttf")).unwrap();
    unsafe extern "C" fn ink(_: *mut std::ffi::c_void, _: u16, _: *mut math_motif_c::layout::MMLRect) -> bool {
        false
    }
    let face = |ink| unsafe { mml_face_new(MMLFontData { bytes: bytes.as_ptr(), length: bytes.len(), release: None, ink, outline: None, context: null_mut() }, 0, null(), 0) };
    let (unmeasured, measured) = (face(None), face(Some(ink as _)));
    assert_eq!(unmeasured.is_null(), has(MMLFeature::NativeInk));
    assert!(!measured.is_null());
    unsafe {
        let fonts = mml_fonts_new_with_system_fallback(&measured, 1);
        assert_eq!(!fonts.is_null(), has(MMLFeature::SystemFonts));
        mml_fonts_free(fonts);
        mml_face_release(unmeasured);
        mml_face_release(measured);
    }
}

/// These change no answer that the interface gives, so they are held to the build's own settings.
#[test]
fn the_platform_services_are_those_of_the_build() {
    let is_windows_or_android = cfg!(any(target_os = "windows", target_os = "android"));
    let is_supported = is_windows_or_android || cfg!(target_vendor = "apple");
    assert_eq!(has(MMLFeature::NativeXml), cfg!(feature = "native-xml") && is_supported);
    assert_eq!(has(MMLFeature::NativeGraphemes), cfg!(feature = "native-graphemes") && is_supported);
    assert_eq!(has(MMLFeature::NativeBidi), cfg!(feature = "native-bidi") && is_windows_or_android);
}
