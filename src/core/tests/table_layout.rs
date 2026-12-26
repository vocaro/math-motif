//! `mtable`, `mtr`, `mtd` and `mlabeledtr` (MathML 3, 3.5), measured with cells of known sizes in
//! STIX Two Math at 20 points. Each test asserts what the Swift test it is named after asserts
//! through the binding, in `tests/apple/TableTests.swift` and `TableRegressionTests.swift`, read
//! here from the core's own layout as `common::drawn` says.

mod common;

use common::drawn::{AXIS_HEIGHT, EM, FRACTION_RULE_THICKNESS, Formula, Middle, Part, Setting, assert_covers_ink, near};
use math_motif::geometry::Rect;

/// What the Swift tests allow a bitmap's pixel.
const PIXEL: f64 = 0.6;

fn ex(setting: &Setting) -> f64 {
    setting.part("<mspace width='1ex'/>").width
}

fn axis(setting: &Setting) -> f64 {
    setting.constant(AXIS_HEIGHT, EM)
}

/// A colored cell of exact size, in ems.
fn cell(width: f64, height: f64, depth: f64, color: &str, attributes: &str) -> String {
    format!("<mtd {attributes}><mspace width='{width:?}em' height='{height:?}em' depth='{depth:?}em' mathbackground='{color}'/></mtd>")
}

/// Two rows of two cells. Columns are 3em and 2em wide; both rows are 1.5em tall, the first
/// with a 1em ascent and the second with a 0.5em ascent.
///
///     red   1 × (1 + 0.5)        blue  2 × (0.5 + 0.25)
///     lime  3 × (0.5 + 1)        black 1 × (0.25 + 0.25)
fn grid_with(attributes: &str, first_row: &str, last_cell: &str) -> String {
    let (red, blue) = (cell(1.0, 1.0, 0.5, "red", ""), cell(2.0, 0.5, 0.25, "blue", ""));
    let (lime, black) = (cell(3.0, 0.5, 1.0, "lime", ""), cell(1.0, 0.25, 0.25, "black", last_cell));
    format!("<mtable {attributes}><mtr {first_row}>{red}{blue}</mtr><mtr>{lime}{black}</mtr></mtable>")
}

fn grid(attributes: &str) -> String {
    grid_with(attributes, "", "")
}

/// The ink of each color of a formula, all of which it must have.
struct Cells {
    red: Rect,
    blue: Rect,
    green: Rect,
    black: Rect,
}

fn cells_of(formula: &Formula) -> Cells {
    let found = formula.inks();
    Cells { red: found.red.expect("red"), blue: found.blue.expect("blue"), green: found.green.expect("green"), black: found.black.expect("black") }
}

fn cells(setting: &Setting, body: &str) -> Cells {
    cells_of(&setting.formula(body))
}

// The grid

#[test]
fn default_grid_geometry() {
    let Some(setting) = Setting::stix() else { return };
    let (ex, axis) = (ex(&setting), axis(&setting));
    let (part, height) = (setting.part(&grid("")), 3.0 * EM + ex);
    near(part.width, 3.0 * EM + 0.8 * EM + 2.0 * EM, 0.01, "columns as wide as their widest cells, 0.8em apart");
    near(part.height(), height, 0.01, "rows as tall as their tallest cells, 1ex apart");
    near((part.ascent - part.descent) / 2.0, axis, 0.01, "centered on the math axis");
    let (found, top) = (cells(&setting, &grid("")), part.ascent);
    // Cells are centered in their columns.
    near(found.red.mid_x(), 1.5 * EM, PIXEL, "red");
    near(found.green.x, 0.0, PIXEL, "green");
    near(found.blue.x, 3.8 * EM, PIXEL, "blue");
    near(found.black.mid_x(), 4.8 * EM, PIXEL, "black");
    // Rows align on their baselines: the first is 1em below the top.
    near(found.red.max_y(), top, PIXEL, "red");
    near(found.blue.max_y(), top - 0.5 * EM, PIXEL, "blue");
    near(found.red.y, top - 1.5 * EM, PIXEL, "red");
    near(found.green.max_y(), top - 1.5 * EM - ex, PIXEL, "green");
    near(found.black.max_y(), top - 1.5 * EM - ex - 0.25 * EM, PIXEL, "black");
    near(found.green.y, -part.descent, PIXEL, "green");
}

