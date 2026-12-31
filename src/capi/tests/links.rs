//! What a formula is drawn for, and where its elements are in their markup, through the C interface: as
//! the core has both, in bytes and in UTF-16 units, and for a tree of which a host hands over a part.
#![cfg(all(feature = "mathml", feature = "latex"))]

use std::ptr::{null, null_mut};

use math_motif::display::{DisplayList, flatten};
use math_motif::font::{Face, FontStack};
use math_motif::geometry::Point;
use math_motif::layout::{Links, Style, lines};
use math_motif::mathml::{Node, parse};
use math_motif::{latex, mathml};
use math_motif_c::common::*;
use math_motif_c::font::*;
use math_motif_c::layout::*;
use math_motif_c::node::*;
use math_motif_c::tree::*;

#[path = "../../core/tests/common/mod.rs"]
mod common;

const MARKUP: [&str; 6] = [
    "<math><mfrac><mi>𝔸b</mi><msqrt><mn>12</mn></msqrt></mfrac></math>",
    "<math><msup><mi id='x'>é𝔸</mi><mn>2</mn></msup><mo stretchy='true'>(</mo><mtext>a 𝔸𝔸c</mtext></math>",
    "<math><mtable><mtr><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr></mtable></math>",
    "<math><mfenced open='[' close=']'><mi>x</mi><mi>y</mi></mfenced><mphantom><mi>z</mi></mphantom></math>",
    "<math><mtext>𝔸<mglyph alt='𝔸lt'/>b</mtext><ms>q</ms><menclose notation='box'><mi>y</mi></menclose></math>",
    "<math><mi>a</mi><mo linebreak='newline' linebreakstyle='duplicate'>=</mo><mi>b</mi></math>",
];

fn string(text: &str) -> MMLString {
    MMLString { data: text.as_ptr().cast(), length: text.len() }
}

fn array<'a, T>(data: *const T, count: usize) -> &'a [T] {
    if count == 0 { &[] } else { unsafe { std::slice::from_raw_parts(data, count) } }
}

/// The project's bidirectional test font, for the interface and for the core.
fn fonts() -> (*mut MMLFonts, FontStack) {
    let bytes = std::fs::read(common::repository().join("tests/fixtures/fonts/MathMLBidiTest.ttf")).unwrap();
    let data = MMLFontData { bytes: bytes.as_ptr(), length: bytes.len(), release: None, ink: None, outline: None, context: null_mut() };
    let face = unsafe { mml_face_new(data, 0, null(), 0) };
    let fonts = unsafe { mml_fonts_new(&face, 1, null()) };
    unsafe { mml_face_release(face) };
    (fonts, FontStack::new(Face::new(bytes.into(), 0, &[]).unwrap().into()))
}

struct Parsed {
    node: *mut MMLNode,
    source: *mut MMLSource,
}

impl Drop for Parsed {
    fn drop(&mut self) {
        unsafe {
            mml_node_free(self.node);
            mml_source_free(self.source);
        }
    }
}

/// The tree with its source, or the status and the place of the fault.
fn read(markup: &[u8], is_latex: bool, is_utf16: bool) -> Result<Parsed, (MMLStatus, i64)> {
    let (mut node, mut source, mut offset) = (null_mut(), null_mut(), 7);
    let (data, length) = (markup.as_ptr(), markup.len());
    let status = unsafe {
        if is_latex {
            mml_node_parse_latex_with_source(data, length, is_utf16, &mut node, &mut source, &mut offset, null_mut())
        } else {
            mml_node_parse_with_source(data, length, null_mut(), None, is_utf16, &mut node, &mut source, &mut offset, null_mut())
        }
    };
    assert_eq!((node.is_null(), source.is_null()), (status != MMLStatus::Ok, status != MMLStatus::Ok));
    if status == MMLStatus::Ok {
        assert_eq!(offset, -1);
        return Ok(Parsed { node, source });
    }
    Err((status, offset))
}

fn element(parsed: &Parsed, index: usize) -> Option<(usize, usize)> {
    let mut range = MMLRange { start: 7, end: 7 };
    let is_found = unsafe { mml_source_element(parsed.source, index, &mut range) };
    assert!(is_found || range == MMLRange { start: 0, end: 0 });
    is_found.then_some((range.start, range.end))
}

