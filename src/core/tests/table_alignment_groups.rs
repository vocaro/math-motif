//! MathML 3, 3.5.5: `maligngroup` and `malignmark` in the cells of a table, with spaces of exact
//! sizes and the specification's equations of seven groups, in STIX Two Math at 20 points. Each
//! test asserts what the Swift test it is named after asserts through the binding, in
//! `tests/apple/AlignmentGroupTests.swift`, read here from the core's own layout as
//! `common::drawn` says.

mod common;

use common::drawn::{Drawn, EM, Part, Setting, near};
use math_motif::mathml::Node;
use math_motif::{Error, limits::{self, Limit}};

const TOLERANCE: f64 = 0.001;

fn space(width: i32, color: &str) -> String {
    format!("<mspace width='{width}em' height='1em' mathbackground='{color}'/>")
}

fn row_with(body: &str, attributes: &str, cell: &str) -> String {
    format!("<mtr {attributes}><mtd {cell}>{body}</mtd></mtr>")
}

fn row(body: &str) -> String {
    row_with(body, "", "")
}

fn table_with(first: &str, second: &str, attributes: &str) -> String {
    format!("<mtable {attributes}>{}{}</mtable>", row(first), row(second))
}

fn table(first: &str, second: &str) -> String {
    table_with(first, second, "")
}

/// Two groups: a red space of 1em, and a blue one of 2em.
fn first() -> String {
    format!("<maligngroup/>{}<maligngroup/>{}", space(1, "red"), space(2, "blue"))
}

/// Two groups: a lime space of 3em, and a black one of 1em.
fn second() -> String {
    format!("<maligngroup/>{}<maligngroup/>{}", space(3, "lime"), space(1, "black"))
}

/// Where glyph `glyph` of run `run` is drawn, from the part's left edge.
fn glyph_x(part: &Part, run: usize, glyph: usize) -> f64 {
    part.runs()[run].positions[glyph].x
}

#[test]
fn left_right_and_center_side_widths() {
    let Some(setting) = Setting::stix() else { return };
    for (alignment, red_x) in [("left", 0.0), ("right", 2.0), ("center", 1.0)] {
        let part = setting.part(&table_with(&first(), &second(), &format!("groupalign='{{{alignment} left}}'")));
        near(part.width, 5.0 * EM, TOLERANCE, alignment);
        let rects = part.rectangles();
        assert_eq!(rects.len(), 4);
        near(rects[0].x, red_x * EM, TOLERANCE, alignment);
        near(rects[1].x, 3.0 * EM, TOLERANCE, alignment);
        near(rects[2].x, 0.0, TOLERANCE, alignment);
        near(rects[3].x, 3.0 * EM, TOLERANCE, alignment);
    }
}

#[test]
fn explicit_marks_override_automatic_points_and_ignore_extra_marks() {
    let Some(setting) = Setting::stix() else { return };
    let a = format!("<maligngroup/>{}<malignmark edge='right'/>{}<malignmark/>", space(1, "red"), space(2, "blue"));
    let b = format!("<maligngroup/>{}<malignmark/>{}", space(3, "lime"), space(1, "black"));
    let part = setting.part(&table_with(&a, &b, "groupalign='{left}'"));
    let rects = part.rectangles();
    near(part.width, 5.0 * EM, TOLERANCE, "the width");
    near(rects[0].x, 2.0 * EM, TOLERANCE, "the first group");
    near(rects[1].x, rects[3].x, TOLERANCE, "after the marks");
}

