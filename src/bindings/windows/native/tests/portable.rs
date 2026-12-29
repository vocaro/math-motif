//! What a Windows app calls and every system has, on every system that has the C++ and C# packages' tests: fonts
//! from a file, and parsing. What only Windows does is in `windows.rs`.
#![cfg(not(target_os = "android"))]

mod common;

use std::path::PathBuf;

use common::{ahem, font_file, layout, parse, string, text};
use math_motif_windows::common::{MMLRange, MMLStatus, mml_text_free};
use math_motif_windows::font::MMLVariation;
use math_motif_windows::font_cache::{mmlw_fonts_free, mmlw_fonts_new, mmlw_fonts_new_from_file};
use math_motif_windows::layout::mml_layout_free;
use math_motif_windows::node::{MMLNode, mml_node_child, mml_node_free, mml_node_text, mml_source_element, mml_source_free};
use math_motif_windows::parse::mmlw_node_parse_with_source;
use math_motif_windows::version::{MMLFeature, mml_features};

/// Whether legacy encodings are read: by Windows, and elsewhere by a library with the core's tables.
fn decodes() -> bool {
    cfg!(windows) || mml_features() & MMLFeature::Encodings as u32 != 0
}

#[test]
fn a_formula_is_laid_out_with_a_font_file() {
    let fonts = ahem();
    let (formula, size) = layout("<math><mn>1</mn></math>", fonts, &[]);
    assert_eq!((size.width, size.ascent, size.descent), (20.0, 16.0, 4.0));
    unsafe {
        mml_layout_free(formula);
        mmlw_fonts_free(fonts);
    }
    // No file, a file that is no font, and a face that the file does not have.
    let manifest = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
    for (path, index) in [("no such file.ttf", 0), (manifest, 0), (&font_file("Ahem.ttf"), 7)] {
        assert!(unsafe { mmlw_fonts_new_from_file(string(path), index, std::ptr::null(), 0) }.is_null(), "{path}");
    }
    // Only DirectWrite finds an installed font.
    let installed = unsafe { mmlw_fonts_new(string("CambriaMath"), std::ptr::null(), 0) };
    assert_eq!(!installed.is_null(), cfg!(windows));
    unsafe { mmlw_fonts_free(installed) };
}

/// The font's AxisHeight is 200 units of its 1000, and 400 more at its greatest weight.
#[test]
fn a_fonts_variations_are_the_layouts() {
    let file = font_file("MathMLVariationTest.ttf");
    for (weight, axis_height) in [(400.0, 4.0), (900.0, 12.0)] {
        let setting = MMLVariation { tag: u32::from_be_bytes(*b"wght"), value: weight };
        let fonts = unsafe { mmlw_fonts_new_from_file(string(&file), 0, &setting, 1) };
        assert!(!fonts.is_null());
        let (formula, size) = layout("<math><mfrac><mn>1</mn><mn>2</mn></mfrac></math>", fonts, &[]);
        assert!((size.axis_height - axis_height).abs() < 0.01, "{weight}: {size:?}");
        unsafe {
            mml_layout_free(formula);
            mmlw_fonts_free(fonts);
        }
    }
}

#[test]
fn legacy_encodings_are_decoded() {
    let first_text = |node: *mut MMLNode| {
        let said = text(unsafe { mml_node_text(mml_node_child(node, 0)) });
        unsafe { mml_node_free(node) };
        said
    };
    let refused = Err((MMLStatus::InvalidMarkup, "encoding".to_string()));
    let mut latin = b"<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?><math><mtext>".to_vec();
    latin.extend([0xE9, 0xD7]);
    latin.extend(b"</mtext></math>");
    assert_eq!(parse(&latin).map(first_text), if decodes() { Ok("é×".to_string()) } else { refused.clone() });
    let mut japanese = b"<?xml version='1.0' encoding='Shift_JIS'?><math><mtext>".to_vec();
    japanese.extend([0x90, 0x94, 0x8A, 0x77]);
    japanese.extend(b"</mtext></math>");
    assert_eq!(parse(&japanese).map(first_text), if decodes() { Ok("数学".to_string()) } else { refused.clone() });
    assert_eq!(first_text(parse("<?xml version=\"1.0\" encoding=\"UTF-8\"?><math><mtext>数</mtext></math>".as_bytes()).unwrap()), "数");
    assert_eq!(first_text(parse("<math><mtext>数</mtext></math>".as_bytes()).unwrap()), "数");

    assert_eq!(parse(b"<?xml version=\"1.0\" encoding=\"no-such-encoding\"?><math/>").map(first_text), refused);
    // 0x81 is no character of Shift_JIS's on its own.
    let mut malformed = b"<?xml version='1.0' encoding='Shift_JIS'?><math><mtext>".to_vec();
    malformed.push(0x81);
    malformed.extend(b"</mtext></math>");
    assert_eq!(parse(&malformed).map(first_text), refused);
    assert_eq!(parse(b"<math><mi>x</math>").unwrap_err().0, MMLStatus::InvalidMarkup);

    // The cases that every binding runs: `%` and two hexadecimal digits are one byte of a document.
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../../tests/fixtures/formulas/shared-encodings.tsv");
    let file = std::fs::read_to_string(file).unwrap();
    assert_eq!(file.lines().count(), 27);
    for line in file.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        let [id, outcome, escaped, expected] = fields[..] else { panic!("{line:?} is not a case") };
        let (mut document, mut rest) = (Vec::new(), escaped.as_bytes());
        while let [first, tail @ ..] = rest {
            match (first, tail) {
                (b'%', [high, low, tail @ ..]) => {
                    document.push(u8::from_str_radix(std::str::from_utf8(&[*high, *low]).unwrap(), 16).unwrap());
                    rest = tail;
                }
                _ => {
                    document.push(*first);
                    rest = tail;
                }
            }
        }
        let result = parse(&document).map(first_text);
        // The core reads UTF-8 itself, whether or not there is anything that decodes the rest.
        let is_read = outcome == "text" && (decodes() || std::str::from_utf8(&document).is_ok());
        assert_eq!(result, if is_read { Ok(expected.to_string()) } else { refused.clone() }, "{id}");
    }
}

/// The places in a document in a legacy encoding are in its text.
#[test]
fn a_decoded_document_has_the_places_of_its_text() {
    let markup = b"<?xml version='1.0' encoding='windows-1252'?><math><mi>\xE9</mi><mi>x</mi></math>";
    let (mut node, mut source, mut offset, mut detail) = (std::ptr::null_mut(), std::ptr::null_mut(), 7, std::ptr::null_mut());
    let status = unsafe { mmlw_node_parse_with_source(markup.as_ptr(), markup.len(), false, &mut node, &mut source, &mut offset, &mut detail) };
    if !decodes() {
        assert_eq!(status, MMLStatus::InvalidMarkup);
        assert!(node.is_null() && source.is_null());
        unsafe { mml_text_free(detail) };
        return;
    }
    assert_eq!((status, offset), (MMLStatus::Ok, -1));
    let start = markup.windows(4).rposition(|part| part == b"<mi>").unwrap();
    let mut place = MMLRange { start: 0, end: 0 };
    assert!(unsafe { mml_source_element(source, 2, &mut place) });
    // The letter is one byte in the document and two in its text.
    assert_eq!((place.start, place.end), (start + 1, start + 1 + "<mi>x</mi>".len()));
    unsafe {
        mml_source_free(source);
        mml_node_free(node);
    }
}
