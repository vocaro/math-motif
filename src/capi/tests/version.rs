//! What the library says of itself, against what it does.

use std::ptr::{null, null_mut};

use std::ffi::c_void;

use math_motif_c::common::{MMLStatus, MMLString, MMLText, mml_text_append, mml_text_free, mml_text_string};
use math_motif_c::font::*;
use math_motif_c::limits::MML_LIMIT_MARKUP_BYTES;
use math_motif_c::node::{MMLNode, mml_node_child, mml_node_free, mml_node_parse, mml_node_parse_latex, mml_node_parse_with_decoder, mml_node_text};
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

fn text(string: MMLString) -> String {
    if string.data.is_null() { String::new() } else { String::from_utf8(unsafe { std::slice::from_raw_parts(string.data.cast::<u8>(), string.length) }.to_vec()).unwrap() }
}

/// What a host's decoder was asked, and how it answers.
#[derive(Default)]
struct Host {
    asked: Vec<String>,
    /// In pieces, as a host may add its text.
    is_piecewise: bool,
    /// Says that it decoded what it did not.
    is_lying: bool,
}

/// A host with ISO-8859-1 and windows-1252, which the shared cases read.
unsafe extern "C" fn decode(context: *mut c_void, encoding: MMLString, data: *const u8, length: usize, decoded: *mut MMLText) -> bool {
    let host = unsafe { &mut *context.cast::<Host>() };
    let name = text(encoding);
    host.asked.push(name.clone());
    if host.is_lying {
        return true;
    }
    let bytes = unsafe { std::slice::from_raw_parts(data, length) };
    let unicode: String = match name.to_ascii_lowercase().as_str() {
        "iso-8859-1" => bytes.iter().map(|&byte| char::from(byte)).collect(),
        "windows-1252" => bytes.iter().map(|&byte| if byte == 0x80 { '€' } else { char::from(byte) }).collect(),
        _ => return false,
    };
    let pieces: Vec<String> = if host.is_piecewise { unicode.chars().map(String::from).collect() } else { vec![unicode] };
    for piece in &pieces {
        unsafe { mml_text_append(decoded, MMLString { data: piece.as_ptr().cast(), length: piece.len() }) };
    }
    true
}

/// The text of the first child, or the status and its detail.
fn first_text(document: &[u8], host: Option<&mut Host>) -> Result<String, (MMLStatus, String)> {
    let (mut node, mut detail) = (null_mut(), null_mut());
    let status = unsafe {
        match host {
            Some(host) => mml_node_parse_with_decoder(document.as_ptr(), document.len(), std::ptr::from_mut(host).cast(), Some(decode), &mut node, &mut detail),
            None => mml_node_parse_with_decoder(document.as_ptr(), document.len(), null_mut(), None, &mut node, &mut detail),
        }
    };
    let result = if node.is_null() { Err((status, text(unsafe { mml_text_string(detail) }))) } else { Ok(text(unsafe { mml_node_text(mml_node_child(node, 0)) })) };
    unsafe {
        mml_node_free(node);
        mml_text_free(detail);
    }
    result
}

/// The cases that every binding runs, with a host's decoder as a binding gives one.
#[test]
fn a_host_decodes_what_the_library_has_no_tables_for() {
    if !has(MMLFeature::Mathml) {
        return;
    }
    let refused = Err((MMLStatus::InvalidMarkup, "encoding".to_string()));
    let file = std::fs::read_to_string(common::repository().join("tests/fixtures/ExternalFixtures/layout/shared-encodings.tsv")).unwrap();
    assert_eq!(file.lines().count(), 27);
    for line in file.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        let [id, outcome, document, expected] = fields[..] else { panic!("{line:?} is not a case") };
        let mut bytes = Vec::new();
        let mut rest = document.as_bytes();
        while let [first, tail @ ..] = rest {
            (rest, bytes) = match (first, tail) {
                (b'%', [high, low, tail @ ..]) => (tail, [bytes, vec![u8::from_str_radix(std::str::from_utf8(&[*high, *low]).unwrap(), 16).unwrap()]].concat()),
                _ => (tail, [bytes, vec![*first]].concat()),
            };
        }
        for is_piecewise in [false, true] {
            let mut host = Host { is_piecewise, ..Host::default() };
            let result = first_text(&bytes, Some(&mut host));
            assert_eq!(result, if outcome == "text" { Ok(expected.to_string()) } else { refused.clone() }, "{id}");
            // Once at most, and never by a library that has the tables.
            assert!(host.asked.len() <= usize::from(!has(MMLFeature::Encodings)), "{id}: {:?}", host.asked);
        }
    }

    // Without a decoder, and with one that does not decode, a legacy encoding is not known.
    let legacy = b"<?xml version='1.0' encoding='windows-1252'?><math><mi>\xE9</mi></math>";
    let mut liar = Host { is_lying: true, ..Host::default() };
    if has(MMLFeature::Encodings) {
        assert_eq!(first_text(legacy, None), Ok("é".to_string()));
        assert_eq!(first_text(legacy, Some(&mut liar)), Ok("é".to_string()));
        assert!(liar.asked.is_empty());
    } else {
        assert_eq!(first_text(legacy, None), refused);
        // Text that does not begin with the declaration is not the document's.
        assert_eq!(first_text(legacy, Some(&mut liar)), refused);
        assert_eq!(liar.asked, ["windows-1252"]);
    }
    // What is not a legacy encoding needs no decoder.
    assert_eq!(first_text("<math><mi>é</mi></math>".as_bytes(), None), Ok("é".to_string()));
    assert_eq!(first_text(&vec![b' '; MML_LIMIT_MARKUP_BYTES + 1], None).unwrap_err().0, MMLStatus::LimitExceeded);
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
