//! MathML 3, 3.5.1 through 3.5.4: where a cell stands in its row (`rowalign`), and which of the
//! table, the row and the cell says so, in STIX Two Math at 20 points. Each test asserts what the
//! Swift test it is named after asserts through the binding, in
//! `tests/apple/TableRowAlignmentTests.swift`, read here from the core's own layout as
//! `common::drawn` says.

mod common;

use common::drawn::{AXIS_HEIGHT, Drawn, EM, Middle, Part, Setting, assert_covers_ink, near};
use math_motif::geometry::{PathElement, Rect};

const TOLERANCE: f64 = 0.001;

fn cell_with(ascent: f64, descent: f64, attributes: &str) -> String {
    format!("<mtd {attributes}><mspace width='10px' height='{ascent:?}px' depth='{descent:?}px' mathbackground='red'/></mtd>")
}

fn cell(ascent: f64, descent: f64) -> String {
    cell_with(ascent, descent, "")
}

/// The box of the first element of `body`.
fn table(setting: &Setting, body: &str) -> Part {
    setting.part_of(&setting.element(body))
}

/// The colored backgrounds, without the black of a fraction's rule.
fn rectangles(part: &Part) -> Vec<Rect> {
    part.rectangles_where(|color| color.red > 0.0 || color.green > 0.0 || color.blue > 0.0)
}

#[test]
fn all_alignments_with_unequal_cell_heights() {
    let Some(setting) = Setting::stix() else { return };
    for alignment in ["top", "bottom", "center", "baseline", "axis"] {
        let part = table(&setting, &format!("<mtable align='baseline 1' rowalign='{alignment}'><mtr>{}{}</mtr></mtable>", cell(30.0, 10.0), cell(10.0, 5.0)));
        let rects = rectangles(&part);
        assert_eq!(rects.len(), 2);
        near(part.height(), 40.0, TOLERANCE, alignment);
        match alignment {
            "top" => near(rects[0].max_y(), rects[1].max_y(), TOLERANCE, alignment),
            "bottom" => near(rects[0].y, rects[1].y, TOLERANCE, alignment),
            "center" => near(rects[0].mid_y(), rects[1].mid_y(), TOLERANCE, alignment),
            _ => near(rects[0].y + 10.0, rects[1].y + 5.0, TOLERANCE, alignment),
        }
        assert!(rects[1].y >= -part.descent - TOLERANCE, "{alignment}");
        assert!(rects[1].max_y() <= part.ascent + TOLERANCE, "{alignment}");
    }
}

#[test]
fn edge_alignment_uses_tallest_height_instead_of_independent_baseline_extents() {
    let Some(setting) = Setting::stix() else { return };
    let row = format!("<mtr>{}{}</mtr>", cell(30.0, 0.0), cell(0.0, 30.0));
    for alignment in ["top", "bottom", "center"] {
        let part = table(&setting, &format!("<mtable rowalign='{alignment}'>{row}</mtable>"));
        near(part.height(), 30.0, TOLERANCE, alignment);
        near(rectangles(&part)[0].y, rectangles(&part)[1].y, TOLERANCE, alignment);
    }
    for alignment in ["", "rowalign='baseline'", "rowalign='axis'"] {
        near(table(&setting, &format!("<mtable {alignment}>{row}</mtable>")).height(), 60.0, TOLERANCE, alignment);
    }
}

#[test]
fn table_list_repeats_last_value_and_ignores_excess() {
    let Some(setting) = Setting::stix() else { return };
    let row = format!("<mtr>{}{}</mtr>", cell(30.0, 10.0), cell(10.0, 5.0));
    let rects = rectangles(&table(&setting, &format!("<mtable rowalign='top bottom'>{row}{row}{row}</mtable>")));
    near(rects[0].max_y(), rects[1].max_y(), TOLERANCE, "the first row");
    near(rects[2].y, rects[3].y, TOLERANCE, "the second row");
    near(rects[4].y, rects[5].y, TOLERANCE, "the third row");
    let excess = table(&setting, &format!("<mtable rowalign='top bottom bottom center'>{row}{row}{row}</mtable>"));
    assert_eq!(rects, rectangles(&excess));
}

