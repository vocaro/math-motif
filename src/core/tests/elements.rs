//! Where marked elements are placed: the box of each element with an `id` or an `href`, by row,
//! against the ink drawn for it, with STIX Two Math at 20 points.
//!
//! A case marks one element with `@`, which stands for its attributes. The element is drawn red, so
//! its ink is told from the rest, and with a yellow `mathbackground` its layout box is drawn too:
//! its box is then the whole of what is red and yellow.

use std::sync::Arc;

use math_motif::display::{Color, DisplayList, Item, PlacedElement, Row, flatten};
use math_motif::font::{Face, FontStack};
use math_motif::geometry::{Point, Rect};
use math_motif::layout::{Style, layout, lines};
use math_motif::mathml::parse;

mod common;

const PLAIN: &str = "id='e' mathcolor='red'";
const PAINTED: &str = "id='e' mathcolor='red' mathbackground='yellow'";
const UNMARKED: &str = "mathcolor='red'";

fn stix() -> Option<FontStack> {
    let data = common::read_system_font("Supplemental/STIXTwoMath.otf")?;
    let face = Arc::new(Face::new(Arc::from(data), 0, &[]).ok()?);
    Some(FontStack::new(face))
}

/// The rows of `markup`, which is a formula or what is in one.
fn rows(fonts: &FontStack, markup: &str, width: f64, first: Option<f64>) -> DisplayList {
    let formula = if markup.starts_with("<math") { markup.to_string() } else { format!("<math>{markup}</math>") };
    lines(&parse(formula.as_bytes()).unwrap(), fonts, &Style::new(20.0), width, first).unwrap()
}

/// What `items` draw in `color`, from their origin.
fn ink(items: &[Item], color: &str) -> Option<Rect> {
    pieces_of(items, color).into_iter().reduce(|found, rect| found.union(&rect))
}

/// Each thing `items` draw in `color`, from their origin.
fn pieces_of(items: &[Item], color: &str) -> Vec<Rect> {
    let color = Color::parse(color).unwrap();
    let mut commands = Vec::new();
    flatten(items, Point::new(0.0, 0.0), &mut commands);
    let mut found = Vec::new();
    for command in commands {
        let rect = match command.item {
            Item::Glyphs(run) if run.color == color && (run.ink.width != 0.0 || run.ink.height != 0.0) => run.ink,
            Item::Rect(rect, fill) if *fill == color => *rect,
            Item::Image { rect, color: fill, .. } if *fill == color => *rect,
            Item::Path { path, line_width, color: stroke, .. } | Item::Dashes { path, line_width, color: stroke, .. } if *stroke == color => {
                let Some(bounds) = path.bounds() else { continue };
                Rect::new(bounds.x - line_width / 2.0, bounds.y - line_width / 2.0, bounds.width + line_width, bounds.height + line_width)
            }
            _ => continue,
        };
        found.push(rect.offset(command.origin.x, command.origin.y));
    }
    found
}

fn union(a: Option<Rect>, b: Option<Rect>) -> Option<Rect> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.union(&b)),
        (a, b) => a.or(b),
    }
}

/// The boxes of the element whose `id` is `id` on `row`.
fn boxes(row: &Row, id: &str) -> Vec<Rect> {
    row.elements.iter().filter(|element| element.id.as_deref() == Some(id)).map(|element| element.frame).collect()
}

fn near(a: &Rect, b: &Rect) -> bool {
    let close = |a: f64, b: f64| (a - b).abs() < 1e-6;
    close(a.x, b.x) && close(a.y, b.y) && close(a.width, b.width) && close(a.height, b.height)
}

fn contains(outer: &Rect, inner: &Rect) -> bool {
    outer.x <= inner.x + 1e-6 && outer.y <= inner.y + 1e-6 && outer.max_x() + 1e-6 >= inner.max_x() && outer.max_y() + 1e-6 >= inner.max_y()
}

