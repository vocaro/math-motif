//! Cells that span rows and columns (`rowspan`, `columnspan`), in STIX Two Math at 20 points.
//! Each test asserts what the Swift test it is named after asserts through the binding, in
//! `tests/apple/TableSpanTests.swift` and `TableIntegrationTests.swift`, read here from the
//! core's own layout as `common::drawn` says.

mod common;

use common::drawn::{AXIS_HEIGHT, EM, Middle, Setting, assert_covers_ink, near};
use math_motif::Error;
use math_motif::limits::Limit;

/// What the Swift tests allow a bitmap's pixel.
const PIXEL: f64 = 0.6;

/// A colored cell of exact size, in points.
fn sized(color: &str, width: f64, height: f64, descent: f64, attributes: &str) -> String {
    format!("<mtd {attributes}><mspace width='{width:?}px' height='{height:?}px' depth='{descent:?}px' mathbackground='{color}'/></mtd>")
}

/// A cell 10 points high.
fn cell(color: &str, width: f64) -> String {
    sized(color, width, 10.0, 0.0, "")
}

#[test]
fn combined_spans_skip_occupied_columns_and_constrain_dimensions() {
    let Some(setting) = Setting::stix() else { return };
    let body = format!(
        "<mtable columnspacing='5px' rowspacing='0'><mtr>{}{}</mtr><mtr>{}</mtr><mtr>{}</mtr></mtable>",
        sized("red", 40.0, 10.0, 60.0, "rowspan='3' columnspan='2'"),
        cell("blue", 10.0),
        cell("lime", 20.0),
        cell("black", 10.0)
    );
    let (part, found) = (setting.part(&body), setting.formula(&body).inks());
    near(part.width, 65.0, 0.001, "three columns and their gaps");
    near(part.height(), 70.0, 0.001, "the spanning cell");
    let (red, green) = (found.red.unwrap(), found.green.unwrap());
    near(red.x, 0.0, PIXEL, "the spanning cell");
    near(green.x, 45.0, PIXEL, "the third column");
    near(found.blue.unwrap().mid_x(), green.mid_x(), PIXEL, "the first row's cell");
    near(found.black.unwrap().mid_x(), green.mid_x(), PIXEL, "the third row's cell");
    near(red.y, -part.descent, PIXEL, "the bottom");
    assert_covers_ink(&setting.formula(&body), 0.5, &body);
}

#[test]
fn sparse_rows_and_mixed_spacing_contribute_inside_spans() {
    let Some(setting) = Setting::stix() else { return };
    let body = format!(
        "<mtable columnspacing='4px 6px' rowspacing='2px 3px'><mtr>{}</mtr><mtr/><mtr/></mtable>",
        sized("red", 60.0, 10.0, 40.0, "rowspan='3' columnspan='3'")
    );
    let part = setting.part(&body);
    near(part.width, 60.0, 0.001, "internal gaps count toward the span width");
    near(part.height(), 50.0, 0.001, "internal row gaps count toward the span depth");
    let ink = part.ink().unwrap();
    near(ink.width, part.width, 0.001, "the ink's width");
    near(ink.height, part.height(), 0.001, "the ink's height");
}

#[test]
fn full_rectangle_search_avoids_partial_overlap() {
    let Some(setting) = Setting::stix() else { return };
    let cell = |attributes: &str, width: i32, color: &str| format!("<mtd {attributes}><mspace width='{width}px' height='5px' mathbackground='{color}'/></mtd>");
    let table = format!(
        "<mtable columnspacing='0' rowspacing='0' columnalign='left'><mtr>{}{}</mtr><mtr>{}</mtr></mtable>",
        cell("", 10, "red"),
        cell("rowspan='2'", 20, "lime"),
        cell("columnspan='2'", 30, "blue")
    );
    let part = setting.part(&table);
    let left: Vec<Vec<f64>> = ["red", "lime", "blue"].iter().map(|color| part.colored(color).iter().map(|rect| rect.x).collect()).collect();
    assert_eq!(left, [[0.0], [10.0], [30.0]], "a free starting slot cannot overlap the occupied second slot");
    assert_eq!(part.rectangles().len(), 3);
}

