//! How tables and stacks measure and place their parts, with STIX Two Math at 20 points.

mod common;

use std::sync::Arc;

use math_motif::display::{Color, DisplayList, DrawCommand, Item, flatten};
use math_motif::font::{Face, FontStack};
use math_motif::geometry::Rect;
use math_motif::layout::{Style, lines};
use math_motif::mathml::parse;

fn stix() -> Option<FontStack> {
    let data = common::read_system_font("Supplemental/STIXTwoMath.otf")?;
    Some(FontStack::new(Arc::new(Face::new(Arc::from(data), 0, &[]).ok()?)))
}

fn lay_out(fonts: &FontStack, markup: &str, width: f64) -> DisplayList {
    lines(&parse(markup.as_bytes()).unwrap(), fonts, &Style::new(20.0), width, None).unwrap()
}

/// The rectangles of a color, in drawing order.
fn rectangles(formula: &DisplayList, color: &str) -> Vec<Rect> {
    let mut commands: Vec<DrawCommand> = Vec::new();
    for row in &formula.rows {
        flatten(&row.items, row.origin, &mut commands);
    }
    let color = Color::parse(color).unwrap();
    let rectangle = |command: &DrawCommand| match command.item {
        Item::Rect(rect, found) if *found == color => Some(rect.offset(command.origin.x, command.origin.y)),
        _ => None,
    };
    commands.iter().filter_map(rectangle).collect()
}

fn near(actual: f64, expected: f64, what: &str) {
    assert!((actual - expected).abs() < 1e-6, "{what}: {actual}, not {expected}");
}

fn equation(sign: &str, groups: bool) -> String {
    let group = if groups { "<maligngroup/>" } else { "" };
    format!("<mtr><mtd>{group}<mi mathbackground='red'>x</mi>{group}{sign}{group}<mn>1</mn></mtd></mtr>")
}

#[test]
fn alignment_groups_keep_the_space_around_operators() {
    let Some(fonts) = stix() else { return };
    let signs = [
        "<mo>=</mo>", "<mo lspace='1em' rspace='2em'>=</mo>", "<mo lspace='0' rspace='0'>=</mo>", "<mrow><mo>=</mo></mrow>", "<mo>+</mo>", "<mo>−</mo>", "<mi>f</mi>",
    ];
    for direction in ["ltr", "rtl"] {
        for sign in signs {
            let width = |groups| lay_out(&fonts, &format!("<math dir='{direction}'><mtable>{}</mtable></math>", equation(sign, groups)), f64::INFINITY).width;
            near(width(true), width(false), &format!("{direction} {sign}"));
        }
    }
    // The widest space makes the room of its group, and the signs line up.
    let wide = "<mo lspace='1em' rspace='1em' mathbackground='blue'>=</mo>";
    let table = |rows: String| lay_out(&fonts, &format!("<math><mtable>{rows}</mtable></math>"), f64::INFINITY);
    let both = table(equation(wide, true) + &equation("<mo mathbackground='blue'>=</mo>", true));
    near(both.width, table(equation(wide, true)).width, "the wider row");
    let signs = rectangles(&both, "blue");
    near(signs[0].x, signs[1].x, "the signs");
    // A group that starts inside the row its operator is the core of has the space before the row.
    let nested = "<mtr><mtd><mrow><maligngroup/><mo lspace='1em' rspace='1em'>=</mo></mrow><maligngroup/><mn>1</mn></mtd></mtr>";
    near(table(nested.into()).width, table(nested.replace("<maligngroup/>", "")).width, "a group in a row");
}

#[test]
fn a_group_broken_over_lines_takes_no_room_from_its_neighbor() {
    let Some(fonts) = stix() else { return };
    // The first group's line is centered over the second's, which starts further left.
    let markup = "<math><mtable><mtr><mtd><maligngroup/><mspace width='2em' height='1em' mathbackground='red'/><mspace linebreak='newline'/>\
        <maligngroup/><mspace width='3em' height='1em' mathbackground='blue'/></mtd></mtr></mtable></math>";
    let formula = lay_out(&fonts, markup, f64::INFINITY);
    near(formula.width, 100.0, "both groups");
    near(rectangles(&formula, "red")[0].x, 0.0, "the first group");
    near(rectangles(&formula, "blue")[0].x, 40.0, "the second group");
}

