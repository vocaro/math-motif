//! Where the parts of formulas go, against LuaTeX with the same font. `tests/fixtures/core/tex-formulas.json` has
//! the formulas, in LaTeX and in MathML with their parts named; `tex-positions.json` the ink bounds of
//! each part as LuaTeX draws it, which `tools/externalvalidation/tex_positions.py` records; and
//! `tex-differences.json` the reviewed differences. See doc/developer-guide.md#comparison-with-tex.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use math_motif::display::{Color, DrawCommand, Item, flatten};
use math_motif::font::{Face, FontStack};
use math_motif::geometry::{Affine, Path, Point, Rect};
use math_motif::layout::{Style, layout};
use math_motif::mathml::{Node, parse};
use serde_json::Value;

mod common;

/// Points per em.
const SIZE: f64 = 100.0;
/// The most that an edge of a part may be from TeX's without a review, in ems.
const TOLERANCE: f64 = 0.02;
/// The most that a reviewed difference may be from what was reviewed, in ems.
const CHANGE: f64 = 0.005;
/// The part that is not marked.
const UNMARKED: &str = "unmarked";

const FORMULAS: &str = include_str!("../../../tests/fixtures/core/tex-formulas.json");
const POSITIONS: &str = include_str!("../../../tests/fixtures/core/tex-positions.json");
const DIFFERENCES: &str = include_str!("../../../tests/fixtures/core/tex-differences.json");

/// The left, bottom, right and top of a part's ink in ems, x from the formula's leftmost ink and y up
/// from its baseline.
type Bounds = [f64; 4];

/// Gives each element that has an `id` a color of its own, which its descendants without one take, as
/// a part's own ink is what LuaTeX draws outside its inner parts.
fn color(node: &mut Node, names: &mut Vec<String>) {
    if let Some(name) = node.attributes.remove("id") {
        names.push(name);
        node.attributes.insert("mathcolor".into(), format!("#{:06x}", names.len()));
    }
    node.children.iter_mut().for_each(|child| color(child, names));
}

/// The bounds of an item's ink. A run's outlines give them, as the recorded ones, not its own measure.
fn ink(command: &DrawCommand, faces: &[Arc<Face>]) -> Option<(Color, Rect)> {
    let (color, bounds) = match command.item {
        Item::Glyphs(run) => {
            let scale = run.size / faces[run.font].units_per_em();
            let mut all = Path::new();
            for (&glyph, at) in run.glyphs.iter().zip(&run.positions) {
                let placed = Affine { a: scale, b: 0.0, c: 0.0, d: scale, tx: at.x, ty: at.y };
                all.elements.extend(faces[run.font].outline(glyph)?.transformed(&placed).elements);
            }
            (run.color, all.bounds()?)
        }
        Item::Rect(rect, color) => (*color, *rect),
        Item::Path { path, color, fill: true, .. } => (*color, path.bounds()?),
        Item::Path { path, line_width, color, .. } => {
            let (bounds, half) = (path.bounds()?, line_width / 2.0);
            (*color, Rect::new(bounds.x - half, bounds.y - half, bounds.width + line_width, bounds.height + line_width))
        }
        _ => return None,
    };
    Some((color, bounds.offset(command.origin.x, command.origin.y)))
}

/// Where Math Motif draws the parts of a formula.
fn drawn(formula: &Value, fonts: &FontStack) -> BTreeMap<String, Bounds> {
    let mut node = parse(format!("<math>{}</math>", formula["markup"].as_str().unwrap()).as_bytes()).unwrap();
    let mut names = Vec::new();
    color(&mut node, &mut names);
    // TeX makes scripts as small as the font asks; so does Math Motif with no minimum size.
    if formula["defaultMinimumSize"] != true {
        node.attributes.insert("scriptminsize".into(), "1pt".into());
    }
    let laid_out = layout(&node, fonts, &Style { display: formula["display"] == true, ..Style::new(SIZE) }).unwrap();
    let mut commands = Vec::new();
    flatten(&laid_out.rows[0].items, Point::new(0.0, 0.0), &mut commands);
    let mut parts: BTreeMap<String, Rect> = BTreeMap::new();
    for (color, bounds) in commands.iter().filter_map(|command| ink(command, &laid_out.fonts)) {
        let index = [color.red, color.green, color.blue].iter().fold(0, |index, part| index * 256 + (part * 255.0).round() as usize);
        let name = if index == 0 { UNMARKED } else { &names[index - 1] };
        parts.entry(name.to_string()).and_modify(|part| *part = part.union(&bounds)).or_insert(bounds);
    }
    let left = parts.values().map(|part| part.x).fold(f64::INFINITY, f64::min);
    parts.into_iter().map(|(name, part)| (name, [part.x - left, part.y, part.max_x() - left, part.max_y()].map(|edge| edge / SIZE))).collect()
}