#[test]
fn cells_of_real_content_share_baselines_and_columns() {
    let Some(setting) = Setting::stix() else { return };
    let fraction = "<mfrac mathcolor='blue'><mn>1</mn><mn>2</mn></mfrac>";
    let body = format!(
        "<mtable><mtr><mtd><mi mathcolor='red'>a</mi></mtd><mtd>{fraction}</mtd></mtr>\
         <mtr><mtd><mi mathcolor='lime'>a</mi><mi mathcolor='lime'>a</mi><mi mathcolor='lime'>a</mi></mtd><mtd><mi>a</mi></mtd></mtr></mtable>"
    );
    let found = cells(&setting, &body);
    near(found.red.mid_x(), found.green.mid_x(), 1.0, "one column");
    near(found.blue.mid_x(), found.black.mid_x(), 1.0, "the other column");
    near(found.green.y, found.black.y, 0.3, "one baseline");
    assert!(found.red.y > found.green.max_y(), "rows do not overlap");
    assert!(found.blue.y > found.black.max_y());
    assert!(found.blue.x > found.green.max_x() + 0.7 * EM);
    // The letter beside a fraction sits on the fraction's baseline, not its middle.
    let beside = setting.formula(&format!("<mi mathcolor='red'>a</mi>{fraction}")).inks();
    let (letter, fraction) = (beside.red.unwrap(), beside.blue.unwrap());
    near(found.red.y - found.blue.y, letter.y - fraction.y, 0.5, "the fraction's baseline");
}

#[test]
fn column_align() {
    let Some(setting) = Setting::stix() else { return };
    let cells = |attributes: &str| cells(&setting, &grid(attributes));
    near(cells("columnalign='left'").red.x, 0.0, PIXEL, "left");
    near(cells("columnalign='left'").black.x, 3.8 * EM, PIXEL, "one value applies to every column");
    near(cells("columnalign='right'").red.max_x(), 3.0 * EM, PIXEL, "right");
    near(cells("columnalign='right'").black.max_x(), 5.8 * EM, PIXEL, "right");
    let mixed = cells("columnalign=' Right  left '");
    near(mixed.red.max_x(), 3.0 * EM, PIXEL, "mixed");
    near(mixed.black.x, 3.8 * EM, PIXEL, "mixed");
    near(cells("columnalign='center'").red.mid_x(), 1.5 * EM, PIXEL, "center");
    // A row's value beats the table's, and a cell's beats the row's.
    let by_row = self::cells(&setting, &grid_with("columnalign='right'", "columnalign='left'", ""));
    near(by_row.red.x, 0.0, PIXEL, "the row's");
    near(by_row.black.max_x(), 5.8 * EM, PIXEL, "the table's");
    let by_cell = self::cells(&setting, &grid_with("columnalign='right'", "", "columnalign='left'"));
    near(by_cell.black.x, 3.8 * EM, PIXEL, "the cell's");
    near(by_cell.red.max_x(), 3.0 * EM, PIXEL, "the table's");
    near(cells("columnalign='bogus'").red.mid_x(), 1.5 * EM, PIXEL, "an unknown value centers");
}

#[test]
fn row_and_column_spacing() {
    let Some(setting) = Setting::stix() else { return };
    let ex = ex(&setting);
    let part = |attributes: &str| setting.part(&grid(attributes));
    let tight = part("rowspacing='0' columnspacing='0'");
    near(tight.width, 5.0 * EM, 0.01, "tight");
    near(tight.height(), 3.0 * EM, 0.01, "tight");
    let loose = part("rowspacing='1em' columnspacing='2em'");
    near(loose.width, 7.0 * EM, 0.01, "loose");
    near(loose.height(), 4.0 * EM, 0.01, "loose");
    near(part("rowspacing='2ex' columnspacing='10px'").height(), 3.0 * EM + 2.0 * ex, 0.01, "ex");
    near(part("rowspacing='2ex' columnspacing='10px'").width, 5.0 * EM + 10.0, 0.01, "px");
    near(part("rowspacing='-1em' columnspacing='-1em'").width, 5.0 * EM, 0.01, "negative spacing is none");
    near(part("rowspacing='bogus' columnspacing='bogus'").width, 5.8 * EM, 0.01, "invalid spacing is the default");
    near(part("columnspacing='thickmathspace'").width, 5.0 * EM + 5.0 * EM / 18.0, 0.01, "a named space");
    // One value per gap; the last repeats.
    let colors: String = ["red", "blue", "lime", "black"].iter().map(|color| cell(1.0, 1.0, 0.0, color, "")).collect();
    let found = cells(&setting, &format!("<mtable columnspacing='1em 2em' rowspacing='0'><mtr>{colors}</mtr></mtable>"));
    near(found.blue.x - found.red.max_x(), EM, PIXEL, "the first gap");
    near(found.green.x - found.blue.max_x(), 2.0 * EM, PIXEL, "the second gap");
    near(found.black.x - found.green.max_x(), 2.0 * EM, PIXEL, "the third gap");
}

// Frame and lines

