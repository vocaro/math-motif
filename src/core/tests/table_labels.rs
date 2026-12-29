//! Where the labels of `mlabeledtr` leave the rows of a table of a set width: a row is centered as
//! it would be without its label, and moved only as far as the label needs (MathML 3, 3.5.3.1), unless
//! it has several columns. In STIX Two Math at 20 points, with cells and labels of known sizes.

mod common;

use std::sync::Arc;

use common::drawn::{Formula, Middle, Setting, assert_covers_ink, near};
use math_motif::font::{Face, FontStack};
use math_motif::layout::{Style, lines};
use math_motif::mathml::parse;

const LINE: f64 = 400.0;
const CLOSE: f64 = 0.001;
/// The width of a label and of the gap before it.
const LABEL: f64 = 40.0;
const GAP: f64 = 10.0;
const FULL: &str = "width='100%' minlabelspacing='10px' columnspacing='0'";

fn strut(width: f64, color: &str) -> String {
    format!("<mspace width='{width}px' height='10px' mathbackground='{color}'/>")
}

fn cell(width: f64, color: &str) -> String {
    format!("<mtd>{}</mtd>", strut(width, color))
}

/// A row with a black label, 40 points wide.
fn labeled(cells: &str) -> String {
    format!("<mlabeledtr>{}{cells}</mlabeledtr>", cell(LABEL, "black"))
}

fn plain(cells: &str) -> String {
    format!("<mtr>{cells}</mtr>")
}

fn table(attributes: &str, rows: &str) -> String {
    format!("<mtable {FULL} {attributes}>{rows}</mtable>")
}

/// The left end of the one thing drawn in `color`.
fn left(formula: &Formula, color: &str) -> f64 {
    let found = formula.drawn().colored(color);
    assert_eq!(found.len(), 1, "{color}");
    found[0].x
}

#[test]
fn a_labeled_row_is_centered_on_the_line_and_moved_only_as_far_as_its_label_needs() {
    let Some(setting) = Setting::stix() else { return };
    for direction in ["ltr", "rtl"] {
        for side in ["left", "right", "leftoverlap", "rightoverlap"] {
            // 300 wide leaves 50 on each side, just the label and its gap.
            for (width, moved) in [(100.0, 0.0), (300.0, 0.0), (310.0, 5.0), (350.0, 25.0)] {
                let body = table(&format!("dir='{direction}' side='{side}'"), &labeled(&cell(width, "red")));
                let formula = setting.formula_at(&body, LINE);
                let start = (LINE - width) / 2.0 + if side.starts_with("left") { moved } else { -moved };
                near(formula.width, LINE, CLOSE, &body);
                near(left(&formula, "red"), start, CLOSE, &body);
                near(left(&formula, "black"), if side.starts_with("left") { 0.0 } else { LINE - LABEL }, CLOSE, &body);
                assert!(formula.height() < 11.0, "{body}: the label is beside the row");
                assert_covers_ink(&formula, 0.001, &body);
            }
        }
    }
}

#[test]
fn labels_that_may_overlap_are_beside_the_rows_only_with_room_there() {
    let Some(setting) = Setting::stix() else { return };
    for (side, start) in [("leftoverlap", 0.0), ("rightoverlap", LINE - LABEL)] {
        // The widest row with room for a label beside it.
        let beside = setting.formula_at(&table(&format!("side='{side}'"), &labeled(&cell(350.0, "red"))), LINE);
        assert!(beside.height() < 11.0, "{side}: beside the row");
        let formula = setting.formula_at(&table(&format!("side='{side}'"), &labeled(&cell(360.0, "red"))), LINE);
        near(left(&formula, "red"), 20.0, CLOSE, side);
        near(left(&formula, "black"), start, CLOSE, side);
        near(formula.height(), 30.0, 1.0, "the label, its gap and the row");
    }
}

#[test]
fn an_equation_with_a_tag_is_under_one_without() {
    let Some(setting) = Setting::stix() else { return };
    let part = |latex: &str| {
        let node = math_motif::latex::parse(latex.as_bytes()).unwrap();
        setting.lay_out(&node, 330.0).unwrap()
    };
    let (alone, tagged) = (part(r"{\color{red}E=mc^2}"), part(r"{\color{red}E=mc^2}\tag{1}"));
    let shift = tagged.inks().red.unwrap().x - alone.inks().red.unwrap().x;
    near(shift, (330.0 - alone.width) / 2.0, 0.2, "centered on the line");
    let both = part(r"\begin{align*}{\color{red}a}&{\color{blue}=b}\tag{1}\\{\color{red}c}&{\color{blue}=d+e+f+g}\end{align*}").inks();
    near(both.red.unwrap().union(&both.blue.unwrap()).mid_x(), 165.0, 1.5, "aligned equations, together");
}