#[test]
fn mstyle_supplies_table_row_alignment_defaults_and_lists() {
    let Some(setting) = Setting::stix() else { return };
    let row = format!("<mtr>{}{}</mtr>", cell(30.0, 10.0), cell(10.0, 5.0));
    for alignment in ["top", "bottom", "center", "baseline", "axis", "top bottom"] {
        let styled = table(&setting, &format!("<mstyle rowalign='{alignment}'><mtable>{row}{row}{row}</mtable></mstyle>"));
        let explicit = table(&setting, &format!("<mtable rowalign='{alignment}'>{row}{row}{row}</mtable>"));
        assert_eq!(rectangles(&styled), rectangles(&explicit), "{alignment}");
        near(styled.height(), explicit.height(), TOLERANCE, alignment);
    }
}

#[test]
fn explicit_table_row_and_cell_alignment_override_mstyle_defaults() {
    let Some(setting) = Setting::stix() else { return };
    let rows = format!(
        "<mtr>{}{}</mtr><mtr rowalign='top'>{}{}</mtr>",
        cell(30.0, 10.0),
        cell(10.0, 5.0),
        cell(30.0, 10.0),
        cell_with(10.0, 5.0, "rowalign='center'")
    );
    let explicit = format!("<mtable rowalign='bottom'>{rows}</mtable>");
    let styled = table(&setting, &format!("<mstyle rowalign='top'>{explicit}</mstyle>"));
    assert_eq!(rectangles(&styled), rectangles(&table(&setting, &explicit)));
    // An mstyle inside a cell supplies nested table defaults, rather than changing its
    // enclosing cell's alignment in the explicit bottom-aligned table.
    let outer = format!(
        "<mtable rowalign='bottom'><mtr>{}<mtd><mstyle rowalign='top'><mspace width='10px' height='10px' depth='5px' mathbackground='red'/></mstyle></mtd></mtr></mtable>",
        cell(30.0, 10.0)
    );
    let rects = rectangles(&table(&setting, &outer));
    near(rects[0].y, rects[1].y, TOLERANCE, "the cell's bottom");
}

#[test]
fn nested_mstyle_defaults_restore_lexically_and_table_overrides_do_not_leak() {
    let Some(setting) = Setting::stix() else { return };
    let row = format!("<mtr>{}{}</mtr>", cell(30.0, 10.0), cell(10.0, 5.0));
    let grid = |attributes: &str| format!("<mtable {attributes}>{row}</mtable>");
    // The nested style sets bottom only for its table. An explicit center table must
    // not replace the outer top default for the following sibling either.
    let scoped = format!(
        "<mstyle rowalign='top'>{}<mstyle rowalign='bottom'>{}</mstyle>{}<mstyle>{}</mstyle></mstyle>{}",
        grid(""),
        grid(""),
        grid("rowalign='center'"),
        grid(""),
        grid("")
    );
    let expected = ["rowalign='top'", "rowalign='bottom'", "rowalign='center'", "rowalign='top'", "rowalign='baseline'"].map(grid).concat();
    assert_eq!(rectangles(&setting.part(&scoped)), rectangles(&setting.part(&expected)));
    // Explicit alignment on the enclosing table is not a default for a nested table.
    let nested = format!("<mstyle rowalign='top'><mtable rowalign='bottom'><mtr><mtd>{}</mtd></mtr></mtable></mstyle>", grid(""));
    let rects = rectangles(&table(&setting, &nested));
    near(rects[0].max_y(), rects[1].max_y(), TOLERANCE, "the nested table's row");
}