/// The grid with cells that draw nothing, so the only ink is the table's own lines: that ink in
/// the formula, and the table's box.
fn lines(setting: &Setting, attributes: &str) -> (Option<Rect>, Part) {
    let mut body = grid(attributes);
    for color in ["red", "blue", "lime", "black"] {
        body = body.replace(&format!(" mathbackground='{color}'"), "");
    }
    (setting.formula(&body).ink(), setting.part(&body))
}

#[test]
fn frame() {
    let Some(setting) = Setting::stix() else { return };
    let ex = ex(&setting);
    assert_eq!(lines(&setting, "").0, None);
    assert_eq!(lines(&setting, "frame='none'").0, None);
    for style in ["solid", "dashed"] {
        let (ink, part) = lines(&setting, &format!("frame='{style}'"));
        let frame = ink.expect(style);
        near(part.width, 5.8 * EM + 2.0 * 0.4 * EM, 0.01, "default framespacing is 0.4em each side");
        near(part.height(), 3.0 * EM + ex + 2.0 * 0.5 * ex, 0.01, "and 0.5ex above and below");
        near(frame.x, 0.0, PIXEL, style);
        near(frame.max_x(), part.width, PIXEL, style);
        near(frame.max_y(), part.ascent, PIXEL, style);
        near(frame.y, -part.descent, PIXEL, style);
    }
    let spaced = lines(&setting, "frame='solid' framespacing='1em 2ex'").1;
    near(spaced.width, 5.8 * EM + 2.0 * EM, 0.01, "framespacing");
    near(spaced.height(), 3.0 * EM + ex + 4.0 * ex, 0.01, "framespacing");
    near(lines(&setting, "framespacing='1em 2ex'").1.width, 5.8 * EM, 0.01, "framespacing needs a frame");
    // The framed cells are inset by the frame spacing.
    near(cells(&setting, &grid("frame='solid' columnalign='left'")).green.x, 0.4 * EM, PIXEL, "inset");
}

#[test]
fn frame_spacing_of_zero() {
    let Some(setting) = Setting::stix() else { return };
    let tight = lines(&setting, "frame='solid' framespacing='0 0'").1;
    near(tight.width, 5.8 * EM, 0.01, "framespacing='0 0' puts the frame against the cells");
    near(tight.height(), 3.0 * EM + ex(&setting), 0.01, "framespacing='0 0'");
    near(lines(&setting, "frame='solid' framespacing='0em 0ex'").1.width, 5.8 * EM, 0.01, "with units");
}

#[test]
fn row_and_column_lines() {
    let Some(setting) = Setting::stix() else { return };
    let ex = ex(&setting);
    let part = setting.part(&grid(""));
    let top = part.ascent;
    for style in ["solid", "dashed"] {
        let row = lines(&setting, &format!("rowlines='{style}'")).0.expect(style);
        near(row.mid_y(), top - 1.5 * EM - ex / 2.0, PIXEL, "a row line is half-way through the gap");
        near(row.x, 0.0, 1.5, style);
        near(row.max_x(), part.width, 1.5, style);
        assert!(row.height < 3.0);
        let column = lines(&setting, &format!("columnlines='{style}'")).0.expect(style);
        near(column.mid_x(), 3.4 * EM, PIXEL, "a column line is half-way through the gap");
        near(column.max_y(), top, 1.5, style);
        near(column.y, -part.descent, 1.5, style);
        assert!(column.width < 3.0);
    }
    assert_eq!(lines(&setting, "rowlines='none' columnlines='none'").0, None);
    // One value per gap; the last repeats. Three rows: no line, then a line.
    let rows = "<mtr><mtd><mspace width='2em' height='1em'/></mtd></mtr>".repeat(4);
    let body = format!("<mtable rowlines='none solid' rowspacing='1em'>{rows}</mtable>");
    let (partial, table) = (setting.formula(&body).ink().unwrap(), setting.part(&body));
    near(partial.max_y(), table.ascent - 3.5 * EM, 1.0, "the first gap has no line");
    near(partial.y, table.ascent - 5.5 * EM, 1.0, "the second and third do");
}

// align

