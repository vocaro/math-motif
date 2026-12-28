//! `shared-errors.tsv` through the C interface: the status and the detail of each case, and the number
//! of each status, which the bindings read the class of an error from.

use std::ptr::{null, null_mut};

use math_motif::c_interface::LIMITS;
use math_motif::limits::Limit;
use math_motif_c::common::{MMLStatus, MMLText, mml_text_free, mml_text_string};
use math_motif_c::font::*;
use math_motif_c::layout::{MMLLayout, mml_layout_free, mml_layout_new, mml_style};
use math_motif_c::node::{MMLNode, mml_node_free, mml_node_parse, mml_node_parse_latex};
use math_motif_c::version::{MMLFeature, mml_features};

#[path = "../../core/tests/common/mod.rs"]
mod common;

/// The detail, freed, or `-` for none, as the fixture has it.
fn taken(detail: *mut MMLText) -> String {
    if detail.is_null() {
        return "-".to_string();
    }
    let string = unsafe { mml_text_string(detail) };
    let text = String::from_utf8(unsafe { std::slice::from_raw_parts(string.data.cast::<u8>(), string.length) }.to_vec()).unwrap();
    unsafe { mml_text_free(detail) };
    text
}

fn fonts() -> *mut MMLFonts {
    let bytes = std::fs::read(common::repository().join("tests/fixtures/fonts/MathMLBidiTest.ttf")).unwrap();
    let data = MMLFontData { bytes: bytes.as_ptr(), length: bytes.len(), release: None, ink: None, outline: None, context: null_mut() };
    let face = unsafe { mml_face_new(data, 0, null(), 0) };
    let fonts = unsafe { mml_fonts_new(&face, 1, null()) };
    unsafe { mml_face_release(face) };
    assert!(!fonts.is_null());
    fonts
}

/// The input with what the fixture repeats written out: `⟦3*ab⟧` is `ababab`.
fn expanded(input: &str) -> String {
    let mut parts = input.split('⟦');
    let mut result = parts.next().unwrap().to_string();
    for part in parts {
        let (repeated, rest) = part.split_once('⟧').unwrap();
        let (count, text) = repeated.split_once('*').unwrap();
        result += &text.repeat(count.parse().unwrap());
        result += rest;
    }
    result
}

/// The status and the detail of a parse, and of the layout of what was parsed, where `laid_out`.
fn outcome(markup: &str, latex: bool, laid_out: bool, fonts: *const MMLFonts) -> (MMLStatus, String) {
    let (mut node, mut detail): (*mut MMLNode, *mut MMLText) = (null_mut(), null_mut());
    let parse = if latex { mml_node_parse_latex } else { mml_node_parse };
    let mut status = unsafe { parse(markup.as_ptr(), markup.len(), &mut node, &mut detail) };
    assert_eq!(node.is_null(), status != MMLStatus::Ok, "{markup}");
    if laid_out && status == MMLStatus::Ok {
        let mut layout: *mut MMLLayout = null_mut();
        status = unsafe { mml_layout_new(node, fonts, &mml_style(20.0), f64::INFINITY, f64::NAN, &mut layout, &mut detail) };
        assert_eq!(layout.is_null(), status != MMLStatus::Ok, "{markup}");
        unsafe { mml_layout_free(layout) };
    }
    unsafe { mml_node_free(node) };
    (status, taken(detail))
}

/// The status that a class of the fixture stands for, where it stands for one.
fn status_of(class: &str, number: u32) -> Option<MMLStatus> {
    Some(match (class, number) {
        ("unsupported", _) => MMLStatus::Unsupported,
        ("limit", _) => MMLStatus::LimitExceeded,
        ("invalid", _) => MMLStatus::InvalidMarkup,
        ("font", _) => MMLStatus::FontUnavailable,
        ("parser", _) => MMLStatus::ParserUnavailable,
        ("internal", 0) => MMLStatus::Ok,
        ("internal", 4) => MMLStatus::InvalidArgument,
        ("internal", 5) => MMLStatus::Internal,
        _ => return None,
    })
}

#[test]
fn each_shared_error_has_its_status() {
    let file = common::repository().join("tests/fixtures/formulas/shared-errors.tsv");
    let cases = std::fs::read_to_string(file).unwrap();
    let fonts = fonts();
    let has = |feature: MMLFeature| mml_features() & feature as u32 != 0;
    let (mut count, mut statuses, mut limits) = (0, std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
    for line in cases.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        let [id, source, input, number, class, text] = fields[..] else { panic!("{line}") };
        let number: u32 = number.parse().unwrap();
        count += 1;
        statuses.insert(number);
        if class == "limit" {
            limits.insert(text);
        }
        // A number that a class stands for is that of its status, which a binding's own numbers repeat.
        match status_of(class, number) {
            Some(status) => assert_eq!(status as u32, number, "{id}"),
            None => assert!(class == "internal" && number > MMLStatus::ParserUnavailable as u32, "{id}"),
        }
        let (latex, laid_out) = match source {
            "mathml" => (false, false),
            "latex" => (true, false),
            "layout" => (false, true),
            "status" => {
                assert_eq!(input, text, "{id}");
                continue;
            }
            _ => panic!("{id} {source}"),
        };
        let format = if latex { MMLFeature::Latex } else { MMLFeature::Mathml };
        let expected = if has(format) {
            (status_of(class, number).unwrap(), text.to_string())
        } else {
            (MMLStatus::ParserUnavailable, if latex { "LaTeX" } else { "MathML" }.to_string())
        };
        assert_eq!(outcome(&expanded(input), latex, laid_out, fonts), expected, "{id}");
    }
    unsafe { mml_fonts_free(fonts) };
    assert_eq!(count, 24);
    // The bindings know each bound by its name, which a case of each holds them to.
    assert_eq!(limits, LIMITS.map(Limit::name).into());
    // Every status is a case, and a number past the last.
    assert_eq!(statuses.into_iter().collect::<Vec<_>>(), [0, 1, 2, 3, 4, 5, 6, 7, 99]);
}

#[test]
fn a_formula_without_fonts_is_not_at_fault() {
    let markup = "<math><video/></math>";
    assert_eq!(outcome(markup, false, true, null()), (MMLStatus::FontUnavailable, "-".to_string()));
}