#[test]
fn groups_can_cross_nested_rows() {
    let Some(setting) = Setting::stix() else { return };
    let a = format!("<mrow><mrow><maligngroup/>{}</mrow><maligngroup/><mrow>{}</mrow></mrow>", space(1, "red"), space(2, "blue"));
    let b = format!("<mstyle><maligngroup/>{}<mrow><maligngroup/>{}</mrow></mstyle>", space(3, "lime"), space(1, "black"));
    let part = setting.part(&table_with(&a, &b, "groupalign='{right left}'"));
    let rects = part.rectangles();
    near(part.width, 5.0 * EM, TOLERANCE, "the width");
    near(rects[0].x, 2.0 * EM, TOLERANCE, "the first group");
    near(rects[1].x, rects[3].x, TOLERANCE, "the second groups");
}

#[test]
fn cell_row_and_group_inheritance_and_repeated_lists() {
    let Some(setting) = Setting::stix() else { return };
    let body = format!(
        "<mtable groupalign='{{left}}'>{}{}</mtable>",
        row_with(&first(), "groupalign='{right left}'", ""),
        row_with(&second(), "", "groupalign='right left'")
    );
    near(setting.part(&body).rectangles()[0].x, 2.0 * EM, TOLERANCE, "the row's list");
    let explicit = first().replace("<maligngroup/>", "<maligngroup groupalign='right'/>");
    let rects = setting.part(&table_with(&explicit, &second(), "groupalign='{right}'")).rectangles();
    near(rects[0].x, 2.0 * EM, TOLERANCE, "the group's own");
    near(rects[1].max_x(), rects[3].max_x(), TOLERANCE, "the second groups");
}

#[test]
fn style_groupalign_defaults_apply_to_tables_and_can_be_overridden() {
    let Some(setting) = Setting::stix() else { return };
    let styled = format!("<mstyle groupalign='{{right left}}'>{}</mstyle>", table(&first(), &second()));
    near(setting.part(&styled).rectangles()[0].x, 2.0 * EM, TOLERANCE, "the style's");
    let overridden = format!("<mstyle groupalign='{{right left}}'>{}</mstyle>", table_with(&first(), &second(), "groupalign='{left}'"));
    near(setting.part(&overridden).rectangles()[0].x, 0.0, TOLERANCE, "the table's");
}

#[test]
fn deferred_stretchy_children_keep_source_first_mark_priority() {
    let Some(setting) = Setting::stix() else { return };
    let element = setting.element("<mrow><mo>(<malignmark/></mo><mn>123<malignmark/></mn><mspace height='3em'/></mrow>");
    let (part, mark) = setting.marked(&element, false);
    let Some(Drawn::Glyphs(digits)) = part.items.last() else { panic!("the digits are drawn last") };
    near(mark, digits.positions[0].x, TOLERANCE, "after the fence, which is laid out last");
}

#[test]
fn independent_columns_repeat_the_last_braced_list() {
    let Some(setting) = Setting::stix() else { return };
    let (first, second) = (first(), second());
    let body = format!(
        "<mtable columnspacing='0' groupalign='{{right}} {{left}}'>\
         <mtr><mtd>{first}</mtd><mtd>{first}</mtd><mtd>{first}</mtd></mtr>\
         <mtr><mtd>{second}</mtd><mtd>{second}</mtd><mtd>{second}</mtd></mtr></mtable>"
    );
    let rects = setting.part(&body).rectangles();
    near(rects[0].x, 2.0 * EM, TOLERANCE, "the first column");
    near(rects[2].x, 5.0 * EM, TOLERANCE, "the second column");
    near(rects[4].x, 10.0 * EM, TOLERANCE, "the third column");
}

#[test]
fn missing_and_empty_groups_and_unaligned_heading() {
    let Some(setting) = Setting::stix() else { return };
    let a = format!("<maligngroup/>{}", space(1, "red"));
    near(setting.part(&table(&a, &second())).width, 4.0 * EM, TOLERANCE, "a missing group");
    let empty = format!("<maligngroup/><maligngroup/>{}", space(1, "red"));
    let rects = setting.part(&table(&empty, &second())).rectangles();
    near(rects[0].x, 3.0 * EM, TOLERANCE, "empty first group remains a distinct source group");
    let heading = format!("<mtable>{}{}{}</mtable>", row(&space(10, "black")), row(&first()), row(&second()));
    let shifted = setting.part(&heading).rectangles();
    near(shifted[1].x, 2.5 * EM, TOLERANCE, "under the heading");
    near(shifted[2].x, shifted[4].x, TOLERANCE, "the second groups");
}

