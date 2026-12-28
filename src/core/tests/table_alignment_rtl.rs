//! MathML 3, 3.5.5 in a right-to-left table: alignment groups, marks, tracks, labels and lines,
//! in STIX Two Math at 20 points. Each test asserts what the Swift test it is named after asserts
//! through the binding, in `tests/apple/RTLAlignmentTests.swift`, read here from the core's own
//! layout as `common::drawn` says. The last three tests are of right-to-left rows outside a
//! table, which that file has with its tables.

mod common;

use common::drawn::{EM, Part, Setting, near};
use math_motif::Error;
use math_motif::geometry::Rect;
use math_motif::limits::Limit;
use math_motif::mathml::Node;

const TOLERANCE: f64 = 0.001;

fn space(width: i32, color: &str) -> String {
    format!("<mspace width='{width}em' height='1em' mathbackground='{color}'/>")
}

fn red(width: i32) -> String {
    space(width, "red")
}

fn cell(body: &str) -> String {
    format!("<mtr><mtd>{body}</mtd></mtr>")
}

fn table_with(a: &str, b: &str, attributes: &str) -> String {
    format!("<mtable dir='rtl' {attributes}>{}{}</mtable>", cell(a), cell(b))
}

fn table(a: &str, b: &str) -> String {
    table_with(a, b, "")
}

/// Two groups: a red space of 1em, and a blue one of 2em.
fn first() -> String {
    format!("<maligngroup/>{}<maligngroup/>{}", red(1), space(2, "blue"))
}

/// Two groups: a lime space of 3em, and a black one of 1em.
fn second() -> String {
    format!("<maligngroup/>{}<maligngroup/>{}", space(3, "lime"), space(1, "black"))
}

fn left(rects: &[Rect]) -> Vec<f64> {
    rects.iter().map(|rect| rect.x).collect()
}

#[test]
fn source_groups_progress_from_right_and_modes_use_physical_edges() {
    let Some(setting) = Setting::stix() else { return };
    for (mode, red_x) in [("left", 2.0), ("right", 4.0), ("center", 3.0)] {
        let part = setting.part(&table_with(&first(), &second(), &format!("groupalign='{{{mode} left}}'")));
        near(part.width, 5.0 * EM, TOLERANCE, mode);
        let rects = part.rectangles();
        assert_eq!(rects.iter().map(|rect| rect.width).collect::<Vec<_>>(), [EM, 2.0 * EM, 3.0 * EM, EM]);
        near(rects[0].x, red_x * EM, TOLERANCE, mode);
        near(rects[1].x, 0.0, TOLERANCE, mode);
        near(rects[2].x, 2.0 * EM, TOLERANCE, mode);
        near(rects[3].x, 0.0, TOLERANCE, mode);
    }
}

#[test]
fn row_mark_edges_choose_physical_neighbors_and_first_source_mark_wins() {
    let Some(setting) = Setting::stix() else { return };
    for edge in ["left", "right"] {
        let node = setting.element(&format!("<mrow>{}<malignmark edge='{edge}'/>{}</mrow>", red(1), red(2)));
        near(setting.marked(&node, true).1, 2.0 * EM, TOLERANCE, edge);
    }
    let a = format!("<maligngroup/>{}<malignmark/>{}<malignmark edge='right'/>", red(1), space(2, "blue"));
    let b = format!("<maligngroup/>{}<malignmark/>{}", space(3, "lime"), space(1, "black"));
    let rects = setting.part(&table(&a, &b)).rectangles();
    near(rects[0].x, rects[2].x, TOLERANCE, "before the marks");
    near(rects[1].max_x(), rects[3].max_x(), TOLERANCE, "after the marks");
}

#[test]
fn missing_groups_reserve_space_on_the_left_and_empty_groups_stay_distinct() {
    let Some(setting) = Setting::stix() else { return };
    let one = format!("<maligngroup/>{}", red(1));
    let part = setting.part(&table(&one, &second()));
    near(part.width, 4.0 * EM, TOLERANCE, "a missing group");
    near(part.rectangles()[0].x, EM, TOLERANCE, "a missing group");
    let empty = format!("<maligngroup/><maligngroup/>{}", red(1));
    near(setting.part(&table(&empty, &second())).rectangles()[0].x, 0.0, TOLERANCE, "an empty group");
}

#[test]
fn same_direction_nested_groups_and_opposite_direction_atomic_extents() {
    let Some(setting) = Setting::stix() else { return };
    for wrapper in ["mrow", "mstyle"] {
        let a = format!("<{wrapper} dir='rtl'>{}</{wrapper}>", first());
        near(setting.part(&table(&a, &second())).width, 5.0 * EM, TOLERANCE, wrapper);
        let changed = format!("<{wrapper} dir='ltr'>{}</{wrapper}>", first());
        near(setting.part(&table(&changed, &second())).width, 4.0 * EM, TOLERANCE, wrapper);
        let outer = format!("<maligngroup/>{changed}<maligngroup/>{}", space(1, "black"));
        near(setting.part(&table(&outer, &second())).width, 4.0 * EM, TOLERANCE, wrapper);
    }
}