fn text(parsed: &Parsed, index: usize, start: usize, end: usize) -> Option<(usize, usize)> {
    let mut range = MMLRange { start: 7, end: 7 };
    let is_found = unsafe { mml_source_text(parsed.source, index, start, end, &mut range) };
    is_found.then_some((range.start, range.end))
}

/// The elements of `root` in document order.
fn elements(root: &Node) -> Vec<&Node> {
    let (mut found, mut pending) = (Vec::new(), vec![root]);
    while let Some(node) = pending.pop() {
        found.push(node);
        pending.extend(node.children.iter().rev());
    }
    found
}

/// How many UTF-16 units of `text` are before the byte at `offset`.
fn units(text: &str, offset: usize) -> usize {
    text[..offset].encode_utf16().count()
}

fn laid_out(node: *const MMLNode, fonts: *const MMLFonts, links: u32, is_utf16: bool) -> *mut MMLLayout {
    let style = MMLStyle { links, links_are_utf16: is_utf16, ..mml_style(20.0) };
    let mut layout = null_mut();
    assert_eq!(unsafe { mml_layout_new(node, fonts, &style, f64::INFINITY, f64::NAN, &mut layout, null_mut()) }, MMLStatus::Ok);
    layout
}

fn links<'a>(layout: *const MMLLayout, row: usize) -> &'a [MMLLink] {
    let mut count = 7;
    let data = unsafe { mml_layout_links(layout, row, &mut count) };
    array(data, count)
}

fn places<'a>(layout: *const MMLLayout, row: usize) -> &'a [MMLElement] {
    let mut count = 7;
    let data = unsafe { mml_layout_elements(layout, row, &mut count) };
    array(data, count)
}

fn assert_same(layout: *const MMLLayout, own: &DisplayList, root: &Node, is_utf16: bool) {
    let elements = elements(root);
    assert_eq!(unsafe { mml_layout_row_count(layout) }, own.rows.len());
    for (index, row) in own.rows.iter().enumerate() {
        let mut commands = 7;
        unsafe { mml_layout_commands(layout, index, &mut commands) };
        let mut drawn = Vec::new();
        flatten(&row.items, Point::default(), &mut drawn);
        assert_eq!(commands, drawn.len());
        let theirs = links(layout, index);
        assert_eq!(theirs.len(), row.links.len());
        for (theirs, own) in theirs.iter().zip(&row.links) {
            assert_eq!((theirs.command, theirs.glyphs, theirs.element, theirs.frame), (own.command, own.glyphs.clone().into(), own.element, own.frame.into()));
            assert_eq!(theirs.has_text, own.text.is_some());
            let place = |offset| if is_utf16 { units(&elements[own.element].text, offset) } else { offset };
            let expected = own.text.as_ref().map_or(0..0, |range| place(range.start)..place(range.end));
            assert_eq!(theirs.text, expected.into());
        }
        let theirs = places(layout, index);
        assert_eq!(theirs.len(), row.elements.len());
        for (theirs, own) in theirs.iter().zip(&row.elements) {
            assert_eq!((theirs.index, theirs.frame), (own.index.map_or(-1, |index| index as i64), own.frame.into()));
        }
    }
}

#[test]
fn a_layout_has_the_links_of_the_core_in_the_unit_that_is_asked_for() {
    let (fonts, stack) = fonts();
    let mut wide = 0;
    for markup in MARKUP {
        let root = parse(markup.as_bytes()).unwrap();
        let parsed = read(markup.as_bytes(), false, false).unwrap();
        for (number, setting) in [(MMLLinks::Off as u32, Links::Off), (MMLLinks::Elements as u32, Links::Elements), (MMLLinks::Characters as u32, Links::Characters), (3, Links::Off), (u32::MAX, Links::Off)] {
            let own = lines(&root, &stack, &Style::new(20.0).with_script_forms(true).with_links(setting), f64::INFINITY, None).unwrap();
            assert_eq!(own.rows.iter().all(|row| row.links.is_empty()), setting == Links::Off);
            for is_utf16 in [false, true] {
                let layout = laid_out(parsed.node, fonts, number, is_utf16);
                assert_same(layout, &own, &root, is_utf16);
                assert!(links(layout, own.rows.len()).is_empty());
                unsafe { mml_layout_free(layout) };
            }
            wide += own.rows.iter().flat_map(|row| &row.links).filter(|link| link.text.as_ref().is_some_and(|range| range.len() == 4)).count();
        }
    }
    assert!(wide > 4, "too few characters of two units: {wide}");
    assert!(links(null(), 0).is_empty());
    unsafe {
        assert!(mml_layout_links(null(), 0, null_mut()).is_null());
        mml_fonts_free(fonts);
    }
}

