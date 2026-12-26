//! An operator that is all a cell holds stretches to its row's height or its column's width
//! (MathML 3, 3.2.5.8), in STIX Two Math at 20 points. Each test asserts what the Swift test it is
//! named after asserts through the binding, in `tests/apple/TableCellStretchTests.swift`, read
//! here from the core's own layout as `common::drawn` says: the blue ink is the ink of the
//! operator's glyphs, where the Swift tests find its pixels.

mod common;

use common::drawn::{Setting, assert_covers_ink, near};
use math_motif::geometry::Rect;

fn blue(setting: &Setting, body: &str) -> Rect {
    setting.formula(body).inks().blue.expect("blue")
}

fn arrow(attributes: &str) -> String {
    format!("<mo mathcolor=\"blue\" {attributes}>→</mo>")
}

#[test]
fn whole_cell_vertical_operator_covers_tall_row_neighbor() {
    let Some(setting) = Setting::stix() else { return };
    let body = "<mtable><mtr><mtd><mo mathcolor=\"blue\" symmetric=\"false\">(</mo></mtd>\
        <mtd><mspace height=\"60px\" depth=\"20px\" width=\"10px\"/></mtd></mtr></mtable>";
    assert!(blue(&setting, body).height > 70.0);
    assert_covers_ink(&setting.formula(body), 0.5, body);
}

#[test]
fn whole_cell_horizontal_operator_covers_column_neighbor() {
    let Some(setting) = Setting::stix() else { return };
    let body = format!("<mtable><mtr><mtd>{}</mtd></mtr><mtr><mtd><mspace width=\"120px\"/></mtd></mtr></mtable>", arrow(""));
    assert!(blue(&setting, &body).width > 115.0);
    assert_covers_ink(&setting.formula(&body), 0.5, &body);
}

#[test]
fn embellished_arrow_keeps_external_stretch_with_its_label() {
    let Some(setting) = Setting::stix() else { return };
    let body = format!("<mtable><mtr><mtd><munder>{}<mi>x</mi></munder></mtd></mtr><mtr><mtd><mspace width=\"120px\"/></mtd></mtr></mtable>", arrow(""));
    assert!(blue(&setting, &body).width > 115.0);
}

#[test]
fn disabled_stretch_and_maximum_size_are_honored() {
    let Some(setting) = Setting::stix() else { return };
    for attributes in ["stretchy=\"false\"", "maxsize=\"100%\""] {
        let body = format!("<mtable><mtr><mtd>{}</mtd></mtr><mtr><mtd><mspace width=\"120px\"/></mtd></mtr></mtable>", arrow(attributes));
        assert!(blue(&setting, &body).width < 40.0, "{attributes}");
    }
}

#[test]
fn multiple_direct_cell_expressions_are_not_whole_cell_operators() {
    let Some(setting) = Setting::stix() else { return };
    let body = format!("<mtable><mtr><mtd>{}<mi>x</mi></mtd></mtr><mtr><mtd><mspace width=\"120px\"/></mtd></mtr></mtable>", arrow(""));
    assert!(blue(&setting, &body).width < 40.0);
}

#[test]
fn crossing_column_span_does_not_stretch_an_arrow() {
    let Some(setting) = Setting::stix() else { return };
    let body = format!("<mtable><mtr><mtd>{}</mtd><mtd><mi>x</mi></mtd></mtr><mtr><mtd columnspan=\"2\"><mspace width=\"120px\"/></mtd></mtr></mtable>", arrow(""));
    assert!(blue(&setting, &body).width < 40.0);
}

#[test]
fn crossing_row_span_does_not_stretch_a_fence() {
    let Some(setting) = Setting::stix() else { return };
    let body = "<mtable><mtr><mtd><mo mathcolor=\"blue\">(</mo></mtd>\
        <mtd rowspan=\"2\"><mspace height=\"60px\" depth=\"20px\"/></mtd></mtr><mtr/></mtable>";
    assert!(blue(&setting, body).height < 40.0);
}