#[test]
fn rtl_decimal_points_and_explicit_numeric_token_marks_keep_digits_ltr() {
    let Some(setting) = Setting::stix() else { return };
    for marker in ["", "<malignmark/>"] {
        let a = format!("<maligngroup/><mn>12{marker}.3</mn><maligngroup/>{}", red(1));
        let b = format!("<maligngroup/><mn>4{marker}.56</mn><maligngroup/>{}", red(2));
        let part = setting.part(&table_with(&a, &b, "groupalign='{decimalpoint left}'"));
        let drawn = part.runs();
        assert_eq!(drawn.len(), 2);
        near(drawn[0].positions[2].x, drawn[1].positions[1].x, TOLERANCE, "the decimal points");
        assert!(drawn[0].positions[0].x < drawn[0].positions[1].x);
    }
}

#[test]
fn rtl_cell_and_nested_backgrounds_expand_across_groups() {
    let Some(setting) = Setting::stix() else { return };
    for wrapper in ["mtd", "mrow", "mstyle"] {
        let a = if wrapper == "mtd" {
            format!("<mtr><mtd mathbackground='black'>{}</mtd></mtr>", first())
        } else {
            cell(&format!("<{wrapper} mathbackground='black'>{}</{wrapper}>", first()))
        };
        let part = setting.part(&format!("<mtable dir='rtl'>{a}{}</mtable>", cell(&second())));
        near(part.rectangles()[0].x, 0.0, TOLERANCE, wrapper);
        near(part.rectangles()[0].width, 5.0 * EM, TOLERANCE, wrapper);
        let ink = part.ink().expect(wrapper);
        assert!(ink.x >= -0.001, "{wrapper}");
        assert!(ink.max_x() <= part.width + 0.001, "{wrapper}");
    }
}

#[test]
fn rtl_tracks_keep_source_attribute_lists_and_physical_labels() {
    let Some(setting) = Setting::stix() else { return };
    let (first, second) = (first(), second());
    for side in ["left", "right"] {
        let body = format!(
            "<mtable dir='rtl' columnspacing='1em' groupalign='{{right}} {{left}}' side='{side}' minlabelspacing='1em'>\
             <mlabeledtr><mtd>{}</mtd><mtd>{first}</mtd><mtd>{first}</mtd></mlabeledtr>\
             <mtr><mtd>{second}</mtd><mtd>{second}</mtd></mtr></mtable>",
            space(1, "black")
        );
        let rects = setting.part(&body).rectangles();
        let gutter = if side == "left" { 2.0 * EM } else { 0.0 };
        near(rects[0].x, gutter + 10.0 * EM, TOLERANCE, side);
        near(rects[2].x, gutter + 2.0 * EM, TOLERANCE, side);
        near(rects[4].x, if side == "left" { 0.0 } else { 12.0 * EM }, TOLERANCE, side);
    }
}

#[test]
fn rtl_column_alignment_and_spans_use_reflected_tracks() {
    let Some(setting) = Setting::stix() else { return };
    let body = format!(
        "<mtable dir='rtl' columnspacing='1em' columnalign='left right'>\
         <mtr><mtd>{}</mtd><mtd>{}</mtd></mtr><mtr><mtd>{}</mtd><mtd>{}</mtd></mtr>\
         <mtr><mtd columnspan='2'>{}</mtd></mtr></mtable>",
        red(1),
        space(2, "blue"),
        space(3, "lime"),
        space(4, "black"),
        red(8)
    );
    assert_eq!(left(&setting.part(&body).rectangles()), [5.0 * EM, 2.0 * EM, 5.0 * EM, 0.0, 0.0]);
}

#[test]
fn rtl_table_scopes_keep_nested_marks_and_disable_only_requested_columns() {
    let Some(setting) = Setting::stix() else { return };
    let inner = format!("<mtable alignmentscope='false'>{}</mtable>", cell(&format!("{}<malignmark/>{}", red(1), space(2, "blue"))));
    let a = format!("<maligngroup/>{inner}");
    let b = format!("<maligngroup/>{}<malignmark/>{}", space(3, "lime"), space(1, "black"));
    let rects = setting.part(&table(&a, &b)).rectangles();
    near(rects[0].x, rects[2].x, TOLERANCE, "before the marks");
    near(rects[1].max_x(), rects[3].max_x(), TOLERANCE, "after the marks");
    let (first, second) = (first(), second());
    let body = format!(
        "<mtable dir='rtl' alignmentscope='false true' columnspacing='0'>\
         <mtr><mtd>{first}</mtd><mtd>{first}</mtd></mtr><mtr><mtd>{second}</mtd><mtd>{second}</mtd></mtr></mtable>"
    );
    let part = setting.part(&body);
    near(part.width, 9.0 * EM, TOLERANCE, "a scope by column");
    near(part.rectangles()[0].x, 7.5 * EM, TOLERANCE, "the column that is no scope");
}

