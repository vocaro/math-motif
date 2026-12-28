//! MathML 3, 3.5.5: alignment groups and marks in cells that break into lines, in both
//! directions, in STIX Two Math at 20 points. Each test asserts what the Swift test it is named
//! after asserts through the binding, in `tests/apple/WrappedAlignmentTests.swift`,
//! `NeighborAlignmentTests.swift` and `TableAlignmentRegressionTests.swift`, read here from the
//! core's own layout as `common::drawn` says.
//!
//! CoreText gives the Swift tests a font for Hebrew and Arabic letters. Here those are Noto Sans
//! Hebrew and Noto Sans Arabic, after STIX Two Math.

mod common;

use common::drawn::{EM, Part, Setting, assert_covers_ink, near};
use math_motif::layout::{Image, Images};

const TOLERANCE: f64 = 0.001;

const FORCED: &str = "<mspace linebreak='newline' indentalign='left' indentshift='0px'/>";
const AUTOMATIC: &str = "<mspace linebreak='goodbreak' indentalign='left' indentshift='0px'/>";

const DIRECTIONS: [&str; 2] = ["ltr", "rtl"];

fn space(width: i32, color: &str) -> String {
    format!("<mspace width='{width}em' height='1em' mathbackground='{color}'/>")
}

fn row_with(content: &str, attributes: &str) -> String {
    format!("<mtr><mtd {attributes}>{content}</mtd></mtr>")
}

fn row(content: &str) -> String {
    row_with(content, "")
}

fn table_with(a: &str, b: &str, direction: &str, attributes: &str) -> String {
    format!("<mtable dir='{direction}' columnalign='left' {attributes}>{}{}</mtable>", row(a), row(b))
}

fn table(a: &str, b: &str, direction: &str) -> String {
    table_with(a, b, direction, "")
}

/// Where glyph `glyph` of run `run` is drawn, from the part's left edge.
fn glyph_x(part: &Part, run: usize, glyph: usize) -> f64 {
    part.runs()[run].positions[glyph].x
}

/// The mark of a row's last group, which is at the end of the row in its direction.
fn end_mark(direction: &str) -> String {
    format!("<malignmark edge='{}'/>", if direction == "ltr" { "right" } else { "left" })
}

// `WrappedAlignmentTests.swift`

#[test]
fn forced_group_fragments_use_shared_side_widths_in_both_directions() {
    let Some(setting) = Setting::stix() else { return };
    let a = format!("<maligngroup/>{}{FORCED}{}", space(1, "red"), space(2, "blue"));
    let b = format!("<maligngroup/>{}", space(3, "lime"));
    for direction in DIRECTIONS {
        for (mode, x) in [("left", [0.0, 0.0]), ("right", [2.0, 1.0]), ("center", [1.0, 0.5])] {
            let part = setting.part(&table_with(&a, &b, direction, &format!("groupalign='{{{mode}}}'")));
            let drawn = part.rectangles();
            assert_eq!(drawn.len(), 3);
            near(part.width, 3.0 * EM, TOLERANCE, mode);
            near(drawn[0].x, x[0] * EM, TOLERANCE, mode);
            near(drawn[1].x, x[1] * EM, TOLERANCE, mode);
            near(drawn[2].x, 0.0, TOLERANCE, mode);
            assert!(drawn[0].y > drawn[1].max_y());
        }
    }
}

#[test]
fn automatic_group_wrapping_fits_and_reproduces_its_minimum() {
    let Some(setting) = Setting::stix() else { return };
    let a = format!("<maligngroup/>{}{AUTOMATIC}{}", space(2, "red"), space(2, "blue"));
    let b = format!("<maligngroup/>{}{AUTOMATIC}{}", space(3, "lime"), space(1, "black"));
    for direction in DIRECTIONS {
        let body = table_with(&a, &b, direction, "groupalign='{right}'");
        let (natural, narrow) = (setting.formula(&body), setting.formula_at(&body, 3.0 * EM));
        near(natural.width, 4.0 * EM, TOLERANCE, direction);
        near(narrow.width, 3.0 * EM, TOLERANCE, direction);
        near(narrow.widest_unbreakable, 3.0 * EM, TOLERANCE, direction);
        assert!(narrow.height() > natural.height());
        let left: Vec<f64> = narrow.rows[0].part.rectangles().iter().map(|rect| rect.x).collect();
        assert_eq!(left, [EM, EM, 0.0, 2.0 * EM]);
        let exact = setting.formula_at(&body, narrow.widest_unbreakable);
        assert!(exact.width <= narrow.widest_unbreakable + 0.001);
    }
}

