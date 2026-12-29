//! `menclose`'s lines over and under its content: `top` or `bottom` alone as the bar of `mover` or
//! `munder`, and as sides of a frame, closed where an upright side meets them and short where none does.
//! And the room between the frame of an `merror` and its content.

mod common;

use common::drawn::{Drawn, EM, Part, Setting, near};
use math_motif::geometry::{Point, Rect};

/// How far a line stops short of a free end.
const INSET: f64 = 0.04 * EM;

const CONTENTS: [&str; 12] = [
    "<mi>x</mi>",
    "<mi>f</mi>",
    "<mi>i</mi>",
    "<mn>10</mn>",
    "<mi>A</mi><mi>B</mi>",
    "<mi>p</mi><mo>+</mo><mi>q</mi>",
    "<mo>−</mo><mi>x</mi>",
    "<msup><mi>x</mi><mn>2</mn></msup>",
    "<mfrac><mi>a</mi><mi>b</mi></mfrac>",
    "<mtext>two words</mtext>",
    "<mspace width='1em'/>",
    "",
];

fn enclosed(notation: &str, content: &str) -> String {
    format!("<menclose notation='{notation}'>{content}</menclose>")
}

fn barred(over: bool, content: &str) -> String {
    if over { format!("<mover><mrow>{content}</mrow><mo>¯</mo></mover>") } else { format!("<munder><mrow>{content}</mrow><mo>_</mo></munder>") }
}

/// `count` terms, a sum that breaks at each operator.
fn sum(count: usize) -> String {
    (1..=count).map(|term| format!("<msub><mi>a</mi><mn>{term}</mn></msub>")).collect::<Vec<_>>().join("<mo>+</mo>")
}

#[test]
fn a_line_alone_is_the_bar_of_mover_or_munder() {
    let Some(setting) = Setting::stix() else { return };
    for setting in [setting.clone(), setting.in_display()] {
        for (notation, over) in [("top", true), ("bottom", false), (" top\n top", true), ("no-such-notation bottom", false)] {
            for content in CONTENTS {
                let (line, bar) = (enclosed(notation, content), barred(over, content));
                // Alone, with scripts, among its neighbors, under another line, and where it stretches.
                for place in [
                    "@",
                    "<msubsup>@<mi>i</mi><mn>2</mn></msubsup>",
                    "<msup>@<mn>2</mn></msup>",
                    "<mi>a</mi>@@<mo>+</mo>@",
                    "<mfrac>@@</mfrac>",
                    "<msqrt>@</msqrt>",
                    "<mover>@<mo>^</mo></mover>",
                    "<mstyle mathcolor='red' mathsize='150%'>@</mstyle>",
                    "<mstack><mscarries>@</mscarries><mn>52</mn></mstack>",
                ] {
                    for direction in ["", "dir='rtl'"] {
                        let [line, bar] = [&line, &bar].map(|part| setting.try_part_in(direction, &place.replace('@', part)).unwrap());
                        assert_eq!(line, bar, "{notation:?} {place} {direction} {content}");
                    }
                }
            }
        }
    }
}

#[test]
fn a_line_alone_takes_the_color_and_the_background_of_its_element() {
    let Some(setting) = Setting::stix() else { return };
    let line = setting.part("<menclose notation='top' mathcolor='red' mathbackground='blue'><mi>x</mi></menclose>");
    assert_eq!(line, setting.part("<mover mathcolor='red' mathbackground='blue'><mi>x</mi><mo>¯</mo></mover>"));
    assert_eq!(line.colored("blue").len(), 1);
}

