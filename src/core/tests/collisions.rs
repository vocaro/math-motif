//! Ink that meets ink: no part of a formula may be drawn over another. Each glyph's outline, rule,
//! stroke and image is a shape, and a formula has a collision where the shapes of two drawing
//! commands cover the same place. The formulas are generated combinations of schemata, in two math
//! fonts and both directions, and the formulas of the other fixtures. See
//! doc/developer-guide.md#ink-collisions.
//!
//! What draws one part over another on purpose is left out: backgrounds, strikes and crossed-out
//! digits. Every other collision is in `KNOWN`, with its reason, and a collision that is there but no
//! longer occurs fails the test too, so that its entry is removed.

use std::collections::BTreeMap;
use std::sync::Arc;

use math_motif::display::{DrawCommand, Item, flatten};
use math_motif::font::{Face, FontStack};
use math_motif::geometry::{Affine, Path, PathElement, Point};
use math_motif::layout::{Image, Images, Style, lines};
use math_motif::mathml::{Node, parse};
use serde_json::Value;

mod common;

/// How many lines across an em the shapes are compared on.
const LINES: f64 = 50.0;
/// The least area two shapes share in a collision, in square ems: a fiftieth of an em
/// by a two-hundredth. Shapes that only touch share less.
const LEAST: f64 = 0.0001;

/// The most that two lines share where they meet at a corner, in square ems: a little more than the
/// square of the thickness of STIX Two Math's rules.
const CORNER: f64 = 0.006;

// The shapes.

/// A shape's filled spans on each line: the line's number, and the span's ends.
type Spans = Vec<(i32, f64, f64)>;

/// A path's lines, with each curve as a few.
fn segments(path: &Path) -> Vec<(Point, Point)> {
    const STEPS: usize = 6;
    let mut found = Vec::new();
    let (mut start, mut current) = (Point::default(), Point::default());
    for element in &path.elements {
        let (from, end) = match *element {
            PathElement::MoveTo(p) => {
                (start, current) = (p, p);
                continue;
            }
            PathElement::LineTo(p) | PathElement::QuadTo(_, p) | PathElement::CurveTo(_, _, p) => (current, p),
            PathElement::Close => (current, start),
        };
        for step in 1..STEPS {
            let t = step as f64 / STEPS as f64;
            let u = 1.0 - t;
            let next = match *element {
                PathElement::QuadTo(c, p) => {
                    let at = |a: f64, b: f64, c: f64| u * u * a + 2.0 * u * t * b + t * t * c;
                    Point::new(at(from.x, c.x, p.x), at(from.y, c.y, p.y))
                }
                PathElement::CurveTo(c0, c1, p) => {
                    let at = |a: f64, b: f64, c: f64, d: f64| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d;
                    Point::new(at(from.x, c0.x, c1.x, p.x), at(from.y, c0.y, c1.y, p.y))
                }
                _ => break,
            };
            found.push((current, next));
            current = next;
        }
        found.push((current, end));
        current = end;
    }
    found
}

/// The outline of a stroke, as polygons that all go one way: each line's rectangle, and a disc where
/// lines meet.
fn stroked(path: &Path, width: f64) -> Vec<(Point, Point)> {
    const CORNERS: usize = 8;
    let half = width / 2.0;
    let mut outline = Vec::new();
    for (a, b) in segments(path) {
        let length = (b.x - a.x).hypot(b.y - a.y);
        if length > 0.0 {
            let (nx, ny) = ((b.y - a.y) / length * half, (a.x - b.x) / length * half);
            let corners = [Point::new(a.x + nx, a.y + ny), Point::new(b.x + nx, b.y + ny), Point::new(b.x - nx, b.y - ny), Point::new(a.x - nx, a.y - ny)];
            outline.extend((0..4).map(|index| (corners[index], corners[(index + 1) % 4])));
        }
        let corner = |index: usize| {
            let angle = index as f64 * std::f64::consts::TAU / CORNERS as f64;
            Point::new(b.x + half * angle.cos(), b.y + half * angle.sin())
        };
        outline.extend((0..CORNERS).map(|index| (corner(index), corner(index + 1))));
    }
    outline
}