#[test]
fn rtl_spanning_cells_and_grid_lines_reflect_as_one_grid() {
    let Some(setting) = Setting::stix() else { return };
    let paths = |part: &Part| part.paths().iter().map(|path| path.bounds().unwrap()).collect::<Vec<Rect>>();
    let body = format!(
        "<mtable frame='solid' columnlines='solid dashed' rowlines='solid' columnspacing='1em 2em'>\
         <mtr><mtd rowspan='2'>{}</mtd><mtd columnspan='2'>{}</mtd></mtr><mtr><mtd>{}</mtd><mtd>{}</mtd></mtr></mtable>",
        red(1),
        red(7),
        red(2),
        red(3)
    );
    let (ltr, rtl) = (setting.part(&body), setting.part(&format!("<mstyle dir='rtl'>{body}</mstyle>")));
    near(ltr.width, rtl.width, TOLERANCE, "the width");
    let (expected, actual) = (paths(&ltr), paths(&rtl));
    assert_eq!(expected.len(), actual.len());
    for (a, b) in expected.iter().zip(&actual) {
        near(ltr.width - a.max_x(), b.x, TOLERANCE, "a line's left");
        near(ltr.width - a.x, b.max_x(), TOLERANCE, "a line's right");
        near(a.y, b.y, TOLERANCE, "a line's bottom");
        near(a.max_y(), b.max_y(), TOLERANCE, "a line's top");
    }
}

#[test]
fn rtl_many_empty_groups_and_combined_side_widths_stay_bounded() {
    let Some(setting) = Setting::stix() else { return };
    let cell = Node::new("mtd").with_children(vec![Node::new("maligngroup"); 10_000]);
    let body = Node::new("mtable").with_attribute("dir", "rtl").with_children(vec![Node::new("mtr").with_children(vec![cell])]);
    assert_eq!(setting.part_of(&body).width, 0.0);
    let huge = format!("<maligngroup/>{}<malignmark/>", "<mspace width='50000px'/>".repeat(3));
    let other = format!("<maligngroup/><malignmark/>{}", "<mspace width='50000px'/>".repeat(3));
    assert!(matches!(setting.try_part(&table(&huge, &other)), Err(Error::LimitExceeded(Limit::Extent))));
}

// Right-to-left rows outside a table

#[test]
fn rtl_rows_keep_child_drawing_and_forced_breaks_in_source_order() {
    let Some(setting) = Setting::stix() else { return };
    let body = format!("{}{}<mspace linebreak='newline'/>{}{}", red(1), space(2, "blue"), space(3, "lime"), space(4, "black"));
    let unbroken = setting.try_part_in("dir='rtl'", &body.replace(" linebreak='newline'", "")).unwrap();
    assert_eq!(left(&unbroken.rectangles()), [9.0 * EM, 7.0 * EM, 4.0 * EM, 0.0]);
    let formula = setting.try_formula_in("dir='rtl'", &body, f64::INFINITY).unwrap();
    assert_eq!(formula.rows.len(), 2);
    assert_eq!(left(&formula.rows[0].part.rectangles()), [2.0 * EM, 0.0]);
    assert_eq!(left(&formula.rows[1].part.rectangles()), [4.0 * EM, 0.0]);
}

#[test]
fn rtl_indent_targets_name_physical_left_edges_including_opaque_ltr_children() {
    let Some(setting) = Setting::stix() else { return };
    for content in [
        format!("{}<mrow id='target'>{}{}</mrow>{}", red(1), space(2, "blue"), space(3, "lime"), space(4, "black")),
        format!("{}<mrow dir='ltr' mathbackground='black'><mspace id='target' width='2em' height='1em'/>{}</mrow>{}", red(1), space(3, "lime"), space(4, "black")),
    ] {
        let body = format!("{content}<mspace linebreak='newline' indentalign='id' indenttarget='target'/>{}", red(1));
        let rows = setting.try_formula_in("dir='rtl'", &body, f64::INFINITY).unwrap().rows;
        assert_eq!(rows.len(), 2);
        near(rows[1].origin.x, 4.0 * EM, TOLERANCE, &content);
    }
}

#[test]
fn rtl_opposite_direction_rows_resolve_their_own_forced_breaks() {
    let Some(setting) = Setting::stix() else { return };
    // The right-to-left `math` is itself inside the `math` whose box is read, as in the Swift test.
    let body = format!("<math dir='rtl'>{}<mrow dir='ltr'>{}<mspace linebreak='newline'/>{}</mrow>{}</math>", red(1), red(2), red(3), red(4));
    let part = setting.part(&body);
    near(part.width, 8.0 * EM, TOLERANCE, "the width");
    assert!(part.height() > 2.0 * EM);
    assert_eq!(left(&part.rectangles()), [7.0 * EM, 4.0 * EM, 4.0 * EM, 0.0]);
}