#[test]
fn alignment_uses_full_span_and_grid_column_after_skip() {
    let Some(setting) = Setting::stix() else { return };
    for (align, expected) in [("left", 14.0), ("center", 41.0), ("right", 68.0)] {
        let body = format!(
            "<mtable columnspacing='4px' columnalign='left {align}'><mtr>{}{}</mtr><mtr columnalign='left {align}'>{}</mtr><mtr>{}{}{}</mtr></mtable>",
            sized("red", 10.0, 10.0, 0.0, "rowspan='2'"),
            cell("blue", 40.0),
            sized("lime", 10.0, 10.0, 0.0, "columnspan='2'"),
            cell("black", 10.0),
            cell("black", 40.0),
            cell("black", 20.0)
        );
        near(setting.formula(&body).inks().green.unwrap().x, expected, PIXEL, align);
    }
}

#[test]
fn spans_and_labels_use_separate_columns() {
    let Some(setting) = Setting::stix() else { return };
    for side in ["left", "right"] {
        let body = format!(
            "<mtable side='{side}' columnspacing='4px' minlabelspacing='3px'><mtr>{}{}</mtr><mlabeledtr>{}{}</mlabeledtr></mtable>",
            sized("red", 30.0, 10.0, 0.0, "rowspan='2' columnspan='2'"),
            cell("blue", 10.0),
            cell("black", 6.0),
            cell("lime", 10.0)
        );
        let (part, found) = (setting.part(&body), setting.formula(&body).inks());
        near(part.width, 53.0, 0.001, side);
        near(found.blue.unwrap().x, found.green.unwrap().x, PIXEL, side);
        let (red, label) = (found.red.unwrap(), found.black.unwrap());
        if side == "left" {
            assert!(label.max_x() < red.x);
        } else {
            assert!(label.x > found.green.unwrap().max_x());
        }
    }
}

#[test]
fn vertical_alignment_uses_full_row_span() {
    let Some(setting) = Setting::stix() else { return };
    for align in ["baseline", "top", "bottom", "center"] {
        let body = format!(
            "<mtable rowspacing='5px'><mtr>{}{}</mtr><mtr>{}</mtr></mtable>",
            sized("red", 20.0, 10.0, 0.0, &format!("rowspan='2' rowalign=' {align} '")),
            sized("blue", 20.0, 10.0, 0.0, ""),
            sized("lime", 20.0, 30.0, 0.0, "")
        );
        let found = setting.formula(&body).inks();
        let red = found.red.unwrap();
        let (top, bottom) = (found.blue.unwrap().max_y(), found.green.unwrap().y);
        match align {
            "bottom" => near(red.y, bottom, PIXEL, align),
            "center" => near(red.mid_y(), (top + bottom) / 2.0, PIXEL, align),
            _ => near(red.max_y(), top, PIXEL, align),
        }
        assert_covers_ink(&setting.formula(&body), 0.5, &body);
    }
}

#[test]
fn spanning_label_reserves_height_without_consuming_grid_slots() {
    let Some(setting) = Setting::stix() else { return };
    let body = format!(
        "<mtable side='left' minlabelspacing='3px' rowspacing='0'><mlabeledtr>{}{}</mlabeledtr><mtr>{}</mtr></mtable>",
        sized("red", 6.0, 10.0, 60.0, "rowspan='2' columnspan='3'"),
        cell("blue", 20.0),
        cell("lime", 20.0)
    );
    let (part, found) = (setting.part(&body), setting.formula(&body).inks());
    near(part.width, 29.0, 0.001, "the label, its spacing and one column");
    near(part.height(), 70.0, 0.001, "the label's height");
    near(found.blue.unwrap().x, found.green.unwrap().x, PIXEL, "one column");
    near(found.red.unwrap().y, -part.descent, PIXEL, "the bottom");
    assert_covers_ink(&setting.formula(&body), 0.5, &body);
}

