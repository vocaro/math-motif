//! The widths of a table and its columns (`width`, `columnwidth`, `equalcolumns`, `equalrows`),
//! in STIX Two Math at 20 points. Each test asserts what the Swift test it is named after asserts
//! through the binding, in `tests/apple/TableSizingTests.swift` and `TableImageMinimumTests.swift`,
//! read here from the core's own layout as `common::drawn` says.

mod common;

use common::drawn::{Formula, Middle, Setting, assert_covers_ink, near};
use math_motif::Error;
use math_motif::layout::{Image, Images, StretchDirection};
use math_motif::limits::Limit;

/// What the Swift tests allow a bitmap's pixel.
const PIXEL: f64 = 0.6;

/// A colored cell of exact size, in points.
fn sized(width: f64, height: f64, depth: f64, color: &str, attributes: &str) -> String {
    format!("<mtd {attributes}><mspace width='{width:?}px' height='{height:?}px' depth='{depth:?}px' mathbackground='{color}'/></mtd>")
}

/// A cell 10 points high.
fn cell(width: f64, color: &str, attributes: &str) -> String {
    sized(width, 10.0, 0.0, color, attributes)
}

fn red(width: f64) -> String {
    cell(width, "red", "")
}

/// `body` in a `math` with a `maxwidth`, if any, on a line of `width`.
fn lay_out(setting: &Setting, body: &str, width: f64, maxwidth: Option<&str>) -> Formula {
    let attributes = maxwidth.map_or(String::new(), |maxwidth| format!("maxwidth='{maxwidth}'"));
    setting.try_formula_in(&attributes, body, width).unwrap()
}

#[test]
fn equal_columns_solve_spanning_constraint_including_internal_gap() {
    let Some(setting) = Setting::stix() else { return };
    for direction in ["ltr", "rtl"] {
        let body = format!(
            "<mtable dir='{direction}' equalcolumns='true' columnspacing='4px' rowspacing='0'><mtr>{}</mtr><mtr>{}{}</mtr></mtable>",
            cell(64.0, "red", "columnspan='2'"),
            cell(10.0, "blue", ""),
            cell(20.0, "lime", "")
        );
        near(setting.part(&body).width, 64.0, 0.001, direction);
        let found = setting.formula(&body).inks();
        near((found.blue.unwrap().mid_x() - found.green.unwrap().mid_x()).abs(), 34.0, PIXEL, direction);
        assert_covers_ink(&setting.formula(&body), 0.5, &body);
    }
}

#[test]
fn equal_rows_preserve_baseline_offsets_and_exclude_inter_row_gaps() {
    let Some(setting) = Setting::stix() else { return };
    let body = format!(
        "<mtable equalrows='true' columnspacing='0' rowspacing='5px'><mtr>{}{}</mtr><mtr>{}</mtr></mtable>",
        sized(10.0, 20.0, 10.0, "red", ""),
        sized(10.0, 10.0, 5.0, "blue", ""),
        sized(10.0, 10.0, 0.0, "lime", "")
    );
    let (part, found) = (setting.part(&body), setting.formula(&body).inks());
    near(part.height(), 65.0, 0.001, "two rows of 30 and their gap");
    near(found.red.unwrap().max_y() - found.blue.unwrap().max_y(), 10.0, PIXEL, "one baseline");
    near(found.green.unwrap().max_y(), part.ascent - 45.0, PIXEL, "the second row");
    assert_covers_ink(&setting.formula(&body), 0.5, &body);
}

#[test]
fn absolute_relative_percentage_and_fit_widths_have_independent_geometry() {
    let Some(setting) = Setting::stix() else { return };
    let row = format!("<mtr>{}{}{}</mtr>", red(10.0), cell(10.0, "blue", ""), cell(10.0, "lime", ""));
    let body = format!("<mtable width='200px' columnwidth='2em 25% fit' columnspacing='5px' columnalign='left'>{row}</mtable>");
    let (part, found) = (setting.part(&body), setting.formula(&body).inks());
    near(part.width, 200.0, 0.001, "the table's width");
    near(found.blue.unwrap().x, 45.0, PIXEL, "after 2em and a gap");
    near(found.green.unwrap().x, 100.0, PIXEL, "after a quarter and a gap");
    let half = format!("<mtable width='50%' columnwidth='auto fit' columnspacing='0'><mtr>{}{}</mtr></mtable>", red(20.0), red(20.0));
    near(lay_out(&setting, &half, 200.0, None).width, 100.0, 0.001, "half the line");
    near(lay_out(&setting, &half.replace("50%", "0.5"), 200.0, None).width, 100.0, 0.001, "half the line, without a unit");
    near(setting.part(&half).width, 40.0, 0.001, "no finite host means an unresolved relative table width is auto");
}