#[test]
fn labels_do_not_change_group_widths_or_column_indices() {
    let Some(setting) = Setting::stix() else { return };
    let body = format!(
        "<mtable groupalign='{{right left}}'><mlabeledtr><mtd>{}</mtd><mtd>{}</mtd></mlabeledtr>{}</mtable>",
        space(10, "black"),
        first(),
        row(&second())
    );
    let rects = setting.part(&body).rectangles();
    near(rects[0].x, 2.0 * EM, TOLERANCE, "the first group");
    near(rects[1].x, rects[4].x, TOLERANCE, "the second groups");
}

#[test]
fn explicit_token_mark_positions_are_retained_without_changing_text() {
    let Some(setting) = Setting::stix() else { return };
    let parsed = setting.element("<mn>12<malignmark/>.3<malignmark edge='right'/></mn>");
    assert_eq!(parsed.text, "12.3");
    // Offsets in the core count the bytes of UTF-8, which for these digits are the binding's
    // UTF-16 units.
    assert_eq!(parsed.children.iter().map(|mark| mark.token_text_offset).collect::<Vec<_>>(), [Some(2), Some(4)]);
    let body = table("<maligngroup/><mn>12<malignmark/>.3</mn>", "<maligngroup/><mn>4<malignmark/>.56</mn>");
    let part = setting.part(&body);
    near(glyph_x(&part, 0, 2), glyph_x(&part, 1, 1), TOLERANCE, "the decimal points");
    near(setting.formula("<mn>12<malignmark/>.3</mn>").width, setting.formula("<mn>12.3</mn>").width, TOLERANCE, "a mark has no width");
}

#[test]
fn decimal_point_and_inherited_comma_align_at_the_first_number() {
    let Some(setting) = Setting::stix() else { return };
    for decimal in [".", ","] {
        let numbers = table_with(&format!("<maligngroup/><mn>12{decimal}3</mn>"), &format!("<maligngroup/><mn>4{decimal}56</mn>"), "groupalign='{decimalpoint}'");
        let part = setting.part(&format!("<mstyle decimalpoint='{decimal}'>{numbers}</mstyle>"));
        near(glyph_x(&part, 0, 2), glyph_x(&part, 1, 1), TOLERANCE, decimal);
    }
    let no_decimal = table_with("<maligngroup/><mn>12</mn>", "<maligngroup/><mn>4.56</mn>", "groupalign='{decimalpoint}'");
    let part = setting.part(&no_decimal);
    near(glyph_x(&part, 0, 0) + setting.part("<mn>12</mn>").width, glyph_x(&part, 1, 1), TOLERANCE, "a number without a decimal point");
}

#[test]
fn specification_seven_group_simultaneous_equations() {
    let Some(setting) = Setting::stix() else { return };
    let equation = |a: &str, sign: &str, b: &str, rhs: &str| {
        format!(
            "<mrow><mrow><mrow><maligngroup/><mn>{a}</mn><mo>&#x2062;</mo><maligngroup/><mi>x</mi></mrow>\
             <maligngroup/><mo>{sign}</mo><mrow><maligngroup/><mn>{b}</mn><mo>&#x2062;</mo><maligngroup/><mi>y</mi></mrow></mrow>\
             <maligngroup/><mo>=</mo><maligngroup/>{rhs}</mrow>"
        )
    };
    for direction in ["ltr", "rtl"] {
        let body = table_with(
            &equation("8.44", "+", "55", "<mn>0</mn>"),
            &equation("3.1", "-", "0.7", "<mrow><mo>-</mo><mn>1.1</mn></mrow>"),
            &format!("dir='{direction}' groupalign='{{decimalpoint left left decimalpoint left left decimalpoint}}'"),
        );
        let part = setting.part(&body);
        // 7 runs in the first equation, 8 in the second (the negative constant adds a sign).
        assert_eq!(part.runs().len(), 15, "{direction}");
        near(glyph_x(&part, 0, 1), glyph_x(&part, 7, 1), TOLERANCE, direction);
        for (a, b) in [(1, 8), (2, 9), (4, 11), (5, 12)] {
            near(glyph_x(&part, a, 0), glyph_x(&part, b, 0), TOLERANCE, direction);
        }
        near(glyph_x(&part, 3, 0) + setting.part("<mn>55</mn>").width, glyph_x(&part, 10, 1), TOLERANCE, direction);
    }
}

