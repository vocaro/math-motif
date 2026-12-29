//! Where three dots go between two factors: as far from the ink on one side as on the other.
#![cfg(feature = "mathml")]

use std::sync::Arc;

use math_motif::display::{Item, flatten};
use math_motif::font::{Face, FontStack};
use math_motif::geometry::{Affine, PathElement, Point};
use math_motif::layout::{Style, layout};
use math_motif::mathml::parse;

mod common;

use common::fuzz::assert_cpu_scaling;

/// Points per em.
const SIZE: f64 = 100.0;
/// The most that the dots move, in ems.
const REACH: f64 = 0.05;

const FACTORS: &[&str] = &[
    "<msub><mi>a</mi><mn>1</mn></msub>",
    "<msub><mi>a</mi><mn>2</mn></msub>",
    "<msub><mi>a</mi><mi>n</mi></msub>",
    "<msub><mi>a</mi><mi>j</mi></msub>",
    "<msup><mi>a</mi><mn>2</mn></msup>",
    "<msubsup><mi>x</mi><mn>1</mn><mn>2</mn></msubsup>",
    "<mi>a</mi>",
    "<mi>d</mi>",
    "<mi>f</mi>",
    "<mi>j</mi>",
    "<mi>x</mi>",
    "<mi>A</mi>",
    "<mi>T</mi>",
    "<mi>V</mi>",
    "<mi>W</mi>",
    "<mn>1</mn>",
    "<mn>7</mn>",
    "<mfrac><mn>1</mn><mn>2</mn></mfrac>",
    "<msqrt><mi>x</mi></msqrt>",
];

struct Drawn {
    width: f64,
    /// Each glyph's place and size, in drawing order.
    glyphs: Vec<(u16, Point, f64)>,
}

fn face(name: &str) -> Option<Arc<Face>> {
    Some(Arc::new(Face::new(Arc::from(common::read_system_font(name)?), 0, &[]).unwrap()))
}

fn fonts(name: &str) -> Option<FontStack> {
    face(name).map(FontStack::new)
}

fn draw(markup: &str, fonts: &FontStack) -> Drawn {
    let laid_out = layout(&parse(format!("<math>{markup}</math>").as_bytes()).unwrap(), fonts, &Style::new(SIZE)).unwrap();
    let row = &laid_out.rows[0];
    let (mut commands, mut glyphs) = (Vec::new(), Vec::new());
    flatten(&row.items, row.origin, &mut commands);
    for command in commands {
        if let Item::Glyphs(run) = command.item {
            glyphs.extend(run.glyphs.iter().zip(&run.positions).map(|(&glyph, at)| (glyph, Point::new(at.x + command.origin.x, at.y + command.origin.y), run.size)));
        }
    }
    Drawn { width: laid_out.width, glyphs }
}

/// How far the dots of `{0}` in `markup` are moved, in ems of the size they are drawn at. Dots with a
/// spacing of their own stay where the row puts them.
fn moved(markup: &str, dots: &str, fonts: &FontStack) -> f64 {
    let own = draw(&markup.replace("{0}", &format!("<mo lspace='0em'>{dots}</mo>")), fonts);
    let now = draw(&markup.replace("{0}", &format!("<mo>{dots}</mo>")), fonts);
    assert!((own.width - now.width).abs() < 1e-6, "{markup}: the width changed");
    let changes: Vec<f64> =
        own.glyphs.iter().zip(&now.glyphs).filter(|(own, now)| (own.1.x - now.1.x).abs() > 1e-9).map(|(own, now)| (now.1.x - own.1.x) / own.2).collect();
    assert!(changes.len() <= 1, "{markup}: more than the dots moved");
    changes.first().copied().unwrap_or(0.0)
}