/// What an outline fills by the nonzero rule, on lines `step` apart.
fn spans(outline: &[(Point, Point)], step: f64) -> Spans {
    let mut crossings: Vec<(i32, f64, i32)> = Vec::new();
    for &(a, b) in outline {
        let (low, high, winding) = if a.y <= b.y { (a, b, 1) } else { (b, a, -1) };
        // The lines are at the middle of each step.
        for line in (low.y / step - 0.5).ceil() as i32..(high.y / step - 0.5).ceil() as i32 {
            let y = (f64::from(line) + 0.5) * step;
            crossings.push((line, low.x + (y - low.y) / (high.y - low.y) * (high.x - low.x), winding));
        }
    }
    crossings.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut found = Vec::new();
    let mut winding = 0;
    for pair in crossings.windows(2) {
        winding += pair[0].2;
        if winding != 0 {
            found.push((pair[0].0, pair[0].1, pair[1].1));
        }
    }
    found
}

/// A shape, what it is, and the drawing command it is of. The glyphs of one run are shaped together,
/// and the pieces of a stretched delimiter overlap, so shapes of the same command do not collide.
struct Shape {
    name: String,
    command: usize,
    spans: Spans,
}

fn shapes(commands: &[DrawCommand], faces: &[Arc<Face>], step: f64, size: f64) -> Vec<Shape> {
    let mut found = Vec::new();
    for (command, DrawCommand { item, origin }) in commands.iter().enumerate() {
        let mut add = |name: String, outline: Vec<(Point, Point)>| {
            let outline: Vec<_> = outline.into_iter().map(|(a, b)| (Point::new(a.x + origin.x, a.y + origin.y), Point::new(b.x + origin.x, b.y + origin.y))).collect();
            // A test of limits can ask for a part as large as it likes.
            if outline.iter().all(|(a, _)| a.x.abs().max(a.y.abs()) < 200.0 * size) {
                found.push(Shape { name, command, spans: spans(&outline, step) });
            }
        };
        let rectangle = |rect| {
            let mut path = Path::new();
            path.add_rect(rect);
            segments(&path)
        };
        match item {
            Item::Glyphs(run) if run.color.alpha > 0.0 => {
                let face = &faces[run.font];
                let scale = run.size / face.units_per_em();
                for (&glyph, at) in run.glyphs.iter().zip(&run.positions) {
                    let Some(outline) = face.outline(glyph) else { continue };
                    let own = run.glyph_transform.unwrap_or(Affine { a: 1.0, b: 0.0, c: 0.0, d: 1.0, tx: 0.0, ty: 0.0 });
                    let placed = Affine { a: scale * own.a, b: scale * own.b, c: scale * own.c, d: scale * own.d, tx: at.x + own.tx, ty: at.y + own.ty };
                    let mut path = outline.transformed(&placed);
                    if let Some(width) = run.reflection_width {
                        path = path.transformed(&Affine { a: -1.0, b: 0.0, c: 0.0, d: 1.0, tx: width, ty: 0.0 });
                    }
                    add(format!("glyph {glyph}"), segments(&path));
                }
            }
            Item::Rect(rect, color) if color.alpha > 0.0 => add("rule".into(), rectangle(*rect)),
            Item::Image { rect, source, .. } => add(format!("image {source}"), rectangle(*rect)),
            Item::Path { path, color, fill: true, .. } if color.alpha > 0.0 => add("path".into(), segments(path)),
            Item::Path { path, line_width, color, .. } | Item::Dashes { path, line_width, color, .. } if color.alpha > 0.0 => {
                add("stroke".into(), stroked(path, *line_width));
            }
            _ => {}
        }
    }
    found
}

/// Two shapes that share more than `LEAST`.
struct Collision {
    /// In square ems.
    area: f64,
    /// Whether both are rules or strokes.
    is_of_lines: bool,
    description: String,
}

/// By the name of a formula.
type Found = BTreeMap<String, Vec<Collision>>;