#[test]
fn alignment_scopes_and_nested_marks() {
    let Some(setting) = Setting::stix() else { return };
    let (first, second) = (first(), second());
    near(setting.part(&table_with(&first, &second, "alignmentscope='false'")).width, 4.0 * EM, TOLERANCE, "no scope");
    let scoped = format!(
        "<mtable alignmentscope='false true' columnspacing='0'><mtr><mtd>{first}</mtd><mtd>{first}</mtd></mtr>\
         <mtr><mtd>{second}</mtd><mtd>{second}</mtd></mtr></mtable>"
    );
    near(setting.part(&scoped).width, 9.0 * EM, TOLERANCE, "a scope by column");
    let inner = |width: i32, scope: &str| {
        format!("<mtable alignmentscope='{scope}'>{}</mtable>", row(&format!("{}<malignmark edge='right'/>{}", space(width, "red"), space(1, "blue"))))
    };
    let a = format!("<maligngroup/>{}", inner(1, "false"));
    let b = format!("<maligngroup/>{}<malignmark edge='right'/>{}", space(3, "lime"), space(1, "black"));
    let rects = setting.part(&table(&a, &b)).rectangles();
    near(rects[1].x, rects[3].x, TOLERANCE, "a mark in a table that is no scope");
    let opaque = setting.part(&table(&format!("<maligngroup/>{}", inner(1, "true")), &b)).rectangles();
    assert_ne!(opaque[1].x, opaque[3].x);
}

#[test]
fn distinct_span_scopes_and_unbreakable_groups_keep_their_natural_widths() {
    let Some(setting) = Setting::stix() else { return };
    let (first, second) = (first(), second());
    let span = format!("<mtable>{}{}</mtable>", row_with(&first, "", "columnspan='2'"), row_with(&second, "", "rowspan='2'"));
    let spanning = setting.part(&span);
    near(spanning.width, 4.8 * EM, TOLERANCE, "spanning tracks retain their internal gap");
    assert_eq!(spanning.rectangles(), setting.part(&span.replace("<maligngroup/>", "")).rectangles(), "groups in different column intervals remain independent");
    near(setting.part(&format!("<mstyle dir='rtl'>{}</mstyle>", table(&first, &second))).width, 5.0 * EM, TOLERANCE, "right to left");
    let narrow = setting.formula_at(&table(&first, &second), 2.0 * EM);
    assert_eq!(narrow.rows.len(), 1);
    near(narrow.width, 5.0 * EM, TOLERANCE, "these groups contain no legal automatic breaks");
    let forced = format!("<maligngroup/>{}<mspace linebreak='newline'/>{}", space(1, "red"), space(2, "blue"));
    let broken = setting.formula(&table(&forced, &second));
    assert!(broken.ascent + broken.descent > 3.0 * EM);
}