#[test]
fn row_and_cell_overrides_include_mixed_baseline_and_edge_alignment() {
    let Some(setting) = Setting::stix() else { return };
    let cells = [
        cell(30.0, 10.0),
        cell(10.0, 5.0),
        cell_with(10.0, 5.0, "rowalign='bottom'"),
        cell_with(10.0, 5.0, "rowalign='center'"),
        cell_with(10.0, 5.0, "rowalign='baseline'"),
    ];
    let part = table(&setting, &format!("<mtable align='baseline 1' rowalign='bottom'><mtr rowalign='top'>{}</mtr></mtable>", cells.concat()));
    let rects = rectangles(&part);
    near(part.height(), 40.0, TOLERANCE, "the row");
    near(rects[0].max_y(), rects[1].max_y(), TOLERANCE, "the row's top");
    near(rects[0].y, rects[2].y, TOLERANCE, "a cell's bottom");
    near(rects[0].mid_y(), rects[3].mid_y(), TOLERANCE, "a cell's center");
    near(rects[4].y + 5.0, 0.0, TOLERANCE, "a cell's baseline");
    // An edge-aligned cell can be taller than all baseline-aligned cells: the row grows.
    near(part.ascent, 22.5, TOLERANCE, "the ascent");
    near(part.descent, 17.5, TOLERANCE, "the descent");
}

#[test]
fn invalid_and_empty_overrides_fall_back_to_inherited_alignment() {
    let Some(setting) = Setting::stix() else { return };
    let reference = table(&setting, &format!("<mtable rowalign='top'><mtr>{}{}</mtr></mtable>", cell(30.0, 10.0), cell(10.0, 5.0)));
    for invalid in ["", "invalid", "top bottom"] {
        let overridden = format!("<mtable rowalign='top'><mtr rowalign='{invalid}'>{}{}</mtr></mtable>", cell(30.0, 10.0), cell_with(10.0, 5.0, &format!("rowalign='{invalid}'")));
        assert_eq!(rectangles(&table(&setting, &overridden)), rectangles(&reference), "{invalid}");
    }
    let normalized = format!("<mtable rowalign=' TOP \t'><mtr rowalign='\n Top \t'>{}{}</mtr></mtable>", cell(30.0, 10.0), cell_with(10.0, 5.0, "rowalign=' Top \t'"));
    assert_eq!(rectangles(&table(&setting, &normalized)), rectangles(&reference));
}

#[test]
fn axis_alignment_accounts_for_cell_and_row_font_sizes() {
    let Some(setting) = Setting::stix() else { return };
    let axis = setting.constant(AXIS_HEIGHT, EM);
    for alignment in ["baseline 1", "axis 1", "axis -1"] {
        let body = format!("<mtable align='{alignment}' rowalign='axis'><mtr mathsize='40px'>{}{}</mtr></mtable>", cell(30.0, 10.0), cell_with(10.0, 5.0, "mathsize='20px'"));
        let part = table(&setting, &body);
        let rects = rectangles(&part);
        let (first_baseline, second_baseline) = (rects[0].y + 10.0, rects[1].y + 5.0);
        near(first_baseline + 2.0 * axis, second_baseline + axis, TOLERANCE, alignment);
        near(first_baseline, if alignment == "baseline 1" { 0.0 } else { -axis }, TOLERANCE, alignment);
        near(part.height(), 40.0, TOLERANCE, alignment);
    }
    // Unlike baseline, axis aligns differently sized cells even without a row size override.
    let body = format!("<mtable align='axis 1' rowalign='axis'><mtr>{}{}</mtr></mtable>", cell_with(30.0, 10.0, "mathsize='40px'"), cell(10.0, 5.0));
    let rects = rectangles(&table(&setting, &body));
    near(rects[0].y + 10.0, -axis, TOLERANCE, "the larger cell");
    near(rects[1].y + 5.0, 0.0, TOLERANCE, "the smaller cell");
}

