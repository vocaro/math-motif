//! Alignment groups on several lines of a cell: each line's part of a group aligns by itself, as
//! the group of another cell would. In STIX Two Math at 20 points, read as `common::drawn` says.

mod common;

use common::drawn::{EM, Part, Setting, near};

const TOLERANCE: f64 = 0.001;
const DIRECTIONS: [&str; 2] = ["ltr", "rtl"];
/// A break that leaves the next line where the cell's alignment puts it.
const NEWLINE: &str = "<mspace linebreak='newline'/>";

fn space(width: f64, color: &str) -> String {
    format!("<mspace width='{width}em' height='1em' mathbackground='{color}'/>")
}

/// A table of one column with a row for each of `cells`, whose groups align as `modes` says.
fn table(cells: &[&str], direction: &str, modes: &str) -> String {
    let rows: String = cells.iter().map(|cell| format!("<mtr><mtd>{cell}</mtd></mtr>")).collect();
    format!("<mtable dir='{direction}' groupalign='{{{modes}}}'>{rows}</mtable>")
}

/// The places of the rectangles drawn, in ems: left edges as they are left to right, and right to
/// left the distance of right edges from the right.
fn starts(part: &Part, direction: &str) -> Vec<f64> {
    part.rectangles().iter().map(|rect| if direction == "ltr" { rect.x } else { part.width - rect.max_x() } / EM).collect()
}

#[track_caller]
fn assert_places(found: &[f64], expected: &[f64], what: &str) {
    assert_eq!(found.len(), expected.len(), "{what}: {found:?}");
    for (found, expected) in found.iter().zip(expected) {
        near(*found, *expected, TOLERANCE, what);
    }
}

#[test]
fn every_line_of_a_group_aligns_by_itself() {
    let Some(setting) = Setting::stix() else { return };
    // Two groups on the first line, and the second goes on alone on two more.
    let broken = format!("<maligngroup/>{}<maligngroup/>{}{NEWLINE}{}{NEWLINE}{}", space(2.0, "red"), space(1.0, "blue"), space(3.0, "orange"), space(2.0, "lime"));
    let other = format!("<maligngroup/>{}<maligngroup/>{}", space(1.0, "purple"), space(4.0, "black"));
    for direction in DIRECTIONS {
        // The same places from the start of the line in either direction, so left and right change over.
        let (near_side, far_side) = if direction == "ltr" { ("left", "right") } else { ("right", "left") };
        for (mode, places) in [(near_side, [0.0, 2.0, 2.0, 2.0, 0.0, 2.0]), (far_side, [0.0, 5.0, 3.0, 4.0, 1.0, 2.0]), ("center", [0.0, 3.5, 2.5, 3.0, 0.5, 2.0])] {
            let what = format!("{direction} {mode}");
            let part = setting.part(&table(&[&broken, &other], direction, mode));
            near(part.width, 6.0 * EM, TOLERANCE, &what);
            assert_places(&starts(&part, direction), &places, &what);
        }
    }
}

#[test]
fn a_group_needs_the_room_of_its_widest_line() {
    let Some(setting) = Setting::stix() else { return };
    // The last line starts where the first group does, before it is aligned.
    let broken = format!("<maligngroup/>{}<maligngroup/>{}{NEWLINE}{}", space(3.0, "red"), space(1.0, "blue"), space(2.0, "lime"));
    for direction in DIRECTIONS {
        for mode in ["left", "right", "center"] {
            near(setting.part(&table(&[&broken], direction, mode)).width, 5.0 * EM, TOLERANCE, &format!("{direction} {mode}"));
        }
    }
}

/// A mark on the edge toward the end of the line: of what is before it.
fn end_mark(direction: &str) -> String {
    format!("<malignmark edge='{}'/>", if direction == "ltr" { "right" } else { "left" })
}

#[test]
fn lines_before_a_mark_end_at_it_and_lines_after_it_start_there() {
    let Some(setting) = Setting::stix() else { return };
    for direction in DIRECTIONS {
        let marked = format!(
            "<maligngroup/>{}{NEWLINE}{}{}{}{NEWLINE}{}",
            space(2.0, "red"),
            space(1.0, "blue"),
            end_mark(direction),
            space(1.0, "orange"),
            space(3.0, "lime")
        );
        let other = format!("<maligngroup/>{}{}{}", space(3.0, "purple"), end_mark(direction), space(1.0, "black"));
        // Whatever the group's own alignment is: the mark overrides it.
        for mode in ["left", "right", "center", "decimalpoint"] {
            let what = format!("{direction} {mode}");
            let part = setting.part(&table(&[&marked, &other], direction, mode));
            near(part.width, 6.0 * EM, TOLERANCE, &what);
            assert_places(&starts(&part, direction), &[1.0, 2.0, 3.0, 3.0, 0.0, 3.0], &what);
        }
    }
}