#[test]
fn fixed_column_list_repeats_and_content_minima_beat_host_and_authored_widths() {
    let Some(setting) = Setting::stix() else { return };
    let body = format!("<mtable width='200px' columnwidth='25px 35px' columnspacing='4px'><mtr>{}{}{}</mtr></mtable>", red(10.0), red(10.0), red(10.0));
    // Three fixed columns total 95px, plus two gaps. A desired width distributes excess.
    near(setting.part(&body).width, 200.0, 0.001, "the table's width");
    let narrow = lay_out(&setting, &body, 20.0, None);
    near(narrow.width, 103.0, 0.001, "the columns and their gaps");
    near(narrow.widest_unbreakable, 103.0, 0.001, "what cannot break");
    near(lay_out(&setting, &body, narrow.widest_unbreakable, None).width, 103.0, 0.001, "at that width");
    let content = format!("<mtable width='10px' columnwidth='5px' columnspacing='0'><mtr>{}</mtr></mtable>", red(30.0));
    near(lay_out(&setting, &content, 1.0, None).width, 30.0, 0.001, "the content");
    near(lay_out(&setting, &body, 300.0, Some("120px")).width, 120.0, 0.001, "maxwidth");
}

#[test]
fn explicit_column_width_wraps_without_host_and_handles_nested_tables_and_forced_breaks() {
    let Some(setting) = Setting::stix() else { return };
    let text = "<mtext>alpha beta gamma delta epsilon zeta eta</mtext>";
    let table = format!("<mtable columnwidth='70px' columnspacing='0' frame='solid' framespacing='2px 2px'><mtr><mtd>{text}</mtd></mtr></mtable>");
    near(setting.part(&table).width, 74.0, 0.01, "the column and the frame's space");
    assert!(setting.part(&table).height() > setting.part(text).height() * 2.0);
    assert_covers_ink(&setting.formula(&table), 0.5, &table);
    let nested = format!("<mtable width='110px' columnwidth='fit'><mtr><mtd>{table}</mtd></mtr></mtable>");
    near(lay_out(&setting, &nested, 100.0, None).width, 100.0, 0.01, "the line's width");
    assert_covers_ink(&lay_out(&setting, &nested, 100.0, None), 0.5, &nested);
    let forced = format!(
        "<mtable equalcolumns='true' columnwidth='40px' columnspacing='4px'><mtr><mtd><mi>a</mi><mspace linebreak='newline'/><mi>b</mi></mtd>{}</mtr></mtable>",
        red(20.0)
    );
    near(setting.part(&forced).width, 84.0, 0.01, "two columns and their gap");
    assert_covers_ink(&lay_out(&setting, &forced, 84.0, None), 0.5, &forced);
}

