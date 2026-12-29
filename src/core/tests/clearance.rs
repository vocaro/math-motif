//! Ink that has to stay apart: a beveled fraction's slash and its parts, and a base and the script on
//! its left.

mod common;

use std::sync::Arc;

use math_motif::display::{DrawCommand, Item, flatten};
use math_motif::font::{Face, FontStack};
use math_motif::geometry::{Affine, Path, PathElement, Point, Rect};
use math_motif::layout::{Style, layout};
use math_motif::mathml::parse;

fn stix() -> Option<(FontStack, Arc<Face>)> {
    let data = common::read_system_font("Supplemental/STIXTwoMath.otf")?;
    let face = Arc::new(Face::new(Arc::from(data), 0, &[]).ok()?);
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

/// The outlines of what a formula draws at 100 points, a run of glyphs or an enclosure's box each, in
/// drawing order, and its width.
fn drawn(fonts: &FontStack, face: &Face, markup: &str) -> (Vec<Vec<(Point, Point)>>, f64) {
    let formula = layout(&parse(markup.as_bytes()).unwrap(), fonts, &Style::new(100.0)).unwrap();
    let mut commands: Vec<DrawCommand> = Vec::new();
    flatten(&formula.rows[0].items, Point::new(0.0, 0.0), &mut commands);
    let runs = commands.iter().filter_map(|command| {
        let run = match command.item {
            Item::Glyphs(run) => run,
            Item::Path { path, line_width, fill: false, .. } => {
                let bounds = path.bounds()?.offset(command.origin.x, command.origin.y);
                let mut outer = Path::new();
                outer.add_rect(Rect::new(bounds.x - line_width / 2.0, bounds.y - line_width / 2.0, bounds.width + line_width, bounds.height + line_width));
                return Some(lines(&outer));
            }
            _ => return None,
        };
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
    (runs.collect(), formula.rows[0].width)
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

/// The box is stroked, not a glyph, and its corners are where a slash first meets it.
#[test]
fn a_slash_is_clear_of_a_box() {
    let Some((fonts, face)) = stix() else { return };
    let boxed = |body: &str| format!("<menclose notation='box'>{body}</menclose>");
    for dir in ["ltr", "rtl"] {
        for body in ["<mi>f</mi>", "<mi>x</mi>", "<mfrac><mi>a</mi><mi>b</mi></mfrac>"] {
            for (numerator, denominator) in [(boxed(body), "<mi>x</mi>".to_string()), ("<mi>x</mi>".to_string(), boxed(body)), (boxed(body), boxed(body))] {
                let markup = beveled(dir, &numerator, &denominator);
                let (runs, _) = drawn(&fonts, &face, &markup);
                let slash = drawn(&fonts, &face, &format!("<math display='block'>{numerator}</math>")).0.len();
                for (other, run) in runs.iter().enumerate().filter(|&(other, _)| other != slash) {
                    let is_left = (other < slash) == (dir == "ltr");
                    let gap = if is_left { gap(run, &runs[slash]) } else { gap(&runs[slash], run) };
                    assert!(gap.is_none_or(|gap| gap > 1.0), "{markup}: {gap:?} from run {other}");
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

/// A background may reach under the part beside it, and moves nothing: not a token's, not a row's, and not
/// one on another.
#[test]
fn a_background_moves_no_script_no_slash_and_no_index() {
    let Some((fonts, face)) = stix() else { return };
    let painted: [fn(&str) -> String; 5] = [
        |part| format!("<semantics>{part}</semantics>"),
        |part| part.replacen('>', " mathbackground='yellow'>", 1),
        |part| format!("<semantics mathbackground='yellow'>{part}</semantics>"),
        |part| format!("<semantics mathbackground='yellow'>{}</semantics>", part.replacen('>', " mathbackground='red'>", 1)),
        |part| part.replace("<mi>", "<mi mathbackground='yellow'>"),
    ];
    let forms = [
        "<msub>BS</msub>",
        "<msup>BS</msup>",
        "<msubsup>BSS</msubsup>",
        "<mmultiscripts>BSS<mprescripts/>SS</mmultiscripts>",
        "<munderover>BSS</munderover>",
        "<mover accent='true'>B<mo>^</mo></mover>",
        "<mfrac bevelled='true'>BS</mfrac>",
        "<mroot>BS</mroot>",
    ];
    let parts = ["<mi>f</mi>", "<mi>j</mi>", "<mi>V</mi>", "<mi>A</mi>", "<mn>2</mn>", "<mi>&#x393;</mi>", "<mrow><mi>f</mi><mi>j</mi></mrow>", "<msup><mi>f</mi><mi>j</mi></msup>"];
    for dir in ["ltr", "rtl"] {
        for form in forms {
            for (base, script) in parts.iter().flat_map(|base| parts.iter().map(move |script| (*base, *script))) {
                let draw = |base: &str, script: &str| {
                    drawn(&fonts, &face, &format!("<math dir='{dir}'>{}</math>", form.replace('B', base).replace('S', script)))
                };
                let (plain, width) = draw(base, script);
                for paint in &painted {
                    for (base, script) in [(paint(base), script.to_string()), (base.to_string(), paint(script)), (paint(base), paint(script))] {
                        let (moved, moved_width) = draw(&base, &script);
                        assert!((moved_width - width).abs() < 1e-9, "{dir} {form} of {base} and {script}: {width} wide, then {moved_width}");
                        assert_eq!(plain.len(), moved.len());
                        for (from, to) in plain.iter().flatten().flat_map(|line| [line.0, line.1]).zip(moved.iter().flatten().flat_map(|line| [line.0, line.1])) {
                            assert!((from.x - to.x).abs() < 1e-9 && (from.y - to.y).abs() < 1e-9, "{dir} {form} of {base} and {script}: from {from:?} to {to:?}");
                        }
                    }
                }
            }
        }
    }
}

/// The cell's groups are moved, and its backgrounds with them: they are still no ink to keep clear of.
#[test]
fn a_background_in_an_aligned_cell_moves_no_script() {
    let Some((fonts, face)) = stix() else { return };
    let letters = ["A", "V", "f", "j"];
    for dir in ["ltr", "rtl"] {
        for form in ["msub", "msup"] {
            for (base, script) in letters.iter().flat_map(|base| letters.iter().map(move |script| (base, script))) {
                let draw = |paint: &str, in_base: bool| {
                    let letter = |letter: &str| format!("<mi>{letter}</mi>");
                    let cell = |letter: &str| format!("<mtable><mtr><mtd><maligngroup/><mrow{paint}><mi>{letter}</mi></mrow></mtd></mtr></mtable>");
                    let (base, script) = if in_base { (cell(base), letter(script)) } else { (letter(base), cell(script)) };
                    drawn(&fonts, &face, &format!("<math dir='{dir}'><{form}>{base}{script}</{form}></math>"))
                };
                for in_base in [true, false] {
                    assert_same(&draw("", in_base), &draw(" mathbackground='yellow'", in_base), &format!("{dir} {form} {base} {script} {in_base}"));
                }
            }
        }
    }
}

type Drawn = (Vec<Vec<(Point, Point)>>, f64);

/// Fails unless both formulas are as wide and draw the same outlines in the same places.
fn assert_same((plain, width): &Drawn, (moved, moved_width): &Drawn, what: &str) {
    assert!((moved_width - width).abs() < 1e-9, "{what}: {width} wide, then {moved_width}");
    assert_eq!(plain.len(), moved.len(), "{what}");
    let ends = |runs: &Vec<Vec<(Point, Point)>>| -> Vec<Point> { runs.iter().flatten().flat_map(|line| [line.0, line.1]).collect() };
    for (from, to) in ends(plain).iter().zip(&ends(moved)) {
        assert!((from.x - to.x).abs() < 1e-9 && (from.y - to.y).abs() < 1e-9, "{what}: from {from:?} to {to:?}");
    }
}

/// A phantom takes the room of what it hides, and its background is no ink: neither moves what is beside it
/// from where the phantom alone has it.
#[test]
fn a_phantoms_background_moves_nothing() {
    let Some((fonts, face)) = stix() else { return };
    let forms = [
        "<msub>BS</msub>",
        "<msup>BS</msup>",
        "<msubsup>BSS</msubsup>",
        "<mmultiscripts>BSS<mprescripts/>SS</mmultiscripts>",
        "<munderover>BSS</munderover>",
        "<mfrac bevelled='true'>BS</mfrac>",
        "<mfrac bevelled='true'>SB</mfrac>",
        "<mroot>BS</mroot>",
        "<msub>SB</msub>",
        "<mmultiscripts>S<mprescripts/>B<none/></mmultiscripts>",
    ];
    let around: [(&str, &str); 8] = [
        ("<mphantom>P</mphantom>", "<mphantom mathbackground='yellow'>P</mphantom>"),
        ("<mrow><mphantom>P</mphantom></mrow>", "<mrow mathbackground='red'><mphantom mathbackground='yellow'>P</mphantom></mrow>"),
        ("<semantics><mphantom>P</mphantom></semantics>", "<semantics mathbackground='red'><mphantom mathbackground='yellow'>P</mphantom></semantics>"),
        ("<mrow><mphantom>P</mphantom><mi>x</mi></mrow>", "<mrow><mphantom mathbackground='yellow'>P</mphantom><mi>x</mi></mrow>"),
        ("<mrow><mi>x</mi><mphantom>P</mphantom></mrow>", "<mrow><mi>x</mi><mphantom mathbackground='yellow'>P</mphantom></mrow>"),
        ("<mphantom><mphantom>P</mphantom></mphantom>", "<mphantom><mphantom mathbackground='yellow'>P</mphantom></mphantom>"),
        ("<mphantom><mphantom>P</mphantom></mphantom>", "<mphantom mathbackground='red'><mphantom mathbackground='yellow'>P</mphantom></mphantom>"),
        ("<mrow><mphantom><mrow><mphantom>P</mphantom></mrow></mphantom></mrow>", "<mrow mathbackground='blue'><mphantom mathbackground='red'><mrow><mphantom mathbackground='yellow'>P</mphantom></mrow></mphantom></mrow>"),
    ];
    for dir in ["ltr", "rtl"] {
        for form in forms {
            for base in ["A", "f", "j", "V"] {
                for hidden in ["<mi>f</mi>", "<mi>j</mi>", "<mrow><mi>f</mi><mi>j</mi></mrow>", "<msup><mi>f</mi><mi>j</mi></msup>"] {
                    for (plain, painted) in around {
                        let draw = |script: &str| {
                            let body = form.replace('B', &format!("<mi>{base}</mi>")).replace('S', &script.replace('P', hidden));
                            drawn(&fonts, &face, &format!("<math dir='{dir}'>{body}</math>"))
                        };
                        assert_same(&draw(plain), &draw(painted), &format!("{dir} {form} of {base} and {painted} of {hidden}"));
                    }
                }
            }
        }
    }
}

/// Backgrounds one above another, or in the middle of what a part draws, are none of its ink either.
#[test]
fn a_background_behind_part_of_a_script_moves_nothing() {
    let Some((fonts, face)) = stix() else { return };
    let parts = [
        "<mtable><mtr@><mtd><mi>f</mi></mtd></mtr><mtr@><mtd><mi>j</mi></mtd></mtr><mtr@><mtd><mi>f</mi></mtd></mtr><mtr@><mtd><mi>j</mi></mtd></mtr></mtable>",
        "<mtable><mtr><mtd@><mi>f</mi></mtd></mtr><mtr@><mtd@><mi>j</mi></mtd></mtr><mtr><mtd><mi>f</mi></mtd></mtr></mtable>",
        "<mstack><mn@>17</mn><mn@>7</mn><mn@>7</mn></mstack>",
        "<mstack><msgroup@><mn>17</mn><mn>7</mn></msgroup><msline/><mn@>7</mn></mstack>",
    ];
    for dir in ["ltr", "rtl"] {
        for form in ["<msub>BS</msub>", "<msup>BS</msup>", "<mmultiscripts>B<mprescripts/>S<none/></mmultiscripts>", "<mfrac bevelled='true'>SB</mfrac>", "<mfrac bevelled='true'>BS</mfrac>", "<mroot>BS</mroot>"] {
            for base in ["A", "f", "j"] {
                for part in parts {
                    let draw = |attribute: &str| {
                        let body = form.replace('B', &format!("<mi>{base}</mi>")).replace('S', &part.replace('@', attribute));
                        drawn(&fonts, &face, &format!("<math display='block' dir='{dir}'>{body}</math>"))
                    };
                    assert_same(&draw(""), &draw(" mathbackground='yellow'"), &format!("{dir} {form} of {base} and {part}"));
                }
            }
        }
    }
}

/// A negative space or a narrower box puts a part over its neighbor on purpose.
#[test]
fn a_part_moved_past_its_own_box_stays() {
    let Some((fonts, face)) = stix() else { return };
    for narrow in ["<mrow><mi>M</mi><mspace width='-0.5em'/></mrow>", "<mpadded width='0.4em'><mi>M</mi></mpadded>"] {
        for (markup, base) in [
            (format!("<math dir='rtl'><msub>{narrow}<mi>x</mi></msub></math>"), 0),
            (format!("<math><mmultiscripts><mi>M</mi><mprescripts/>{narrow}<none/></mmultiscripts></math>"), 1),
        ] {
            let (runs, _) = drawn(&fonts, &face, &markup);
            let gap = gap(&runs[1 - base], &runs[base]);
            assert!(gap.is_some_and(|gap| gap < -3.0), "{markup}: {gap:?}");
        }
    }
}