#[test]
fn multiple_groups_keep_source_indices_across_forced_lines() {
    let Some(setting) = Setting::stix() else { return };
    let a = format!("<maligngroup/>{}{FORCED}{}<maligngroup/>{}", space(2, "red"), space(2, "blue"), space(1, "orange"));
    let b = format!("<maligngroup/>{}{FORCED}{}<maligngroup/>{}", space(3, "lime"), space(1, "black"), space(2, "purple"));
    for direction in DIRECTIONS {
        let part = setting.part(&table(&a, &b, direction));
        let drawn = part.rectangles();
        near(part.width, 5.0 * EM, TOLERANCE, direction);
        assert_eq!(drawn.len(), 6);
        near(drawn[2].x, drawn[5].x, TOLERANCE, direction);
        near(drawn[2].x, if direction == "ltr" { 3.0 * EM } else { 0.0 }, TOLERANCE, direction);
        assert!(drawn[0].y > drawn[1].max_y());
    }
}

#[test]
fn row_spanning_groups_align_with_ordinary_cells_in_their_column() {
    let Some(setting) = Setting::stix() else { return };
    let a = format!("<maligngroup/>{}<maligngroup/>{}", space(1, "red"), space(2, "blue"));
    let b = format!("<maligngroup/>{}<maligngroup/>{}", space(3, "lime"), space(1, "black"));
    for direction in DIRECTIONS {
        let body = format!("<mtable dir='{direction}' columnalign='left'>{}<mtr/>{}</mtable>", row_with(&a, "rowspan='2'"), row(&b));
        let part = setting.part(&body);
        let drawn = part.rectangles();
        near(part.width, 5.0 * EM, TOLERANCE, direction);
        near(drawn[1].x, drawn[3].x, TOLERANCE, direction);
        near(drawn[0].x, if direction == "ltr" { 0.0 } else { 2.0 * EM }, TOLERANCE, direction);
    }
}

#[test]
fn column_spanning_groups_share_only_an_identical_column_interval() {
    let Some(setting) = Setting::stix() else { return };
    let a = format!("<maligngroup/>{}<maligngroup/>{}", space(1, "red"), space(2, "blue"));
    let b = format!("<maligngroup/>{}<maligngroup/>{}", space(3, "lime"), space(1, "black"));
    for direction in DIRECTIONS {
        let body = format!(
            "<mtable dir='{direction}' columnspacing='1em' columnalign='left'>{}{}<mtr><mtd>{}</mtd><mtd>{}</mtd></mtr></mtable>",
            row_with(&a, "columnspan='2'"),
            row_with(&b, "columnspan='2'"),
            space(10, "orange"),
            space(1, "purple")
        );
        let part = setting.part(&body);
        let drawn = part.rectangles();
        near(part.width, 12.0 * EM, TOLERANCE, direction);
        near(drawn[1].x, drawn[3].x, TOLERANCE, direction);
        let separate = format!("<mtable dir='{direction}' columnalign='left' columnspacing='0'>{}{}</mtable>", row_with(&a, "columnspan='2'"), row(&b));
        let independent = setting.part(&separate).rectangles();
        if direction == "ltr" {
            near(independent[1].x, EM, TOLERANCE, direction);
            near(independent[3].x, 3.0 * EM, TOLERANCE, direction);
        } else {
            near(independent[0].x, 2.0 * EM, TOLERANCE, direction);
            near(independent[2].x, EM, TOLERANCE, direction);
        }
    }
}