/// The distances of the first and last of the dots from the nearest ink on their sides, in ems, in
/// glyphs of which the dots are at `index`.
fn distances(drawn: &Drawn, index: usize, face: &Face) -> (f64, f64) {
    let points = |&(glyph, at, size): &(u16, Point, f64)| -> Vec<Point> {
        let scale = size / face.units_per_em();
        let outline = face.outline(glyph).unwrap().transformed(&Affine { a: scale, b: 0.0, c: 0.0, d: scale, tx: at.x, ty: at.y });
        let (mut points, mut current, mut start) = (Vec::new(), Point::default(), Point::default());
        for element in &outline.elements {
            let curve = match *element {
                PathElement::MoveTo(p) => {
                    (current, start) = (p, p);
                    continue;
                }
                PathElement::LineTo(p) => [current, p, p],
                PathElement::QuadTo(c, p) => [c, c, p],
                PathElement::CurveTo(a, b, p) => [a, b, p],
                PathElement::Close => [current, start, start],
            };
            for step in 0..=60 {
                let t = f64::from(step) / 60.0;
                let u = 1.0 - t;
                let is_line = matches!(element, PathElement::LineTo(_) | PathElement::Close);
                let at = |p: f64, a: f64, b: f64, q: f64| match element {
                    _ if is_line => u * p + t * q,
                    PathElement::QuadTo(..) => u * u * p + 2.0 * u * t * a + t * t * q,
                    _ => u * u * u * p + 3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t * q,
                };
                points.push(Point::new(at(current.x, curve[0].x, curve[1].x, curve[2].x), at(current.y, curve[0].y, curve[1].y, curve[2].y)));
            }
            current = curve[2];
        }
        points
    };
    let dots = points(&drawn.glyphs[index]);
    let bound = |pick: fn(&Point) -> f64, choose: fn(f64, f64) -> f64| dots.iter().map(pick).reduce(choose).unwrap();
    let (left, right) = (bound(|p| p.x, f64::min), bound(|p| p.x, f64::max));
    let (bottom, top) = (bound(|p| p.y, f64::min), bound(|p| p.y, f64::max));
    let (middle, radius) = ((bottom + top) / 2.0, (top - bottom) / 2.0);
    let nearest = |glyphs: &[(u16, Point, f64)], x: f64| {
        glyphs.iter().flat_map(points).map(|p| (p.x - x).hypot(p.y - middle)).reduce(f64::min).unwrap() / SIZE
    };
    (nearest(&drawn.glyphs[..index], left + radius), nearest(&drawn.glyphs[index + 1..], right - radius))
}

#[test]
fn dots_are_as_far_from_the_factor_before_them_as_from_the_one_after() {
    for font in ["Supplemental/STIXTwoMath.otf", "latinmodern-math.otf"] {
        let Some(face) = face(font) else { continue };
        let fonts = FontStack::new(face.clone());
        // A radical's sign and a fraction's bar are no glyphs of the parts beside the dots.
        let letters = &FACTORS[..FACTORS.len() - 2];
        for dots in ["…", "⋯"] {
            for left in letters {
                for right in letters {
                    let name = format!("{left}{dots}{right}, {font}");
                    let shift = moved(&format!("{left}{{0}}{right}"), dots, &fonts);
                    assert!(shift.abs() <= REACH + 1e-9, "{name}: moved {shift}");
                    let index = draw(left, &fonts).glyphs.len();
                    let of = |dots: String| distances(&draw(&format!("{left}{dots}{right}"), &fonts), index, &face);
                    let (own, now) = (of(format!("<mo lspace='0em'>{dots}</mo>")), of(format!("<mo>{dots}</mo>")));
                    let (before, after) = ((own.0 - own.1).abs(), (now.0 - now.1).abs());
                    // Ink is compared in bands of 0.01 em.
                    assert!(after <= before + 0.005, "{name}: {before} apart, then {after}");
                    // The distance to ink that is higher or lower changes by less than the dots move.
                    assert!(after < 0.035 || shift.abs() > REACH - 1e-9, "{name}: {now:?} after {shift}");
                }
            }
        }
    }
}

