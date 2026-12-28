//! An `mphantom` takes the room its content would and moves nothing (MathML 3, 3.3.7): a formula with a
//! part in one is laid out as with the part visible, and draws the rest of itself in the same places.

mod common;

use std::sync::Arc;

use math_motif::display::{DisplayList, Item};
use math_motif::font::{Face, FontStack};
use math_motif::geometry::Point;
use math_motif::layout::{Image, Images, Style, lines};
use math_motif::mathml::{Node, parse};
use serde_json::Value;

fn stix() -> Option<FontStack> {
    let data = common::read_system_font("Supplemental/STIXTwoMath.otf")?;
    Some(FontStack::new(Arc::new(Face::new(Arc::from(data), 0, &[]).ok()?)))
}

/// How far apart two places that are the same may be, in points.
const PLACE: f64 = 1e-6;

fn near(a: Point, b: Point) -> bool {
    (a.x - b.x).abs() < PLACE && (a.y - b.y).abs() < PLACE
}

/// How `hidden` is laid out other than `visible`, but for what it leaves out.
fn difference(visible: &DisplayList, hidden: &DisplayList) -> Option<String> {
    let sizes = |list: &DisplayList| {
        let rows = list.rows.iter().flat_map(|row| [row.origin.x, row.origin.y, row.width, row.ascent, row.descent]);
        [list.width, list.ascent, list.descent].into_iter().chain(rows).collect::<Vec<f64>>()
    };
    let (before, after) = (sizes(visible), sizes(hidden));
    if before.len() != after.len() || before.iter().zip(&after).any(|(a, b)| (a - b).abs() > PLACE) {
        return Some(format!("sizes {before:.2?}, then {after:.2?}"));
    }
    let shown = visible.draw_commands(Point::default());
    let mut shown = shown.iter();
    for command in hidden.draw_commands(Point::default()) {
        if !shown.any(|other| other.item == command.item && near(other.origin, command.origin)) {
            let name = match command.item {
                Item::Glyphs(run) => format!("glyphs {:?}", run.glyphs),
                other => format!("{other:?}"),
            };
            return Some(format!("{name} moved to {:?}", command.origin));
        }
    }
    None
}

fn at<'a>(root: &'a mut Node, path: &[usize]) -> &'a mut Node {
    path.iter().fold(root, |node, &index| &mut node.children[index])
}

/// Elements that place their parts by what those draw, and some that do not. `B` is a letter, and `S` has the
/// phantom.
const FORMS: [&str; 18] = [
    "<mroot>BS</mroot>",
    "<mroot>SB</mroot>",
    "<msub>BS</msub>",
    "<msup>BS</msup>",
    "<msubsup>BSS</msubsup>",
    "<msup>SB</msup>",
    "<msub>SB</msub>",
    "<mmultiscripts>BSS<mprescripts/>SS</mmultiscripts>",
    "<mmultiscripts>S<mprescripts/>BB</mmultiscripts>",
    "<mfrac bevelled='true'>SB</mfrac>",
    "<mfrac bevelled='true'>BS</mfrac>",
    "<mfrac bevelled='true'>SS</mfrac>",
    "<mfrac>SB</mfrac>",
    "<munderover>BSS</munderover>",
    "<mover accent='true'>S<mo>^</mo></mover>",
    "<menclose notation='box'>S</menclose>",
    "<mfrac bevelled='true'><mtable><mtr><mtd>S</mtd></mtr><mtr><mtd>B</mtd></mtr></mtable>B</mfrac>",
    "<mroot>B<msup>BS</msup></mroot>",
];

/// Where the part `P` is in a longer one. A phantom takes the place of each `mrow@`.
const PLACES: [&str; 9] = [
    "<mrow@>P</mrow@>",
    "<mrow><mi>x</mi><mrow@>P</mrow@></mrow>",
    "<mrow><mrow@>P</mrow@><mi>x</mi></mrow>",
    "<mrow><mi>f</mi><mrow@>P</mrow@><mi>j</mi></mrow>",
    "<mrow><mi>x</mi><mrow@><mi>f</mi><mrow@>P</mrow@></mrow@></mrow>",
    "<mrow><mi>x</mi><mrow@ mathbackground='yellow'>P</mrow@></mrow>",
    "<mrow@ mathbackground='yellow'><mi>f</mi><mrow@ mathbackground='red'>P</mrow@></mrow@>",
    "<mstyle><mi>x</mi><mpadded><mrow@>P</mrow@></mpadded></mstyle>",
    "<mrow><mrow@>P</mrow@><mrow@>P</mrow@></mrow>",
];