#[test]
fn decimal_lookup_skips_script_and_fraction_numbers() {
    let Some(setting) = Setting::stix() else { return };
    let a = "<maligngroup/><msup><mi>x</mi><mn>999.9</mn></msup><mfrac><mn>123.45</mn><mn>6.7</mn></mfrac><mn>12.3</mn>";
    let b = "<maligngroup/><mn>4.56</mn>";
    let part = setting.part(&table_with(a, b, "groupalign='{decimalpoint}'"));
    assert_eq!(part.runs().len(), 6);
    near(glyph_x(&part, 4, 2), glyph_x(&part, 5, 1), TOLERANCE, "the decimal points");
}

#[test]
fn explicit_marks_inside_fractions_reach_the_outer_scope() {
    let Some(setting) = Setting::stix() else { return };
    let a = format!("<maligngroup/><mfrac><mrow>{}<malignmark edge='right'/>{}</mrow><mn>1</mn></mfrac>", space(1, "red"), space(2, "blue"));
    let b = format!("<maligngroup/><mfrac><mrow>{}<malignmark/>{}</mrow><mn>2</mn></mfrac>", space(3, "lime"), space(1, "black"));
    let rects = setting.part(&table(&a, &b)).rectangles();
    assert_eq!(rects.len(), 6, "fraction rules are drawing rectangles too");
    // Each fraction draws its rule first, followed by the two numerator spaces.
    near(rects[2].x, rects[5].x, TOLERANCE, "after the marks");
}

#[test]
fn phantom_groups_keep_their_source_order() {
    let Some(setting) = Setting::stix() else { return };
    let a = format!("<mphantom><maligngroup/>{}<maligngroup/>{}</mphantom><maligngroup/>{}", space(1, "red"), space(2, "blue"), space(1, "black"));
    let b = format!("{}<maligngroup/>{}", second(), space(2, "lime"));
    let part = setting.part(&table(&a, &b));
    let rects = part.rectangles();
    near(rects[0].x, rects[3].x, TOLERANCE, "the third groups");
    near(part.width, 7.0 * EM, TOLERANCE, "the width");
}

#[test]
fn invalid_leading_content_and_alignment_marker_styling_are_inert() {
    let Some(setting) = Setting::stix() else { return };
    let invalid = format!("{}<maligngroup/>{}", space(1, "red"), space(2, "blue"));
    near(setting.part(&table(&invalid, &invalid)).width, 3.0 * EM, TOLERANCE, "content before the first group");
    let marked = first().replace("<maligngroup/>", "<maligngroup mathbackground='red' mathsize='50em'/>");
    assert_eq!(setting.part(&table(&marked, &second())).rectangles().len(), 4, "alignment elements have no background");
}

#[test]
fn group_spanning_cell_background_expands_to_the_aligned_width() {
    let Some(setting) = Setting::stix() else { return };
    let body = format!("<mtable groupalign='{{right left}}'>{}{}</mtable>", row_with(&first(), "", "mathbackground='black'"), row(&second()));
    let part = setting.part(&body);
    near(part.rectangles()[0].width, 5.0 * EM, TOLERANCE, "the background");
    near(part.ink().map_or(0.0, |ink| ink.width), part.width, TOLERANCE, "the ink");
}

#[test]
fn grouped_radicals_enclosures_and_fractions_stay_inside_their_columns() {
    let Some(setting) = Setting::stix() else { return };
    for body in ["<msqrt><mn>2</mn></msqrt>", "<menclose notation='box'><mn>2</mn></menclose>", "<mfrac><mn>1</mn><mn>2</mn></mfrac>"] {
        let grouped = format!("<mtable frame='solid' columnspacing='0'><mtr><mtd><maligngroup/>{body}</mtd><mtd>{}</mtd></mtr></mtable>", space(1, "red"));
        let part = setting.part(&grouped);
        let ink = part.ink().expect(body);
        assert!(ink.x >= -0.001, "{body}");
        assert!(ink.max_x() <= part.width + 0.001, "{body}");
        let rect = part.rectangles().into_iter().find(|rect| rect.height == EM).expect(body);
        assert!(rect.x >= setting.part(body).ink().map_or(0.0, |ink| ink.width), "{body}");
    }
}