/// The cases that every binding's tests share.
#[test]
fn the_elements_at_a_point_are_those_of_the_core() {
    let cases = common::at_point::cases();
    assert_eq!(cases.len(), common::at_point::CASES);
    let bytes = std::fs::read(common::repository().join("tests/fixtures/fonts/Ahem.ttf")).unwrap();
    let data = MMLFontData { bytes: bytes.as_ptr(), length: bytes.len(), release: None, ink: None, outline: None, context: null_mut() };
    let face = unsafe { mml_face_new(data, 0, null(), 0) };
    let fonts = unsafe { mml_fonts_new(&face, 1, null()) };
    let stack = FontStack::new(Face::new(bytes.clone().into(), 0, &[]).unwrap().into());
    let empty = MMLFoundElement { row: 7, place: 7, distance: 7.0 };
    for case in &cases {
        let parsed = read(case.markup.as_bytes(), false, false).unwrap();
        let own = lines(&parse(case.markup.as_bytes()).unwrap(), &stack, &Style::new(20.0).with_script_forms(true).with_links(case.links), f64::INFINITY, None).unwrap();
        let links = if case.links == Links::Off { MMLLinks::Off } else { MMLLinks::Elements };
        let layout = laid_out(parsed.node, fonts, links as u32, false);
        let boxes = unsafe { mml_layout_element_boxes(layout) };
        assert_eq!(boxes.is_null(), own.rows.iter().all(|row| row.elements.is_empty()), "{}", case.id);
        // They do not need the layout.
        unsafe { mml_layout_free(layout) };
        let point = case.point(&own);
        let at = |found: &mut [MMLFoundElement]| unsafe { mml_element_boxes_at(boxes, MMLPoint { x: point.x, y: point.y }, case.distance, found.as_mut_ptr(), found.len()) };
        let mut found = vec![empty; 20];
        let count = at(&mut found);
        assert!(found[count..].iter().all(|&rest| rest == empty), "{}", case.id);
        case.compare(&own, found[..count].iter().map(|found| (found.row, found.place, found.distance))).unwrap();
        // Room for fewer has the first of them, and the count is of all.
        for room in 0..count {
            let mut fewer = vec![empty; room];
            assert_eq!((at(&mut fewer), &fewer[..]), (count, &found[..room]));
        }
        assert_eq!(unsafe { mml_element_boxes_at(boxes, MMLPoint { x: point.x, y: point.y }, case.distance, null_mut(), 5) }, count);
        unsafe { mml_element_boxes_free(boxes) };
    }
    unsafe {
        assert!(mml_layout_element_boxes(null()).is_null());
        assert_eq!(mml_element_boxes_at(null(), MMLPoint { x: 0.0, y: 0.0 }, f64::INFINITY, null_mut(), 0), 0);
        mml_element_boxes_free(null_mut());
        mml_fonts_free(fonts);
        mml_face_release(face);
    }
}

#[test]
fn a_source_has_the_places_of_the_core() {
    let latex_markup = ["é𝔸+\\frac{𝔸b}{\\alpha}", "\\text{𝔸é c}^{2}"];
    for (markup, is_latex) in MARKUP.map(|markup| (markup, false)).into_iter().chain(latex_markup.map(|markup| (markup, true))) {
        let bytes = markup.as_bytes();
        let (root, own) = if is_latex { latex::parse_with_source(bytes) } else { mathml::parse_with_source(bytes, &mut |_, _| None) }.unwrap();
        for is_utf16 in [false, true] {
            let place = |offset| if is_utf16 { units(markup, offset) } else { offset };
            let parsed = read(bytes, is_latex, is_utf16).unwrap();
            for (index, node) in elements(&root).iter().enumerate() {
                let expected = own.element(index).map(|range| (place(range.start), place(range.end)));
                assert!(expected.is_some());
                assert_eq!(element(&parsed, index), expected, "{markup} {index}");
                for (start, character) in node.text.char_indices() {
                    let end = start + character.len_utf8();
                    let expected = own.text(index, start..end).map(|range| (place(range.start), place(range.end)));
                    let within = |offset| if is_utf16 { units(&node.text, offset) } else { offset };
                    assert_eq!(text(&parsed, index, within(start), within(end)), expected, "{markup} {index} {start}");
                }
            }
            assert_eq!(element(&parsed, elements(&root).len()), None);
            assert_eq!(text(&parsed, usize::MAX, 0, 1), None);
        }
    }
    assert!(!unsafe { mml_source_element(null(), 0, null_mut()) } && !unsafe { mml_source_text(null(), 0, 0, 1, null_mut()) });
    unsafe { mml_source_free(null_mut()) };
}

