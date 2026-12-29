//! The arrays of bytes that cross to the Android package, against `tests/fixtures/android`: one tree
//! and one layout that have every part of their formats, each value another. The package's host tests
//! (`src/bindings/android/src/test`) read the same files and expect the same values, so a change to
//! what `src/bytes.rs` writes fails here until the files are written again, and there until the readers
//! follow. To write the files again, after raising the format's version:
//!
//!     UPDATE_BYTES=1 cargo test --package math-motif-c --test bytes

use math_motif::mathml::Node;
use math_motif_c::bytes::{LAYOUT_FORMAT, TREE_FORMAT, layout_of, tree};
use math_motif_c::common::{MMLRange, MMLString};
use math_motif_c::layout::*;

#[path = "../../core/tests/common/mod.rs"]
mod common;

/// Holds `bytes` to the file `name`, or writes the file where `UPDATE_BYTES` is set.
fn hold(name: &str, bytes: &[u8]) {
    let path = common::repository().join("tests/fixtures/android").join(name);
    if std::env::var_os("UPDATE_BYTES").is_some() {
        std::fs::write(&path, bytes).unwrap();
    }
    let current = std::fs::read(&path).unwrap_or_default();
    assert!(
        current == bytes,
        "{name} is not what src/capi/src/bytes.rs writes. Raise the format's version there and in the Android package, then run\n\n    \
         UPDATE_BYTES=1 cargo test --package math-motif-c --test bytes\n\nand change the package's reader and its host test to match."
    );
}

fn element(name: &str, attributes: &[(&str, &str)], text: &str, children: Vec<Node>) -> Node {
    let mut node = Node::new(name);
    node.attributes = attributes.iter().map(|&(name, value)| (name.to_string(), value.to_string())).collect();
    node.text = text.to_string();
    node.children = children;
    node
}

/// `ByteFormatTests.aTreeIsReadAsItWasWritten` of the package expects this tree.
#[test]
fn a_tree_is_written_as_the_package_reads_it() {
    // The mark is after the two-unit letter: 8 bytes of UTF-8 into the text, and 4 units of UTF-16.
    let text = "a\u{FFFC}\u{1D538}b";
    let mut mark = element("malignmark", &[("edge", "right")], "", vec![]);
    mark.token_text_offset = Some("a\u{FFFC}\u{1D538}".len());
    let token = element("mi", &[], text, vec![element("mglyph", &[("src", "s.png"), ("alt", "é")], "", vec![]), mark, element("malignmark", &[], "", vec![])]);
    let root = element("math", &[("display", "block"), ("alttext", "")], "", vec![element("mrow", &[("id", "r")], "", vec![token, element("mn", &[], "1", vec![])]), element("mspace", &[], "", vec![])]);
    let bytes = tree(&root).unwrap();
    assert_eq!(bytes[0], TREE_FORMAT);
    hold("tree.bin", &bytes);
}

/// A tree far deeper than any thread has stack for a call for each level of.
#[test]
fn a_deep_tree_is_written_without_a_call_for_each_level() {
    const DEPTH: usize = 200_000;
    let mut root = Node::new("mrow");
    for _ in 1..DEPTH {
        let mut parent = Node::new("mrow");
        parent.children.push(root);
        root = parent;
    }
    let bytes = tree(&root).unwrap();
    assert_eq!(bytes.iter().filter(|&&byte| byte == b'm').count(), DEPTH);
    // Dropped level by level too.
    let mut rest = vec![root];
    while let Some(mut node) = rest.pop() {
        rest.append(&mut node.children);
    }
}

fn string(text: &'static str) -> MMLString {
    MMLString { data: text.as_ptr().cast(), length: text.len() }
}

fn point(x: f64, y: f64) -> MMLPoint {
    MMLPoint { x, y }
}

fn rect(x: f64, y: f64, width: f64, height: f64) -> MMLRect {
    MMLRect { x, y, width, height }
}

fn command(origin: MMLPoint, color: [f64; 4], kind: MMLCommandKind, content: MMLContent) -> MMLCommand {
    let [red, green, blue, alpha] = color;
    MMLCommand { origin, color: MMLColor { red, green, blue, alpha }, kind, content }
}

