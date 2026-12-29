//! MathML 3, 3.5.5: `malignmark` in a token beside `mglyph` images and their fallbacks, where an
//! alignment group of a table finds the mark, in STIX Two Math at 20 points. Each test asserts
//! what the Swift test it is named after asserts through the binding, in
//! `tests/apple/AlignmentGlyphTests.swift`, read here from the core's own layout as
//! `common::drawn` says.
//!
//! The Swift tests give every `src` a transparent image of 30 by 10 points. Here the source `g`
//! has that size, and a test without images has none, as in Swift.

mod common;

use common::drawn::{EM, Part, Setting, near};
use math_motif::layout::{Image, Images};
use math_motif::mathml::Node;
use math_motif::{Error, limits::{self, Limit}};

const TOLERANCE: f64 = 0.001;

fn with_images(setting: &Setting) -> Setting {
    setting.clone().with_images(Images::from([("g".to_string(), Image::new(30.0, 10.0))]))
}

/// What `body` is laid out as, with its first mark.
fn marked(setting: &Setting, body: &str) -> (Part, f64) {
    setting.marked(&setting.element(body), false)
}

fn marked_rtl(setting: &Setting, body: &str) -> (Part, f64) {
    setting.marked(&setting.element(body), true)
}

fn marked_in_display(setting: &Setting, body: &str) -> (Part, f64) {
    setting.try_marked(&setting.element(body), false, true).unwrap()
}

#[test]
fn image_edges_in_every_token_and_first_source_mark_wins() {
    let Some(setting) = Setting::stix() else { return };
    let setting = with_images(&setting);
    for token in ["mi", "mn", "mo", "mtext", "ms"] {
        let quotes = if token == "ms" { "lquote='' rquote=''" } else { "" };
        for (body, edge) in [("12<malignmark/><mglyph src='g'/>3<malignmark/>", false), ("12<mglyph src='g'/><malignmark/>3<malignmark/>", true)] {
            let (part, mark) = marked(&setting, &format!("<{token} {quotes}>{body}</{token}>"));
            let rect = part.images()[0];
            near(mark, if edge { rect.max_x() } else { rect.x }, TOLERANCE, token);
        }
    }
}

/// CoreText gives the Swift test a font for the Hebrew letters. Here it is Noto Sans Hebrew.
#[test]
fn image_boundary_marks_use_drawn_edges_beside_natural_rtl_text() {
    let Some(setting) = Setting::stix().and_then(|setting| setting.with_font("NotoSansHebrew-Regular.ttf")) else { return };
    let setting = with_images(&setting);
    for (body, after) in [("אב<malignmark/><mglyph src='g'/>גד", false), ("אב<mglyph src='g'/><malignmark/>גד", true)] {
        let (part, mark) = marked(&setting, &format!("<mtext>{body}</mtext>"));
        let rect = part.images()[0];
        near(mark, if after { rect.x } else { rect.max_x() }, TOLERANCE, body);
    }
}

#[test]
fn inline_image_mark_aligns_table_cells_and_retains_bounds() {
    let Some(setting) = Setting::stix() else { return };
    let xml = "<mtable frame='solid'><mtr><mtd><maligngroup/><mtext>1<mglyph src='g' width='1em'/><malignmark/>3</mtext></mtd></mtr>\
        <mtr><mtd><maligngroup/><mtext>123<mglyph src='g' width='2em'/><malignmark/>4</mtext></mtd></mtr></mtable>";
    let part = with_images(&setting).part(xml);
    let rects = part.images();
    assert_eq!(rects.len(), 2);
    near(rects[0].max_x(), rects[1].max_x(), TOLERANCE, "the images' ends");
    let ink = part.ink().unwrap();
    assert!(ink.x >= -0.001);
    assert!(ink.max_x() <= part.width + 0.001);
}