#[test]
fn the_dots_between_differentials_move_left() {
    let Some(fonts) = fonts("Supplemental/STIXTwoMath.otf") else { return };
    // Near the baseline a subscript 1 has only its stem, and its foot is below.
    let differentials = "<mi>d</mi><msub><mi>x</mi><mn>1</mn></msub>{0}<mi>d</mi><msub><mi>x</mi><mi>n</mi></msub>";
    let shift = moved(differentials, "…", &fonts);
    assert!((shift + REACH).abs() < 1e-9, "{shift}");
    // In a script, in the same proportion, and in a row of their own.
    let script = moved(&format!("<msup><mn>2</mn><mrow>{differentials}</mrow></msup>"), "…", &fonts);
    assert!((script + REACH).abs() < 1e-9, "{script}");
    // After a 2, whose ink is nearer, by less.
    let two = moved(&differentials.replace("<mn>1</mn>", "<mn>2</mn>"), "…", &fonts);
    assert!((-0.045..-0.01).contains(&two), "{two}");
    let marked = |dots: &str| draw(&differentials.replace("{0}", dots), &fonts).glyphs;
    let plain = marked("<mo>…</mo>");
    for same in [
        "<mi>…</mi>",
        "<mstyle mathcolor='red'><mo>…</mo></mstyle>",
        "<mrow><mo>…</mo></mrow>",
        "<mo>\u{2062}</mo><mo>…</mo><mo>\u{2062}</mo>",
        "<mspace/><mo>…</mo>",
    ] {
        assert!(marked(same).iter().zip(&plain).all(|(a, b)| (a.1.x - b.1.x).abs() < 1e-9), "{same}");
    }
    // A phantom keeps the place of what it hides.
    let hidden = differentials.replacen("<mi>d</mi><msub><mi>x</mi><mi>n", "<mphantom><mi>d</mi></mphantom><msub><mi>x</mi><mi>n", 1);
    assert!((moved(&hidden, "…", &fonts) - shift).abs() < 1e-9);
    // The background of a factor is not ink.
    let behind = differentials.replacen("<mi>d</mi><msub><mi>x</mi><mi>n", "<mi mathbackground='yellow'>d</mi><msub><mi>x</mi><mi>n", 1);
    assert!((moved(&behind, "…", &fonts) - shift).abs() < 1e-9);
}

#[test]
fn right_to_left_dots_are_even_too() {
    let Some(fonts) = fonts("Supplemental/STIXTwoMath.otf") else { return };
    let (one, letter) = ("<msub><mi>x</mi><mn>1</mn></msub>", "<mi>d</mi>");
    for (first, second) in [(one, letter), (letter, one)] {
        // Scripts go to the left of their base here, so what is beside the dots differs.
        let shift = moved(&format!("<mrow dir='rtl'>{first}{{0}}{second}</mrow>"), "…", &fonts);
        assert!(shift != 0.0 && shift.abs() <= REACH + 1e-9, "{shift}");
    }
    let mirrored = |dir: &str, row: &str| moved(&format!("<mrow dir='{dir}'>{row}</mrow>"), "…", &fonts);
    // Letters in the other order draw the same.
    let (forth, back) = (mirrored("ltr", "<mi>T</mi>{0}<mi>a</mi>"), mirrored("rtl", "<mi>a</mi>{0}<mi>T</mi>"));
    assert!((forth - back).abs() < 1e-9 && forth < 0.0, "{forth} {back}");
}