#[test]
fn each_row_keeps_clear_of_its_own_label() {
    let Some(setting) = Setting::stix() else { return };
    let at = |rows: &str, attributes: &str, line: f64| setting.formula_at(&table(attributes, rows), line);
    // One of the labels is in the way of its row, which moves alone.
    let rows = labeled(&cell(100.0, "red")) + &labeled(&cell(330.0, "blue")) + &plain(&cell(60.0, "lime"));
    for (side, start) in [("right", 20.0), ("left", 50.0)] {
        for direction in ["ltr", "rtl"] {
            let formula = at(&rows, &format!("side='{side}' dir='{direction}'"), LINE);
            near(left(&formula, "blue"), start, CLOSE, "the wide row");
            near(left(&formula, "red"), 150.0, CLOSE, "the narrow row");
            near(left(&formula, "lime"), 170.0, CLOSE, "the row without a label");
        }
    }
    // Only a row with a label keeps clear of the labels.
    let rows = labeled(&cell(100.0, "red")) + &plain(&cell(390.0, "blue"));
    for side in ["left", "right"] {
        let formula = at(&rows, &format!("side='{side}'"), LINE);
        near(left(&formula, "blue"), 5.0, CLOSE, "without a label");
        near(left(&formula, "red"), 150.0, CLOSE, "with a label");
        for line in [390.0, 380.0] {
            let least = at(&rows, &format!("side='{side}'"), line);
            near(least.width, 390.0, CLOSE, "the least width of the table");
            near(least.widest_unbreakable, 390.0, CLOSE, "what cannot break");
        }
    }
    // A label over two rows keeps both clear, and a cell over two rows is in both.
    let spanning = format!("<mlabeledtr><mtd rowspan='2'>{}</mtd>{}</mlabeledtr>", strut(LABEL, "black"), cell(100.0, "red"));
    near(left(&at(&(spanning + &plain(&cell(330.0, "blue"))), "", LINE), "blue"), 20.0, CLOSE, "a label over two rows");
    let spanning = format!("<mtr><mtd rowspan='2'>{}</mtd></mtr>", strut(330.0, "red"));
    near(left(&at(&(spanning + &labeled("")), "", LINE), "red"), 20.0, CLOSE, "a cell over two rows");
    // Each label is as far from its row as its own place asks: the narrow one is at the far end.
    let row = |label: f64, width: f64, color: &str| format!("<mlabeledtr><mtd columnalign='right'>{}</mtd>{}</mlabeledtr>", strut(label, "black"), cell(width, color));
    let formula = at(&(row(100.0, 100.0, "red") + &row(20.0, 340.0, "blue")), "", LINE);
    near(left(&formula, "blue"), 30.0, CLOSE, "beside the narrow label");
    near(left(&formula, "red"), 150.0, CLOSE, "beside the wide label");
}

#[test]
fn equations_beside_each_other_stay_evenly_spaced() {
    let Some(setting) = Setting::stix() else { return };
    let cells = |width: f64| cell(width, "red") + &cell(width, "blue") + &cell(width, "lime") + &cell(width, "yellow");
    let places = |width: f64, attributes: &str| {
        let formula = setting.formula_at(&table(&attributes, &labeled(&cells(width))), LINE);
        near(formula.width, LINE, CLOSE, attributes);
        ["red", "blue", "lime", "yellow"].map(|color| left(&formula, color))
    };
    // The label leaves 350, and what the equations leave of that is shared as 1, 2 and 1.
    for (width, before, between) in [(40.0, 47.5, 95.0), (60.0, 27.5, 55.0), (87.5, 0.0, 0.0)] {
        let first = [before, before + width, before + 2.0 * width + between, before + 3.0 * width + between];
        let last = first.map(|start| LINE - start - width);
        for (found, expected) in places(width, "columnalign='right left right left'").into_iter().zip(first) {
            near(found, expected, CLOSE, "from the left");
        }
        for (found, expected) in places(width, "side='left' dir='rtl' columnalign='left right left right'").into_iter().zip(last) {
            near(found, expected, CLOSE, "from the right");
        }
    }
}