/// An enclosure is no embellished operator (MathML 3, 3.2.5.7.3), so what surrounds it does not
/// space it as one or set limits on it, and the bar is over an operator as it is over a letter.
#[test]
fn an_operator_under_a_line_is_none_outside_it() {
    let Some(setting) = Setting::stix() else { return };
    let width = |body: &str| setting.part(body).width;
    for notation in ["top", "bottom"] {
        for operator in ["+", "=", "→", "∑", "("] {
            let line = enclosed(notation, &format!("<mo>{operator}</mo>"));
            let apart = 2.0 * width("<mi>a</mi>") + width(&line);
            near(width(&format!("<mi>a</mi>{line}<mi>a</mi>")), apart, 1e-6, &line);
            near(width(&line), width(&format!("<mo>{operator}</mo>")), 1e-6, &line);
            let part = setting.part(&line);
            let [bar] = part.paths()[..] else { panic!("{line}: {part:?}") };
            let bar = bar.bounds().unwrap();
            assert!(bar.x > 0.0 && bar.max_x() < part.width, "{line}: {bar:?}");
        }
    }
}

#[test]
fn lines_over_neighbors_stay_apart() {
    let Some(setting) = Setting::stix() else { return };
    for notation in ["top", "bottom", "top bottom"] {
        for (first, second) in [("A", "B"), ("x", "y"), ("i", "l")] {
            let part = setting.part(&[first, second].map(|letter| enclosed(notation, &format!("<mi>{letter}</mi>"))).concat());
            // The ink of each line, with the round ends of a stroked one.
            let mut ends: Vec<(f64, f64)> = part
                .items
                .iter()
                .filter_map(|item| match item {
                    Drawn::Path { path, line_width, .. } => path.bounds().map(|line| (line.x - line_width / 2.0, line.max_x() + line_width / 2.0)),
                    _ => None,
                })
                .collect();
            ends.sort_by(|a, b| a.0.total_cmp(&b.0));
            let [first, second] = ends[..] else { panic!("{notation}: {ends:?}") };
            near(second.0 - first.1, 2.0 * INSET, 0.05, notation);
        }
    }
}

/// The straight lines of `notation`, each from its left or lower end, and the box they are in.
fn sides(setting: &Setting, notation: &str, direction: &str) -> (Vec<(Point, Point)>, f64) {
    let part = setting.try_part_in(direction, &enclosed(notation, "<mspace width='2em' height='1em' depth='0.5em'/>")).unwrap();
    let Some(Drawn::Path { line_width, .. }) = part.items.iter().find(|item| matches!(item, Drawn::Path { .. })) else { panic!("{notation}") };
    let half = line_width / 2.0;
    let mut lines: Vec<_> = part.segments().into_iter().map(|(a, b)| if (a.x, a.y) <= (b.x, b.y) { (a, b) } else { (b, a) }).collect();
    for (from, to) in &mut lines {
        // The ink of the round ends reaches half a stroke further.
        if from.y == to.y {
            (from.x, to.x) = (from.x - half, to.x + half);
        }
    }
    (lines, part.width)
}

#[test]
fn a_line_is_short_where_no_side_meets_it_and_closed_where_one_does() {
    let Some(setting) = Setting::stix() else { return };
    // Whether the lines over and under the content reach the left and the right edge of the box.
    let cases = [
        ("top bottom", "", (false, false)),
        ("left top", "", (true, false)),
        ("left bottom", "", (true, false)),
        ("top right", "", (false, true)),
        ("left top bottom", "", (true, false)),
        ("top bottom right", "", (false, true)),
        ("left right top bottom", "", (true, true)),
        ("left right top", "", (true, true)),
        ("box top", "", (true, true)),
        ("top updiagonalstrike", "", (false, false)),
        ("top verticalstrike", "", (false, false)),
        ("left top", "dir='rtl'", (true, false)),
        // Sides that a notation draws itself count, and its line is short with the others.
        ("actuarial bottom", "", (false, true)),
        ("actuarial bottom", "dir='rtl'", (true, false)),
        ("madruwb top", "", (false, true)),
        ("longdiv bottom", "", (true, false)),
        ("longdiv bottom", "dir='rtl'", (false, true)),
        ("longdiv right bottom", "", (true, true)),
        // Alone, or without `top` or `bottom`, those keep their look.
        ("actuarial", "", (true, true)),
        ("madruwb", "", (true, true)),
        ("longdiv", "", (true, true)),
        ("actuarial left", "", (true, true)),
        ("actuarial updiagonalstrike", "", (true, true)),
    ];
    for (notation, direction, (left, right)) in cases {
        let (lines, width) = sides(&setting, notation, direction);
        let level: Vec<_> = lines.iter().filter(|(from, to)| (from.y - to.y).abs() < 1e-9).collect();
        assert!(!level.is_empty(), "{notation}");
        for (from, to) in level {
            // `top` with `box` draws its line on the frame's.
            near(from.x, if left { 0.0 } else { INSET }, 1e-6, &format!("{notation} {direction} left"));
            near(to.x, if right { width } else { width - INSET }, 1e-6, &format!("{notation} {direction} right"));
        }
    }
}