#[test]
fn undecorated_fallback_uses_full_token_shaping() {
    let Some(setting) = Setting::stix() else { return };
    let width = |text: &str| setting.part(&format!("<mtext>{text}</mtext>")).width;
    let (part, mark) = marked(&setting, "<mtext>1<mglyph src='missing' alt='  WIDE  '/><malignmark/>.3</mtext>");
    near(mark, width("1WIDE"), TOLERANCE, "after the fallback");
    near(part.width, width("1WIDE.3"), TOLERANCE, "the token");
    assert!(part.images().is_empty());
    let before = marked(&setting, "<mtext>1<malignmark/><mglyph src='missing' alt='  WIDE  '/>.3</mtext>").1;
    near(before, width("1"), TOLERANCE, "before the fallback");
}

/// The Swift test names the math font by the PostScript name that CoreText gives it, which for
/// STIX Two Math is this one.
#[test]
fn decorated_fallback_and_legacy_glyph_use_their_box_advances() {
    let Some(setting) = Setting::stix() else { return };
    for attributes in ["src='missing' alt='WIDE' mathbackground='red'", "fontfamily='STIXTwoMath-Regular' index='65'"] {
        let mark = marked(&setting, &format!("<mtext>1<mglyph {attributes}/><malignmark/>3</mtext>")).1;
        let prefix = setting.part(&format!("<mtext>1<mglyph {attributes}/></mtext>"));
        near(mark, prefix.width, TOLERANCE, attributes);
        assert!(prefix.width > setting.part("<mtext>1</mtext>").width, "{attributes}");
    }
}

#[test]
fn parser_surrogates_whitespace_variants_and_string_quotes_map_to_rendered_edges() {
    let Some(setting) = Setting::stix() else { return };
    let setting = with_images(&setting);
    let node = setting.element("<mi mathvariant='bold'> \n𝛼 \tA<mglyph src='g'/><malignmark/> B</mi>");
    // The binding counts 8 units of UTF-16 to the mark. The core counts these 12 bytes of UTF-8.
    assert_eq!(node.children[1].token_text_offset, Some(12));
    let (part, mark) = setting.marked(&node, false);
    near(mark, part.images()[0].max_x(), TOLERANCE, "after the image");
    let (part, mark) = marked(&setting, "<mi mathvariant='bold'> \n𝛼 \tA<malignmark/><mglyph src='g'/> B</mi>");
    near(mark, part.images()[0].x, TOLERANCE, "before the image");
    let (part, mark) = marked(&setting, "<ms lquote='&lt;&lt;' rquote='&gt;&gt;'> A<mglyph src='g'/><malignmark/> B</ms>");
    near(mark, part.images()[0].max_x(), TOLERANCE, "in a string");
}

/// The offsets of the Swift test count units of UTF-16 and can be negative; the binding gives the
/// core none below zero, in bytes of UTF-8. These are the core's: the start, a byte inside the
/// four of 𝛼, and one past every end. What the binding does to its own offsets stays in Swift.
#[test]
fn host_offsets_clamp_and_round_inside_surrogates_and_nil_means_displayed_end() {
    let Some(setting) = Setting::stix() else { return };
    let setting = with_images(&setting);
    let glyph = || Node::new("mglyph").with_attribute("src", "g");
    let mark_at = |offset: Option<usize>| {
        let mut mark = Node::new("malignmark");
        mark.token_text_offset = offset;
        mark
    };
    for (offset, at_end) in [(0, false), (1, false), (usize::MAX, true)] {
        let node = Node::new("mi").with_text("𝛼\u{FFFC}").with_children(vec![glyph(), mark_at(Some(offset))]);
        let (part, mark) = setting.marked(&node, false);
        near(mark, if at_end { part.width } else { 0.0 }, TOLERANCE, &format!("offset {offset}"));
    }
    let host = Node::new("mtext").with_text("12").with_children(vec![glyph(), mark_at(None)]);
    let (part, mark) = setting.marked(&host, false);
    near(mark, part.width, TOLERANCE, "a mark without an offset");
    near(part.images()[0].max_x(), part.width, TOLERANCE, "the image at the end");
    let explicit = Node::new("mtext").with_text("12").with_children(vec![glyph(), mark_at(Some(usize::MAX))]);
    let (part, mark) = setting.marked(&explicit, false);
    near(mark, part.images()[0].x, TOLERANCE, "explicit offsets address raw text, before an unmarked appended host glyph");
    let scalar_operator = Node::new("mo").with_text("𝛼").with_children(vec![mark_at(Some(1))]);
    near(setting.marked(&scalar_operator, false).1, 0.0, TOLERANCE, "inside a character");
}