#[test]
fn align() {
    let Some(setting) = Setting::stix() else { return };
    let (ex, axis) = (ex(&setting), axis(&setting));
    let height = 3.0 * EM + ex;
    let extents = |align: &str| {
        let part = setting.part(&grid(&format!("align='{align}'")));
        near(part.height(), height, 0.01, align);
        (part.ascent, part.descent)
    };
    near(extents("axis").0, height / 2.0 + axis, 0.01, "axis");
    near(extents("center").0, height / 2.0, 0.01, "center");
    near(extents("baseline").0, height / 2.0, 0.01, "baseline, without a row, is the center (MathML 3)");
    near(extents("top").0, 0.0, 0.01, "the table hangs from the baseline");
    near(extents("bottom").1, 0.0, 0.01, "the table stands on the baseline");
    near(extents(" TOP ").0, 0.0, 0.01, "case and space");
    near(extents("bogus").0, height / 2.0 + axis, 0.01, "an unknown value is the default");
    // With a row number, that row takes the place: row 1 is 1em + 0.5em, row 2 is 0.5em + 1em.
    near(extents("baseline 1").0, EM, 0.01, "baseline 1");
    near(extents("baseline 2").0, 1.5 * EM + ex + 0.5 * EM, 0.01, "baseline 2");
    near(extents("baseline -1").0, 1.5 * EM + ex + 0.5 * EM, 0.01, "negative numbers count from the bottom");
    near(extents("baseline -2").0, EM, 0.01, "baseline -2");
    near(extents("top 2").0, 1.5 * EM + ex, 0.01, "top 2");
    near(extents("bottom 1").0, 1.5 * EM, 0.01, "bottom 1");
    near(extents("center 1").0, 0.75 * EM, 0.01, "center 1");
    near(extents("center 2").0, 1.5 * EM + ex + 0.75 * EM, 0.01, "center 2");
    near(extents("baseline 0").0, height / 2.0, 0.01, "row 0 does not exist: ignored");
    near(extents("baseline x").0, height / 2.0, 0.01, "no number");
    // A row-aligned table of text reads along the line: x = [a; b] with the first row on the baseline.
    let found = setting
        .formula("<mi mathcolor='red'>x</mi><mtable align='baseline 1'><mtr><mtd><mi mathcolor='blue'>x</mi></mtd></mtr><mtr><mtd><mi>x</mi></mtd></mtr></mtable>")
        .inks();
    near(found.red.unwrap().y, found.blue.unwrap().y, 0.01, "the first row on the baseline");
}

/// MathML 3, 3.5.1.2: with a row number, "axis" aligns that row's axis with the environment's,
/// which puts the row's baseline on the baseline; and a row number that is out of range is ignored.
#[test]
fn align_with_a_row_number_follows_mathml3() {
    let Some(setting) = Setting::stix() else { return };
    let ascent = |align: &str| setting.part(&grid(&format!("align='{align}'"))).ascent;
    near(ascent("axis 1"), ascent("baseline 1"), 0.01, "axis 1: row 1's axis on the axis");
    near(ascent("axis 2"), ascent("baseline 2"), 0.01, "axis 2");
    near(ascent("axis -1"), ascent("baseline 2"), 0.01, "axis -1");
    near(ascent("top 9"), ascent("top"), 0.01, "an out-of-range row number is ignored");
    near(ascent("bottom -9"), ascent("bottom"), 0.01, "bottom -9");
    // The grid has two rows: 2 and -2 are the last numbers that name one.
    near(ascent("top 3"), ascent("top"), 0.01, "top 3");
    near(ascent("bottom -3"), ascent("bottom"), 0.01, "bottom -3");
    near(ascent("bottom -2"), ascent("bottom 1"), 0.01, "bottom -2");
    for align in ["axis", "center", "baseline"] {
        near(ascent(&format!("{align} 3")), ascent(align), 0.01, &format!("{align} 3"));
        near(ascent(&format!("{align} -9223372036854775808")), ascent(align), 0.01, &format!("{align} with the least integer"));
    }
    // A row of text set on the line by its axis is on the line: x = [x; x] with `axis 1`.
    let found = setting
        .formula("<mi mathcolor='red'>x</mi><mtable align='axis 1'><mtr><mtd><mi mathcolor='blue'>x</mi></mtd></mtr><mtr><mtd><mi>x</mi></mtd></mtr></mtable>")
        .inks();
    near(found.red.unwrap().y, found.blue.unwrap().y, 0.01, "the first row on the line");
}

// Style in cells

const FRACTION_CELL: &str = "<mfrac><mi>a</mi><mi>b</mi></mfrac>";

#[test]
fn cells_are_in_text_style_by_default() {
    let Some(setting) = Setting::stix() else { return };
    let in_display = setting.clone().in_display();
    // MathML Core 3.5.1: displaystyle is false in a table whatever surrounds it.
    let (text, display) = (setting.part(FRACTION_CELL), in_display.part(FRACTION_CELL));
    assert!(display.height() > text.height() + 2.0);
    for outer in [&setting, &in_display] {
        near(outer.part(&format!("<mtable><mtr><mtd>{FRACTION_CELL}</mtd></mtr></mtable>")).height(), text.height(), 0.01, "a table's cell");
    }
    // displaystyle on a row or a cell, or an mstyle in the cell, turns it on.
    for body in [
        format!("<mtable><mtr displaystyle='true'><mtd>{FRACTION_CELL}</mtd></mtr></mtable>"),
        format!("<mtable><mtr><mtd displaystyle='true'>{FRACTION_CELL}</mtd></mtr></mtable>"),
        format!("<mtable><mtr><mtd><mstyle displaystyle='true'>{FRACTION_CELL}</mstyle></mtd></mtr></mtable>"),
    ] {
        near(setting.part(&body).height(), display.height(), 0.01, &body);
    }
    // The script level is the surroundings': a cell's em is the table's.
    near(setting.part("<mtable><mtr><mtd><mspace width='1em'/></mtd></mtr></mtable>").width, EM, 0.01, "a cell's em");
    let smaller = "<mstyle scriptlevel='1'><mtable><mtr><mtd><mspace width='1em'/></mtd></mtr></mtable></mstyle>";
    near(setting.part(smaller).width, 0.7 * EM, 0.01, "a script level");
}