#[test]
fn sides_in_combination_pad_like_a_box() {
    let Some(setting) = Setting::stix() else { return };
    for content in CONTENTS {
        let frame = setting.part(&enclosed("box", content));
        for notation in ["top bottom", "left top bottom", "top bottom right", "left", "right"] {
            let part = setting.part(&enclosed(notation, content));
            assert_eq!((part.width, part.ascent, part.descent), (frame.width, frame.ascent, frame.descent), "{notation} {content}");
        }
    }
}

#[test]
fn a_wide_sum_under_a_line_has_one_on_every_row() {
    let Some(setting) = Setting::stix() else { return };
    for (notation, over) in [("top", true), ("bottom", false)] {
        for direction in ["", "dir='rtl'"] {
            for place in ["@", "@<mo>=</mo><mi>s</mi>", "<mfrac>@<mi>n</mi></mfrac>", "<msqrt>@</msqrt>", "<msup>@<mn>2</mn></msup>", "<mrow dir='rtl'>@</mrow>"] {
                let at = |part: &str| setting.try_formula_in(direction, &place.replace('@', part), 160.0).unwrap();
                let line = at(&enclosed(notation, &sum(12)));
                assert_eq!(line, at(&barred(over, &sum(12))), "{notation} {direction} {place}");
                assert!(line.width <= 160.001, "{notation} {direction} {place}: {}", line.width);
            }
            let rows = setting.try_formula_in(direction, &enclosed(notation, &sum(12)), 160.0).unwrap().rows;
            assert!(rows.len() > 2);
            for row in rows {
                let [bar] = row.part.paths()[..] else { panic!("{:?}", row.part) };
                near(bar.bounds().unwrap().width, row.part.width - 2.0 * INSET, 0.5, notation);
            }
        }
    }
}

#[test]
fn a_wide_sum_between_two_lines_stacks_inside_them() {
    let Some(setting) = Setting::stix() else { return };
    let formula = setting.formula_at(&enclosed("top bottom", &sum(12)), 160.0);
    assert!(formula.rows.len() == 1 && formula.width <= 160.001, "{formula:?}");
    assert_eq!(formula.drawn().segments().len(), 2);
}

#[test]
fn lines_in_one_another_take_what_bars_do() {
    let Some(setting) = Setting::stix() else { return };
    for count in [1, 6, 20] {
        let nested = |open: &str, close: &str| format!("{}<mrow>{}</mrow>{}", open.repeat(count), sum(12), close.repeat(count));
        let (line, bar) = (nested("<menclose notation='top'>", "</menclose>"), nested("<mover>", "<mo>¯</mo></mover>"));
        for width in [f64::INFINITY, 100.0] {
            let formula = setting.formula_at(&line, width);
            assert_eq!(formula, setting.formula_at(&bar, width), "{count} {width}");
            assert!(formula.width <= width + 1e-3, "{count}: {}", formula.width);
        }
    }
}

/// The least room between the content and the inside of an `merror`'s frame.
const ERROR_ROOM: f64 = 0.15 * EM;