#[test]
fn other_dots_stay_where_they_are() {
    let Some(fonts) = fonts("Supplemental/STIXTwoMath.otf") else { return };
    let one = "<msub><mi>x</mi><mn>1</mn></msub>";
    for markup in [
        // Beside an operator, a comma or a delimiter.
        format!("{one}<mo>+</mo>{{0}}<mo>+</mo><mi>d</mi>"),
        format!("{one}<mo>,</mo>{{0}}<mo>,</mo><mi>d</mi>"),
        format!("{one}<mo>+</mo>{{0}}<mi>d</mi>"),
        format!("{one}{{0}}<mo>=</mo><mi>d</mi>"),
        format!("<mo>(</mo>{one}<mo>)</mo>{{0}}<mi>d</mi>"),
        format!("<mrow><mo>(</mo>{one}<mo>)</mo></mrow>{{0}}<mi>d</mi>"),
        format!("{one}{{0}}<mrow><mrow><mo>(</mo><mi>d</mi><mo>)</mo></mrow><mi>d</mi></mrow>"),
        format!("{one}{{0}}<msup><mo>)</mo><mn>2</mn></msup>"),
        // Beside a space or nothing.
        format!("{one}<mspace width='0.2em'/>{{0}}<mi>d</mi>"),
        format!("{one}{{0}}<mspace width='0.2em'/><mi>d</mi>"),
        format!("{one}{{0}}"),
        "{0}<mi>d</mi>".into(),
    ] {
        for dots in ["…", "⋯"] {
            assert_eq!(moved(&markup, dots, &fonts), 0.0, "{markup}");
        }
    }
}

#[test]
fn backgrounds_and_phantoms_move_no_dots() {
    let Some(fonts) = fonts("Supplemental/STIXTwoMath.otf") else { return };
    let dots_at = |markup: &str| {
        let drawn = draw(markup, &fonts);
        let dot = fonts.faces()[0].glyph('…').unwrap();
        drawn.glyphs.iter().find(|glyph| glyph.0 == dot).unwrap().1.x
    };
    let row = |left: &str, dots: &str, right: &str| format!("{left}{dots}{right}");
    for left in FACTORS {
        for right in ["<mi>d</mi>", "<mi>V</mi>", "<mi>j</mi>"] {
            let plain = dots_at(&row(left, "<mo>…</mo>", right));
            let within = |name: &str, part: &str| format!("<{name}>{part}</{}>", name.split(' ').next().unwrap());
            for name in ["mrow mathbackground='yellow'", "mphantom"] {
                for markup in [
                    row(&within(name, left), "<mo>…</mo>", right),
                    row(left, "<mo>…</mo>", &within(name, right)),
                    row(left, "<mo mathbackground='yellow'>…</mo>", right),
                ] {
                    let moved = dots_at(&markup);
                    assert!((moved - plain).abs() < 1e-9, "{markup}: from {plain} to {moved}");
                }
            }
        }
    }
}

#[test]
fn dots_of_any_size_are_laid_out() {
    let Some(fonts) = fonts("Supplemental/STIXTwoMath.otf") else { return };
    let root = parse(b"<math><mi>V</mi><mo>\xE2\x80\xA6</mo><mi>V</mi></math>").unwrap();
    for power in (-300..=300).step_by(10) {
        // A size may be refused, and is not to be worked on without end.
        let _ = layout(&root, &fonts, &Style::new(10f64.powi(power)));
    }
}

/// The time this thread has run, without its waits for a core, which a busy host makes long.
#[cfg(unix)]
fn cpu_time() -> std::time::Duration {
    let mut time = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: `time` is a valid place for the clock to write.
    assert_eq!(unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut time) }, 0);
    std::time::Duration::new(time.tv_sec as u64, time.tv_nsec as u32)
}

#[cfg(not(unix))]
fn cpu_time() -> std::time::Duration {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap()
}

/// Dots beside a row look at the outlines near them, not at all of the row at every level it is nested in.
#[test]
fn dots_beside_nested_rows_are_bounded() {
    let Some(fonts) = fonts("Supplemental/STIXTwoMath.otf") else { return };
    let nested = |between: &str| {
        let inner = "<mi>x</mi>".repeat(2000);
        let row = (0..28).fold(inner, |row, _| format!("<mrow><mi>a</mi>{between}<mrow>{row}</mrow>{between}<mi>b</mi></mrow>"));
        parse(format!("<math>{row}</math>").as_bytes()).unwrap()
    };
    let (letters, dots) = (nested("<mi>y</mi>"), nested("<mo>…</mo>"));
    let work = |node| assert!(layout(node, &fonts, &Style::new(SIZE)).is_ok());
    assert_cpu_scaling(cpu_time, 6.0, "dots at 28 levels", || work(&letters), || work(&dots));
}