#[test]
fn rows_aligned_with_each_other_move_together() {
    let Some(setting) = Setting::stix() else { return };
    let at = |attributes: &str, rows: &str| setting.formula_at(&table(attributes, rows), LINE);
    // One aligned equation: two columns that meet. The label of the wide row is in the way of both.
    let rows = |left: &str, right: &str| labeled(&(cell(100.0, left) + &cell(230.0, right))) + &plain(&(cell(20.0, "lime") + &cell(20.0, "yellow")));
    for (attributes, start) in [("columnalign='right left'", 20.0), ("columnalign='right left' side='left'", 50.0)] {
        let formula = at(attributes, &rows("red", "blue"));
        for (color, place) in [("red", 0.0), ("blue", 100.0), ("lime", 80.0), ("yellow", 100.0)] {
            near(left(&formula, color), start + place, CLOSE, attributes);
        }
    }
    // The same from right to left, where the first column is on the right.
    near(left(&at("dir='rtl' columnalign='left right'", &rows("red", "blue")), "blue"), 20.0, CLOSE, "right to left");
    let short = labeled(&(cell(40.0, "red") + &cell(60.0, "blue")));
    near(left(&at("columnalign='right left'", &short), "red"), 150.0, CLOSE, "with room for the label");
    // Any other two columns are spaced over the 350 that the label leaves.
    for (attributes, start) in [("columnalign='right left' columnwidth='auto fit'", 0.0), ("columnalign='left right'", 0.0), ("", 62.5), ("columnalign='right left' dir='rtl'", 310.0)] {
        near(left(&at(attributes, &short), "red"), start, CLOSE, attributes);
    }
    let apart = table("columnalign='right left'", &short).replace("columnspacing='0'", "columnspacing='10px'");
    near(left(&setting.formula_at(&apart, LINE), "red"), 120.0, CLOSE, "columns with space between them");
    // Groups that line up, or a row that is not centered, in one column.
    let group = |width: f64, color: &str| format!("<mtd><maligngroup/>{}</mtd>", strut(width, color));
    let formula = at("groupalign='left'", &(labeled(&group(100.0, "red")) + &labeled(&group(330.0, "blue"))));
    near(left(&formula, "blue"), 20.0, 0.01, "the wide group");
    near(left(&formula, "red"), 20.0, 0.01, "the group that lines up with it");
}

#[test]
fn a_row_with_no_room_beside_its_label_wraps() {
    let Some(setting) = Setting::stix() else { return };
    let words = "<mtd><mtext mathcolor='red'>one two three four five six seven eight nine ten eleven twelve thirteen</mtext></mtd>";
    for side in ["left", "right"] {
        for line in [300.0, 200.0, 150.0] {
            let formula = setting.formula_at(&table(&format!("side='{side}'"), &labeled(words)), line);
            let (words, label) = (formula.inks().red.unwrap(), formula.drawn().colored("black")[0]);
            near(formula.width, line, CLOSE, side);
            assert!(formula.height() > 30.0, "{side} at {line}");
            let space = if side == "left" { words.x - label.max_x() } else { label.x - words.max_x() };
            assert!(space >= GAP - 1.0, "{side} at {line}: {space}");
        }
    }
    // Only the row whose label is in the way wraps. The other has the whole line.
    let formula = setting.formula_at(&table("", &(labeled(words) + &plain(&cell(290.0, "blue")))), 300.0);
    near(left(&formula, "blue"), 5.0, CLOSE, "the row without a label");
    assert!(formula.inks().red.unwrap().max_x() <= 250.0, "the row with one");
    // The lines of the second column end before the room for it does, which leaves space at the label's side alone.
    let sum = "<mtd><mrow mathcolor='red'><mo>=</mo><mi>a</mi><mo>+</mo><mi>b</mi><mo>+</mo><mi>c</mi><mo>+</mo><mi>d</mi><mo>+</mo><mi>e</mi><mo>+</mo><mi>f</mi></mrow></mtd>";
    for line in [240.0, 220.0, 200.0] {
        let formula = setting.formula_at(&table("columnalign='right left'", &labeled(&(cell(20.0, "blue") + sum))), line);
        let (start, end) = (left(&formula, "blue"), formula.inks().red.unwrap().max_x());
        assert!(formula.height() > 30.0, "wrapped at {line}");
        // In the middle of the line, or as near to it as the label lets them.
        let expected = ((line - (end - start)) / 2.0).min(line - LABEL - GAP - (end - start));
        near(start, expected, 1.0, &format!("at {line}"));
    }
}