#[test]
fn a_fault_has_its_place() {
    let (latex, xml) = ("𝔸é\\nothing", "<math>𝔸é<mi></mo></math>");
    let (command, close) = (latex.find('\\').unwrap(), xml.find("</mo>").unwrap());
    let fault = |markup: &str, is_latex, is_utf16| read(markup.as_bytes(), is_latex, is_utf16).err().unwrap();
    assert_eq!(fault(latex, true, false).1, command as i64);
    assert_eq!(fault(latex, true, true).1, units(latex, command) as i64);
    let (status, place) = fault(xml, false, false);
    assert_eq!(status, MMLStatus::InvalidMarkup);
    assert!((close..=close + 5).contains(&(place as usize)), "{place}");
    assert_eq!(fault(xml, false, true).1, place - 3, "two bytes and one");
    // No place is known, and none is asked for.
    assert_eq!(fault("<?xml version='1.0' encoding='none-such'?><math/>", false, false), (MMLStatus::InvalidMarkup, -1));
    let status = unsafe { mml_node_parse_latex_with_source(latex.as_ptr(), latex.len(), false, null_mut(), null_mut(), null_mut(), null_mut()) };
    assert_eq!(status, MMLStatus::InvalidArgument);
}

/// Hands `node` over as a binding does, with what the tree does not take passed over where `counts`.
fn hand(tree: *mut MMLTree, node: &Node, counts: bool) {
    unsafe {
        let pass = |count: usize| {
            if counts {
                mml_tree_pass_over(tree, count);
            }
        };
        if !mml_tree_open(tree, string(&node.name)) {
            return pass(elements(node).len() - 1);
        }
        for (name, value) in &node.attributes {
            mml_tree_set_attribute(tree, string(name), string(value));
        }
        mml_tree_set_text(tree, string(&node.text));
        for (index, child) in node.children.iter().enumerate() {
            if !mml_tree_wants_child(tree) {
                pass(node.children[index..].iter().map(|child| elements(child).len()).sum());
                break;
            }
            hand(tree, child, counts);
        }
        mml_tree_close(tree);
    }
}

#[test]
fn a_tree_handed_over_in_part_keeps_the_places_of_the_hosts() {
    let trees = [
        "<math><semantics><mi>a</mi><annotation encoding='x'>t</annotation><annotation-xml encoding='y'><p><q/></p></annotation-xml></semantics><mi>b</mi></math>",
        "<math><semantics><annotation-xml encoding='y'><p><q/></p></annotation-xml><mi>a</mi><mi>c</mi><mrow><mi>d</mi></mrow></semantics><mfrac><mi>b</mi><mi>c</mi></mfrac></math>",
        "<math><mmultiscripts><mi>a</mi><none/><mi>b</mi><mprescripts/><mi>c</mi><none/></mmultiscripts><mi>d</mi></math>",
        "<math><semantics><ci>f</ci><annotation-xml encoding='MathML-Content'><plus/></annotation-xml><annotation-xml encoding='MathML-Presentation'><mi>g</mi><mi>h</mi></annotation-xml></semantics><mi>b</mi></math>",
    ];
    let (fonts, _) = fonts();
    for markup in trees {
        let root = parse(markup.as_bytes()).unwrap();
        let whole = read(markup.as_bytes(), false, false).unwrap();
        let expected = laid_out(whole.node, fonts, MMLLinks::Characters as u32, false);
        let tree = mml_tree_new();
        unsafe { mml_tree_keep_places(tree) };
        hand(tree, &root, true);
        let layout = laid_out(unsafe { mml_tree_node(tree) }, fonts, MMLLinks::Characters as u32, false);
        assert_eq!(links(layout, 0), links(expected, 0), "{markup}");
        let indices = |layout| places(layout, 0).iter().map(|place| place.index).collect::<Vec<_>>();
        assert_eq!(indices(layout), indices(expected), "{markup}");
        assert_eq!(links(layout, 0).last().unwrap().element, elements(&root).len() - usize::from(!markup.contains("mfrac")) - usize::from(markup.contains("mfrac")));
        unsafe {
            mml_layout_free(layout);
            mml_layout_free(expected);
            mml_tree_free(tree);
        }
    }
    unsafe { mml_fonts_free(fonts) };
}