/// Lays `case` out at `width` and checks the marked element's box on each row against what the
/// row draws for it. Returns how many boxes each row has.
fn check(fonts: &FontStack, case: &str, width: f64, first: Option<f64>) -> Vec<usize> {
    let what = format!("{case} at {width}, first {first:?}");
    let plain = rows(fonts, &case.replace('@', PLAIN), width, first);
    let painted = rows(fonts, &case.replace('@', PAINTED), width, first);
    assert_eq!(plain.rows.len(), painted.rows.len(), "{what}");
    let mut counts = Vec::new();
    for (index, (row, colored)) in plain.rows.iter().zip(&painted.rows).enumerate() {
        let found = boxes(row, "e");
        let red = ink(&row.items, "red");
        // One that is not drawn on a row has no box there.
        assert_eq!(found.is_empty(), red.is_none(), "row {index} of {what}: {found:?}, ink {red:?}");
        let around = found.iter().copied().map(Some).reduce(union).flatten();
        if let (Some(around), Some(red)) = (around, red) {
            assert!(contains(&around, &red), "row {index} of {what}: {found:?} leaves out ink {red:?}");
        }
        // With a background the element's layout box is drawn: its boxes are what is red and yellow.
        let drawn = union(ink(&colored.items, "red"), ink(&colored.items, "yellow"));
        let with_background = boxes(colored, "e");
        let around_drawn = with_background.iter().copied().map(Some).reduce(union).flatten();
        match (around_drawn, drawn) {
            (Some(around), Some(drawn)) => assert!(near(&around, &drawn), "row {index} of {what}: {with_background:?} is not {drawn:?}"),
            (None, None) => {}
            other => panic!("row {index} of {what}: {other:?}"),
        }
        // Each box is around one piece of the background, which follows the element onto each line.
        let pieces = pieces_of(&colored.items, "yellow");
        assert_eq!(pieces.len(), with_background.len(), "row {index} of {what}: {with_background:?} for {pieces:?}");
        for piece in &pieces {
            assert!(with_background.iter().any(|found| contains(found, piece)), "row {index} of {what}: {with_background:?} leave out {piece:?}");
        }
        // A background moves nothing, so they are the boxes without one.
        if let Some((colored, red)) = ink(&colored.items, "red").zip(red) {
            assert!(near(&colored, &red), "row {index} of {what}: {red:?} without a background, {colored:?} with one");
        }
        assert_eq!(found.len(), with_background.len(), "row {index} of {what}");
        for (a, b) in found.iter().zip(&with_background) {
            assert!(near(a, b), "row {index} of {what}: {a:?} without a background, {b:?} with one");
        }
        counts.push(found.len());
    }
    counts
}

const SUM: &str = "<mi>a</mi><mo>+</mo><mi>b</mi><mo>+</mo><mi>c</mi><mo>+</mo><mi>d</mi><mo>+</mo><mi>e</mi><mo>+</mo><mi>f</mi><mo>+</mo><mi>g</mi>";