#[test]
fn decimal_lookup_after_images_includes_their_advances() {
    let Some(setting) = Setting::stix() else { return };
    let xml = "<mtable groupalign='{decimalpoint}'><mtr><mtd><maligngroup/><mn>1<mglyph src='g' width='1em'/>.3</mn></mtd></mtr>\
        <mtr><mtd><maligngroup/><mn>12<mglyph src='g' width='2em'/>.4</mn></mtd></mtr></mtable>";
    let rects = with_images(&setting).part(xml).images();
    near(rects[0].max_x(), rects[1].max_x(), TOLERANCE, "the images' ends");
}

#[test]
fn image_operator_affine_scaling_retains_first_mark_and_source_priority() {
    let Some(setting) = Setting::stix() else { return };
    let setting = with_images(&setting);
    let natural = marked(&setting, "<mo stretchy='true'>→<mglyph src='g'/><malignmark/>x<malignmark/></mo>").1;
    let (wide, mark) = marked(&setting, "<mover><mo stretchy='true'>→<mglyph src='g'/><malignmark/>x<malignmark/></mo><mspace width='8em'/></mover>");
    near(mark, wide.images()[0].max_x(), TOLERANCE, "after the image");
    assert!(mark > natural);
    let (large, mark) = marked_in_display(&setting, "<mo largeop='true'><mglyph src='g'/><malignmark/>x</mo>");
    near(mark, large.images()[0].max_x(), TOLERANCE, "a large operator");
    assert!(mark > 30.0);
    let (row, mark) = marked_in_display(&setting, "<mrow><mo largeop='true'><mglyph src='g'/><malignmark/>x</mo><mn>123<malignmark/></mn></mrow>");
    near(mark, row.images()[0].max_x(), TOLERANCE, "the first mark in the source");
}

#[test]
fn redundant_ltr_declarations_preserve_groups_and_changed_direction_does_not() {
    let Some(setting) = Setting::stix() else { return };
    let a = "<maligngroup/><mspace width='1em' mathbackground='red' height='1em'/><maligngroup/><mspace width='2em' height='1em'/>";
    let b = "<maligngroup/><mspace width='3em' height='1em'/><maligngroup/><mspace width='1em' height='1em'/>";
    for wrapper in ["mrow", "mstyle"] {
        let xml = format!("<mtable><mtr><mtd><{wrapper} dir='ltr'>{a}</{wrapper}></mtd></mtr><mtr><mtd>{b}</mtd></mtr></mtable>");
        let part = setting.part(&xml);
        near(part.width, 5.0 * EM, TOLERANCE, wrapper);
        near(part.rectangles()[0].x, 0.0, TOLERANCE, wrapper);
        near(setting.part(&xml.replace("dir='ltr'", "dir='rtl'")).width, 4.0 * EM, TOLERANCE, wrapper);
    }
}

#[test]
fn changed_direction_retains_one_atomic_extent_inside_the_outer_ltr_group() {
    let Some(setting) = Setting::stix() else { return };
    let xml = "<mtable columnalign='left'><mtr><mtd><maligngroup/><mrow dir='rtl' mathbackground='red'><maligngroup/><mspace width='2em' height='1em'/><malignmark/></mrow><maligngroup/><mspace width='1em' height='1em' mathbackground='blue'/></mtd></mtr>\
        <mtr><mtd><maligngroup/><mspace width='1em' height='1em' mathbackground='lime'/><maligngroup/><mspace width='3em' height='1em' mathbackground='black'/></mtd></mtr></mtable>";
    let part = setting.part(xml);
    let rects = part.rectangles();
    near(part.width, 5.0 * EM, TOLERANCE, "the width");
    assert_eq!(rects.len(), 4);
    near(rects[0].x, 0.0, TOLERANCE, "the first group");
    near(rects[0].max_x(), rects[1].x, TOLERANCE, "the second group");
    near(rects[1].x, rects[3].x, TOLERANCE, "the second groups");
    // The child has a zero authored advance but visible, overhanging ink.
    let child = "<mrow dir='rtl'><mpadded width='0px' lspace='-1em'><mspace width='2em' height='1em' mathbackground='red'/></mpadded></mrow>";
    let overhang = format!(
        "<mtable columnalign='left'><mtr><mtd><maligngroup/>{child}<maligngroup/><mspace width='1em' height='1em' mathbackground='blue'/></mtd></mtr>\
         <mtr><mtd><maligngroup/><mspace width='1em' height='1em'/><maligngroup/><mspace width='1em' height='1em'/></mtd></mtr></mtable>"
    );
    let overhanging = setting.part(&overhang);
    let fills = overhanging.rectangles();
    near(overhanging.width, 3.0 * EM, TOLERANCE, "the width");
    near(fills[0].x, 0.0, TOLERANCE, "the overhanging ink");
    near(fills[0].max_x(), fills[1].x, TOLERANCE, "the second group");
    let ink = overhanging.ink().unwrap();
    assert!(ink.x >= -0.001);
    assert!(ink.max_x() <= overhanging.width + 0.001);
}