const PARTS: [&str; 9] = [
    "<mi>f</mi><mi>j</mi>",
    "<mi>f</mi>",
    "<mi>j</mi>",
    "<mi>V</mi>",
    "<mfrac><mi>f</mi><mi>j</mi></mfrac>",
    "<msqrt><mi>f</mi></msqrt>",
    "<msup><mi>f</mi><mi>j</mi></msup>",
    "<mo>(</mo><mi>f</mi><mo>)</mo>",
    "<menclose notation='box'><mi>j</mi></menclose>",
];

#[test]
fn a_phantom_moves_nothing() {
    let Some(fonts) = stix() else { return };
    let (mut count, mut found) = (0, Vec::new());
    for dir in ["ltr", "rtl"] {
        for form in FORMS {
            for place in PLACES {
                for part in PARTS {
                    for base in ["<mi>A</mi>", "<mi>j</mi>"] {
                        let markup = format!("<math display='block' dir='{dir}'>{}</math>", form.replace('B', base).replace('S', &place.replace('P', part)));
                        // One part alone needs no row in the place of the phantom.
                        let alone = if part.matches("<m").count() == 1 { markup.replace(&format!("<mrow@>{part}</mrow@>"), part) } else { markup.clone() };
                        let lay_out = |markup: String| lines(&parse(markup.as_bytes()).unwrap(), &fonts, &Style::new(40.0), f64::INFINITY, None).unwrap();
                        count += 1;
                        found.extend(difference(&lay_out(alone.replace("mrow@", "mrow")), &lay_out(markup.replace("mrow@", "mphantom"))).map(|difference| format!("{markup}: {difference}")));
                    }
                }
            }
        }
    }
    assert!(found.is_empty(), "{} of {count}:\n{}", found.len(), found.join("\n"));
}

/// Each part of each formula of the layout tests in turn.
#[test]
fn a_phantom_moves_nothing_in_the_recorded_formulas() {
    let Some(fonts) = stix() else { return };
    let golden: Value = serde_json::from_str(include_str!("../../../tests/fixtures/golden/layout.json")).unwrap();
    let images: Images = golden["images"].as_object().unwrap().iter()
        .map(|(source, image)| (source.clone(), Image::new(image["width"].as_f64().unwrap(), image["height"].as_f64().unwrap())))
        .collect();
    let (mut count, mut differences) = (0, Vec::new());
    for case in golden["cases"].as_array().unwrap() {
        let Ok(root) = parse(case["markup"].as_str().unwrap().as_bytes()) else { continue };
        let width = case["maximumWidth"].as_f64().unwrap_or(f64::INFINITY);
        let mut pending: Vec<Vec<usize>> = vec![Vec::new()];
        while let Some(path) = pending.pop() {
            let mut root = root.clone();
            let node = at(&mut root, &path).clone();
            let fixed = node.is_token() || ["mtable", "mtr", "mlabeledtr", "mstack", "mlongdiv", "msgroup", "msrow", "mscarries", "mscarry"].contains(&node.name.as_str());
            if !node.is_token() {
                for index in 0..node.children.len() {
                    pending.push([path.clone(), vec![index]].concat());
                    let child = &node.children[index];
                    if fixed || ["none", "mprescripts", "annotation", "annotation-xml", "mtr", "mlabeledtr", "mtd"].contains(&child.name.as_str()) {
                        continue;
                    }
                    // The slope of a strike goes by the elements it is around, not by what they draw.
                    if node.name == "menclose" && node.children.len() == 1 {
                        continue;
                    }
                    let mut lay_out = |part: Node| {
                        at(&mut root, &path).children[index] = part;
                        lines(&root, &fonts, &Style::new(20.0).with_images(&images), width, None)
                    };
                    let mut within = |name: &str| lay_out(Node::new(name).with_children(vec![child.clone()]));
                    let (hidden, row) = (within("mphantom"), within("mrow"));
                    // The last, so that the formula is itself again.
                    let (Ok(visible), Ok(hidden), Ok(row)) = (lay_out(child.clone()), hidden, row) else { continue };
                    count += 1;
                    // Some elements mean something only to the element they are directly in, as a mark or a word
                    // of text does. An `mphantom` comes between the two as an `mrow` does.
                    if let Some(found) = difference(&visible, &hidden).filter(|_| difference(&row, &hidden).is_some()) {
                        differences.push(format!("{} {path:?} {index} {}: {found}", case["id"], child.name));
                    }
                }
            }
        }
    }
    assert!(count > 2000, "only {count} parts were hidden");
    assert!(differences.is_empty(), "{} of {count}:\n{}", differences.len(), differences.join("\n"));
}