#[test]
fn a_token_a_script_a_fraction_part_and_a_table_cell_have_their_boxes() {
    let Some(fonts) = stix() else { return };
    let cases = [
        // Tokens.
        "<mi>a</mi><mo>+</mo><mi @>f</mi>",
        "<mi>a</mi><mo @>+</mo><mi>b</mi>",
        "<mn @>12</mn><mtext>and</mtext>",
        "<mi>a</mi><mtext @>some words</mtext>",
        "<ms @>text</ms>",
        // Scripts, and what has them.
        "<msup><mi>x</mi><mn @>2</mn></msup>",
        "<msub><mi>x</mi><mi @>j</mi></msub>",
        "<msub><mi>f</mi><mn @>2</mn></msub>",
        "<msub><mi @>f</mi><mn>2</mn></msub>",
        "<msubsup><mi @>f</mi><mn>1</mn><mn>2</mn></msubsup>",
        "<msup @><mi>x</mi><mn>2</mn></msup><mo>+</mo><mi>y</mi>",
        "<mmultiscripts><mi>x</mi><mi>a</mi><mi @>b</mi><mprescripts/><mi>c</mi><mi>d</mi></mmultiscripts>",
        "<munderover><mo>&#x2211;</mo><mrow @><mi>i</mi><mo>=</mo><mn>0</mn></mrow><mi>n</mi></munderover>",
        "<mover @><mi>x</mi><mo>&#xAF;</mo></mover>",
        // The parts of a fraction and of a root.
        "<mfrac><mrow @><mi>a</mi><mo>+</mo><mi>b</mi></mrow><mi>c</mi></mfrac>",
        "<mfrac><mi>a</mi><mi @>c</mi></mfrac>",
        "<mfrac @><mi>a</mi><mi>c</mi></mfrac>",
        "<mfrac bevelled='true'><mi @>a</mi><mi>c</mi></mfrac>",
        "<msqrt><mi @>x</mi><mo>+</mo><mn>1</mn></msqrt>",
        "<mroot><mi>x</mi><mn @>3</mn></mroot>",
        "<msqrt @><mi>x</mi></msqrt>",
        // Rows and what wraps them.
        "<mi>a</mi><mrow @><mi>b</mi><mo>+</mo><mi>c</mi></mrow><mi>d</mi>",
        "<mfenced @><mi>a</mi><mi>b</mi></mfenced>",
        "<mfenced><mi>a</mi><mi @>b</mi></mfenced>",
        "<mrow><mo>(</mo><mfrac><mi @>a</mi><mi>b</mi></mfrac><mo>)</mo></mrow>",
        "<menclose notation='box' @><mi>a</mi><mi>b</mi></menclose>",
        "<mpadded width='+1em' lspace='0.5em' @><mi>a</mi></mpadded>",
        "<mpadded width='+1em' lspace='0.5em'><mi @>a</mi></mpadded>",
        "<mstyle @><mi>a</mi><mo>+</mo><mi>b</mi></mstyle>",
        "<merror @><mtext>wrong</mtext></merror>",
        "<semantics @><mi>a</mi><annotation>a</annotation></semantics>",
        "<maction actiontype='toggle' selection='2'><mi>a</mi><mi @>b</mi></maction>",
        // Tables.
        "<mtable><mtr><mtd @><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr><mtr><mtd><mi>c</mi></mtd><mtd><mfrac><mi>d</mi><mi>e</mi></mfrac></mtd></mtr></mtable>",
        "<mtable><mtr><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr><mtr><mtd><mi>c</mi></mtd><mtd><mfrac><mi @>d</mi><mi>e</mi></mfrac></mtd></mtr></mtable>",
        "<mtable><mtr><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr><mtr @><mtd><mi>c</mi></mtd><mtd><mfrac><mi>d</mi><mi>e</mi></mfrac></mtd></mtr></mtable>",
        "<mtable @><mtr><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr></mtable>",
        "<mtable><mlabeledtr @><mtd><mtext>(1)</mtext></mtd><mtd><mi>a</mi></mtd></mlabeledtr></mtable>",
        "<mtable><mlabeledtr><mtd @><mtext>(1)</mtext></mtd><mtd><mi>a</mi></mtd></mlabeledtr></mtable>",
        "<mtable><mtr><mtd><mi>a</mi><maligngroup/><mo>=</mo><mi @>b</mi></mtd></mtr><mtr><mtd><mi>a</mi><mi>a</mi><mi>a</mi><maligngroup/><mo>=</mo><mi>c</mi></mtd></mtr></mtable>",
        "<mtable><mtr><mtd @><mi>a</mi><maligngroup/><mo>=</mo><mi>b</mi></mtd></mtr><mtr><mtd><mi>a</mi><mi>a</mi><mi>a</mi><maligngroup/><mo>=</mo><mi>c</mi></mtd></mtr></mtable>",
        "<mtable><mtr><mtd><mi>a</mi><maligngroup/><mo>=</mo><mi>b</mi></mtd></mtr><mtr><mtd><mi>a</mi><mrow @><mi>a</mi><mi>a</mi><maligngroup/><mo>=</mo></mrow><mi>c</mi></mtd></mtr></mtable>",
    ];
    for case in cases {
        assert_eq!(check(&fonts, case, f64::INFINITY, None), [1], "{case}");
        // In a formula that breaks around it, and written right to left.
        check(&fonts, &format!("{SUM}<mo>+</mo>{case}<mo>+</mo>{SUM}"), 150.0, Some(60.0));
        check(&fonts, &format!("<mrow dir='rtl'><mi>z</mi><mo>+</mo>{case}</mrow>"), f64::INFINITY, None);
    }
}