#[test]
fn vertical_span_covers_contained_rows_and_their_gap() {
    let Some(setting) = Setting::stix() else { return };
    let body = "<mtable rowspacing=\"10px\"><mtr><mtd rowspan=\"2\"><mo mathcolor=\"blue\" symmetric=\"false\">(</mo></mtd>\
        <mtd><mspace height=\"30px\" depth=\"5px\"/></mtd></mtr>\
        <mtr><mtd><mspace height=\"30px\" depth=\"5px\"/></mtd></mtr></mtable>";
    assert!(blue(&setting, body).height > 70.0);
    assert_covers_ink(&setting.formula(body), 0.5, body);
}

#[test]
fn whole_cell_minimum_width_uses_the_core_normal_width() {
    let Some(setting) = Setting::stix() else { return };
    let body = format!("<mtable><mtr><mtd>{}</mtd></mtr><mtr><mtd><mi>x</mi></mtd></mtr></mtable>", arrow("minsize=\"4\""));
    assert!(blue(&setting, &body).width > 60.0);
}

#[test]
fn lone_cell_horizontal_operator_honors_minimum_size() {
    let Some(setting) = Setting::stix() else { return };
    assert!(blue(&setting, &format!("<mtable><mtr><mtd>{}</mtd></mtr></mtable>", arrow("minsize=\"4\""))).width > 60.0);
}

#[test]
fn all_stretchy_row_targets_normal_sizes_before_minimum_bounds() {
    let Some(setting) = Setting::stix() else { return };
    let body = "<mtable><mtr><mtd><mo mathcolor=\"blue\">(</mo></mtd><mtd><mo minsize=\"80px\">|</mo></mtd></mtr></mtable>";
    assert!(blue(&setting, body).height < 40.0, "another operator's author minimum must not become this operator's target");
}

#[test]
fn top_aligned_cell_does_not_apply_symmetric_stretching() {
    let Some(setting) = Setting::stix() else { return };
    let body = "<mtable rowalign=\"top\"><mtr><mtd><mo mathcolor=\"blue\" symmetric=\"true\">(</mo></mtd>\
        <mtd><mspace height=\"60px\"/></mtd></mtr></mtable>";
    assert!(blue(&setting, body).height > 50.0);
    assert!(blue(&setting, body).height < 80.0);
}

#[test]
fn lone_horizontal_operator_fills_authored_column_width() {
    let Some(setting) = Setting::stix() else { return };
    let body = format!("<mtable columnwidth=\"100px\"><mtr><mtd>{}</mtd></mtr></mtable>", arrow(""));
    assert!(blue(&setting, &body).width > 95.0);
}

#[test]
fn vertical_stretch_preserves_shared_group_alignment_and_reserved_width() {
    let Some(setting) = Setting::stix() else { return };
    let body = "<mtable groupalign='{right}' columnspacing='0'><mtr>\
        <mtd><mrow><maligngroup/><mo mathcolor='blue'>(<malignmark edge='right'/></mo></mrow></mtd>\
        <mtd><mspace width='10px' height='60px'/></mtd></mtr><mtr>\
        <mtd><mrow><maligngroup/><mspace width='80px' height='10px' mathbackground='red'/></mrow></mtd>\
        <mtd/></mtr></mtable>";
    let found = setting.formula(body).inks();
    let (fence, reference) = (found.blue.expect("blue"), found.red.expect("red"));
    assert!(fence.height > 50.0);
    // The mark is at the end of the fence's advance, 0.8 points past its ink. The Swift test
    // reads the fence from a bitmap of four pixels to the point, where the ink ends at the edge
    // of a pixel, a quarter of a point: that edge is within the tolerance, and the ink's own
    // end is not.
    let pixel_edge = (fence.max_x() * 4.0).ceil() / 4.0;
    near(pixel_edge, reference.max_x(), 0.75, "the fence's mark");
    near(setting.part(body).width, 90.0, 0.01, "the reserved width");
}