fn collisions(shapes: &[Shape], step: f64, size: f64) -> Vec<Collision> {
    let mut all: Vec<(i32, f64, f64, usize)> = Vec::new();
    for (index, shape) in shapes.iter().enumerate() {
        all.extend(shape.spans.iter().map(|&(line, from, to)| (line, from, to, index)));
    }
    all.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut shared: BTreeMap<(usize, usize), f64> = BTreeMap::new();
    for (index, &(line, _, to, first)) in all.iter().enumerate() {
        for &(_, from, end, second) in all[index + 1..].iter().take_while(|next| next.0 == line && next.1 < to) {
            if shapes[first].command != shapes[second].command {
                *shared.entry((first.min(second), first.max(second))).or_default() += (to.min(end) - from) * step;
            }
        }
    }
    let is_line = |shape: &Shape| shape.name == "rule" || shape.name == "stroke";
    shared
        .into_iter()
        .map(|((first, second), area)| (&shapes[first], &shapes[second], area / (size * size)))
        .filter(|(_, _, area)| *area > LEAST)
        .map(|(first, second, area)| Collision {
            area,
            is_of_lines: is_line(first) && is_line(second),
            description: format!("{} over {}, {area:.4} em²", second.name, first.name),
        })
        .collect()
}

/// Takes out what is drawn over other parts on purpose.
fn without_deliberate_overlaps(node: &mut Node) {
    node.attributes.remove("mathbackground");
    node.attributes.remove("background");
    node.attributes.remove("crossout");
    if let Some(notation) = node.attributes.get_mut("notation") {
        let kept: Vec<&str> = notation.split_whitespace().filter(|name| !name.ends_with("strike") && !name.ends_with("arrow")).collect();
        *notation = kept.join(" ");
    }
    node.children.iter_mut().for_each(without_deliberate_overlaps);
}

/// The collisions of a formula, or `None` if it is refused.
fn scan(markup: &str, fonts: &FontStack, images: &Images, size: f64, width: f64) -> Option<Vec<Collision>> {
    let mut node = parse(markup.as_bytes()).ok()?;
    without_deliberate_overlaps(&mut node);
    let style = Style { images: Some(images), ..Style::new(size) };
    let formula = lines(&node, fonts, &style, width, None).ok()?;
    let mut commands = Vec::new();
    for row in &formula.rows {
        flatten(&row.content.items, row.origin, &mut commands);
    }
    let step = size / LINES;
    Some(collisions(&shapes(&commands, &formula.fonts, step, size), step, size))
}

// The formulas.

/// What the schemata are filled with: slanted and hanging letters, and parts with ink near their edges.
const PARTS: [(&str, &str); 19] = [
    ("x", "<mi>x</mi>"),
    ("f", "<mi>f</mi>"),
    ("j", "<mi>j</mi>"),
    ("frac", "<mfrac><mi>a</mi><mi>b</mi></mfrac>"),
    ("cube", "<mroot><mi>x</mi><mn>3</mn></mroot>"),
    ("sup", "<msup><mi>f</mi><mi>j</mi></msup>"),
    ("sqrt", "<msqrt><mi>x</mi></msqrt>"),
    ("paren", "<mrow><mo>(</mo><mfrac><mi>a</mi><mi>b</mi></mfrac><mo>)</mo></mrow>"),
    ("V", "<mi>V</mi>"),
    ("T", "<mi>T</mi>"),
    ("A", "<mi>A</mi>"),
    ("rootj", "<mroot><mi>f</mi><mi>j</mi></mroot>"),
    ("int", "<mo>∫</mo>"),
    ("sum", "<mo>∑</mo>"),
    ("hat", "<mover accent='true'><mi>f</mi><mo>^</mo></mover>"),
    ("vec", "<mover accent='true'><mrow><mi>A</mi><mi>B</mi></mrow><mo>→</mo></mover>"),
    ("under", "<munder><mrow><mi>f</mi><mi>g</mi></mrow><mo>⏟</mo></munder>"),
    ("table", "<mtable><mtr><mtd><mi>f</mi></mtd></mtr><mtr><mtd><mi>j</mi></mtd></mtr></mtable>"),
    ("box", "<menclose notation='box'><mi>f</mi></menclose>"),
];