/// `ByteFormatTests.aLayoutIsReadAsItWasWritten` of the package expects this layout.
#[test]
fn a_layout_is_written_as_the_package_reads_it() {
    let metrics = MMLMetrics { width: 101.5, ascent: 102.5, descent: 103.5, axis_height: 104.5, widest_unbreakable_width: 105.5 };
    let faces = [0x1122_3344_5566_7788, -2];

    let glyphs = [7u16, 65535];
    let positions = [point(31.0, 32.0), point(33.0, 34.0)];
    let run = MMLGlyphs {
        face: 1,
        size: 21.5,
        glyphs: glyphs.as_ptr(),
        positions: positions.as_ptr(),
        count: glyphs.len(),
        is_reflected: true,
        reflection_width: 22.5,
        transform: MMLTransform { a: 23.0, b: 24.0, c: 25.0, d: 26.0, tx: 27.0, ty: 28.0 },
        ink: rect(41.0, 42.0, 43.0, 44.0),
    };
    let verbs = [MMLPathVerb::Move, MMLPathVerb::Line, MMLPathVerb::Quad, MMLPathVerb::Curve, MMLPathVerb::Close];
    let elements: Vec<MMLPathElement> = verbs
        .iter()
        .enumerate()
        .map(|(index, &verb)| {
            let base = 100.0 * (index + 1) as f64;
            MMLPathElement { verb: verb as u32, points: [point(base + 1.0, base + 2.0), point(base + 3.0, base + 4.0), point(base + 5.0, base + 6.0)] }
        })
        .collect();
    let filled = MMLPath { elements: elements.as_ptr(), count: elements.len(), is_filled: true, line_width: 61.5, dashes: std::ptr::null(), dash_count: 0 };
    let dashes = [71.0, 72.0, 73.0];
    let stroked = MMLPath { elements: elements.as_ptr(), count: 2, is_filled: false, line_width: 62.5, dashes: dashes.as_ptr(), dash_count: dashes.len() };
    let image = MMLImagePlace { source: string("img/π.png"), rect: rect(81.0, 82.0, 83.0, 84.0) };

    let first = vec![
        command(point(11.0, 12.0), [0.125, 0.25, 0.375, 0.5], MMLCommandKind::Glyphs, MMLContent { glyphs: run }),
        command(point(13.0, 14.0), [0.0, 0.0, 0.0, 1.0], MMLCommandKind::Rect, MMLContent { rect: rect(51.0, 52.0, 53.0, 54.0) }),
        command(point(15.0, 16.0), [1.0, 0.75, 0.625, 0.875], MMLCommandKind::Path, MMLContent { path: filled }),
    ];
    let second = vec![
        command(point(17.0, 18.0), [0.5, 0.5, 0.5, 0.5], MMLCommandKind::Path, MMLContent { path: stroked }),
        command(point(19.0, 20.0), [0.25, 0.5, 0.75, 1.0], MMLCommandKind::Image, MMLContent { image }),
    ];
    let marked = vec![
        MMLElement { id: string("x𝔸"), href: string("#top"), frame: rect(91.0, 92.0, 93.0, 94.0), index: 7 },
        MMLElement { id: MMLString { data: std::ptr::null(), length: 0 }, href: string("h"), frame: rect(95.0, 96.0, 97.0, 98.0), index: -1 },
    ];
    let range = |start, end| MMLRange { start, end };
    let links = vec![
        MMLLink { command: 0, glyphs: range(1, 2), element: 5, has_text: true, text: range(3, 6), frame: rect(111.0, 112.0, 113.0, 114.0) },
        MMLLink { command: 1, glyphs: range(0, 0), element: 4, has_text: false, text: range(0, 0), frame: rect(115.0, 116.0, 117.0, 118.0) },
    ];
    let rows = [
        (MMLRow { origin: point(1.0, 2.0), width: 3.0, ascent: 4.0, descent: 5.0 }, first, marked, links),
        (MMLRow { origin: point(6.0, -7.0), width: 8.0, ascent: 9.0, descent: 10.0 }, second, vec![], vec![]),
    ];
    let bytes = unsafe { layout_of(metrics, &faces, &rows) }.unwrap();
    assert_eq!(bytes[0], LAYOUT_FORMAT);
    hold("layout.bin", &bytes);
}