#[test]
fn wrapped_nested_unscoped_marks_keep_their_rendered_coordinates() {
    let Some(setting) = Setting::stix() else { return };
    let inner = format!("<mtable alignmentscope='false' columnalign='left'>{}</mtable>", row(&format!("<mn>1<malignmark/>.2</mn>{FORCED}<mn>123</mn>")));
    let other = "<maligngroup/><mn>123<malignmark/>.4</mn>";
    for direction in DIRECTIONS {
        let part = setting.part(&table(&format!("<maligngroup/>{inner}"), other, direction));
        assert_eq!(part.runs().len(), 3);
        near(glyph_x(&part, 0, 1), glyph_x(&part, 2, 3), TOLERANCE, direction);
    }
}

#[test]
fn embedded_text_marks_survive_word_splitting_and_contextual_shaping() {
    let Some(setting) = Setting::stix().and_then(|setting| setting.with_font("NotoSansHebrew-Regular.ttf")) else { return };
    for direction in DIRECTIONS {
        for text in ["alpha beta", "אב גד"] {
            let (first, second) = text.split_once(' ').unwrap();
            let a = format!("<maligngroup/><mtext mathcolor='red'>{first} <malignmark/>{second}</mtext>");
            let b = format!("<maligngroup/><mtext mathcolor='lime'><malignmark/>{second}</mtext>");
            let body = table(&a, &b, direction);
            let result = setting.formula_at(&body, 0.0);
            assert!(result.width > 0.0);
            let part = &result.rows[0].part;
            assert_eq!(part.runs().len(), 3, "{direction}: {text}");
            near(glyph_x(part, 1, 0), glyph_x(part, 2, 0), TOLERANCE, &format!("{direction}: {text}"));
            let exact = setting.formula_at(&body, result.widest_unbreakable);
            assert!(exact.width <= result.widest_unbreakable + 0.001);
        }
    }
}

#[test]
fn first_source_mark_wins_after_deferred_operator_and_text_wrapping() {
    let Some(setting) = Setting::stix() else { return };
    let a = format!("<maligngroup/><mo mathbackground='red'>(<malignmark/></mo><mtext>alpha <malignmark/>beta</mtext>{FORCED}<mfrac><mn>1</mn><mn>2</mn></mfrac>");
    let b = format!("<maligngroup/>{}<malignmark edge='right'/>", space(3, "lime"));
    for direction in DIRECTIONS {
        let drawn = setting.part(&table(&a, &b, direction)).rectangles();
        let (fence, other) = (drawn[0], drawn[drawn.len() - 1]);
        if direction == "ltr" {
            near(fence.max_x(), other.max_x(), TOLERANCE, direction);
        } else {
            near(fence.x, other.x, TOLERANCE, direction);
        }
    }
}

#[test]
fn cached_cells_keep_mark_priority_when_nested_tables_are_narrowed() {
    let Some(setting) = Setting::stix() else { return };
    let a = format!(
        "<maligngroup/><mo mathbackground='red'>(<malignmark/></mo><mtext>alpha <malignmark/>beta gamma delta</mtext>{FORCED}<mfrac><mn>1</mn><mn>2</mn></mfrac>"
    );
    let b = format!("<maligngroup/>{}<malignmark edge='right'/>", space(3, "lime"));
    for direction in DIRECTIONS {
        let body = format!("<mtable><mtr><mtd>{}</mtd><mtd><mtext>one two three four five six</mtext></mtd></mtr></mtable>", table(&a, &b, direction));
        let natural = setting.formula(&body);
        let lines = setting.formula_at(&body, natural.width / 2.0);
        let drawn = lines.rows[0].part.rectangles();
        let (fence, other) = (drawn[0], drawn[drawn.len() - 1]);
        if direction == "ltr" {
            near(fence.max_x(), other.max_x(), TOLERANCE, direction);
        } else {
            near(fence.x, other.x, TOLERANCE, direction);
        }
        let exact = setting.formula_at(&body, lines.widest_unbreakable);
        assert!(exact.width <= lines.widest_unbreakable + 0.001);
    }
}