#[test]
fn a_table_with_room_for_its_labels_outside_keeps_them_there() {
    let Some(setting) = Setting::stix() else { return };
    let rows = labeled(&cell(100.0, "red"));
    // Without a line there is nothing to be centered on.
    let formula = setting.formula(&table("", &rows));
    near(formula.width, 150.0, CLOSE, "the row, the gap and the label");
    near(left(&formula, "red"), 0.0, CLOSE, "the row");
    // A table without a width is as wide as its rows, however wide the line is.
    near(setting.formula_at(&table("", &rows).replace("width='100%'", ""), LINE).width, 150.0, CLOSE, "no width");
    for (width, total, start) in [("200px", 250.0, 50.0), ("350px", 400.0, 125.0), ("380px", 400.0, 140.0), ("500px", 400.0, 150.0)] {
        let formula = setting.formula_at(&table("", &rows).replace("100%", width), LINE);
        near(formula.width, total, CLOSE, width);
        near(left(&formula, "red"), start, CLOSE, width);
        near(left(&formula, "black"), total - LABEL, CLOSE, width);
    }
}

#[test]
fn columns_keep_their_alignment_and_their_widths() {
    let Some(setting) = Setting::stix() else { return };
    let at = |attributes: &str, cells: &str| setting.formula_at(&table(attributes, &labeled(cells)), LINE);
    for (side, align, start) in [("right", "left", 0.0), ("right", "right", 250.0), ("left", "left", 50.0), ("left", "right", 300.0)] {
        near(left(&at(&format!("side='{side}' columnalign='{align}'"), &cell(100.0, "red")), "red"), start, CLOSE, side);
    }
    let two = cell(60.0, "red") + &cell(100.0, "blue");
    // Halves of what the label leaves, with a cell centered in each.
    for attributes in ["equalcolumns='true'", "columnwidth='50%'"] {
        let formula = at(attributes, &two);
        near(left(&formula, "red"), 57.5, CLOSE, attributes);
        near(left(&formula, "blue"), 212.5, CLOSE, attributes);
    }
    // A width to fill without one of the table's own.
    near(left(&setting.formula_at(&table("columnwidth='fit'", &labeled(&cell(100.0, "red"))).replace("width='100%'", ""), LINE), "red"), 150.0, CLOSE, "fit");
    // An operator that covers its column ends before the label.
    let arrow = at("", "<mtd><mo mathcolor='red' stretchy='true'>&#x2192;</mo></mtd>").inks().red.unwrap();
    assert!(arrow.width > 300.0 && arrow.max_x() <= 351.0, "{arrow:?}");
}

#[test]
fn labels_are_outside_of_lines_around_and_between_rows() {
    let Some(setting) = Setting::stix() else { return };
    let rows = labeled(&cell(100.0, "red")) + &plain(&cell(100.0, "blue"));
    for attributes in ["frame='solid'", "rowlines='dashed'"] {
        let formula = setting.formula_at(&table(attributes, &rows), LINE);
        near(left(&formula, "red"), 125.0, CLOSE, attributes);
        assert!(formula.drawn().paths().iter().all(|path| path.bounds().unwrap().max_x() <= 350.0), "{attributes}");
    }
    near(left(&setting.formula_at(&table("rowlines='none'", &rows), LINE), "red"), 150.0, CLOSE, "no lines");
}

#[test]
fn boxes_of_elements_follow_a_moved_row() {
    let Some(data) = common::read_system_font("Supplemental/STIXTwoMath.otf") else { return };
    let fonts = FontStack::new(Arc::new(Face::new(Arc::from(data), 0, &[]).unwrap()));
    let row = format!("<mlabeledtr id='row'><mtd id='label'>{}</mtd><mtd id='cell'>{}</mtd></mlabeledtr>", strut(LABEL, "black"), strut(330.0, "red"));
    let markup = format!("<math>{}</math>", table("", &(row + &plain(&cell(100.0, "blue")))));
    let formula = lines(&parse(markup.as_bytes()).unwrap(), &fonts, &Style::new(20.0), LINE, None).unwrap();
    let place = |id: &str| {
        let element = formula.rows[0].elements.iter().find(|element| element.id.as_deref() == Some(id)).unwrap();
        (element.frame.x, element.frame.max_x())
    };
    for (id, start, end) in [("row", 0.0, LINE), ("cell", 20.0, 350.0), ("label", 360.0, LINE)] {
        near(place(id).0, start, CLOSE, id);
        near(place(id).1, end, CLOSE, id);
    }
}