/// MathML 3, 3.5.1.2 and MathML Core 3.5.1: `<mtable displaystyle="true">` sets its cells in
/// display style. LaTeX converters write aligned equations and `cases` this way.
#[test]
fn display_style_on_the_table_reaches_its_cells() {
    let Some(setting) = Setting::stix() else { return };
    let in_display = setting.clone().in_display();
    let (display, text) = (in_display.part(FRACTION_CELL), setting.part(FRACTION_CELL));
    for (outer, name) in [(&setting, false), (&in_display, true)] {
        let table = outer.part(&format!("<mtable displaystyle='true'><mtr><mtd>{FRACTION_CELL}</mtd></mtr></mtable>"));
        near(table.height(), display.height(), 0.01, &format!("mtable displaystyle=true, outer display {name}"));
        near(table.width, display.width, 0.01, "its width");
    }
    near(in_display.part(&format!("<mtable displaystyle='false'><mtr><mtd>{FRACTION_CELL}</mtd></mtr></mtable>")).height(), text.height(), 0.01, "false");
    near(setting.part(&format!("<mtable displaystyle=' TRUE '><mtr><mtd>{FRACTION_CELL}</mtd></mtr></mtable>")).height(), display.height(), 0.01, "case and space");
    // A row or a cell may still say otherwise, and a row's label is in the style of its cells.
    for body in [
        format!("<mtable displaystyle='true'><mtr displaystyle='false'><mtd>{FRACTION_CELL}</mtd></mtr></mtable>"),
        format!("<mtable displaystyle='true'><mtr><mtd displaystyle='false'>{FRACTION_CELL}</mtd></mtr></mtable>"),
    ] {
        near(setting.part(&body).height(), text.height(), 0.01, &body);
    }
    let labeled = format!("<mtable displaystyle='true'><mlabeledtr><mtd>{FRACTION_CELL}</mtd><mtd><mi>x</mi></mtd></mlabeledtr></mtable>");
    near(setting.part(&labeled).height(), display.height(), 0.01, "a label");
    // A sum in an aligned display keeps its limits above and below.
    let sum = "<munderover><mo>∑</mo><mi>i</mi><mi>n</mi></munderover>";
    let stacked = in_display.part(sum);
    near(setting.part(&format!("<mtable displaystyle='true'><mtr><mtd>{sum}</mtd></mtr></mtable>")).height(), stacked.height(), 0.01, "a sum");
}

#[test]
fn style_attributes_on_rows_and_cells_are_inherited() {
    let Some(setting) = Setting::stix() else { return };
    let body = "<mtable><mtr mathcolor='red'><mtd><mi>a</mi></mtd><mtd mathcolor='blue'><mi>b</mi></mtd></mtr>\
        <mtr><mtd mathvariant='bold' mathcolor='lime'><mi>c</mi></mtd><mtd><mi>d</mi></mtd></mtr></mtable>";
    let found = cells(&setting, body);
    assert!(found.red.max_x() < found.blue.x);
    assert!(found.green.max_y() < found.red.y);
    let bold = setting.part("<mtable><mtr><mtd mathvariant='bold'><mi>c</mi></mtd></mtr></mtable>").width;
    near(bold, setting.part("<mi mathvariant='bold'>c</mi>").width, 0.01, "bold");
    near(setting.part("<mtable mathsize='40px'><mtr><mtd><mspace width='1em'/></mtd></mtr></mtable>").width, 40.0, 0.01, "mathsize");
}

// Labels

