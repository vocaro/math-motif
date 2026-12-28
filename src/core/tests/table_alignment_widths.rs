//! Cells with alignment groups at every width: more room never costs a cell more lines, and a table
//! fits whatever width it says it needs. In STIX Two Math at 20 points, read as `common::drawn` says.

mod common;

use std::collections::HashMap;

use common::drawn::{Formula, Setting};

/// The colors that tell the cells of a formula apart, in the order of its `{}`.
const COLORS: [&str; 6] = ["#100000", "#200000", "#300000", "#400000", "#500000", "#600000"];

const SUM: &str = "<mi>a</mi><mo>+</mo><mi>b</mi><mo>+</mo><mi>c</mi><mo>+</mo><mi>d</mi><mo>+</mo><mi>e</mi>";
const SHORT: &str = "<mi>f</mi><mo>+</mo><mi>g</mi><mo>+</mo><mi>h</mi>";

/// A table of rows of cells, each cell its content with a `maligngroup` for every `|` in it.
fn table(rows: &[&[&str]]) -> String {
    let mut colors = COLORS.iter();
    let mut cell = |content: &str| {
        let content = content.replace('|', "<maligngroup/>").replace("SUM", SUM).replace("SHORT", SHORT);
        let span = if content.contains("SPAN") { " columnspan='2'" } else { "" };
        format!("<mtd{span}><mstyle mathcolor='{}'>{}</mstyle></mtd>", colors.next().unwrap(), content.replace("SPAN", ""))
    };
    let rows: String = rows.iter().map(|row| format!("<mtr>{}</mtr>", row.iter().map(|content| cell(content)).collect::<String>())).collect();
    format!("<mtable>{rows}</mtable>")
}

/// The lines of each cell of `formula`, by its color: the baselines its glyphs are on.
fn cell_lines(formula: &Formula) -> HashMap<String, usize> {
    let mut baselines: HashMap<String, Vec<f64>> = HashMap::new();
    for row in &formula.rows {
        for run in row.part.runs() {
            let known = baselines.entry(format!("{:?}", run.color)).or_default();
            for y in run.positions.iter().map(|at| at.y + row.origin.y) {
                if !known.iter().any(|known| (known - y).abs() < 0.01) {
                    known.push(y);
                }
            }
        }
    }
    baselines.into_iter().map(|(cell, baselines)| (cell, baselines.len())).collect()
}

/// Lays `body` out from the width it needs to the one it has unbroken, every `step` points, in both
/// directions.
#[track_caller]
fn assert_more_room_costs_no_lines(body: &str, step: f64) {
    let Some(setting) = Setting::stix() else { return };
    for direction in ["ltr", "rtl"] {
        let attributes = format!("dir='{direction}'");
        let at = |width: f64| setting.try_formula_in(&attributes, body, width).unwrap();
        let (least, natural) = (at(0.0).widest_unbreakable, at(f64::INFINITY));
        let whole = cell_lines(&natural);
        let first = (least / step).ceil();
        let widths = (0..).map(|index| (first + f64::from(index)) * step).take_while(|&width| width < natural.width);
        let mut before: HashMap<String, usize> = HashMap::new();
        let mut layouts = 0;
        for width in std::iter::once(least).chain(widths).chain([natural.width]) {
            let formula = at(width);
            assert!(formula.width <= width + 0.001, "{} wide at {width} {direction}: {body}", formula.width);
            let lines = cell_lines(&formula);
            if before.is_empty() {
                assert!(lines.iter().any(|(cell, &count)| count > whole[cell] + 1), "nothing broke {direction}: {body}");
            }
            for (cell, &count) in &lines {
                let less = before.get(cell).copied().unwrap_or(usize::MAX);
                assert!(count <= less, "{count} lines in {cell} at {width} {direction}, {less} in less room: {body}");
            }
            layouts += usize::from(lines != before);
            before = lines;
        }
        assert!(layouts > 2, "nothing between fully broken and whole {direction}: {body}");
        assert_eq!(before, whole, "broken at its whole width {direction}: {body}");
    }
}