#[test]
fn overlap_labels_reserve_no_gutter_and_keep_drawing_inside_reported_bounds() {
    let Some(setting) = Setting::stix() else { return };
    for direction in ["ltr", "rtl"] {
        for side in ["leftoverlap", "rightoverlap"] {
            for alignment in ["top", "baseline"] {
                let body = format!(
                    "<mtable dir='{direction}' side='{side}' minlabelspacing='3px' rowalign='{alignment}' columnspacing='0'><mlabeledtr>{}{}</mlabeledtr></mtable>",
                    cell(6.0, "blue", "columnspan='4'"),
                    red(40.0)
                );
                let whole = lay_out(&setting, &body, 40.0, None);
                let (red, label) = (whole.inks().red.unwrap(), whole.inks().blue.unwrap());
                near(whole.width, 40.0, 0.01, &body);
                near(label.x, if side == "leftoverlap" { 0.0 } else { 34.0 }, PIXEL, &body);
                if alignment == "top" {
                    assert!(label.y > red.max_y() + 2.0, "{body}");
                } else {
                    assert!(label.max_y() < red.y - 2.0, "{body}");
                }
                assert_covers_ink(&whole, 0.5, &body);
                // A line with room for the labels has them beside the table: 40, 3 and 6 wide.
                let beside = lay_out(&setting, &body, 49.0, None);
                near(beside.width, 49.0, 0.01, &body);
                near(beside.inks().blue.unwrap().x, if side == "leftoverlap" { 0.0 } else { 43.0 }, PIXEL, &body);
                near(beside.inks().red.unwrap().x, if side == "leftoverlap" { 9.0 } else { 0.0 }, PIXEL, &body);
            }
        }
    }
    let wide = format!("<mtable side='rightoverlap' columnspacing='0'><mlabeledtr>{}{}</mlabeledtr></mtable>", cell(80.0, "blue", ""), red(40.0));
    let formula = lay_out(&setting, &wide, 1.0, None);
    near(formula.width, 80.0, 0.01, "the label's width");
    near(formula.widest_unbreakable, 80.0, 0.01, "what cannot break");
    assert_covers_ink(&formula, 0.5, &wide);
}

#[test]
fn authored_table_width_and_column_percentages_exclude_independent_label_gutter() {
    let Some(setting) = Setting::stix() else { return };
    let body = format!(
        "<mtable width='100px' columnwidth='50% fit' side='left' columnspacing='0' minlabelspacing='3px' columnalign='left'><mlabeledtr>{}{}{}</mlabeledtr></mtable>",
        cell(6.0, "black", ""),
        red(10.0),
        cell(10.0, "blue", "")
    );
    let found = setting.formula(&body).inks();
    near(setting.part(&body).width, 109.0, 0.01, "the table, the spacing and the label");
    near(found.red.unwrap().x, 9.0, PIXEL, "after the label");
    near(found.blue.unwrap().x, 59.0, PIXEL, "after half the table");
    near(lay_out(&setting, &body, 100.0, None).width, 100.0, 0.01, "the line's width");
    assert_covers_ink(&lay_out(&setting, &body, 100.0, None), 0.5, &body);
}

#[test]
fn oversubscribed_and_malformed_sizing_stay_bounded_and_repeatable() {
    let Some(setting) = Setting::stix() else { return };
    for values in ["80% 80%", "100000000% fit", "-20px nonsense", "1width auto", "nanpx inf%"] {
        let body = format!("<mtable width='100px' columnwidth='{values}' columnspacing='4px' equalrows='true'><mtr>{}{}</mtr></mtable>", red(20.0), red(20.0));
        let (first, second) = (lay_out(&setting, &body, 100.0, None), lay_out(&setting, &body, 100.0, None));
        assert!(first.width <= 100.01, "{values}: {}", first.width);
        near(first.width, second.width, 0.001, values);
        near(first.height(), second.height(), 0.001, values);
        assert_covers_ink(&first, 0.5, &body);
    }
}

#[test]
fn sized_grouped_columns_keep_shared_mark_geometry_in_both_directions() {
    let Some(setting) = Setting::stix() else { return };
    for direction in ["ltr", "rtl"] {
        // The colored struts themselves are the groups' children, not cells.
        let strut = |width: f64, color: &str| cell(width, color, "").replace("<mtd >", "").replace("</mtd>", "");
        let a = strut(10.0, "red") + "<malignmark/>" + &strut(20.0, "blue");
        let b = strut(30.0, "lime") + "<malignmark/>" + &strut(10.0, "black");
        let body = format!("<mtable dir='{direction}' columnwidth='70px' columnspacing='0'><mtr><mtd><maligngroup/>{a}</mtd></mtr><mtr><mtd><maligngroup/>{b}</mtd></mtr></mtable>");
        let found = setting.formula(&body).inks();
        let (red, green, blue) = (found.red.unwrap(), found.green.unwrap(), found.blue.unwrap());
        near(setting.part(&body).width, 70.0, 0.01, direction);
        if direction == "ltr" {
            near(red.max_x(), 40.0, PIXEL, "the mark");
            near(green.max_x(), red.max_x(), PIXEL, "one mark");
            near(blue.x, red.max_x(), PIXEL, "after the mark");
        } else {
            near(red.x, green.x, PIXEL, "one mark");
            near(blue.max_x(), red.x, PIXEL, "after the mark");
        }
        let narrow = lay_out(&setting, &body, 1.0, None);
        near(narrow.widest_unbreakable, 70.0, 0.01, direction);
        assert_covers_ink(&narrow, 0.5, &body);
    }
}