#[test]
fn stretched_operator_token_end_uses_its_rendered_width() {
    let Some(setting) = Setting::stix() else { return };
    let element = setting.element("<mover><mo>→<malignmark edge='right'/></mo><mspace width='8em'/></mover>");
    let (part, mark) = setting.marked(&element, false);
    near(mark, part.width, TOLERANCE, "the operator's end");
    assert!(mark > setting.part("<mo>→</mo>").width * 3.0);
}

#[test]
fn nested_table_in_script_has_its_own_decimal_baseline() {
    let Some(setting) = Setting::stix() else { return };
    let body = format!("<msup><mi>x</mi>{}</msup>", table_with("<maligngroup/><mn>12.3</mn>", "<maligngroup/><mn>4.56</mn>", "groupalign='{decimalpoint}'"));
    let part = setting.part(&body);
    near(glyph_x(&part, 1, 2), glyph_x(&part, 2, 1), TOLERANCE, "the decimal points");
}

#[test]
fn invisible_operator_marks_override_automatic_alignment_and_are_counted() {
    let Some(setting) = Setting::stix() else { return };
    let a = format!("<maligngroup groupalign='right'/><mo>&#x2062;<malignmark/></mo>{}", space(1, "red"));
    let b = format!("<maligngroup/>{}<malignmark edge='right'/>{}", space(3, "lime"), space(1, "black"));
    let rects = setting.part(&table(&a, &b)).rectangles();
    near(rects[0].x, rects[2].x, TOLERANCE, "after the marks");
    let marks = vec![Node::new("malignmark"); limits::NODES];
    let invisible = Node::new("mo").with_text("\u{2062}").with_children(marks.clone());
    assert!(matches!(setting.try_part_of(&invisible), Err(Error::LimitExceeded(Limit::Nodes))));
    let number = Node::new("mn").with_text("1").with_children(marks);
    assert!(matches!(setting.try_part_of(&number), Err(Error::LimitExceeded(Limit::Nodes))));
}

#[test]
fn selected_action_marks_address_their_enclosing_row_neighbors() {
    let Some(setting) = Setting::stix() else { return };
    let a = format!("<maligngroup/>{}<maction><malignmark/></maction><mo lspace='1em' rspace='0px'>x</mo>", space(1, "red"));
    let b = format!("<maligngroup/>{}<maction selection='2'><mi>unused</mi><malignmark/></maction><mo lspace='0px' rspace='0px'>x</mo>", space(3, "lime"));
    let part = setting.part(&table(&a, &b));
    assert_eq!(part.runs().len(), 2);
    near(glyph_x(&part, 0, 0), glyph_x(&part, 1, 0), TOLERANCE, "after the marks");
}

#[test]
fn outside_scope_is_inert_and_hostile_groups_stay_bounded() {
    let Some(setting) = Setting::stix() else { return };
    near(setting.part(&first()).width, 3.0 * EM, TOLERANCE, "groups outside a table");
    let cell_of = |count: usize| {
        let cell = Node::new("mtd").with_children(vec![Node::new("maligngroup"); count]);
        Node::new("mtable").with_children(vec![Node::new("mtr").with_children(vec![cell])])
    };
    assert_eq!(setting.part_of(&cell_of(10_000)).width, 0.0);
    let huge = format!("<maligngroup/>{}<malignmark/>", "<mspace width='50000px'/>".repeat(3));
    let other = format!("<maligngroup/><malignmark/>{}", "<mspace width='50000px'/>".repeat(3));
    assert!(matches!(setting.try_part(&table(&huge, &other)), Err(Error::LimitExceeded(Limit::Extent))));
    assert!(matches!(setting.try_part_of(&cell_of(limits::NODES)), Err(Error::LimitExceeded(Limit::Nodes))));
}