#[test]
fn a_row_that_breaks_has_a_box_on_each_row() {
    let Some(fonts) = stix() else { return };
    let row = format!("<mi>x</mi><mo>=</mo><mrow @>{SUM}</mrow><mo>+</mo><mi>y</mi>");
    assert_eq!(check(&fonts, &row, f64::INFINITY, None), [1]);
    let counts = check(&fonts, &row, 80.0, None);
    assert!(counts.len() > 3, "{counts:?}");
    // The last row has only what follows the element.
    let (last, before) = counts.split_last().unwrap();
    assert!(*last == 0 && before.iter().all(|&count| count == 1), "{counts:?}");
    // Its rows are no wider than the line, and so its boxes are not.
    let broken = rows(&fonts, &row.replace('@', PLAIN), 80.0, None);
    for line in &broken.rows[..before.len()] {
        assert!(boxes(line, "e")[0].max_x() <= 80.0 + 1e-6);
    }
    // A first row that has less room starts the element later or not at all.
    let counts = check(&fonts, &row, 80.0, Some(30.0));
    assert!(counts.len() > 3, "{counts:?}");
    assert_eq!(counts[0], 0, "only `x =` fits the first row: {counts:?}");
    // The formula itself, a row within the row, and one that is all of a wrapper.
    for case in [
        format!("<mrow @>{SUM}</mrow>"),
        format!("<mstyle @>{SUM}</mstyle>"),
        format!("<mi>x</mi><mrow><mi>y</mi><mrow @>{SUM}</mrow><mi>z</mi></mrow>"),
        format!("<mpadded @><mi>y</mi>{SUM}</mpadded>"),
        format!("<mrow mathbackground='silver'><mi>y</mi><mrow @>{SUM}</mrow><mi>z</mi></mrow>"),
        format!("<mrow @><mi>y</mi><mrow mathbackground='silver'>{SUM}</mrow><mi>z</mi></mrow>"),
        format!("<math dir='rtl'><mrow @>{SUM}</mrow></math>"),
        format!("<math dir='rtl'><mi>x</mi><mrow @>{SUM}</mrow></math>"),
        format!("<math @>{SUM}</math>"),
        format!("<mi>x</mi><mtext @>several words that go on to the next line and on</mtext>"),
        format!("<merror @>{SUM}</merror>"),
        format!("<munder @><mrow>{SUM}</mrow><mo>&#x23DF;</mo></munder>"),
    ] {
        let counts = check(&fonts, &case, 80.0, None);
        assert!(counts.len() > 1 && counts.iter().all(|&count| count == 1), "{case}: {counts:?}");
        check(&fonts, &case, 80.0, Some(40.0));
        check(&fonts, &case, 0.0, None);
    }
    // A row written the other way is a part of its line, and breaks within it.
    check(&fonts, &format!("<mi>x</mi><mrow dir='rtl' @>{SUM}</mrow>"), 80.0, None);
}

#[test]
fn what_wraps_within_a_part_has_a_box_on_each_of_its_lines() {
    let Some(fonts) = stix() else { return };
    // The lines a part wraps into are all on the formula's one row, each line under the one before.
    for case in [
        // A numerator, and a row within one.
        format!("<mfrac><mrow @>{SUM}<mo>+</mo>{SUM}</mrow><mi>z</mi></mfrac>"),
        format!("<mfrac><mrow><mi>y</mi><mrow @>{SUM}<mo>+</mo>{SUM}</mrow></mrow><mi>z</mi></mfrac>"),
        // A table cell, a radicand and what is enclosed.
        format!("<mtable><mtr><mtd @>{SUM}<mo>+</mo>{SUM}</mtd><mtd><mi>z</mi></mtd></mtr></mtable>"),
        format!("<msqrt><mrow @>{SUM}<mo>+</mo>{SUM}</mrow></msqrt>"),
        format!("<menclose notation='box'><mrow @>{SUM}<mo>+</mo>{SUM}</mrow></menclose>"),
        "<mtable><mtr><mtd @><mi>y</mi><mo linebreak='newline'>+</mo><mi>z</mi></mtd></mtr></mtable>".to_string(),
    ] {
        let counts = check(&fonts, &case, 100.0, None);
        assert!(counts.len() == 1 && counts[0] > 1, "{case}: {counts:?}");
        let wrapped = rows(&fonts, &case.replace('@', PLAIN), 100.0, None);
        let found = boxes(&wrapped.rows[0], "e");
        for pair in found.windows(2) {
            assert!(pair[1].max_y() <= pair[0].y + 1e-6, "{case}: each line's box is under the one before: {found:?}");
        }
    }
    // What holds the lines, or is on one of them, is one box.
    for case in [
        format!("<mfrac @><mrow>{SUM}<mo>+</mo>{SUM}</mrow><mi>z</mi></mfrac>"),
        format!("<msqrt @>{SUM}<mo>+</mo>{SUM}</msqrt>"),
        format!("<mtable><mtr @><mtd>{SUM}<mo>+</mo>{SUM}</mtd><mtd><mi>z</mi></mtd></mtr></mtable>"),
        "<mtable><mtr><mtd><mi>y</mi><mo linebreak='newline'>+</mo><mi @>z</mi></mtd></mtr></mtable>".to_string(),
    ] {
        assert_eq!(check(&fonts, &case, 100.0, None), [1], "{case}");
    }
}

