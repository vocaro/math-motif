//! Ink that has to stay apart: a beveled fraction's slash and its parts, and a base and the script on
//! its left.

mod common;

use std::sync::Arc;

use math_motif::display::{DrawCommand, Item, flatten};
use math_motif::font::{Face, FontStack};
use math_motif::geometry::{Affine, Path, PathElement, Point};
use math_motif::layout::{Style, layout};
use math_motif::mathml::parse;

fn stix() -> Option<(FontStack, Arc<Face>)> {
    let data = common::read_system_font("Supplemental/STIXTwoMath.otf")?;
    let face = Arc::new(Face::new(Arc::from(data), 0, &[])?);
    Some((FontStack::new(face.clone()), face))
}

/// The lines of a path, with each curve as several.
fn lines(path: &Path) -> Vec<(Point, Point)> {
    let mut lines = Vec::new();
    let (mut start, mut current) = (Point::default(), Point::default());
    for element in &path.elements {
        let (c0, c1, end) = match *element {
            PathElement::MoveTo(p) => {
                (start, current) = (p, p);
                continue;
            }
            PathElement::LineTo(p) => (current, p, p),
            PathElement::Close => (current, start, start),
            PathElement::QuadTo(c, p) => {
                let toward = |from: Point| Point::new(from.x + (c.x - from.x) * 2.0 / 3.0, from.y + (c.y - from.y) * 2.0 / 3.0);
                (toward(current), toward(p), p)
            }
            PathElement::CurveTo(c0, c1, p) => (c0, c1, p),
        };
        let from = current;
        for step in 1..=16 {
            let t = step as f64 / 16.0;
            let u = 1.0 - t;
            let at = |a: f64, b: f64, c: f64, d: f64| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d;
            let next = Point::new(at(from.x, c0.x, c1.x, end.x), at(from.y, c0.y, c1.y, end.y));
            lines.push((current, next));
            current = next;
        }
    }
    lines
}

/// The outlines of the glyphs a formula draws at 100 points, a run each, in drawing order, and its width.
fn drawn(fonts: &FontStack, face: &Face, markup: &str) -> (Vec<Vec<(Point, Point)>>, f64) {
    let formula = layout(&parse(markup.as_bytes()).unwrap(), fonts, &Style::new(100.0)).unwrap();
    let mut commands: Vec<DrawCommand> = Vec::new();
    flatten(&formula.root.items, Point::new(0.0, 0.0), &mut commands);
    let runs = commands.iter().filter_map(|command| {
        let Item::Glyphs(run) = command.item else { return None };
        let scale = run.size / face.units_per_em();
        Some(run.glyphs.iter().zip(&run.positions).flat_map(|(&glyph, at)| {
            let mut to = Affine { a: scale, b: 0.0, c: 0.0, d: scale, tx: at.x, ty: at.y };
            if let Some(width) = run.reflection_width {
                to = to.then(&Affine { a: -1.0, b: 0.0, c: 0.0, d: 1.0, tx: width, ty: 0.0 });
            }
            let outline = face.outline(glyph).expect("an outline");
            lines(&outline.transformed(&to.then(&Affine::translation(command.origin.x, command.origin.y))))
        }).collect())
    });
    (runs.collect(), formula.root.width)
}

/// The least distance along any level line from the ink of `left` to that of `right`, which is negative
/// where they cross; `None` where no height has both.
fn gap(left: &[(Point, Point)], right: &[(Point, Point)]) -> Option<f64> {
    let crossings = |lines: &[(Point, Point)], y: f64| -> Vec<f64> {
        lines.iter().filter(|(a, b)| (a.y <= y) != (b.y <= y)).map(|(a, b)| a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x)).collect()
    };
    (-1600..1600)
        .filter_map(|step| {
            let y = f64::from(step) / 4.0 + 0.01;
            let (left, right) = (crossings(left, y), crossings(right, y));
            (!left.is_empty() && !right.is_empty())
                .then(|| right.iter().copied().fold(f64::MAX, f64::min) - left.iter().copied().fold(f64::MIN, f64::max))
        })
        .reduce(f64::min)
}

fn table(rows: &[&str]) -> String {
    format!("<mtable>{}</mtable>", rows.iter().map(|row| format!("<mtr><mtd>{row}</mtd></mtr>")).collect::<String>())
}