#[test]
fn spanning_cell_wraps_within_all_tracks_and_keeps_ink_covered() {
    let Some(setting) = Setting::stix() else { return };
    let body = "<mtable frame='solid' columnspacing='4px' columnalign='left'><mtr><mtd columnspan='2' rowspan='2'>\
        <mtext>alpha beta gamma delta epsilon zeta eta theta iota</mtext></mtd><mtd><mi>x</mi></mtd></mtr>\
        <mtr><mtd><mi>y</mi></mtd></mtr><mtr><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd><mtd><mi>c</mi></mtd></mtr></mtable>";
    let natural = setting.formula(body);
    for width in [180.0, 120.0, 100.0] {
        let formula = setting.formula_at(body, width);
        assert_eq!(formula.rows.len(), 1);
        assert!(formula.width <= width + 0.01, "{} at {width}", formula.width);
        assert!(formula.height() > natural.height());
        assert_covers_ink(&formula, 0.5, body);
    }
    let too_narrow = setting.formula_at(body, 90.0);
    assert!(too_narrow.width > 90.0, "a word plus the remaining track and frame cannot fit");
    near(too_narrow.width, too_narrow.widest_unbreakable, 0.01, "what cannot break");
    let at_minimum = setting.formula_at(body, too_narrow.widest_unbreakable);
    assert!(at_minimum.width <= too_narrow.widest_unbreakable + 0.01);
    let forced = "<mtable><mtr><mtd columnspan='2'><mi>a</mi><mspace linebreak='newline'/><mi>b</mi></mtd></mtr></mtable>";
    assert!(setting.part(forced).height() > setting.part("<mtable><mtr><mtd columnspan='2'><mi>a</mi><mi>b</mi></mtd></mtr></mtable>").height());
}

#[test]
fn rules_stop_at_combined_spans_and_frames_keep_ink_inside() {
    let Some(setting) = Setting::stix() else { return };
    for style in ["solid", "dashed"] {
        let body = format!(
            "<mtable frame='{style}' rowlines='{style}' columnlines='{style}' framespacing='0 0' rowspacing='4px' columnspacing='4px'><mtr>{}{}</mtr><mtr>{}</mtr><mtr>{}{}{}</mtr></mtable>",
            sized("red", 40.0, 10.0, 35.0, "rowspan='2' columnspan='2'"),
            cell("blue", 20.0),
            cell("lime", 20.0),
            cell("black", 20.0),
            cell("black", 20.0),
            cell("black", 20.0)
        );
        let (part, red) = (setting.part(&body), setting.formula(&body).inks().red.unwrap());
        // Frame lies on the outside edge; no segment may cross the interior of the span.
        for (a, b) in part.segments() {
            if (a.y - b.y).abs() < 0.001 && a.y < red.max_y() - 1.0 && a.y > red.y + 1.0 {
                assert!(a.x.max(b.x) <= red.x + 0.6 || a.x.min(b.x) >= red.max_x() - 0.6, "{style}: {a:?} to {b:?}");
            }
            if (a.x - b.x).abs() < 0.001 && a.x > red.x + 1.0 && a.x < red.max_x() - 1.0 {
                assert!(a.y.max(b.y) <= red.y + 0.6 || a.y.min(b.y) >= red.max_y() - 0.6, "{style}: {a:?} to {b:?}");
            }
        }
        assert_covers_ink(&setting.formula(&body), 0.5, &body);
    }
}

#[test]
fn rules_with_negative_frame_spacing_stay_within_rule_bounds() {
    let Some(setting) = Setting::stix() else { return };
    for style in ["solid", "dashed"] {
        let rows: String = (0..20).map(|index| format!("<mtr>{}</mtr>", sized("red", 20.0, 20.0, 0.0, if index == 1 { "columnspan='2'" } else { "" }))).collect();
        let body = format!("<mtable framespacing='0 -100px' rowspacing='0' columnlines='{style}' frame='{style}'>{rows}</mtable>");
        let part = setting.part(&body);
        for (a, b) in part.segments() {
            for point in [a, b] {
                assert!(point.y >= -part.descent - 0.001, "{style}: {point:?}");
                assert!(point.y <= part.ascent + 0.001, "{style}: {point:?}");
                assert!(point.x >= -0.001, "{style}: {point:?}");
                assert!(point.x <= part.width + 0.001, "{style}: {point:?}");
            }
        }
        assert_covers_ink(&setting.formula(&body), 0.5, &body);
    }
}