#[test]
fn an_operator_repeated_at_a_line_break_has_both_boxes() {
    let Some(fonts) = stix() else { return };
    let case = "<mi>a</mi><mo @ linebreak='newline' linebreakstyle='duplicate'>+</mo><mi>b</mi>";
    assert_eq!(check(&fonts, case, f64::INFINITY, None), [1, 1]);
    let broken = rows(&fonts, &case.replace('@', PLAIN), f64::INFINITY, None);
    let (first, second) = (boxes(&broken.rows[0], "e")[0], boxes(&broken.rows[1], "e")[0]);
    assert!(first.x > second.x, "it ends the first row and starts the second: {first:?}, {second:?}");
    // It is in the row it is in on both rows, and in no row it is outside of.
    let inside = "<mrow id='e' mathcolor='red'><mi>a</mi><mo linebreak='newline' linebreakstyle='duplicate'>+</mo><mi>b</mi></mrow>";
    let broken = rows(&fonts, inside, f64::INFINITY, None);
    for line in &broken.rows {
        assert!(near(&boxes(line, "e")[0], &union(Some(boxes(line, "e")[0]), ink(&line.items, "red")).unwrap()));
        assert_eq!(ink(&line.items, "black"), None, "{inside}");
    }
    let outside = "<mi>a</mi><mo linebreak='newline' linebreakstyle='duplicate'>+</mo><mrow id='e' mathcolor='red'><mi>b</mi><mi>c</mi></mrow>";
    let broken = rows(&fonts, outside, f64::INFINITY, None);
    assert!(boxes(&broken.rows[0], "e").is_empty());
    let (found, plus) = (boxes(&broken.rows[1], "e")[0], ink(&broken.rows[1].items, "black").unwrap());
    assert!(found.x >= plus.max_x(), "the repeated + is before the row: {found:?}, {plus:?}");
    // An element that the operator ends is on both rows too, with a background or without one.
    let copied = "<mo linebreak='newline' linebreakstyle='duplicate'>+</mo>";
    let shown = copied.replace("<mo", "<mo linebreakmultchar='&#xD7;'").replace('+', "&#x2062;");
    for operator in [copied, &shown] {
        for around in ["@", "<mrow mathbackground='lime'>@</mrow>", "<mpadded width='+1em' lspace='0.5em'>@</mpadded>"] {
            for dir in ["ltr", "rtl"] {
                for (element, counts) in [
                    (format!("<mrow @><mi>a</mi>{operator}</mrow>"), [1, 1]),
                    (format!("<mstyle @><mi>x</mi><mrow><mi>a</mi>{operator}</mrow></mstyle>"), [1, 1]),
                    (format!("<munder @><mrow><mi>a</mi>{operator}</mrow><mi>n</mi></munder>"), [1, 1]),
                    (format!("<mi>a</mi>{operator}<mrow @><mi>b</mi><mi>c</mi></mrow>"), [0, 1]),
                ] {
                    let case = format!("<math dir='{dir}'>{}<mi>z</mi></math>", around.replace('@', &element));
                    assert_eq!(check(&fonts, &case, f64::INFINITY, None), counts, "{case}");
                }
            }
        }
    }
    // An invisible times that shows where the line breaks is drawn there, and nowhere else. The
    // sign is drawn in the row's color, so here it is all that is black.
    let counts = |attributes: &str, rest: &str| -> Vec<usize> {
        let markup = format!("<mi mathcolor='blue'>a</mi><mo id='e' linebreakmultchar='&#xD7;' {attributes}>&#x2062;</mo><mi mathcolor='blue'>b</mi>{rest}");
        // An element that the operator is in is drawn as often as the sign is.
        let around = markup.replace("<mo id='e'", "<semantics id='e'><mo").replace("&#x2062;</mo>", "&#x2062;</mo></semantics>");
        let counted = |markup: &str| -> Vec<usize> { rows(&fonts, markup, f64::INFINITY, None).rows.iter().map(|line| boxes(line, "e").len()).collect() };
        assert_eq!(counted(&markup), counted(&around), "{around}");
        let found = rows(&fonts, &markup, f64::INFINITY, None);
        for line in &found.rows {
            let (found, sign) = (boxes(line, "e"), ink(&line.items, "black"));
            assert_eq!(found.len(), usize::from(sign.is_some()), "{markup}");
            assert!(found.iter().all(|found| contains(found, &sign.unwrap())), "{markup}");
        }
        found.rows.iter().map(|line| boxes(line, "e").len()).collect()
    };
    assert_eq!(counts("", "<mo mathcolor='blue' linebreak='newline'>+</mo><mi mathcolor='blue'>c</mi>"), [0, 0]);
    assert_eq!(counts("linebreak='newline'", ""), [0, 1]);
    assert_eq!(counts("linebreak='newline' linebreakstyle='after'", ""), [1, 0]);
    assert_eq!(counts("linebreak='newline' linebreakstyle='duplicate'", ""), [1, 1]);
}