/// The Swift test also counts the calls of its image provider. The core takes images that the
/// host has resolved and calls nothing, so that count stays in Swift.
#[test]
fn mixed_glyph_marks_keep_shared_node_text_and_provider_bounds() {
    let Some(setting) = Setting::stix() else { return };
    let mut children = vec![Node::new("malignmark"); limits::NODES - 1];
    children.push(Node::new("mglyph").with_attribute("src", "g"));
    let node = Node::new("mn").with_text("\u{FFFC}").with_children(children);
    assert!(matches!(with_images(&setting).try_marked(&node, false, false), Err(Error::LimitExceeded(Limit::Nodes))));
    let large_alt = format!("<mn><mglyph src='missing' alt='{}'/><malignmark/>2</mn>", "1".repeat(limits::TEXT_LENGTH));
    assert!(matches!(setting.try_part(&large_alt), Err(Error::LimitExceeded(Limit::TextLength))));
}

#[test]
fn rtl_token_marks_beside_images_and_fallbacks_retain_rendered_coordinates() {
    let Some(setting) = Setting::stix() else { return };
    let pictured = with_images(&setting);
    const FALLBACK: &str = "src='missing' alt='WIDE' mathbackground='red'";
    for token in ["mi", "mn", "mo", "mtext", "ms"] {
        for glyph in ["src='g'", FALLBACK, "fontfamily='STIX Two Math' index='65'"] {
            let setting = if glyph == "src='g'" { &pictured } else { &setting };
            let mark = marked_rtl(setting, &format!("<{token} lquote='' rquote=''>1<mglyph {glyph}/><malignmark/>3</{token}>")).1;
            let prefix = setting.part(&format!("<mrow dir='rtl'><{token} lquote='' rquote=''>1<mglyph {glyph}/></{token}></mrow>"));
            let expected = if token == "mtext" && glyph != FALLBACK { setting.part("<mtext>3</mtext>").width } else { prefix.width };
            near(mark, expected, TOLERANCE, &format!("{token} {glyph}"));
        }
    }
    let body = "<mtable dir='rtl'><mtr><mtd><maligngroup/><mtext>1<mglyph src='g' width='1em'/><malignmark/>3</mtext></mtd></mtr>\
        <mtr><mtd><maligngroup/><mtext>123<mglyph src='g' width='2em'/><malignmark/>4</mtext></mtd></mtr></mtable>";
    let rects = pictured.part(body).images();
    assert_eq!(rects.len(), 2);
    near(rects[0].x, rects[1].x, TOLERANCE, "the images' starts");
}

#[test]
fn rtl_stretched_operator_token_edges_use_direction_and_rendered_width() {
    let Some(setting) = Setting::stix() else { return };
    let setting = with_images(&setting);
    for (text, end) in [("→<malignmark/>", true), ("<malignmark/>→", false)] {
        let (stretched, mark) = marked_rtl(&setting, &format!("<mover><mo>{text}</mo><mspace width='8em'/></mover>"));
        near(mark, if end { 0.0 } else { stretched.width }, TOLERANCE, text);
    }
}