#[test]
fn nested_sibling_and_label_spans_share_the_work_budget() {
    let Some(setting) = Setting::stix() else { return };
    let large = "<mtable columnspacing='0'><mtr><mtd columnspan='20000'/></mtr></mtable>";
    for content in [large.repeat(11), format!("<mtable><mtr><mtd>{}</mtd></mtr></mtable>", large.repeat(11))] {
        assert!(matches!(setting.try_part(&content), Err(Error::LimitExceeded(Limit::TableWork))));
    }
    let label = "<mlabeledtr><mtd rowspan='1000'><mspace/></mtd></mlabeledtr>";
    let labels = format!("<mtable>{}</mtable>", label.repeat(1000));
    assert!(matches!(setting.try_part(&labels), Err(Error::LimitExceeded(Limit::TableWork))), "independent labels cannot multiply track work without bound");
}

#[test]
fn invalid_oversized_and_area_limited_spans() {
    let Some(setting) = Setting::stix() else { return };
    let spanned = |attribute: &str| {
        let row = |first: &str| format!("<mtr><mtd {first}><mi>x</mi></mtd><mtd><mi>y</mi></mtd></mtr>");
        setting.part(&format!("<mtable columnspacing='7px'>{}{}</mtable>", row(attribute), row(""))).width
    };
    assert!(spanned("columnspan='2'") > spanned("") + 5.0);
    for value in ["0", "-1", "+2", "1.5", "bad", "", "NaN"] {
        assert_eq!(spanned(&format!("columnspan='{value}'")), spanned(""), "{value}");
    }
    for value in ["20001", "999999999999999999999999999999999999"] {
        let body = format!("<mtable><mtr><mtd columnspan='{value}'><mi>x</mi></mtd></mtr></mtable>");
        assert!(matches!(setting.try_part(&body), Err(Error::LimitExceeded(Limit::TableWork))), "{value}");
    }
    let rows = |count: usize, first: &str| format!("<mtable><mtr>{first}</mtr>{}</mtable>", "<mtr/>".repeat(count - 1));
    assert!(matches!(setting.try_part(&rows(201, "<mtd rowspan='201' columnspan='100'/>")), Err(Error::LimitExceeded(Limit::TableWork))), "a cell's area is bounded");
    let clipped = setting.part("<mtable rowspacing='0' columnspacing='0'><mtr><mtd rowspan='20000' columnspan='20000'/></mtr></mtable>");
    assert_eq!(clipped.width, 0.0);
    assert_eq!(clipped.height(), 0.0);
    assert!(setting.try_formula("<mtable columnspacing='3px'><mtr><mtd columnspan='20000'/></mtr></mtable>", f64::INFINITY).is_err());
}

// `TableIntegrationTests.swift`

fn space(width: i32, height: i32, depth: i32, color: &str) -> String {
    format!("<mspace width='{width}px' height='{height}px' depth='{depth}px' mathbackground='{color}'/>")
}

#[test]
fn spanning_cells_use_their_full_rectangle_for_vertical_alignment() {
    let Some(setting) = Setting::stix() else { return };
    for alignment in ["top", "bottom", "center"] {
        let body = format!(
            "<mstyle rowalign='{alignment}'><mtable rowspacing='0px' columnspacing='0px'>\
             <mtr><mtd rowspan='2'>{}</mtd><mtd>{}</mtd></mtr><mtr><mtd>{}</mtd></mtr></mtable></mstyle>",
            space(10, 30, 10, "red"),
            space(10, 25, 5, "lime"),
            space(10, 15, 5, "blue")
        );
        let part = setting.part(&body);
        let rects = part.rectangles();
        assert_eq!(rects.len(), 3);
        near(part.height(), 50.0, 0.001, alignment);
        match alignment {
            "top" => near(rects[0].max_y(), part.ascent, 0.001, alignment),
            "bottom" => near(rects[0].y, -part.descent, 0.001, alignment),
            _ => near(rects[0].mid_y(), (part.ascent - part.descent) / 2.0, 0.001, alignment),
        }
    }
}