#[test]
fn what_is_not_drawn_has_no_box() {
    let Some(fonts) = stix() else { return };
    for case in [
        "<mi>a</mi><mphantom><mi id='e'>b</mi></mphantom>",
        "<mi>a</mi><mphantom id='e'><mi>b</mi></mphantom>",
        "<mi>a</mi><mphantom><mrow id='e'><mi>b</mi><mo>+</mo><mi>c</mi></mrow></mphantom>",
        "<mi>a</mi><mrow mathbackground='yellow'><mphantom><mi id='e'>b</mi></mphantom></mrow>",
        "<maction actiontype='toggle' selection='2'><mi id='e'>a</mi><mi>b</mi></maction>",
        "<semantics><mi>a</mi><annotation id='e'>a</annotation></semantics>",
        "<semantics><mi>a</mi><annotation-xml encoding='MathML-Presentation'><mi id='e'>b</mi></annotation-xml></semantics>",
        "<mi>a</mi><mspace id='e' width='1em'/><mi>b</mi>",
        "<mi>a</mi><mrow id='e'></mrow><mi>b</mi>",
        "<mi>a</mi><mo id='e'>&#x2062;</mo><mi>b</mi>",
        "<mmultiscripts><mi>x</mi><none id='e'/><mi>b</mi></mmultiscripts>",
        "<mtable><mtr id='e'><mtd><mspace width='1em'/></mtd></mtr><mtr><mtd><mi>a</mi></mtd></mtr></mtable>",
        "<mstack><mn>12</mn><msrow><none id='e'/><mn>3</mn></msrow></mstack>",
    ] {
        for width in [f64::INFINITY, 20.0] {
            let found = rows(&fonts, case, width, None);
            assert!(found.rows.iter().all(|row| boxes(row, "e").is_empty()), "{case}");
        }
    }
    // A space that is drawn, by its background, has its box.
    let space = rows(&fonts, "<mi>a</mi><mspace id='e' width='1em' height='1ex' mathbackground='yellow'/>", f64::INFINITY, None);
    assert!(near(&boxes(&space.rows[0], "e")[0], &ink(&space.rows[0].items, "yellow").unwrap()));
    // And a phantom's background is drawn, though nothing in the phantom is.
    let hidden = rows(&fonts, "<mi>a</mi><mphantom id='e' mathbackground='yellow'><mi id='f'>b</mi></mphantom>", f64::INFINITY, None);
    assert!(near(&boxes(&hidden.rows[0], "e")[0], &ink(&hidden.rows[0].items, "yellow").unwrap()));
    assert!(boxes(&hidden.rows[0], "f").is_empty());
}