fn beveled(dir: &str, numerator: &str, denominator: &str) -> String {
    format!("<math display='block' dir='{dir}'><mfrac bevelled='true'>{numerator}{denominator}</mfrac></math>")
}

#[test]
fn a_slash_is_clear_of_both_parts() {
    let Some((fonts, face)) = stix() else { return };
    let parts = [
        "<mi>x</mi>".to_string(),
        "<mi>f</mi>".to_string(),
        "<mi>j</mi>".to_string(),
        "<mn>8</mn>".to_string(),
        table(&["<mi>f</mi>", "<mi>j</mi>"]),
        table(&["<mi>M</mi>", "<mi>M</mi>"]),
        table(&["<mn>1</mn>", "<mn>888</mn>"]),
        table(&["<mi>x</mi>", "<mi>j</mi>", "<mi>f</mi>", "<mi>j</mi>"]),
    ];
    for dir in ["ltr", "rtl"] {
        for (index, numerator) in parts.iter().enumerate() {
            for denominator in &parts {
                let (runs, _) = drawn(&fonts, &face, &beveled(dir, numerator, denominator));
                // The slash is drawn between the parts.
                let slash = if index < 4 { 1 } else { numerator.matches("<mtr>").count() };
                for (other, run) in runs.iter().enumerate().filter(|&(other, _)| other != slash) {
                    let is_left = (other < slash) == (dir == "ltr");
                    let gap = if is_left { gap(run, &runs[slash]) } else { gap(&runs[slash], run) };
                    assert!(gap.is_none_or(|gap| gap > 1.0), "{dir} {numerator} / {denominator}: {gap:?} from run {other}");
                }
            }
        }
    }
}

#[test]
fn a_slash_that_is_clear_stays_in_place() {
    let Some((fonts, face)) = stix() else { return };
    let width = |dir: &str, numerator: &str| drawn(&fonts, &face, &beveled(dir, numerator, "<mi>x</mi>")).1;
    // Left to right, the slant of the letters already keeps them clear, and nothing moves.
    let tall = table(&["<mi>f</mi>", "<mi>j</mi>"]);
    assert!((width("ltr", &tall) - 201.1).abs() < 0.01, "{}", width("ltr", &tall));
    assert!(width("rtl", &tall) > width("ltr", &tall) + 5.0);
    assert!((width("rtl", "<mi>x</mi>") - width("ltr", "<mi>x</mi>")).abs() < 0.01);
}

#[test]
fn a_script_on_the_left_is_clear_of_its_base() {
    let Some((fonts, face)) = stix() else { return };
    let scripts = [
        "<mi>f</mi>",
        "<msup><mi>f</mi><mi>j</mi></msup>",
        "<msub><mi>f</mi><mi>j</mi></msub>",
        "<mrow><mi>f</mi><mi>j</mi></mrow>",
        "<mrow><mo>(</mo><mi>f</mi><mo>)</mo></mrow>",
    ];
    for base in ["A", "M", "X", "f", "j"] {
        for script in scripts {
            for (name, form) in [
                ("sub", format!("<math dir='rtl'><msub><mi>{base}</mi>{script}</msub></math>")),
                ("sup", format!("<math dir='rtl'><msup><mi>{base}</mi>{script}</msup></math>")),
                ("presub", format!("<math><mmultiscripts><mi>{base}</mi><mprescripts/>{script}<none/></mmultiscripts></math>")),
            ] {
                let (runs, _) = drawn(&fonts, &face, &form);
                let at = if name == "presub" { runs.len() - 1 } else { 0 };
                for (other, run) in runs.iter().enumerate().filter(|&(other, _)| other != at) {
                    let gap = gap(run, &runs[at]);
                    assert!(gap.is_none_or(|gap| gap > 0.5), "{name} {base} {script}: {gap:?} from run {other}");
                }
            }
        }
    }
}

/// A script's background may reach under its base, and moves nothing.
#[test]
fn a_background_is_no_ink_to_clear() {
    let Some((fonts, face)) = stix() else { return };
    let width = |attribute: &str| {
        let script = format!("<mrow {attribute}><mi>x</mi><mi>x</mi></mrow>");
        drawn(&fonts, &face, &format!("<math dir='rtl'><msubsup><mi>A</mi>{script}{script}</msubsup></math>")).1
    };
    assert_eq!(width(""), width("mathbackground='yellow'"));
}
