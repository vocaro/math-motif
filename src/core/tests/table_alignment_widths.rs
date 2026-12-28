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