#[test]
fn elementary_math_has_boxes_for_its_rows_groups_numbers_rules_and_carries() {
    let Some(fonts) = stix() else { return };
    let cases = [
        ("<mstack><mn @>123</mn><msrow><mo>+</mo><mn>45</mn></msrow><msline/><mn>168</mn></mstack>", true),
        ("<mstack><mn>123</mn><msrow @><mo>+</mo><mn>45</mn></msrow><msline/><mn>168</mn></mstack>", true),
        ("<mstack><mn>123</mn><msrow><mo @>+</mo><mn>45</mn></msrow><msline/><mn>168</mn></mstack>", true),
        ("<mstack><mn>123</mn><msrow><mo>+</mo><mn @>45</mn></msrow><msline/><mn>168</mn></mstack>", true),
        ("<mstack><mn>123</mn><msrow><mo>+</mo><mstyle @><mn>4</mn><mn>5</mn></mstyle></msrow><msline/><mn>168</mn></mstack>", true),
        ("<mstack><msgroup @><mn>123</mn><msrow><mo>+</mo><mn>45</mn></msrow></msgroup><msline/><mn>168</mn></mstack>", true),
        ("<mstack @><mn>123</mn><msrow><mo>+</mo><mn>45</mn></msrow><msline/><mn>168</mn></mstack>", true),
        ("<mstack><mscarries @><mn>1</mn><none/></mscarries><mn>58</mn><msrow><mo>+</mo><mn>45</mn></msrow></mstack>", true),
        ("<mstack><mscarries><mscarry @><mn>1</mn></mscarry><none/></mscarries><mn>58</mn><msrow><mo>+</mo><mn>45</mn></msrow></mstack>", true),
        ("<mstack><mscarries><mn @>1</mn><none/></mscarries><mn>58</mn><msrow><mo>+</mo><mn>45</mn></msrow></mstack>", true),
        ("<mlongdiv><mn @>3</mn><mn>41</mn><mn>123</mn></mlongdiv>", true),
        ("<mlongdiv><mn>3</mn><mn @>41</mn><mn>123</mn></mlongdiv>", true),
        ("<mlongdiv longdivstyle='stackedleftleft'><mn>3</mn><mn @>41</mn><mn>123</mn></mlongdiv>", true),
        ("<mlongdiv @><mn>3</mn><mn>41</mn><mn>123</mn></mlongdiv>", true),
        // Carries beside the digits they annotate are drawn on the row under their own, and a rule
        // has no background to compare with but its own.
        ("<mstack><mscarries location='nw' @><mn>1</mn><none/></mscarries><mn>58</mn><msrow><mo>+</mo><mn>45</mn></msrow></mstack>", false),
        ("<mstack><mscarries location='nw'><mscarry @><mn>1</mn></mscarry><none/></mscarries><mn>58</mn><msrow><mo>+</mo><mn>45</mn></msrow></mstack>", false),
        ("<mstack><mn>123</mn><msrow><mo>+</mo><mn>45</mn></msrow><msline @/><mn>168</mn></mstack>", false),
        ("<mstack><mn>123</mn><msgroup @><msrow><mo>+</mo><mn>45</mn></msrow><msline/></msgroup><mn>168</mn></mstack>", false),
        // One of a stack's children on its own is a stack of that child.
        ("<msrow @><mo>+</mo><mn>45</mn></msrow>", true),
        ("<msrow><mo>+</mo><mn @>45</mn></msrow>", true),
        ("<mi>a</mi><msline length='3' @/>", false),
    ];
    for (case, painted) in cases {
        if painted {
            assert_eq!(check(&fonts, case, f64::INFINITY, None), [1], "{case}");
            continue;
        }
        let stack = rows(&fonts, &case.replace('@', PLAIN), f64::INFINITY, None);
        let found = boxes(&stack.rows[0], "e");
        assert_eq!(found.len(), 1, "{case}");
        let red = ink(&stack.rows[0].items, "red").unwrap();
        assert!(contains(&found[0], &red), "{case}: {found:?} leaves out {red:?}");
        assert!(found[0].width < red.width + 25.0 && found[0].height < red.height + 25.0, "{case}: {found:?} around {red:?}");
    }
}