#[test]
fn equal_tracks_with_combined_spans_frames_and_rules_keep_exact_width() {
    let Some(setting) = Setting::stix() else { return };
    for direction in ["ltr", "rtl"] {
        let body = format!(
            "<mtable dir='{direction}' width='160px' equalcolumns='true' equalrows='true' frame='solid' framespacing='2px 2px' rowlines='solid' columnlines='dashed' columnspacing='4px' rowspacing='5px'><mtr>{}{}</mtr><mtr>{}</mtr></mtable>",
            sized(90.0, 10.0, 40.0, "red", "rowspan='2' columnspan='2'"),
            cell(10.0, "blue", ""),
            cell(10.0, "lime", "")
        );
        let (first, again) = (lay_out(&setting, &body, 160.0, None), lay_out(&setting, &body, 160.0, None));
        near(first.width, 160.0, 0.01, direction);
        near(first.width, again.width, 0.01, direction);
        near(first.height(), again.height(), 0.01, direction);
        let minimum = lay_out(&setting, &body, 1.0, None);
        assert!(lay_out(&setting, &body, minimum.widest_unbreakable, None).width <= minimum.widest_unbreakable + 0.01, "{direction}");
        assert_covers_ink(&first, 0.5, &body);
        assert_covers_ink(&minimum, 0.5, &body);
    }
    near(setting.part("<mtable width='100px'/>").width, 100.0, 0.01, "a table without rows");
}

#[test]
fn authored_sizing_retains_occupancy_and_stretch_work_limits() {
    let Some(setting) = Setting::stix() else { return };
    let huge = format!("<mtable equalcolumns='true' width='100%'><mtr>{}</mtr></mtable>", cell(1.0, "red", "columnspan='20001'"));
    assert!(matches!(setting.try_formula(&huge, 100.0), Err(Error::LimitExceeded(Limit::TableWork))));
    let many = format!("<mtable columnwidth='fit'><mtr>{}</mtr></mtable>", "<mtd><mo>(</mo></mtd>".repeat(500));
    assert!(matches!(setting.try_formula(&many, 100.0), Err(Error::LimitExceeded(Limit::TableWork))));
}

// `TableImageMinimumTests.swift`

#[test]
fn horizontal_image_minimum_produces_a_feasible_reported_table_minimum() {
    let Some(setting) = Setting::stix() else { return };
    let image = Image::new(20.0, 8.0).with_stretch_direction(StretchDirection::Horizontal);
    let setting = setting.with_images(Images::from([("bar".to_string(), image)]));
    let operator_cell = "<mtd><mo stretchy='true' minsize='100px' lspace='0px' rspace='0px'><mglyph src='bar'/></mo></mtd>";
    for direction in ["ltr", "rtl"] {
        for authored in [false, true] {
            let sizing = if authored { "width='160px' columnwidth='80px 80px'" } else { "" };
            let extra_cell = if authored { "<mtd><mspace width='10px'/></mtd>" } else { "" };
            let body = format!("<mtable dir='{direction}' {sizing} columnspacing='0px'><mtr>{operator_cell}{extra_cell}</mtr></mtable>");
            let minimum = if authored { 180.0 } else { 100.0 };
            let narrow = setting.formula_at(&body, 0.0);
            near(narrow.width, minimum, 0.001, &body);
            near(narrow.widest_unbreakable, minimum, 0.001, &body);
            let retry = setting.formula_at(&body, narrow.widest_unbreakable);
            assert!(retry.width <= narrow.widest_unbreakable + 0.001, "{body}");
            // The Swift test finds the image by its pixels, which are red.
            near(retry.drawn().images()[0].width, 100.0, 0.5, &body);
            assert_covers_ink(&narrow, 0.5, &body);
            assert_covers_ink(&retry, 0.5, &body);
        }
    }
}