#[test]
fn a_mark_goes_to_the_line_of_the_element_whose_edge_it_takes() {
    let Some(setting) = Setting::stix() else { return };
    for direction in DIRECTIONS {
        // The break is between the mark and the element after it, and then the one before it.
        let start_mark = if direction == "ltr" { "<malignmark/>" } else { "<malignmark edge='right'/>" };
        let before = format!("<maligngroup/>{}{start_mark}<mrow>{NEWLINE}{}</mrow>", space(2.0, "red"), space(1.0, "blue"));
        let after = format!("<maligngroup/><mrow>{}{NEWLINE}</mrow>{}{}", space(2.0, "red"), end_mark(direction), space(1.0, "blue"));
        let other = format!("<maligngroup/>{}{}{}", space(3.0, "lime"), end_mark(direction), space(1.0, "black"));
        for marked in [before, after] {
            let part = setting.part(&table(&[&marked, &other], direction, "left"));
            near(part.width, 4.0 * EM, TOLERANCE, &marked);
            assert_places(&starts(&part, direction), &[1.0, 3.0, 0.0, 3.0], &marked);
        }
    }
}

#[test]
fn every_line_aligns_by_its_own_decimal_point() {
    let Some(setting) = Setting::stix() else { return };
    let digits = |text: &str| format!("<mn mathbackground='red'>{text}</mn>");
    let broken = format!("<maligngroup/>{}{NEWLINE}{}{NEWLINE}{}", digits("1.25"), digits("123.5"), space(1.0, "blue"));
    let other = format!("<maligngroup/>{}", digits("12.5"));
    for direction in DIRECTIONS {
        let part = setting.part(&table(&[&broken, &other], direction, "decimalpoint"));
        let rects = part.rectangles();
        assert_eq!(rects.len(), 4);
        // Every digit of the font is as wide as the others.
        let whole = setting.part("<mn>1</mn>").width;
        let points: Vec<f64> = [(0, 1.0), (1, 3.0), (3, 2.0)].iter().map(|&(rect, count): &(usize, f64)| rects[rect].x + count * whole).collect();
        near(points[1], points[0], TOLERANCE, direction);
        near(points[2], points[0], TOLERANCE, direction);
        // A line without a number ends at the point, as a cell without one does.
        near(rects[2].max_x(), points[0], TOLERANCE, direction);
    }
}

#[test]
fn a_background_on_several_lines_covers_the_room_of_the_group_on_each() {
    let Some(setting) = Setting::stix() else { return };
    let broken = format!("<maligngroup/><mrow mathbackground='black'>{}{NEWLINE}{}</mrow>", space(1.0, "red"), space(2.0, "blue"));
    let whole = format!("<mrow mathbackground='black'><maligngroup/>{}{NEWLINE}{}</mrow>", space(1.0, "red"), space(2.0, "blue"));
    let other = format!("<maligngroup/>{}", space(4.0, "lime"));
    for direction in DIRECTIONS {
        for (mode, x) in [("left", [0.0, 0.0]), ("right", [3.0, 2.0]), ("center", [1.5, 1.0])] {
            let backgrounds = |cell: &str| {
                let part = setting.part(&table(&[cell, &other], direction, mode));
                near(part.width, 4.0 * EM, TOLERANCE, mode);
                part.rectangles_where(|color| color.red + color.green + color.blue == 0.0)
            };
            // Around the group's elements it is as wide as they are; around the group, as its column.
            for (rect, (x, width)) in backgrounds(&broken).iter().zip([(x[0], 1.0), (x[1], 2.0)]) {
                near(rect.x, x * EM, TOLERANCE, &format!("{direction} {mode}"));
                near(rect.width, width * EM, TOLERANCE, &format!("{direction} {mode}"));
            }
            for rect in backgrounds(&whole) {
                near(rect.x, 0.0, TOLERANCE, &format!("{direction} {mode}"));
                near(rect.width, 4.0 * EM, TOLERANCE, &format!("{direction} {mode}"));
            }
        }
    }
}

/// An equation with a group on either side of the place before its red equals sign and operators.
fn equation(left: &str, right: &[&str]) -> String {
    let right = right.join("</mi><mo mathcolor='red'>+</mo><mi>");
    format!("<maligngroup/><mi>{left}</mi><maligngroup/><mo mathcolor='red'>=</mo><mi>{right}</mi>")
}

#[test]
fn lines_broken_to_the_width_keep_their_operators_in_line() {
    let Some(setting) = Setting::stix() else { return };
    let (long, short) = (equation("x", &["aaa", "bbb", "ccc", "ddd"]), equation("yyy", &["eee", "fff"]));
    for (direction, modes) in [("ltr", "right left"), ("rtl", "left right")] {
        let body = table(&[&long, &short], direction, modes);
        let natural = setting.formula(&body);
        let mut most = 0;
        for part in [0.9, 0.8, 0.7, 0.6, 0.5] {
            let formula = setting.formula_at(&body, natural.width * part);
            let drawn = &formula.rows[0].part;
            // The first operator of each line, in the direction of the line.
            let mut firsts: Vec<(f64, f64)> = Vec::new();
            for rect in drawn.runs().iter().filter(|run| run.color.red == 1.0).filter_map(|run| run.ink) {
                let start = if direction == "ltr" { rect.x } else { drawn.width - rect.max_x() };
                let middle = rect.y + rect.height / 2.0;
                match firsts.iter_mut().find(|line| (line.0 - middle).abs() < 0.3 * EM) {
                    Some(line) => line.1 = line.1.min(start),
                    None => firsts.push((middle, start)),
                }
            }
            most = most.max(firsts.len());
            for line in &firsts {
                near(line.1, firsts[0].1, TOLERANCE, &format!("{direction} {part}"));
            }
        }
        assert!(most > 3, "{direction}: {most} lines");
    }
}