#[test]
fn a_broken_group_beside_another_never_takes_more_lines_in_more_room() {
    assert_more_room_costs_no_lines(&table(&[&["|SUM|<mi>z</mi>"], &["|<mi>x</mi>|<mi>z</mi>"]]), 0.5);
}

#[test]
fn a_nested_table_in_a_group_never_takes_more_lines_in_more_room() {
    let nested = "<mtable><mtr><mtd>SUM</mtd></mtr></mtable>";
    assert_more_room_costs_no_lines(&table(&[&[&format!("|{nested}|<mi>z</mi>")], &["|<mi>x</mi>|<mi>z</mi>"]]), 0.5);
}

#[test]
fn groups_that_are_wide_in_different_cells_never_take_more_lines_in_more_room() {
    assert_more_room_costs_no_lines(&table(&[&["|SUM|<mi>z</mi>"], &["|<mi>x</mi>|<mo>=</mo>SHORT"]]), 1.0);
    assert_more_room_costs_no_lines(&table(&[&["|SHORT|<mo>=</mo><mi>z</mi>|<mi>u</mi>"], &["|<mi>x</mi>|<mo>=</mo>SUM|<mi>v</mi>"], &["|<mi>y</mi>|<mi>w</mi>|SHORT"]]), 1.0);
}

#[test]
fn grouped_columns_side_by_side_never_take_more_lines_in_more_room() {
    assert_more_room_costs_no_lines(&table(&[&["|SUM|<mi>z</mi>", "|SHORT|<mi>w</mi>"], &["|<mi>x</mi>|<mi>z</mi>", "|<mi>y</mi>|<mo>=</mo><mi>w</mi>"]]), 1.0);
}

#[test]
fn a_spanning_cell_with_groups_never_takes_more_lines_in_more_room() {
    assert_more_room_costs_no_lines(&table(&[&["SPAN|SUM|<mi>z</mi>"], &["SPAN|<mi>x</mi>|<mo>=</mo><mi>z</mi>"], &["|<mi>u</mi>|<mi>w</mi>", "|SHORT"]]), 1.0);
}

/// Lays a table of `rows` out at every width down to `narrowest` of its whole width, in both
/// directions, and asserts that only its first row breaks. A cell is on one line when its first
/// letter and its equals sign, the only things in it with these colors, share a baseline.
#[track_caller]
fn assert_only_the_first_row_breaks(rows: &[[&str; 2]], narrowest: f64) {
    for relation in ["<maligngroup/>", "<malignmark/>"] {
        assert_only_the_first_row_breaks_aligned_by(relation, rows, narrowest);
    }
}

#[track_caller]
fn assert_only_the_first_row_breaks_aligned_by(relation: &str, rows: &[[&str; 2]], narrowest: f64) {
    let Some(setting) = Setting::stix() else { return };
    let baselines = |formula: &Formula, green: f64| -> Vec<f64> {
        let mut found: Vec<(f64, f64)> = Vec::new();
        for run in formula.rows[0].part.runs().iter().filter(|run| run.color.green == green) {
            found.extend(run.positions.iter().map(|at| (run.color.blue, at.y)));
        }
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        found.into_iter().map(|(_, y)| y).collect()
    };
    for (direction, modes) in [("ltr", "right left"), ("rtl", "left right")] {
        // A mark takes the edge of the sign that is toward the start of the line.
        let relation = if direction == "ltr" { relation.to_string() } else { relation.replace("<malignmark/>", "<malignmark edge='right'/>") };
        let rows: String = rows
            .iter()
            .enumerate()
            .map(|(row, [left, right])| {
                let left = left.replacen("<mi>", &format!("<mi mathcolor='#00ff{row:02x}'>"), 1);
                format!("<mtr><mtd><maligngroup/>{left}{relation}<mo mathcolor='#0000{row:02x}'>=</mo>{right}</mtd></mtr>")
            })
            .collect();
        let body = format!("<mtable groupalign='{{{modes}}}'>{}</mtable>", rows.replace("#0000", "#0080"));
        let attributes = format!("dir='{direction}'");
        let at = |width: f64| setting.try_formula_in(&attributes, &body, width).unwrap();
        let natural = at(f64::INFINITY);
        for part in (1..).map(|step| 1.0 - 0.02 * f64::from(step)).take_while(|&part| part >= narrowest) {
            let formula = at(natural.width * part);
            assert!(formula.width <= natural.width * part + 0.001);
            assert!(formula.height() > natural.height() + 1.0, "nothing broke at {part} {direction}: {body}");
            let (letters, equals) = (baselines(&formula, 1.0), baselines(&formula, 128.0 / 255.0));
            assert_eq!(letters.len(), equals.len());
            for (row, (letter, equals)) in letters.iter().zip(&equals).enumerate() {
                assert!((letter - equals).abs() < 0.001, "row {row} is broken at {part} {direction}: {body}");
            }
        }
    }
}