/// The Swift test gives every `src` a transparent image of 20 by 10 points, and finds the cell's
/// red background by its pixels.
#[test]
fn wrapped_column_spans_retain_decoration_images_and_phantom_geometry() {
    let Some(setting) = Setting::stix() else { return };
    let setting = setting.with_images(Images::from([("g".to_string(), Image::new(20.0, 10.0))]));
    let a = "<maligngroup/><mtext>alpha <mglyph src='g' width='1em'/> beta</mtext>";
    let b = "<maligngroup/><mtext>longer words</mtext>";
    for direction in DIRECTIONS {
        // Explicit LTR text permits attachment segmentation inside an RTL formula.
        let content = a.replace("<mtext>", "<mtext dir='ltr'>");
        let formula = |hidden: bool| {
            let first = if hidden { format!("<mphantom>{content}</mphantom>") } else { content.clone() };
            format!(
                "<mtable dir='{direction}' frame='solid' columnspacing='0'>{}{}</mtable>",
                row_with(&first, "columnspan='2' mathbackground='red'"),
                row_with(b, "columnspan='2'")
            )
        };
        let (visible, hidden) = (setting.formula_at(&formula(false), 0.0), setting.formula_at(&formula(true), 0.0));
        near(hidden.width, visible.width, TOLERANCE, direction);
        near(hidden.ascent, visible.ascent, TOLERANCE, direction);
        near(hidden.descent, visible.descent, TOLERANCE, direction);
        assert!(visible.height() > 3.0 * EM);
        assert!(visible.inks().red.is_some());
        assert!(hidden.inks().red.is_some());
        assert_covers_ink(&visible, 0.5, &format!("wrapped decorated span {direction}"));
        assert_covers_ink(&hidden, 0.5, &format!("wrapped phantom span {direction}"));
        let exact = setting.formula_at(&formula(false), visible.widest_unbreakable);
        assert!(exact.width <= visible.widest_unbreakable + 0.001);
    }
}

// `NeighborAlignmentTests.swift`

#[test]
fn mark_follows_a_nested_rows_drawn_edge_after_fence_shrinkage() {
    let Some(setting) = Setting::stix() else { return };
    for direction in DIRECTIONS {
        for edge in ["left", "right"] {
            let mark = format!("<malignmark edge='{edge}'/>");
            let opening = "<mrow><mrow><mo mathbackground='red'>(</mo><mspace width='0px'/></mrow></mrow>";
            let prefix = if (edge == "left") == (direction == "ltr") { format!("{mark}{opening}") } else { format!("{opening}{mark}") };
            let a = format!("<maligngroup/>{prefix}<mn>1</mn><mo>)</mo>{FORCED}<mfrac><mn>2</mn><mfrac><mn>3</mn><mn>4</mn></mfrac></mfrac>");
            let b = format!("<maligngroup/>{}{}", space(3, "lime"), end_mark(direction));
            let drawn = setting.part(&table(&a, &b, direction)).rectangles();
            let (fence, other) = (drawn[0], drawn[drawn.len() - 1]);
            near(if edge == "right" { fence.max_x() } else { fence.x }, if direction == "ltr" { other.max_x() } else { other.x }, TOLERANCE, &format!("{direction} {edge}"));
        }
    }
}

#[test]
fn mark_uses_the_full_rendered_bounds_of_a_neighbor_broken_across_lines() {
    let Some(setting) = Setting::stix() else { return };
    for direction in DIRECTIONS {
        for edge in ["left", "right"] {
            let mark = format!("<malignmark edge='{edge}'/>");
            let content = format!("<mrow>{}{FORCED}{}</mrow>", space(1, "red"), space(2, "blue"));
            let marked = if (edge == "left") == (direction == "ltr") { format!("{mark}{content}") } else { format!("{content}{mark}") };
            let other = format!("<maligngroup/>{}{}", space(3, "lime"), end_mark(direction));
            let drawn = setting.part(&table(&format!("<maligngroup/>{marked}"), &other, direction)).rectangles();
            assert_eq!(drawn.len(), 3);
            let actual = if edge == "right" { drawn[0].max_x().max(drawn[1].max_x()) } else { drawn[0].x.min(drawn[1].x) };
            near(actual, if direction == "ltr" { drawn[2].max_x() } else { drawn[2].x }, TOLERANCE, &format!("{direction} {edge}"));
        }
    }
}