#[test]
fn fit_columns_are_automatic_without_a_width() {
    let Some(fonts) = stix() else { return };
    let table = |attributes: &str, width| {
        let row = "<mtr><mtd><mi>a</mi><mo>+</mo><mi>b</mi><mo>+</mo><mi>c</mi></mtd><mtd><mi>p</mi><mo>−</mo><mi>q</mi><mo>−</mo><mi>r</mi></mtd></mtr>";
        lay_out(&fonts, &format!("<math><mtable {attributes}>{row}</mtable></math>"), width)
    };
    for (fit, auto) in [
        ("columnwidth='auto fit'", ""),
        ("columnwidth='fit'", ""),
        ("columnwidth='fit' equalcolumns='true'", "equalcolumns='true'"),
        ("columnwidth='8em fit'", "columnwidth='8em auto'"),
        // A share of a line that has no end is no width either.
        ("columnwidth='fit' width='50%'", ""),
    ] {
        let (fit_table, auto_table) = (table(fit, f64::INFINITY), table(auto, f64::INFINITY));
        near(fit_table.width, auto_table.width, fit);
        near(fit_table.rows[0].height(), auto_table.rows[0].height(), fit);
    }
    near(table("columnwidth='auto fit'", 300.0).width, 300.0, "a line's width");
    near(table("columnwidth='auto fit' width='20em'", f64::INFINITY).width, 400.0, "a table's width");
}

#[test]
fn a_row_number_counts_lines_but_not_carries() {
    let Some(fonts) = stix() else { return };
    let ascent = |element: &str, align: &str, rows: &str| lay_out(&fonts, &format!("<math><{element} align='{align}'>{rows}</{element}></math>"), f64::INFINITY).ascent;
    let rows = "<msline/><mn>010</mn><msline/><mn>111</mn><msline/>";
    for align in ["top", "bottom", "center", "baseline", "axis"] {
        for number in 1..=5 {
            let (down, up) = (format!("{align} {number}"), format!("{align} {}", number - 6));
            near(ascent("mstack", &down, rows), ascent("mstack", &up, rows), &down);
        }
        for number in [-6, 0, 6] {
            near(ascent("mstack", &format!("{align} {number}"), rows), ascent("mstack", align, rows), "no such row");
        }
    }
    let tops: Vec<f64> = (1..=5).map(|number| ascent("mstack", &format!("top {number}"), rows)).collect();
    assert!(tops.windows(2).all(|pair| pair[0] < pair[1]), "{tops:?}");
    let carried = format!("<mscarries><mn>1</mn><none/></mscarries>{}", "<mn>12</mn><msline/><mn>34</mn>");
    near(ascent("mstack", "baseline 3", &carried), ascent("mstack", "baseline -1", &carried), "carries");
    // The bar over a dividend is the division's own.
    let division = "<mn>7</mn><mn>58</mn><mn>406</mn><mn>35</mn><msline/><mn>56</mn>";
    near(ascent("mlongdiv", "baseline 5", division), ascent("mlongdiv", "baseline -1", division), "a division");
}

#[test]
fn labels_overlap_rows_only_without_room_beside_them() {
    let Some(fonts) = stix() else { return };
    let table = |attributes: &str, width| {
        let row = |label: &str| format!("<mlabeledtr><mtd><mtext>{label}</mtext></mtd><mtd><mspace width='5em' height='1em' mathbackground='red'/></mtd></mlabeledtr>");
        lay_out(&fonts, &format!("<math><mtable {attributes}>{}{}</mtable></math>", row("(1)"), row("(12)")), width)
    };
    for side in ["left", "right"] {
        for extra in ["", " width='6em'", " columnwidth='7em'", " frame='solid'", " width='100%'", " columnwidth='fit'"] {
            let (overlap, beside) = (format!("side='{side}overlap'{extra}"), format!("side='{side}'{extra}"));
            let full = table(&beside, f64::INFINITY);
            let widths = match extra {
                " width='100%'" => vec![f64::INFINITY],
                _ => vec![f64::INFINITY, full.width + 50.0, full.width],
            };
            for width in widths {
                let (overlapping, plain) = (table(&overlap, width), table(&beside, width));
                near(overlapping.width, plain.width, &format!("{overlap} at {width}"));
                assert_eq!(rectangles(&overlapping, "red"), rectangles(&plain, "red"), "{overlap} at {width}");
                let minimum = table(&overlap, 0.0).width;
                near(overlapping.widest_unbreakable_width, minimum, &format!("{overlap} at {width}"));
                assert!(table(&overlap, overlapping.widest_unbreakable_width).width <= minimum + 0.002, "{overlap}");
            }
            // The table fits; the labels beside it do not, nor in the em that it has beside its rows.
            let line = full.width - if extra == " width='6em'" { 21.0 } else { 1.0 };
            let narrow = table(&overlap, line);
            assert!(narrow.width <= line + 1e-6, "{overlap}");
            assert!(narrow.descent > full.descent + 10.0, "{overlap}: the last label is below its row");
        }
    }
    // What stands beside the table takes its room too.
    let markup = "<math><mspace width='5em'/><mtable side='leftoverlap'><mlabeledtr><mtd><mspace width='2em' height='1em'/></mtd><mtd><mspace width='5em' height='1em'/></mtd></mlabeledtr></mtable></math>";
    near(lay_out(&fonts, markup, 260.0).width, 256.0, "room for all");
    near(lay_out(&fonts, markup, 250.0).width, 200.0, "room without the labels");
}