const POLYNOMIAL: &str = "<msup><mi>x</mi><mn>4</mn></msup><mo>+</mo><mn>3</mn><msup><mi>x</mi><mn>3</mn></msup><mo>-</mo>\
                          <mn>7</mn><msup><mi>x</mi><mn>2</mn></msup><mo>+</mo><mi>x</mi><mo>-</mo><mn>12</mn>";
const OF_X: &str = "<mo>(</mo><mi>x</mi><mo>)</mo>";

/// The fraction makes the fences of its row taller and wider while the row is whole.
#[test]
fn a_cell_that_fits_whole_beside_a_broken_one_stays_whole() {
    let (long, short) = (format!("<mi>P</mi>{OF_X}"), format!("<mi>Q</mi>{OF_X}<mo>+</mo><mi>R</mi>{OF_X}"));
    let half = "<mfrac><mrow><mi>x</mi><mo>+</mo><mn>1</mn></mrow><mn>2</mn></mfrac><mo>+</mo><mi>x</mi>";
    assert_only_the_first_row_breaks(&[[&long, POLYNOMIAL], [&short, half]], 0.73);
    assert_only_the_first_row_breaks(&[[&long, POLYNOMIAL], [&short, half], ["<mi>S</mi>", "<mn>2</mn><mi>x</mi><mo>+</mo><mn>1</mn>"]], 0.73);
}

#[test]
fn a_cell_with_a_table_stays_whole_where_it_fits() {
    let nested = "<mtable><mtr><mtd><mi>x</mi><mo>+</mo><mn>1</mn></mtd></mtr><mtr><mtd><mn>2</mn></mtd></mtr></mtable>";
    let (long, short) = (format!("<mi>P</mi>{OF_X}"), format!("<mi>Q</mi>{OF_X}<mo>+</mo><mi>R</mi>{OF_X}"));
    assert_only_the_first_row_breaks(&[[&long, POLYNOMIAL], [&short, nested]], 0.73);
}

/// A table that tried widths for the tables in its cells while they did the same would take ten
/// times the work for each level.
#[test]
fn tables_with_groups_in_tables_with_groups_stay_within_the_limits() {
    let Some(setting) = Setting::stix() else { return };
    let mut body = SUM.to_string();
    for _ in 0..8 {
        body = format!(
            "<mtable><mtr><mtd><maligngroup/>{body}<maligngroup/><mi>z</mi></mtd></mtr>\
             <mtr><mtd><maligngroup/><mi>x</mi><maligngroup/><mo>=</mo>{SHORT}</mtd></mtr></mtable>"
        );
    }
    let natural = setting.formula(&body).width;
    for part in [0.9, 0.7, 0.5, 0.3] {
        let formula = setting.formula_at(&body, natural * part);
        assert!(formula.width <= (natural * part).max(formula.widest_unbreakable) + 0.001);
    }
}