#[test]
fn fractions_align_by_final_cell_boxes() {
    let Some(setting) = Setting::stix() else { return };
    let fraction = "<mfrac><mn>1</mn><mn>2</mn></mfrac>";
    for alignment in ["top", "bottom", "center"] {
        let body = format!("<mtable rowalign='{alignment}'><mtr><mtd mathbackground='red'><mi>x</mi></mtd><mtd mathbackground='blue'>{fraction}</mtd></mtr></mtable>");
        let part = table(&setting, &body);
        let rects = rectangles(&part);
        assert_eq!(rects.len(), 2);
        near(part.height(), rects[0].height.max(rects[1].height), TOLERANCE, alignment);
        match alignment {
            "top" => near(rects[0].max_y(), rects[1].max_y(), TOLERANCE, alignment),
            "bottom" => near(rects[0].y, rects[1].y, TOLERANCE, alignment),
            _ => near(rects[0].mid_y(), rects[1].mid_y(), TOLERANCE, alignment),
        }
        assert_covers_ink(&setting.formula(&body), 0.5, alignment);
    }
}

#[test]
fn labels_inherit_row_alignment_and_accept_cell_overrides() {
    let Some(setting) = Setting::stix() else { return };
    for side in ["left", "right"] {
        for alignment in ["top", "bottom", "center", "baseline", "axis"] {
            let body = format!("<mtable side='{side}' rowalign='{alignment}'><mlabeledtr>{}{}</mlabeledtr></mtable>", cell(10.0, 5.0), cell(30.0, 10.0));
            // The grid's cell, then the label.
            let rects = rectangles(&table(&setting, &body));
            match alignment {
                "top" => near(rects[0].max_y(), rects[1].max_y(), TOLERANCE, &body),
                "bottom" => near(rects[0].y, rects[1].y, TOLERANCE, &body),
                "center" => near(rects[0].mid_y(), rects[1].mid_y(), TOLERANCE, &body),
                _ => near(rects[0].y + 10.0, rects[1].y + 5.0, TOLERANCE, &body),
            }
            assert_covers_ink(&setting.formula(&body), 0.5, &body);
        }
        let body = format!("<mtable side='{side}' rowalign='baseline'><mlabeledtr rowalign='top'>{}{}</mlabeledtr></mtable>", cell_with(10.0, 5.0, "rowalign='bottom'"), cell(30.0, 10.0));
        let overridden = rectangles(&table(&setting, &body));
        near(overridden[0].y, overridden[1].y, TOLERANCE, side);
    }
}

#[test]
fn spacing_rules_and_frames_follow_aligned_row_height() {
    let Some(setting) = Setting::stix() else { return };
    let body = format!(
        "<mtable align='top' rowalign='top bottom' rowspacing='8px' frame='solid' framespacing='4px 6px' rowlines='solid'><mtr>{}{}</mtr><mtr>{}{}</mtr></mtable>",
        cell(30.0, 0.0),
        cell(0.0, 30.0),
        cell(10.0, 5.0),
        cell(30.0, 0.0)
    );
    let part = table(&setting, &body);
    let rects = rectangles(&part);
    near(part.ascent, 0.0, TOLERANCE, "the ascent");
    near(part.descent, 80.0, TOLERANCE, "the descent");
    near(rects[0].max_y(), -6.0, TOLERANCE, "the first row");
    near(rects[2].y, -74.0, TOLERANCE, "the second row");
    let solid: Vec<_> = part.items.iter().filter_map(|item| if let Drawn::Path { path, dashed: false, .. } = item { Some(path) } else { None }).collect();
    assert_eq!(solid.len(), 1);
    let line_ends = solid[0].elements.iter().filter_map(|element| if let PathElement::LineTo(point) = element { Some(point.y) } else { None });
    assert!(line_ends.clone().any(|y| (y + 40.0).abs() < TOLERANCE), "rule is halfway between final rows");
    let ink = part.ink().unwrap();
    near(ink.max_y(), part.ascent, TOLERANCE, "the ink's top");
    near(ink.y, -part.descent, TOLERANCE, "the ink's bottom");
    assert_covers_ink(&setting.formula(&body), 0.5, &body);
}