/// How many of `PARTS` go in the second place. All pairs of neighbors are in `row`, so the schemata that
/// only set their parts side by side take a few, and those that set the second part apart take one of
/// each kind: the letters, a fraction, a root and scripts.
const ALL: usize = 19;
const SMALL: usize = 6;
const FEW: usize = 3;

/// Schemata with places for two parts, `@` and `#`, and how many parts go in the second.
const SCHEMATA: [(&str, usize, &str); 17] = [
    ("sup", SMALL, "<msup>@#</msup>"),
    ("sub", SMALL, "<msub>@#</msub>"),
    ("subsup", SMALL, "<msubsup>@##</msubsup>"),
    ("prescripts", SMALL, "<mmultiscripts>@##<mprescripts/>##</mmultiscripts>"),
    ("limits", SMALL, "<munderover>@##</munderover>"),
    ("fraction", SMALL, "<mfrac>@#</mfrac>"),
    ("beveled", SMALL, "<mfrac bevelled='true'>@#</mfrac>"),
    ("root", SMALL, "<mroot>@#</mroot>"),
    ("row", ALL, "<mrow>@#</mrow>"),
    ("fences", FEW, "<mrow><mo>[</mo>@<mo>|</mo>#<mo>]</mo></mrow>"),
    ("radical", FEW, "<menclose notation='radical'>@#</menclose>"),
    ("longdiv", FEW, "<menclose notation='longdiv'>@#</menclose>"),
    ("circle", FEW, "<menclose notation='circle'>@#</menclose>"),
    ("phasor", FEW, "<menclose notation='phasorangle roundedbox'>@#</menclose>"),
    ("overbar", FEW, "<mover>@<mo stretchy='true'>¯</mo></mover>#"),
    ("rows", FEW, "<mtable rowlines='solid'><mtr><mtd>@</mtd></mtr><mtr><mtd>#</mtd></mtr></mtable>"),
    ("columns", FEW, "<mtable columnlines='dashed'><mtr><mtd>@</mtd><mtd>#</mtd></mtr></mtable>"),
];

/// Every collision of the generated formulas in the math font `file`, by the formula's name.
fn generated(file: &str) -> Option<(usize, Found)> {
    let data = common::read_system_font(file)?;
    let face = Arc::new(Face::new(Arc::from(data), 0, &[])?);
    // A thread for each direction, for time.
    let parts = std::thread::scope(|scope| {
        let started = ["ltr", "rtl"].map(|dir| scope.spawn({
            let face = face.clone();
            move || generated_in(dir, &FontStack::new(face))
        }));
        started.map(|thread| thread.join().unwrap())
    });
    let count = parts.iter().map(|(count, _)| count).sum();
    Some((count, parts.into_iter().flat_map(|(_, found)| found).collect()))
}

fn generated_in(dir: &str, fonts: &FontStack) -> (usize, Found) {
    let (mut count, mut found) = (0, Found::new());
    for (schema, seconds, markup) in SCHEMATA {
        for (first_name, first) in PARTS {
            for (second_name, second) in &PARTS[..seconds] {
                let body = markup.replace('@', first).replace('#', second);
                // A large operator is drawn smaller, and with its limits beside it, in inline formulas.
                let displays: &[&str] = if matches!(first_name, "int" | "sum") { &["block", "inline"] } else { &["block"] };
                for display in displays {
                    let name = format!("{schema}({first_name},{second_name}) {dir} {display}");
                    let markup = format!("<math display='{display}' dir='{dir}'>{body}</math>");
                    let collisions = scan(&markup, fonts, &Images::new(), 20.0, f64::INFINITY).expect(&name);
                    count += 1;
                    if !collisions.is_empty() {
                        found.insert(name, collisions);
                    }
                }
            }
        }
    }
    (count, found)
}

