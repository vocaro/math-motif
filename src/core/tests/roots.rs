//! Where a root's index goes, and how its sign joins its bar.

mod common;

use std::sync::Arc;

use math_motif::display::{DisplayList, DrawCommand, Item, flatten};
use math_motif::font::{Face, FontStack};
use math_motif::geometry::{Path, PathElement, Point, Rect};
use math_motif::layout::{Style, layout};
use math_motif::mathml::parse;

fn stix() -> Option<FontStack> {
    let data = common::read_system_font("Supplemental/STIXTwoMath.otf")?;
    Some(FontStack::new(Arc::new(Face::new(Arc::from(data), 0, &[])?)))
}

fn lay_out(fonts: &FontStack, markup: &str) -> DisplayList {
    layout(&parse(markup.as_bytes()).unwrap(), fonts, &Style::new(100.0)).unwrap()
}

/// The first path drawn, which is the outermost sign's in a formula whose parts are glyphs, where it is
/// drawn, and the ink of the first run, which is the index's.
fn sign_and_index(formula: &DisplayList) -> (Path, Rect) {
    let mut commands: Vec<DrawCommand> = Vec::new();
    flatten(&formula.rows[0].items, Point::new(0.0, 0.0), &mut commands);
    let mut sign = None;
    let mut index: Option<Rect> = None;
    for command in commands {
        match command.item {
            Item::Path { path, .. } if sign.is_none() => {
                sign = Some(path.transformed(&math_motif::geometry::Affine::translation(command.origin.x, command.origin.y)));
            }
            // The index is drawn before the sign.
            Item::Glyphs(run) if sign.is_none() => {
                let ink = run.ink.offset(command.origin.x, command.origin.y);
                index = Some(index.map_or(ink, |index| index.union(&ink)));
            }
            _ => {}
        }
    }
    (sign.expect("a sign"), index.unwrap_or_default())
}

/// The path's points; STIX's signs have no curves.
fn points(path: &Path) -> Vec<Point> {
    path.elements.iter().filter_map(|element| match *element {
        PathElement::MoveTo(p) | PathElement::LineTo(p) => Some(p),
        _ => None,
    }).collect()
}

/// Whether the point is in the path, by the nonzero rule.
fn is_filled(path: &Path, at: Point) -> bool {
    let (mut winding, mut start, mut current) = (0, Point::default(), Point::default());
    let mut cross = |a: Point, b: Point| {
        if (a.y <= at.y) != (b.y <= at.y) && a.x + (at.y - a.y) / (b.y - a.y) * (b.x - a.x) > at.x {
            winding += if b.y > a.y { 1 } else { -1 };
        }
    };
    for element in &path.elements {
        match *element {
            PathElement::MoveTo(p) => (start, current) = (p, p),
            PathElement::LineTo(p) => {
                cross(current, p);
                current = p;
            }
            PathElement::Close => {
                cross(current, start);
                current = start;
            }
            _ => panic!("STIX's signs have no curves"),
        }
    }
    winding != 0
}

const RADICANDS: [&str; 4] = [
    "<mi>x</mi>",
    "<mfrac><mi>a</mi><mi>b</mi></mfrac>",
    "<mfrac><mfrac><mi>a</mi><mi>b</mi></mfrac><mfrac><mi>c</mi><mi>d</mi></mfrac></mfrac>",
    // An assembled sign.
    "<mspace width='1em' height='6em' depth='5em'/>",
];