#[test]
fn labels_beside_a_table_are_aligned_with_each_other() {
    let Some(fonts) = stix() else { return };
    // Labels 1em and 3em wide: where the first one starts, from the start of the second.
    for (alignment, row_alignment, start) in [("", "", 0.0), ("left", "right", 0.0), ("center", "", 20.0), ("right", "", 40.0), ("RIGHT", "", 40.0), ("", "right", 40.0)] {
        let row = |width: f64, color: &str| format!("<mlabeledtr columnalign='{row_alignment}'><mtd{}><mspace width='{width}em' height='1em' mathbackground='{color}'/></mtd><mtd><mi>x</mi></mtd></mlabeledtr>",
            if alignment.is_empty() { String::new() } else { format!(" columnalign='{alignment}'") });
        for side in ["left", "right"] {
            let formula = lay_out(&fonts, &format!("<math><mtable side='{side}'>{}{}</mtable></math>", row(1.0, "red"), row(3.0, "blue")), f64::INFINITY);
            near(rectangles(&formula, "red")[0].x - rectangles(&formula, "blue")[0].x, start, &format!("{alignment} {row_alignment} {side}"));
        }
    }
}

#[test]
fn the_background_of_a_row_is_behind_its_cells() {
    let Some(fonts) = stix() else { return };
    let cell = |width: f64, color: &str| format!("<mtd><mspace width='{width}em' height='1em' mathbackground='{color}'/></mtd>");
    let rows = format!("<mtr mathbackground='red'>{}{}</mtr><mtr>{}{}</mtr>", cell(1.0, "blue"), cell(1.0, "blue"), cell(3.0, "lime"), cell(2.0, "lime"));
    for (attributes, inset) in [("", 0.0), ("frame='solid' framespacing='1em 1em'", 20.0), ("dir='rtl'", 0.0)] {
        let formula = lay_out(&fonts, &format!("<math><mtable columnspacing='1em' {attributes}>{rows}</mtable></math>"), f64::INFINITY);
        let row = rectangles(&formula, "red");
        assert_eq!(row.len(), 1);
        near(row[0].x, inset, "the left edge");
        near(row[0].width, 120.0, "both columns and the gap");
        near(row[0].height, 20.0, "the row without the gap after it");
        near(row[0].y, rectangles(&formula, "blue")[0].y, "the row's place");
    }
    // Over the label where it is beside the table, and never over other rows.
    let label = format!("<mlabeledtr mathbackground='red'>{}{}</mlabeledtr>", cell(1.0, "lime"), cell(5.0, "blue"));
    for (side, x, width, line) in [("right", 0.0, 140.0, 200.0), ("left", 0.0, 140.0, 200.0), ("leftoverlap", 0.0, 140.0, 200.0), ("leftoverlap", 0.0, 100.0, 110.0)] {
        let formula = lay_out(&fonts, &format!("<math><mtable minlabelspacing='1em' side='{side}'>{label}</mtable></math>"), line);
        let row = rectangles(&formula, "red");
        near(row[0].x, x, side);
        near(row[0].width, width, side);
        near(row[0].height, 20.0, side);
    }
    // A row outside a table, whose background is drawn once.
    assert_eq!(rectangles(&lay_out(&fonts, &format!("<math><mtr mathbackground='red'>{}</mtr></math>", cell(1.0, "blue")), f64::INFINITY), "red").len(), 1);
}