/// The collisions of the other fixtures' formulas, in STIX Two Math.
fn recorded() -> Option<(usize, Found)> {
    let stix = FontStack::new(Arc::new(Face::new(Arc::from(common::read_system_font("Supplemental/STIXTwoMath.otf")?), 0, &[])?));
    let own = std::fs::read(common::repository().join("tests/fixtures/ExternalFixtures/fonts/MathMLBidiTest.ttf")).unwrap();
    let own = FontStack::new(Arc::new(Face::new(Arc::from(own), 0, &[])?));
    let (mut count, mut found) = (0, Found::new());
    let mut add = |name: String, markup: &str, fonts: &FontStack, images: &Images, width: Option<f64>| {
        let markup = if markup.trim_start().starts_with("<math") { markup.to_string() } else { format!("<math>{markup}</math>") };
        // Some are there to be refused.
        let Some(mut collisions) = scan(&markup, fonts, images, 20.0, width.unwrap_or(f64::INFINITY)) else { return };
        // The lines of a long division meet at their corners.
        if markup.contains("<mlongdiv") {
            collisions.retain(|collision| !(collision.is_of_lines && collision.area < CORNER));
        }
        count += 1;
        if !collisions.is_empty() {
            found.insert(name, collisions);
        }
    };

    let manifest: Value = serde_json::from_str(include_str!("../../../tests/fixtures/core/swift-layout-manifest.json")).unwrap();
    let images = manifest["images"].as_object().unwrap().iter()
        .map(|(source, image)| (source.clone(), Image::new(image["width"].as_f64().unwrap(), image["height"].as_f64().unwrap())))
        .collect();
    for case in manifest["cases"].as_array().unwrap() {
        let fonts = if case["font"].is_string() { &own } else { &stix };
        add(format!("layout {}", case["id"].as_str().unwrap()), case["markup"].as_str().unwrap(), fonts, &images, case["maximumWidth"].as_f64());
    }

    let attributes: Value = serde_json::from_str(include_str!("../../../tests/fixtures/core/mathml3-attributes.json")).unwrap();
    let images = attributes["images"].as_object().unwrap().iter()
        .map(|(source, size)| (source.clone(), Image::new(size[0].as_f64().unwrap(), size[1].as_f64().unwrap())))
        .collect();
    for row in attributes["rows"].as_array().unwrap() {
        let set = row["set"].as_str().unwrap_or("");
        let name = format!("attribute {} {set}: {}", row["element"].as_str().unwrap(), row["expects"].as_str().unwrap());
        add(name, &row["markup"].as_str().unwrap().replace('@', set), &stix, &images, row["width"].as_f64());
    }

    let formats: Value = serde_json::from_str(include_str!("../../../tests/fixtures/core/input-formats.json")).unwrap();
    for case in formats.as_array().unwrap() {
        add(format!("format {}", case["name"].as_str().unwrap()), case["mathml"].as_str().unwrap(), &stix, &Images::new(), None);
    }
    Some((count, found))
}


// The reviewed collisions.

const BEVELED: &str = "issue #66: the slash of a beveled fraction runs into a table beside it in a right-to-left formula";
const SUBSCRIPT: &str = "issue #67: the subscript's f reaches back under the A in a right-to-left formula";
const SLASH: &str = "a suspected fault: the slash of a beveled fraction touches the corner of a box beside it";
const BEARING: &str = "the letter's ink goes past its advance, and nothing is between it and its neighbor";
const NEGATIVE: &str = "the markup moves the part back with a negative space";
const OVERLAP: &str = "side='leftoverlap' and 'rightoverlap' let a label run over its row";
const FRAME: &str = "the lines of one enclosure or table meet";

const STIX: [(&str, &str); 10] = [
    ("beveled(box,x) ltr block", SLASH),
    ("beveled(box,x) rtl block", SLASH),
    ("beveled(table,f) rtl block", BEVELED),
    ("beveled(table,j) rtl block", BEVELED),
    ("beveled(table,x) rtl block", BEVELED),
    ("row(A,A) ltr block", BEARING),
    ("row(A,A) rtl block", BEARING),
    ("row(A,box) rtl block", BEARING),
    ("row(box,A) ltr block", BEARING),
    ("sub(A,sup) rtl block", SUBSCRIPT),
];

const LATIN_MODERN: [(&str, &str); 8] = [
    ("beveled(table,x) rtl block", BEVELED),
    ("circle(box,j) ltr block", BEARING),
    ("longdiv(box,j) ltr block", BEARING),
    ("overbar(box,j) ltr block", BEARING),
    ("phasor(box,j) ltr block", BEARING),
    ("radical(box,j) ltr block", BEARING),
    ("row(box,j) ltr block", BEARING),
    ("row(j,box) rtl block", BEARING),
];