#[test]
fn tall_labels_and_cell_axis_overrides_stay_inside_framed_rows() {
    let Some(setting) = Setting::stix() else { return };
    for alignment in ["top", "bottom", "center", "baseline", "axis"] {
        let body = format!(
            "<mtable rowalign='{alignment}' side='left' frame='dashed' rowlines='solid' rowspacing='8px'><mlabeledtr>{}{}</mlabeledtr><mtr>{}</mtr></mtable>",
            cell_with(50.0, 20.0, "mathsize='40px' rowalign='axis'"),
            cell(10.0, 5.0),
            cell(10.0, 5.0)
        );
        let part = table(&setting, &body);
        let (rects, ink) = (rectangles(&part), part.ink().unwrap());
        assert!(rects[1].y - rects[2].max_y() >= 8.0 - TOLERANCE, "the tall label cannot overlap the following row");
        assert!(ink.y >= -part.descent - TOLERANCE, "{alignment}");
        assert!(ink.max_y() <= part.ascent + TOLERANCE, "{alignment}");
        assert_covers_ink(&setting.formula(&body), 0.5, &body);
    }
}

#[test]
fn wrapping_precedes_vertical_alignment() {
    let Some(setting) = Setting::stix() else { return };
    let text = "<mtext mathcolor='red'>alpha beta gamma delta epsilon zeta eta theta</mtext>";
    let fraction = "<mfrac mathcolor='blue'><mn>1</mn><mn>2</mn></mfrac>";
    let (text_box, fraction_box) = (setting.part(text), setting.part(fraction));
    let (text_ink, fraction_ink) = (text_box.ink().unwrap(), fraction_box.ink().unwrap());
    for alignment in ["top", "bottom", "center", "baseline", "axis"] {
        let body = format!("<mtable rowalign='{alignment}'><mtr><mtd>{text}</mtd><mtd>{fraction}</mtd></mtr></mtable>");
        let (natural, wrapped) = (setting.formula(&body), setting.formula_at(&body, 130.0));
        assert_eq!(wrapped.rows.len(), 1);
        assert!(wrapped.width <= 130.001, "{alignment}");
        assert!(wrapped.height() > natural.height() + EM, "{alignment}");
        let (red, blue) = (wrapped.inks().red.unwrap(), wrapped.inks().blue.unwrap());
        // Text line boxes follow their ink; the fraction's rule can have a small box/ink gap.
        match alignment {
            "top" => near(red.max_y(), blue.max_y() + fraction_box.ascent - fraction_ink.max_y(), 0.6, alignment),
            "bottom" => near(red.y, blue.y - fraction_box.descent - fraction_ink.y, 0.6, alignment),
            "center" => near(red.mid_y(), blue.mid_y() + (fraction_box.ascent - fraction_box.descent) / 2.0 - fraction_ink.mid_y(), 0.6, alignment),
            _ => near(red.max_y() - text_ink.max_y(), blue.max_y() - fraction_ink.max_y(), 0.6, alignment),
        }
        assert_covers_ink(&wrapped, 0.5, alignment);
    }
}

#[test]
fn forced_breaks_use_final_cell_height() {
    let Some(setting) = Setting::stix() else { return };
    let body = "<mtable rowalign='bottom'><mtr><mtd><mi mathcolor='red'>alpha</mi><mspace linebreak='newline'/><mi mathcolor='red'>beta</mi></mtd>\
        <mtd><mi mathcolor='blue'>x</mi></mtd></mtr></mtable>";
    let formula = setting.formula(body);
    let (red, blue) = (formula.inks().red.unwrap(), formula.inks().blue.unwrap());
    assert!(red.height > blue.height + EM * 0.8);
    near(red.y, blue.y, 0.6, "the cells' bottoms");
    assert_covers_ink(&formula, 0.5, body);
}