fn bounds(value: &Value) -> Bounds {
    let edges: Vec<f64> = value.as_array().unwrap().iter().map(|edge| edge.as_f64().unwrap()).collect();
    edges.try_into().unwrap()
}

/// How far each edge of a part is from TeX's, or why there is nothing to compare.
fn difference(ours: Option<&Bounds>, theirs: Option<&Value>) -> Result<Bounds, &'static str> {
    let ours = ours.ok_or("Math Motif does not draw it")?;
    let theirs = bounds(theirs.ok_or("TeX does not draw it")?);
    Ok(std::array::from_fn(|edge| ours[edge] - theirs[edge]))
}

/// What is wrong with a part, given its review.
fn problem(difference: Result<Bounds, &str>, review: Option<&Value>) -> Option<String> {
    let difference = match difference {
        Ok(difference) => difference,
        Err(problem) => return Some(problem.into()),
    };
    let shown = difference.map(|edge| (edge * 1000.0).round() / 1000.0);
    let differs = difference.iter().any(|edge| edge.abs() > TOLERANCE);
    match review {
        None if differs => Some(format!("{shown:?} em from TeX, without a review")),
        // One within the change that a review allows of the tolerance is not stale.
        Some(_) if difference.iter().all(|edge| edge.abs() < TOLERANCE - CHANGE) => Some("no longer differs from TeX; remove its review".into()),
        Some(review) => {
            let observed = bounds(&review["observed"]);
            let changed = observed.iter().zip(difference).any(|(observed, edge)| (observed - edge).abs() > CHANGE);
            changed.then(|| format!("{shown:?} em from TeX, and {observed:?} when it was reviewed"))
        }
        None => None,
    }
}

#[test]
fn parts_are_where_tex_puts_them() {
    let Some(data) = common::read_system_font("Supplemental/STIXTwoMath.otf") else { return };
    let fonts = FontStack::new(Arc::new(Face::new(Arc::from(data), 0, &[]).unwrap()));
    let formulas: Value = serde_json::from_str(FORMULAS).unwrap();
    let positions: Value = serde_json::from_str(POSITIONS).unwrap();
    let reviews: Value = serde_json::from_str(DIFFERENCES).unwrap();
    let (reasons, reviews) = (reviews["reasons"].as_object().unwrap(), reviews["differences"].as_object().unwrap());
    let (mut problems, mut compared, mut used) = (Vec::new(), BTreeSet::new(), BTreeSet::new());
    for formula in formulas.as_array().unwrap() {
        let id = formula["id"].as_str().unwrap();
        let ours = drawn(formula, &fonts);
        let Some(theirs) = positions["formulas"][id].as_object() else {
            problems.push(format!("{id}: no positions from TeX; run tools/externalvalidation/tex_positions.py"));
            continue;
        };
        for part in ours.keys().chain(theirs.keys()).collect::<BTreeSet<_>>() {
            let name = format!("{id}/{part}");
            if let Some(problem) = problem(difference(ours.get(part), theirs.get(part)), reviews.get(&name)) {
                problems.push(format!("{name}: {problem}"));
            }
            compared.insert(name);
        }
    }
    for (name, review) in reviews {
        if !compared.contains(name) {
            problems.push(format!("{name}: a review of a part that is not there"));
        }
        let reason = review["reason"].as_str().unwrap();
        used.insert(reason);
        if reasons.get(reason).is_none_or(|entry| entry["reason"].as_str().is_none_or(str::is_empty)) {
            problems.push(format!("{name}: no reason named {reason}"));
        }
    }
    problems.extend(reasons.keys().filter(|reason| !used.contains(reason.as_str())).map(|reason| format!("{reason}: a reason without a difference")));
    assert!(problems.is_empty(), "{} problems in {} parts:\n{}", problems.len(), compared.len(), problems.join("\n"));
}

#[test]
fn a_misplaced_part_is_a_problem_and_a_review_holds_only_for_what_was_reviewed() {
    let review = serde_json::json!({"observed": [0.1, 0.0, 0.1, 0.0], "reason": "moved"});
    assert_eq!(problem(Ok([0.01, 0.0, -0.01, 0.0]), None), None);
    assert!(problem(Ok([0.0, 0.03, 0.0, 0.03]), None).unwrap().contains("without a review"));
    assert_eq!(problem(Ok([0.102, 0.0, 0.102, 0.0]), Some(&review)), None);
    assert!(problem(Ok([0.12, 0.0, 0.12, 0.0]), Some(&review)).unwrap().contains("when it was reviewed"));
    assert!(problem(Ok([0.0; 4]), Some(&review)).unwrap().contains("remove its review"));
    assert!(problem(difference(None, None), Some(&review)).is_some());
}