/// The attributes of the elements of a tree, each with the element's name.
fn attributes(node: *const MMLNode, found: &mut Vec<String>) {
    unsafe extern "C" fn each(context: *mut std::ffi::c_void, name: MMLString, _: MMLString) {
        let name = unsafe { std::slice::from_raw_parts(name.data.cast::<u8>(), name.length) };
        unsafe { &mut *context.cast::<Vec<String>>() }.push(String::from_utf8(name.to_vec()).unwrap());
    }
    unsafe {
        mml_node_each_attribute(node, (found as *mut Vec<String>).cast(), Some(each));
        for index in 0..mml_node_child_count(node) {
            attributes(mml_node_child(node, index), found);
        }
    }
}

#[test]
fn a_tree_that_keeps_no_places_has_nothing_more() {
    let root = parse(b"<math><semantics><mi>a</mi><annotation>t</annotation></semantics><mi>b</mi></math>").unwrap();
    for (keeps, expected) in [(false, 0), (true, 1)] {
        let tree = mml_tree_new();
        if keeps {
            unsafe { mml_tree_keep_places(tree) };
        }
        hand(tree, &root, true);
        let mut found = Vec::new();
        attributes(unsafe { mml_tree_node(tree) }, &mut found);
        assert_eq!(found.len(), expected, "{found:?}");
        unsafe { mml_tree_free(tree) };
    }
}

#[test]
fn a_tree_of_which_too_much_is_passed_over_is_past_a_bound() {
    for (count, limit) in [(math_motif_c::limits::MML_LIMIT_TREE_NODES, 0), (math_motif_c::limits::MML_LIMIT_TREE_NODES + 1, "nodes".len()), (usize::MAX, "nodes".len())] {
        let tree = mml_tree_new();
        unsafe {
            mml_tree_keep_places(tree);
            assert!(mml_tree_open(tree, string("mi")));
            assert_eq!(mml_tree_pass_over(tree, count), limit == 0);
            assert_eq!(mml_tree_pass_over(tree, 0), limit == 0);
            mml_tree_close(tree);
            assert_eq!(mml_tree_exceeded(tree).length, limit, "{count}");
            mml_tree_free(tree);
        }
    }
    unsafe {
        mml_tree_keep_places(null_mut());
        assert!(!mml_tree_pass_over(null_mut(), 1));
    }
}

#[test]
fn caret_offsets_follow_the_host_and_boxes_outlive_the_layout() {
    let (fonts, _stack) = fonts();
    let parsed = read("<math><mtext>é2</mtext></math>".as_bytes(), false, false).unwrap();
    unsafe {
        for (utf16, expected) in [(false, 2), (true, 1)] {
            let layout = laid_out(parsed.node, fonts, MMLLinks::Characters as u32, utf16);
            let boxes = mml_layout_element_boxes(layout);
            mml_layout_free(layout);
            assert_eq!(mml_carets(boxes, null_mut(), 0), 3);
            let mut stop = [MMLCaret { element: 0, offset: 0, row: 0, line: MMLRect { x: 0., y: 0., width: 0., height: 0. } }; 2];
            assert_eq!(mml_carets(boxes, stop.as_mut_ptr(), 2), 3);
            assert_eq!(stop[1].offset, expected);
            let line = stop[1].line;
            assert_eq!(mml_nearest_caret(boxes, MMLPoint { x: line.x, y: line.y }, false), 1);
            let mut rect = line;
            assert_eq!(mml_selection_rects(boxes, 2, 0, &mut rect, 1), 1);
            assert!(rect.width > 0.0);
            mml_element_boxes_free(boxes);
        }
        assert_eq!(mml_nearest_caret(null(), MMLPoint { x: 0., y: 0. }, true), usize::MAX);
        assert_eq!(mml_carets(null(), null_mut(), 0), 0);
        assert_eq!(mml_selection_rects(null(), 0, 1, null_mut(), 0), 0);
        mml_fonts_free(fonts);
    }
}