#[test]
fn labeled_rows() {
    let Some(setting) = Setting::stix() else { return };
    let labeled = |attributes: &str| {
        let (blue, lime) = (cell(3.0, 1.0, 0.5, "blue", ""), cell(2.0, 1.0, 0.5, "lime", ""));
        format!("<mtable {attributes}><mlabeledtr><mtd><mtext mathcolor='red'>(1)</mtext></mtd>{blue}</mlabeledtr><mtr>{lime}</mtr></mtable>")
    };
    let label = setting.part("<mtext>(1)</mtext>").width;
    let (right, part) = (setting.formula(&labeled("")).inks(), setting.part(&labeled("")));
    near(part.width, 3.0 * EM + 0.8 * EM + label, 0.01, "grid, minlabelspacing of 0.8em, label");
    near(right.red.unwrap().x, 3.8 * EM, 1.5, "the label is at the right by default");
    near(right.blue.unwrap().x, 0.0, PIXEL, "the grid");
    near(right.green.unwrap().mid_x(), 1.5 * EM, PIXEL, "the label is not a column: unlabeled rows keep the grid");
    // The label is on its row's baseline: a parenthesis descends below it.
    assert!(right.red.unwrap().y < right.blue.unwrap().y + 0.5 * EM);
    assert!(right.red.unwrap().y > right.blue.unwrap().y - 0.2 * EM);
    for side in ["left", "LEFT"] {
        let left = setting.formula(&labeled(&format!("side='{side}'"))).inks();
        near(left.blue.unwrap().x, label + 0.8 * EM, PIXEL, side);
        assert!(left.red.unwrap().max_x() < label + 1.0, "{side}");
    }
    let narrow = setting.formula_at(&labeled("side='leftoverlap'"), 3.0 * EM);
    let overlap = narrow.inks();
    near(overlap.blue.unwrap().x, 0.0, PIXEL, "the grid at the line's start");
    near(narrow.width, 3.0 * EM, 0.01, "the line's width");
    assert!(overlap.red.unwrap().max_y() < overlap.blue.unwrap().y);
    near(setting.part(&labeled("side='leftoverlap'")).width, part.width, 0.01, "beside the table where the line has room");
    near(setting.part(&labeled("minlabelspacing='2em'")).width, 5.0 * EM + label, 0.01, "minlabelspacing");
    near(setting.part(&labeled("side='right' minlabelspacing='0'")).width, 3.0 * EM + label, 0.01, "no spacing");
    // A labeled row with only its label, and one with no children at all.
    setting.try_formula("<mtable><mlabeledtr><mtd><mtext>(1)</mtext></mtd></mlabeledtr><mlabeledtr/></mtable>", f64::INFINITY).unwrap();
}

// Irregular tables

#[track_caller]
fn assert_same_box(setting: &Setting, a: &str, b: &str, message: &str) {
    let (first, second) = (setting.part(a), setting.part(b));
    let label = if message.is_empty() { format!("{a} vs {b}") } else { message.to_string() };
    near(first.width, second.width, 0.01, &format!("width: {label}"));
    near(first.ascent, second.ascent, 0.01, &format!("ascent: {label}"));
    near(first.descent, second.descent, 0.01, &format!("descent: {label}"));
}

#[test]
fn rows_and_cells_are_inferred() {
    let Some(setting) = Setting::stix() else { return };
    let table = "<mtable><mtr><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr><mtr><mtd><mi>c</mi></mtd><mtd><mi>d</mi></mtd></mtr></mtable>";
    assert_same_box(&setting, "<mtable><mtr><mi>a</mi><mi>b</mi></mtr><mtr><mi>c</mi><mi>d</mi></mtr></mtable>", table, "cells without mtd");
    let column = "<mtable><mtr><mtd><mi>a</mi></mtd></mtr><mtr><mtd><mi>b</mi></mtd></mtr></mtable>";
    assert_same_box(&setting, "<mtable><mi>a</mi><mi>b</mi></mtable>", column, "rows without mtr");
    assert_same_box(&setting, "<mtable><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtable>", column, "an mtd directly in a table is a row");
    let row = "<mtr><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr>";
    assert_same_box(&setting, row, &format!("<mtable>{row}</mtable>"), "a row outside a table");
    assert_same_box(&setting, "<mtd><mi>a</mi><mo>+</mo><mi>b</mi></mtd>", "<mrow><mi>a</mi><mo>+</mo><mi>b</mi></mrow>", "a cell outside a table is a row");
    assert_same_box(
        &setting,
        "<mtable><mtr><mtd><mi>a</mi><mo>+</mo><mi>b</mi></mtd></mtr></mtable>",
        "<mtable><mtr><mtd><mrow><mi>a</mi><mo>+</mo><mi>b</mi></mrow></mtd></mtr></mtable>",
        "a cell infers a row",
    );
}