#[test]
fn spanning_axis_cells_retain_their_own_font_axis() {
    let Some(setting) = Setting::stix() else { return };
    let body = format!(
        "<mtable rowalign='axis' rowspacing='0px'><mtr><mtd rowspan='2' mathsize='40px'>{}</mtd><mtd>{}</mtd></mtr><mtr><mtd>{}</mtd></mtr></mtable>",
        space(10, 30, 10, "red"),
        space(10, 10, 5, "lime"),
        space(10, 10, 5, "blue")
    );
    let part = setting.part(&body);
    let rects = part.rectangles();
    let (first_baseline, second_baseline) = (rects[0].y + 10.0, rects[1].y + 5.0);
    near(first_baseline + setting.constant(AXIS_HEIGHT, 40.0), second_baseline + setting.constant(AXIS_HEIGHT, EM), 0.001, "one axis");
    for rect in rects {
        assert!(rect.max_y() <= part.ascent + 0.001);
        assert!(rect.y >= -part.descent - 0.001);
    }
}

#[test]
fn groups_and_inherited_lists_address_occupied_grid_columns() {
    let Some(setting) = Setting::stix() else { return };
    let body = format!(
        "<mstyle rowalign='top' groupalign='{{left}} {{right}}'><mtable columnspacing='0px' rowspacing='0px'>\
         <mtr><mtd rowspan='2'>{}</mtd><mtd><maligngroup/>{}</mtd></mtr><mtr><mtd><maligngroup/>{}</mtd></mtr></mtable></mstyle>",
        space(10, 30, 10, "red"),
        space(10, 8, 2, "lime"),
        space(30, 8, 2, "blue")
    );
    let rects = setting.part(&body).rectangles();
    assert_eq!(rects.len(), 3);
    near(rects[1].max_x(), rects[2].max_x(), 0.001, "the second column's groups end together");
    near(rects[1].max_y(), rects[0].max_y(), 0.001, "the first row's cells start together");
    assert!(rects[1].x > rects[2].x);
}

#[test]
fn nested_table_wrapping_inside_spans_keeps_frames_labels_and_group_widths() {
    let Some(setting) = Setting::stix() else { return };
    let text = "<mtext>alpha beta gamma delta epsilon zeta eta theta</mtext>";
    let inner = format!(
        "<mtable frame='solid'><mtr><mtd><maligngroup/><mn>1.5</mn></mtd><mtd>{text}</mtd></mtr>\
         <mtr><mtd><maligngroup/><mn>12.75</mn></mtd><mtd>{text}</mtd></mtr></mtable>"
    );
    let body = format!(
        "<mstyle rowalign='top' groupalign='{{decimalpoint}}'><mtable frame='dashed' side='left' rowlines='solid'>\
         <mlabeledtr><mtd rowspan='2' rowalign='center'><mi>L</mi></mtd><mtd columnspan='2'>{inner}</mtd><mtd>{text}</mtd></mlabeledtr>\
         <mtr><mtd><mi>x</mi></mtd><mtd><mi>y</mi></mtd><mtd>{text}</mtd></mtr></mtable></mstyle>"
    );
    let (natural, tiny) = (setting.formula(&body), setting.formula_at(&body, 0.0));
    assert!(tiny.width < natural.width * 0.8);
    for width in [(natural.width + tiny.width) / 2.0, tiny.widest_unbreakable] {
        let fitted = setting.formula_at(&body, width);
        assert!(fitted.width <= width + 0.001, "{} at {width}", fitted.width);
        assert!(fitted.height() > natural.height());
        assert!(fitted.ink().is_some());
        assert_covers_ink(&fitted, 0.5, &format!("{width}"));
    }
}