#[test]
fn row_marks_follow_automatically_wrapped_text_fragments() {
    let fonts = |setting: Setting| setting.with_font("NotoSansHebrew-Regular.ttf")?.with_font("NotoSansArabic-Regular.ttf");
    let Some(setting) = Setting::stix().and_then(fonts) else { return };
    for direction in DIRECTIONS {
        for text in ["a longest", "אב אבגדה", "بت بتبتبت"] {
            for edge in ["left", "right"] {
                let (token, mark) = (format!("<mtext>{text}</mtext>"), format!("<malignmark edge='{edge}'/>"));
                let marked = if (edge == "left") == (direction == "ltr") { format!("{mark}{token}") } else { format!("{token}{mark}") };
                let peer = format!("<maligngroup/>{}{}", space(1, "lime"), end_mark(direction));
                let layout = |cell: &str| setting.formula_at(&table(cell, &peer, direction), 0.0);
                let actual = layout(&format!("<maligngroup/>{marked}"));
                let expected = layout(&format!("<maligngroup groupalign='{edge}'/>{token}"));
                let (drawn, reference) = (actual.rows[0].part.runs(), expected.rows[0].part.runs());
                let what = format!("{direction} {edge} {text}");
                assert_eq!(drawn.len(), reference.len(), "{what}");
                assert!(drawn.iter().any(|run| run.positions[0].y != drawn[0].positions[0].y), "text must actually wrap: {what}");
                near(actual.width, expected.width, TOLERANCE, &what);
                for (run, other) in drawn.iter().zip(&reference) {
                    assert_eq!(run.positions, other.positions, "{what}");
                }
                let minimum = setting.formula_at(&table(&format!("<maligngroup/>{marked}"), &peer, direction), actual.widest_unbreakable);
                assert!(minimum.width <= actual.widest_unbreakable + 0.001, "{what}");
            }
        }
    }
}

#[test]
fn nested_unscoped_table_exports_the_resolved_fragment_edge() {
    let Some(setting) = Setting::stix() else { return };
    for direction in DIRECTIONS {
        for edge in ["left", "right"] {
            let mark = format!("<malignmark edge='{edge}'/>");
            let target = format!("<mrow>{}{FORCED}{}</mrow>", space(1, "red"), space(2, "blue"));
            let marked = if (edge == "left") == (direction == "ltr") { format!("{mark}{target}") } else { format!("{target}{mark}") };
            let nested = format!("<mtable alignmentscope='false' columnalign='left'>{}</mtable>", row(&marked));
            let peer = format!("<maligngroup/>{}{}", space(3, "lime"), end_mark(direction));
            let drawn = setting.part(&table(&format!("<maligngroup/>{nested}"), &peer, direction)).rectangles();
            assert_eq!(drawn.len(), 3);
            let edge_x = if edge == "right" { drawn[0].max_x().max(drawn[1].max_x()) } else { drawn[0].x.min(drawn[1].x) };
            near(edge_x, if direction == "ltr" { drawn[2].max_x() } else { drawn[2].x }, TOLERANCE, &format!("{direction} {edge}"));
        }
    }
}

// `TableAlignmentRegressionTests.swift`

#[test]
fn separator_marks_keep_their_caret_while_both_words_stay_on_the_line() {
    let Some(setting) = Setting::stix() else { return };
    for direction in DIRECTIONS {
        for text in ["alpha<malignmark/> beta", "alpha <malignmark edge='right'/>beta"] {
            let token = format!("<mtext dir='ltr'>{text}</mtext>");
            let a = format!("<maligngroup/>{token}{FORCED}{}", space(1, "red"));
            let b = format!("<maligngroup/>{token}");
            let part = setting.part(&table(&a, &b, direction));
            assert_eq!(part.runs().len(), 3, "{direction}: {text}");
            near(glyph_x(&part, 0, 0), glyph_x(&part, 2, 0), TOLERANCE, &format!("{direction}: {text}"));
        }
    }
}