#[test]
fn elements_are_in_document_order_with_their_ids_and_links() {
    let Some(fonts) = stix() else { return };
    let markup = "<mrow id='all'><mi href='https://example.com/a'>a</mi><mo>+</mo>\
        <mfrac id='half' href='#half'><mn id='one'>1</mn><mn xlink:href='two' xmlns:xlink='http://www.w3.org/1999/xlink'>2</mn></mfrac>\
        <mi id=''>b</mi><mi href=''>c</mi><mi id='last'>d</mi></mrow>";
    let found = rows(&fonts, markup, f64::INFINITY, None);
    let named = |elements: &[PlacedElement]| -> Vec<(Option<String>, Option<String>)> { elements.iter().map(|element| (element.id.clone(), element.href.clone())).collect() };
    let text = |value: &str| Some(value.to_string());
    let expected = vec![
        (text("all"), None),
        (None, text("https://example.com/a")),
        (text("half"), text("#half")),
        (text("one"), None),
        (None, text("two")),
        (text("last"), None),
    ];
    assert_eq!(named(&found.rows[0].elements), expected);
    // The formula laid out as one box has the same.
    let formula = layout(&parse(format!("<math>{markup}</math>").as_bytes()).unwrap(), &fonts, &Style::new(20.0)).unwrap();
    assert_eq!(named(&formula.rows[0].elements), expected);
    for (one, other) in formula.rows[0].elements.iter().zip(&found.rows[0].elements) {
        assert!(near(&one.frame, &other.frame));
    }
    // Two elements may share an `id` or a link: each has its box.
    let twice = rows(&fonts, "<mi id='x'>a</mi><mo>+</mo><mi id='x'>b</mi>", f64::INFINITY, None);
    let found = boxes(&twice.rows[0], "x");
    assert!(found.len() == 2 && found[0].max_x() < found[1].x, "{found:?}");
}

/// A row's drawing: every item with where it is drawn.
fn drawing(row: &Row) -> Vec<(Item, Point)> {
    let mut commands = Vec::new();
    flatten(&row.items, Point::new(0.0, 0.0), &mut commands);
    commands.into_iter().map(|command| (command.item.clone(), command.origin)).collect()
}

#[test]
fn marking_elements_changes_no_layout_and_no_drawing() {
    let Some(fonts) = stix() else { return };
    let cases = [
        format!("<mi>x</mi><mo>=</mo><mrow @>{SUM}</mrow><mo>+</mo><msup><mi>y</mi><mn @>2</mn></msup>"),
        format!("<mfrac @><mrow @>{SUM}<mo>+</mo>{SUM}</mrow><mi @>z</mi></mfrac>"),
        format!("<mrow mathbackground='silver' @><mi @>y</mi><mrow @>{SUM}</mrow><mi>z</mi></mrow>"),
        "<mtable @><mtr @><mtd @><mi @>a</mi><maligngroup/><mo>=</mo><mi>b</mi></mtd></mtr><mtr><mtd><mi>a</mi><mi @>a</mi><maligngroup/><mo>=</mo><mi>c</mi></mtd></mtr></mtable>".to_string(),
        "<mi>a</mi><mo @ linebreak='newline' linebreakstyle='duplicate'>+</mo><mi>b</mi><mo @ linebreakmultchar='&#xD7;'>&#x2062;</mo><mi>c</mi>".to_string(),
        "<mi>a</mi><msub @><mo @ linebreakmultchar='&#xD7;' linebreakstyle='duplicate'>&#x2062;</mo><mi @>b</mi></msub><mi>c</mi>".to_string(),
        "<mstack @><mscarries @ location='nw'><mscarry @><mn>1</mn></mscarry><none/></mscarries><mn @>58</mn><msgroup @><msrow @><mo>+</mo><mn>45</mn></msrow><msline @/></msgroup></mstack>".to_string(),
        format!("<mrow dir='rtl' @>{SUM}<msqrt @><mi @>x</mi></msqrt><mphantom @><mi @>p</mi></mphantom></mrow>"),
    ];
    for case in &cases {
        for (width, first) in [(f64::INFINITY, None), (80.0, None), (80.0, Some(30.0)), (0.0, None)] {
            let marked = rows(&fonts, &case.replace('@', "id='e' href='#e' mathcolor='red'"), width, first);
            let bare = rows(&fonts, &case.replace('@', UNMARKED), width, first);
            assert_eq!(marked.rows.len(), bare.rows.len(), "{case} at {width}");
            assert_eq!((marked.width, marked.ascent, marked.descent, marked.widest_unbreakable_width), (bare.width, bare.ascent, bare.descent, bare.widest_unbreakable_width), "{case} at {width}");
            for (a, b) in marked.rows.iter().zip(&bare.rows) {
                assert_eq!((a.origin, a.width, a.ascent, a.descent), (b.origin, b.width, b.ascent, b.descent), "{case} at {width}");
                assert_eq!(drawing(a), drawing(b), "{case} at {width}");
                // A formula with no marked element has no boxes.
                assert!(b.elements.is_empty());
            }
            assert!(marked.rows.iter().any(|row| !row.elements.is_empty()), "{case} at {width}");
        }
    }
}