#[test]
fn an_index_is_over_the_tail_and_clear_of_the_sign() {
    let Some(fonts) = stix() else { return };
    for radicand in RADICANDS {
        for index in ["<mn>3</mn>", "<mi>n</mi>", "<mn>12</mn>", "<mrow><mi>n</mi><mo>+</mo><mn>1</mn></mrow>"] {
            for dir in ["ltr", "rtl"] {
                let name = format!("{index} {radicand} {dir}");
                let formula = lay_out(&fonts, &format!("<math dir='{dir}'><mroot>{radicand}{index}</mroot></math>"));
                let (sign, ink) = sign_and_index(&formula);
                // A grid over the index, with 2 units of an em around it.
                for column in 0..=40 {
                    for row in 0..=40 {
                        let at = Point::new(ink.x - 2.0 + (ink.width + 4.0) * column as f64 / 40.0, ink.y - 1.0 + (ink.height + 2.0) * row as f64 / 40.0);
                        assert!(!is_filled(&sign, at), "{name}: the sign meets the index at {at:?}, {ink:?}");
                    }
                }
                // Its near end is well past the tail, over the gap, and it stays inside the box.
                let bounds = sign.bounds().unwrap();
                let reach = if dir == "rtl" { bounds.max_x() - ink.x } else { ink.max_x() - bounds.x };
                assert!(reach > 40.0, "{name}: {reach} of {ink:?}");
                assert!(ink.x >= -0.01 && ink.max_x() <= formula.rows[0].width + 0.01, "{name}: {ink:?}");
                assert!(ink.max_y() <= formula.rows[0].ascent + 0.01, "{name}");
            }
        }
    }
}

#[test]
fn an_index_is_as_close_to_the_tail_at_every_size() {
    let Some(fonts) = stix() else { return };
    for index in ["<mn>3</mn>", "<mi>n</mi>", "<mrow><mi>n</mi><mo>+</mo><mn>1</mn></mrow>"] {
        let measured = RADICANDS.map(|radicand| {
            let (sign, ink) = sign_and_index(&lay_out(&fonts, &format!("<math><mroot>{radicand}{index}</mroot></math>")));
            let tail = points(&sign).into_iter().filter(|p| p.x < ink.max_x() && p.y <= ink.y).map(|p| p.y).fold(f64::MIN, f64::max);
            ink.y - tail
        });
        assert!(measured.iter().all(|gap| (gap - measured[0]).abs() <= 0.1), "{index}: {measured:?}");
    }
}

/// An index is as far from the end of the tail as from the upstroke where the two are closest, whatever the
/// shape of its last character, or a bar's thickness from the upstroke in a gap too narrow for that.
#[test]
fn every_index_is_in_the_middle_of_the_gap() {
    let data = common::read_system_font("Supplemental/STIXTwoMath.otf");
    let (Some(fonts), Some(data)) = (stix(), data) else { return };
    let face = Face::new(Arc::from(data), 0, &[]).unwrap();
    let mut centered = 0;
    for radicand in RADICANDS {
        for index in ["<mn>2</mn>", "<mn>3</mn>", "<mn>4</mn>", "<mn>7</mn>", "<mi>n</mi>", "<mi>k</mi>"] {
            let formula = lay_out(&fonts, &format!("<math><mroot>{radicand}{index}</mroot></math>"));
            let mut commands: Vec<DrawCommand> = Vec::new();
            flatten(&formula.rows[0].items, Point::new(0.0, 0.0), &mut commands);
            let (sign, ink) = sign_and_index(&formula);
            let command = &commands[0];
            let Item::Glyphs(run) = command.item else { panic!("the index is drawn first") };
            let scale = run.size / face.units_per_em();
            let outline = face.outline(run.glyphs[0]).unwrap();
            // The ends of its lines and curves are enough to find the closest place to within a point.
            let closest = outline.elements.iter().filter_map(|element| match *element {
                PathElement::MoveTo(p) | PathElement::LineTo(p) | PathElement::QuadTo(_, p) | PathElement::CurveTo(_, _, p) => Some(p),
                PathElement::Close => None,
            }).filter_map(|p| {
                let at = Point::new(command.origin.x + run.positions[0].x + p.x * scale, command.origin.y + run.positions[0].y + p.y * scale);
                (0..2000).map(|step| step as f64 * 0.05).find(|across| is_filled(&sign, Point::new(at.x + across, at.y)))
            }).fold(f64::MAX, f64::min);
            let below: Vec<Point> = points(&sign).into_iter().filter(|p| p.x < ink.max_x() && p.y <= ink.y).collect();
            let top = below.iter().map(|p| p.y).fold(f64::MIN, f64::max);
            let end = below.iter().filter(|p| (p.y - top).abs() < 0.001).map(|p| p.x).fold(f64::MIN, f64::max);
            let from_tail = ink.x - end;
            if from_tail > 6.8 {
                centered += 1;
                assert!((closest - from_tail).abs() < 1.0, "{index} {radicand}: {closest} from the upstroke, {from_tail} from the tail");
            } else {
                assert!((closest - 6.8).abs() < 1.0, "{index} {radicand}: {closest}");
            }
        }
    }
    assert!(centered >= 12, "{centered}");
}