#[test]
fn ragged_and_empty_tables() {
    let Some(setting) = Setting::stix() else { return };
    // A short row leaves its missing cells empty; the grid is as wide as the longest row.
    let one = |color: &str| cell(1.0, 1.0, 0.0, color, "");
    let ragged = format!("<mtable columnspacing='1em'><mtr>{}</mtr><mtr>{}{}{}</mtr><mtr/></mtable>", one("red"), one("blue"), one("lime"), one("black"));
    near(setting.part(&ragged).width, 5.0 * EM, 0.01, "the longest row");
    let found = cells(&setting, &ragged);
    near(found.red.x, found.blue.x, PIXEL, "the first column");
    for body in [
        "<mtable/>",
        "<mtable></mtable>",
        "<mtable><mtr/></mtable>",
        "<mtable><mtr><mtd/></mtr></mtable>",
        "<mtable><mtr/><mtr/><mtr/></mtable>",
        "<mtable frame='solid' rowlines='solid' columnlines='solid'/>",
        "<mtable align='baseline 1'/>",
        "<mtr/>",
        "<mtd/>",
        "<mlabeledtr/>",
        "<mtable><mtr><mtd><mtable><mtr/></mtable></mtd></mtr></mtable>",
    ] {
        let formula = setting.formula(body);
        assert!(formula.width.is_finite() && formula.ascent.is_finite() && formula.descent.is_finite(), "{body}");
        assert!(formula.width >= 0.0, "{body}");
    }
    // Malformed spans use one cell. Valid spans have separate grid and geometry coverage.
    assert_same_box(
        &setting,
        "<mtable><mtr><mtd columnspan='invalid' rowspan='-3'><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr></mtable>",
        "<mtable><mtr><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr></mtable>",
        "",
    );
}

#[track_caller]
fn assert_ink_inside(part: &Part, what: &str) {
    let ink = part.ink().expect(what);
    assert!(ink.x >= -0.01, "left: {what}");
    assert!(ink.max_x() <= part.width + 0.01, "right: {what}");
    assert!(ink.max_y() <= part.ascent + 0.01, "top: {what}");
    assert!(ink.y >= -part.descent - 0.01, "bottom: {what}");
}

#[test]
fn frames_stay_inside_the_box() {
    let Some(setting) = Setting::stix() else { return };
    for attributes in ["frame='solid'", "frame='dashed'", "frame='solid' framespacing='0.1em 0.1ex'", "side='left' frame='solid'", "frame='solid' align='baseline 2'"] {
        assert_ink_inside(&setting.part(&grid(attributes)), attributes);
    }
}

/// A table's rules end at its edges: they must not stick out of the box, or through a frame.
#[test]
fn row_and_column_lines_stay_inside_the_box() {
    let Some(setting) = Setting::stix() else { return };
    for attributes in [
        "rowlines='solid'",
        "columnlines='solid'",
        "rowlines='dashed' columnlines='dashed'",
        "frame='solid' rowlines='solid' columnlines='solid'",
        "frame='dashed' framespacing='0 0' rowlines='solid' columnlines='dashed'",
        "rowlines='solid' columnlines='solid' rowspacing='0' columnspacing='0' align='top 2'",
    ] {
        assert_ink_inside(&setting.part(&grid(attributes)), attributes);
    }
    // As they are drawn, too: a rule is as long as the table is wide or tall, and no longer.
    let part = setting.part(&grid(""));
    let ink = |attributes: &str| lines(&setting, attributes).0.unwrap();
    near(ink("rowlines='solid'").width, part.width, PIXEL, "a row line");
    near(ink("columnlines='solid'").height, part.height(), PIXEL, "a column line");
    assert!(ink("rowlines='dashed'").width <= part.width + PIXEL);
    assert!(ink("columnlines='dashed'").height <= part.height() + PIXEL);
}

/// A line in a gap of no width at the table's edge is drawn beside the edge, not along it, where
/// half of it would be outside. A table with no room for a line has none.
#[test]
fn lines_of_a_table_with_empty_rows_and_columns_stay_inside_the_box() {
    let Some(setting) = Setting::stix() else { return };
    let (empty, full) = ("<mtd/>", "<mtd><mspace width='1em' height='1em'/></mtd>");
    let attributes = "rowlines='solid' columnlines='dashed' rowspacing='0' columnspacing='0'";
    for rows in [
        format!("<mtr>{empty}{empty}</mtr><mtr>{empty}{full}</mtr>"),
        format!("<mtr>{full}{empty}</mtr><mtr>{empty}{empty}</mtr>"),
        format!("<mtr>{empty}{full}{empty}</mtr><mtr>{empty}{empty}{empty}</mtr><mlabeledtr>{full}{empty}</mlabeledtr>"),
    ] {
        for side in ["right", "left"] {
            assert_ink_inside(&setting.part(&format!("<mtable {attributes} side='{side}'>{rows}</mtable>")), &format!("{side}: {rows}"));
        }
    }
    // The lines are still drawn: one across and one down a table of a single cell's size.
    let drawn = setting.part(&format!("<mtable {attributes}><mtr>{empty}{empty}</mtr><mtr>{empty}{full}</mtr></mtable>")).ink().unwrap();
    near(drawn.width, EM, 0.01, "across");
    near(drawn.height, EM, 0.01, "down");
    // Nothing to draw a line across, or along.
    for body in [
        "<mtable rowlines='solid'><mtr/><mtr/></mtable>".to_string(),
        format!("<mtable columnlines='solid'><mtr>{empty}{empty}</mtr></mtable>"),
        format!("<mtable rowlines='solid' columnlines='solid' rowspacing='0' columnspacing='0'><mtr>{empty}{empty}</mtr><mtr>{empty}{empty}</mtr></mtable>"),
    ] {
        assert_eq!(setting.part(&body).ink(), None, "{body}");
    }
}