#[test]
fn wrapped_nested_background_covers_its_aligned_sections_without_overhang() {
    let Some(setting) = Setting::stix() else { return };
    for direction in DIRECTIONS {
        let first = if direction == "ltr" { 3 } else { 2 };
        let second = 5 - first;
        let a = format!("<mrow mathbackground='black'><maligngroup/>{}{FORCED}<maligngroup/>{}</mrow>", space(first, "red"), space(second, "blue"));
        let b = format!("<maligngroup/>{}<maligngroup/>{}", space(first, "lime"), space(second, "purple"));
        let part = setting.part(&table(&a, &b, direction));
        let mut backgrounds = part.rectangles_where(|color| color.red == 0.0 && color.green == 0.0 && color.blue == 0.0);
        assert_eq!(backgrounds.len(), 2);
        near(part.width, 5.0 * EM, TOLERANCE, direction);
        backgrounds.sort_by(|a, b| a.x.total_cmp(&b.x));
        near(backgrounds[0].x, 0.0, TOLERANCE, direction);
        near(backgrounds[0].width, 3.0 * EM, TOLERANCE, direction);
        near(backgrounds[1].x, 3.0 * EM, TOLERANCE, direction);
        near(backgrounds[1].width, 2.0 * EM, TOLERANCE, direction);
        assert!(part.ink().unwrap().max_x() <= part.width + 0.001);
    }
}

#[test]
fn break_only_spaces_do_not_enlarge_the_previous_group_on_a_later_line() {
    let Some(setting) = Setting::stix() else { return };
    for direction in DIRECTIONS {
        for styling in ["", "mathbackground='black'"] {
            let stop = format!("<mspace linebreak='newline' indentalign='left' {styling}/>");
            let a = format!("<maligngroup/>{}{stop}<maligngroup/>{}", space(2, "red"), space(3, "blue"));
            let b = format!("<maligngroup/>{}<maligngroup/>{}", space(2, "lime"), space(3, "purple"));
            near(setting.part(&table(&a, &b, direction)).width, 5.0 * EM, TOLERANCE, &format!("{direction} {styling}"));
        }
    }
}

#[test]
fn row_marks_keep_the_resolved_neighbor_edge_across_forced_wrapping() {
    let Some(setting) = Setting::stix() else { return };
    for direction in DIRECTIONS {
        let contents = if direction == "ltr" {
            ["<malignmark/><mo>+</mo><mi>x</mi>", "<mi>x</mi><mo>+</mo><malignmark edge='right'/>"]
        } else {
            ["<mo>+</mo><malignmark/><mi>x</mi>", "<mi>x</mi><malignmark edge='right'/><mo>+</mo>"]
        };
        for content in contents {
            let a = format!("<maligngroup/>{content}{FORCED}{}", space(1, "red"));
            let b = format!("<maligngroup/>{content}");
            let part = setting.part(&table(&a, &b, direction));
            assert_eq!(part.runs().len(), 4, "{direction}: {content}");
            near(glyph_x(&part, 0, 0), glyph_x(&part, 2, 0), TOLERANCE, &format!("{direction}: {content}"));
        }
    }
}

#[test]
fn row_marks_follow_the_drawn_edge_of_a_shrinking_fence() {
    let Some(setting) = Setting::stix() else { return };
    for direction in DIRECTIONS {
        for edge in ["left", "right"] {
            let mark = format!("<malignmark edge='{edge}'/>");
            let opening = "<mo mathbackground='red'>(</mo>";
            let prefix = if (edge == "left") == (direction == "ltr") { format!("{mark}{opening}") } else { format!("{opening}{mark}") };
            let tall = "<mfrac><mn>2</mn><mfrac><mn>3</mn><mn>4</mn></mfrac></mfrac>";
            let a = format!("<maligngroup/>{prefix}<mn>1</mn><mo>)</mo>{FORCED}{tall}");
            let b = format!("<maligngroup/>{}{}", space(3, "lime"), end_mark(direction));
            let drawn = setting.part(&table(&a, &b, direction)).rectangles();
            let (fence, other) = (drawn[0], drawn[drawn.len() - 1]);
            let unbroken = setting.try_part_in(&format!("dir='{direction}'"), &format!("{prefix}<mn>1</mn>{tall}<mo>)</mo>")).unwrap();
            assert!(unbroken.rectangles()[0].width > fence.width + 0.001, "{direction} {edge}");
            near(if edge == "right" { fence.max_x() } else { fence.x }, if direction == "ltr" { other.max_x() } else { other.x }, TOLERANCE, &format!("{direction} {edge}"));
        }
    }
}