const RECORDED: [(&str, &str); 8] = [
    ("attribute mtable side='leftoverlap': leftoverlap places the labels accordingly.", OVERLAP),
    ("attribute mtable side='rightoverlap': rightoverlap places the labels accordingly.", OVERLAP),
    ("layout break-negative-space", NEGATIVE),
    ("layout enclose-radical-box", FRAME),
    ("layout enclose-rtl-actuarial", FRAME),
    ("layout padded-negative", NEGATIVE),
    ("layout table-labels-overlap", OVERLAP),
    ("layout table-lines", FRAME),
];

/// Fails on a collision that is not in `known`, and on one there that did not occur.
fn review(scanned: Option<(usize, Found)>, least: usize, known: &[(&str, &str)]) {
    let Some((count, found)) = scanned else { return };
    assert!(count >= least, "only {count} formulas were laid out");
    let mut problems: Vec<String> = found
        .iter()
        .filter(|(name, _)| !known.iter().any(|(known, _)| known == name))
        .map(|(name, collisions)| format!("{name}: {}", collisions.iter().map(|collision| collision.description.as_str()).collect::<Vec<_>>().join("; ")))
        .collect();
    let new = problems.len();
    problems.extend(known.iter().filter(|(name, _)| !found.contains_key(*name)).map(|(name, reason)| format!("{name}: no longer collides; remove its entry ({reason})")));
    assert!(problems.is_empty(), "{new} new collisions in {count} formulas, and {} that are gone:\n{}", problems.len() - new, problems.join("\n"));
}

#[test]
fn generated_formulas_have_no_collisions_in_stix() {
    review(generated("Supplemental/STIXTwoMath.otf"), 3700, &STIX);
}

#[test]
fn generated_formulas_have_no_collisions_in_latin_modern() {
    review(generated("latinmodern-math.otf"), 3700, &LATIN_MODERN);
}

#[test]
fn recorded_formulas_have_no_collisions() {
    review(recorded(), 1100, &RECORDED);
}

/// The scan sees each kind of shape, and not what a formula draws over another part on purpose.
#[test]
fn a_collision_of_each_kind_is_found() {
    let Some(data) = common::read_system_font("Supplemental/STIXTwoMath.otf") else { return };
    let fonts = FontStack::new(Arc::new(Face::new(Arc::from(data), 0, &[]).unwrap()));
    let images = Images::from([("image".to_string(), Image::new(20.0, 20.0))]);
    let over = |part: &str| scan(&format!("<math>{part}<mspace width='-1em'/><mi>M</mi></math>"), &fonts, &images, 20.0, f64::INFINITY).unwrap();
    for (part, kind) in [
        ("<mi>W</mi>", "glyph"),
        ("<mfrac><mspace width='1em' height='0.1em'/><mspace width='1em'/></mfrac>", "rule"),
        ("<msqrt><mspace width='0.3em' height='0.2em'/></msqrt>", "path"),
        ("<menclose notation='circle'><mspace width='0.8em' height='0.5em'/></menclose>", "stroke"),
        ("<mtable frame='dashed'><mtr><mtd><mspace width='0.5em' height='0.3em'/></mtd></mtr></mtable>", "stroke"),
        ("<mglyph src='image'/>", "image"),
    ] {
        let found = over(part);
        assert!(found.iter().any(|collision| collision.description.contains(&format!("over {kind}"))), "{part}: {:?}", found.iter().map(|collision| &collision.description).collect::<Vec<_>>());
    }
    for part in ["<mphantom><mi>W</mi></mphantom>", "<mi mathcolor='transparent'>W</mi>"] {
        assert!(over(part).is_empty(), "{part}");
    }
    for formula in ["<mi mathbackground='red'>x</mi>", "<menclose notation='updiagonalstrike'><mi>x</mi></menclose>", "<menclose notation='horizontalstrike northeastarrow'><mi>x</mi></menclose>"] {
        assert!(scan(&format!("<math>{formula}</math>"), &fonts, &images, 20.0, f64::INFINITY).unwrap().is_empty(), "{formula}");
    }
}