#[test]
fn a_short_index_adds_no_width_and_a_long_one_moves_the_sign() {
    let Some(fonts) = stix() else { return };
    let width = |body: &str| lay_out(&fonts, &format!("<math>{body}</math>")).rows[0].width;
    let square = width("<msqrt><mi>x</mi></msqrt>");
    assert!((width("<mroot><mi>x</mi><mn>3</mn></mroot>") - square).abs() < 0.001);
    assert!(width("<mroot><mi>x</mi><mrow><mi>n</mi><mo>+</mo><mn>1</mn></mrow></mroot>") > square + 50.0);
}

#[test]
fn a_sign_and_its_bar_are_one_shape() {
    let Some(fonts) = stix() else { return };
    for radicand in RADICANDS {
        for dir in ["ltr", "rtl"] {
            let name = format!("{radicand} {dir}");
            let formula = lay_out(&fonts, &format!("<math dir='{dir}'><msqrt>{radicand}</msqrt></math>"));
            let (sign, _) = sign_and_index(&formula);
            let bounds = sign.bounds().unwrap();
            assert!((bounds.width - formula.rows[0].width).abs() < 10.0, "{name}: {bounds:?} {}", formula.rows[0].width);
            // Along the middle of the bar there is no gap, and along its edges no step.
            let corner = points(&sign).into_iter().filter(|p| (p.y - bounds.max_y()).abs() < 0.001).map(|p| p.x);
            let (left, right) = corner.fold((f64::MAX, f64::MIN), |(left, right), x| (left.min(x), right.max(x)));
            for step in 1..200 {
                let x = left + (right - left) * step as f64 / 200.0;
                assert!(is_filled(&sign, Point::new(x, bounds.max_y() - 0.01)), "{name}: a step at {x}");
                assert!(!is_filled(&sign, Point::new(x, bounds.max_y() + 0.01)), "{name}: a step at {x}");
                assert!(is_filled(&sign, Point::new(x, bounds.max_y() - 3.4)), "{name}: a gap at {x}");
            }
        }
    }
}

/// A font without a MATH table has a stroked sign, whose stroke goes on as the bar.
#[test]
fn a_drawn_sign_goes_on_as_its_bar() {
    let data = std::fs::read(common::repository().join("tests/fixtures/ExternalFixtures/fonts/Ahem.ttf")).unwrap();
    let fonts = FontStack::new(Arc::new(Face::new(Arc::from(data), 0, &[]).unwrap()));
    for dir in ["ltr", "rtl"] {
        let formula = lay_out(&fonts, &format!("<math dir='{dir}'><mroot><mi>x</mi><mn>3</mn></mroot></math>"));
        let mut commands = Vec::new();
        flatten(&formula.rows[0].items, Point::new(0.0, 0.0), &mut commands);
        assert!(!commands.iter().any(|command| matches!(command.item, Item::Rect(..))), "{dir}: a bar of its own");
        let (path, half) = commands.iter().find_map(|command| match command.item {
            Item::Path { path, line_width, fill: false, .. } => Some((path.transformed(&math_motif::geometry::Affine::translation(command.origin.x, command.origin.y)), line_width / 2.0)),
            _ => None,
        }).expect("a stroked sign");
        let bounds = path.bounds().unwrap();
        let end = if dir == "rtl" { bounds.x - half } else { formula.rows[0].width - bounds.max_x() - half };
        assert!(end.abs() < 0.001, "{dir}: the bar ends {end} from the box");
    }
}