// `TableRegressionTests.swift`

#[test]
fn frames_are_omitted_when_either_dimension_cannot_hold_their_rule() {
    let Some(setting) = Setting::stix() else { return };
    let stroke = setting.constant(FRACTION_RULE_THICKNESS, EM);
    for frame in ["solid", "dashed"] {
        for (width, height) in [(0.0, 0.0), (stroke / 2.0, stroke / 2.0), (stroke / 2.0, stroke * 2.0), (stroke * 2.0, stroke / 2.0)] {
            for content in [String::new(), format!("<mtr><mtd><mspace width='{width:?}px' height='{height:?}px'/></mtd></mtr>")] {
                let body = format!("<mtable frame='{frame}' framespacing='0 0'>{content}</mtable>");
                let part = setting.part(&body);
                assert_eq!(part.ink(), None, "{body}");
                assert_eq!(setting.formula(&body).ink(), None, "{body}");
                near(part.width, if content.is_empty() { 0.0 } else { width }, 0.001, &body);
                near(part.height(), if content.is_empty() { 0.0 } else { height }, 0.001, &body);
            }
        }
    }
}

#[test]
fn small_frames_with_room_keep_their_strokes_inside_the_box() {
    let Some(setting) = Setting::stix() else { return };
    let size = setting.constant(FRACTION_RULE_THICKNESS, EM) * 2.0;
    for frame in ["solid", "dashed"] {
        let body = format!("<mtable frame='{frame}' framespacing='0 0'><mtr><mtd><mspace width='{size:?}px' height='{size:?}px'/></mtd></mtr></mtable>");
        let part = setting.part(&body);
        let ink = part.ink().expect(&body);
        near(ink.x, 0.0, 0.001, &body);
        near(ink.max_x(), part.width, 0.001, &body);
        near(ink.y, -part.descent, 0.001, &body);
        near(ink.max_y(), part.ascent, 0.001, &body);
        let formula = setting.formula(&body);
        assert!(formula.ink().is_some(), "{body}");
        assert_covers_ink(&formula, 0.1, &body);
    }
}

#[test]
fn bare_rows_inherit_relative_style_once_like_rows_in_tables() {
    let Some(setting) = Setting::stix() else { return };
    let in_display = setting.clone().in_display();
    for name in ["mtr", "mlabeledtr"] {
        for attributes in [
            "scriptlevel='+1'",
            "scriptlevel='-1'",
            "mathsize='150%'",
            "mathsize='0.5em'",
            "mathsize='big'",
            "fontsize='150%'",
            "scriptlevel='+1' mathsize='150%'",
            "scriptlevel='1'",
            "mathsize='30px'",
        ] {
            let label = if name == "mlabeledtr" { "<mtd><mspace width='2em' height='1em' mathbackground='red'/></mtd>" } else { "" };
            let row = format!("<{name} {attributes}>{label}<mtd><mspace width='1em' height='1em' depth='0.5em' mathbackground='blue'/></mtd></{name}>");
            for outer in ["", "scriptlevel='2' scriptminsize='1px'", "mathsize='30px'"] {
                for (styled, display) in [(&setting, false), (&in_display, true)] {
                    let bare = styled.part(&format!("<mstyle {outer}>{row}</mstyle>"));
                    let table = styled.part(&format!("<mstyle {outer}><mtable>{row}</mtable></mstyle>"));
                    let message = format!("{name}: {attributes}, outer {outer}, display {display}");
                    near(bare.width, table.width, 0.001, &message);
                    near(bare.ascent, table.ascent, 0.001, &message);
                    near(bare.descent, table.descent, 0.001, &message);
                    assert_eq!(bare.ink(), table.ink(), "{message}");
                }
            }
        }
    }
    // The em in a bare row increases or shrinks exactly once.
    let width = |body: &str| setting.part(body).width;
    near(width("<mtr scriptlevel='+1'><mtd><mspace width='1em'/></mtd></mtr>"), width("<mstyle scriptlevel='+1'><mspace width='1em'/></mstyle>"), 0.001, "a script level");
    near(width("<mtr mathsize='150%'><mtd><mspace width='1em'/></mtd></mtr>"), 1.5 * EM, 0.001, "a size");
}