/// The frame of each `merror` of `part`, from the outside in, as the box inside its line and the line's thickness.
fn error_frames(part: &Part) -> Vec<(Rect, f64)> {
    let mut frames: Vec<_> = part
        .items
        .iter()
        .filter_map(|item| match item {
            Drawn::Path { path, line_width, color, .. } if color.red > 0.8 && color.green == 0.0 => {
                let (middle, half) = (path.bounds().unwrap(), line_width / 2.0);
                Some((Rect::new(middle.x + half, middle.y + half, middle.width - line_width, middle.height - line_width), *line_width))
            }
            _ => None,
        })
        .collect();
    frames.sort_by(|a, b| b.0.width.total_cmp(&a.0.width));
    frames
}

/// Checks that `ink` has `room` to `frame` above and below, and half of it at the sides, where the ink of a
/// slanted letter such as A may pass the letter's box.
#[track_caller]
fn assert_inside(ink: Rect, frame: Rect, room: f64, what: &str) {
    let sides = [ink.x - frame.x, frame.max_x() - ink.max_x()];
    let ends = [ink.y - frame.y, frame.max_y() - ink.max_y()];
    assert!(sides.iter().all(|&found| found > room / 2.0) && ends.iter().all(|&found| found > room - 1e-6), "{what}: {sides:?} {ends:?}");
}

#[test]
fn the_frame_of_an_error_is_clear_of_its_content() {
    let Some(setting) = Setting::stix() else { return };
    let more = [
        "<mfrac><mn>1</mn><mn>2</mn></mfrac>",
        "<mfrac><mi>a</mi><mrow><mi>b</mi><mo>+</mo><mi>c</mi></mrow></mfrac>",
        "<msqrt><mi>x</mi></msqrt>",
        "<mroot><mi>x</mi><mn>3</mn></mroot>",
        "<msubsup><mi>f</mi><mi>j</mi><mi>f</mi></msubsup>",
        "<mi>j</mi>",
    ];
    for content in CONTENTS.iter().filter(|content| !content.is_empty() && !content.contains("mspace")).chain(&more) {
        for direction in ["", "dir='rtl'"] {
            let part = setting.try_part_in(direction, &format!("<merror>{content}</merror>")).unwrap();
            let [(frame, _)] = error_frames(&part)[..] else { panic!("{content}: {part:?}") };
            assert_inside(part.inks().black.unwrap(), frame, ERROR_ROOM, content);
        }
    }
    // One within another, and one in a script, whose room is of its own size.
    let part = setting.part("<merror><merror><mi>x</mi></merror></merror>");
    let [(outer, _), (inner, line)] = error_frames(&part)[..] else { panic!("{part:?}") };
    assert_inside(Rect::new(inner.x - line, inner.y - line, inner.width + 2.0 * line, inner.height + 2.0 * line), outer, ERROR_ROOM, "nested");
    let part = setting.part("<msup><mi>x</mi><merror><mspace width='1em' height='1em'/></merror></msup>");
    let [(frame, _)] = error_frames(&part)[..] else { panic!("{part:?}") };
    let em = 0.7 * EM;
    near(frame.width, em + 0.3 * em, 1e-6, "in a script");
    near(frame.height, em + 0.3 * em, 1e-6, "in a script");
    // An empty one is a square of the room alone.
    let part = setting.part("<merror/>");
    let [(frame, _)] = error_frames(&part)[..] else { panic!("{part:?}") };
    near(frame.width, 2.0 * ERROR_ROOM, 1e-6, "empty");
    near(frame.height, 2.0 * ERROR_ROOM, 1e-6, "empty");
}

#[test]
fn the_frame_of_an_error_has_the_same_room_on_each_row() {
    let Some(setting) = Setting::stix() else { return };
    let formula = setting.formula_at(&format!("<merror>{}</merror>", sum(8)), 90.0);
    assert!(formula.rows.len() > 2);
    for row in &formula.rows {
        let [(frame, line)] = error_frames(&row.part)[..] else { panic!("{row:?}") };
        near(frame.x, line, 1e-6, "the line is inside the box");
        near(row.part.width, frame.width + 2.0 * line, 1e-6, "the line is inside the box");
        assert_inside(row.part.inks().black.unwrap(), frame, ERROR_ROOM, "a row");
    }
}
