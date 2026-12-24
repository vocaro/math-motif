//! Pairs of formulas for each element and attribute of MathML 3's presentation markup (chapter 3),
//! listed in `tests/fixtures/core/mathml3-attributes.json` and laid out with STIX Two Math at 20
//! points. See doc/developer-guide.md#attribute-pairs.
//!
//! A row's `markup` is the body of a `math` element, with `@` where `set` goes. It is compared with
//! `same`, markup that means the same and must draw the same, or else with `differs` (by default
//! `markup` without `set`), which it must draw differently from. A row with a `gap` names a fault:
//! its comparison must fail, so closing the fault fails the row until the `gap` is removed.
//! `defaults` rows are checked again with `set` on an `mstyle` around them and on `math`.

use std::sync::Arc;

use math_motif::display::{Color, Item, flatten};
use math_motif::font::{Face, FontStack};
use math_motif::geometry::{PathElement, Point};
use math_motif::layout::{Image, Images, Style, lines};
use math_motif::mathml::parse;
use serde_json::Value;

mod common;

const TABLE: &str = include_str!("../../../tests/fixtures/core/mathml3-attributes.json");
const DOCUMENT: &str = include_str!("../../../doc/supported-attributes.md");

/// What a formula draws: what is seen, its extents, and whether any of it is a missing-character
/// box. However the items are grouped, the same drawing has the same picture.
struct Picture {
    ink: Vec<String>,
    extents: String,
    missing: bool,
}

fn picture(fonts: &FontStack, images: &Images, markup: &str, width: f64) -> Result<Picture, String> {
    let markup = if markup.starts_with("<math") { markup.to_string() } else { format!("<math>{markup}</math>") };
    let node = parse(markup.as_bytes()).map_err(|error| format!("{error}: {markup}"))?;
    let style = Style { images: Some(images), ..Style::new(20.0) };
    let formula = lines(&node, fonts, &style, width, None).map_err(|error| format!("{error}: {markup}"))?;
    let (mut ink, mut missing) = (Vec::new(), false);
    let seen = |color: &Color| color.alpha > 0.0;
    let color = |color: &Color| format!("{:.3} {:.3} {:.3} {:.3}", color.red, color.green, color.blue, color.alpha);
    for row in &formula.rows {
        let mut commands = Vec::new();
        flatten(&row.content.items, row.origin, &mut commands);
        for command in commands {
            let at = command.origin;
            let point = |p: &Point| format!("{:.3},{:.3}", unsigned_zero(at.x + p.x), unsigned_zero(at.y + p.y));
            let path = |elements: &[PathElement]| {
                elements.iter().map(|element| match element {
                    PathElement::MoveTo(p) => format!("M {}", point(p)),
                    PathElement::LineTo(p) => format!("L {}", point(p)),
                    PathElement::QuadTo(a, p) => format!("Q {} {}", point(a), point(p)),
                    PathElement::CurveTo(a, b, p) => format!("C {} {} {}", point(a), point(b), point(p)),
                    PathElement::Close => "Z".to_string(),
                }).collect::<Vec<_>>().join(" ")
            };
            match command.item {
                Item::Glyphs(run) => {
                    missing |= run.glyphs.contains(&0);
                    if !seen(&run.color) {
                        continue;
                    }
                    let face = Arc::as_ptr(&formula.fonts[run.font]);
                    for (glyph, position) in run.glyphs.iter().zip(&run.positions) {
                        let reflection = run.reflection_width.map(|x| format!("{:.3}", at.x + x));
                        ink.push(format!("glyph {face:p} {glyph} {:.3} at {} {} {reflection:?} {:?}", run.size, point(position), color(&run.color), run.glyph_transform));
                    }
                }
                Item::Rect(rect, fill) if seen(fill) => {
                    ink.push(format!("rect {} {:.3} {:.3} {}", point(&Point::new(rect.x, rect.y)), rect.width, rect.height, color(fill)));
                }
                Item::Path { path: shape, line_width, color: stroke, fill } if seen(stroke) => {
                    ink.push(format!("path {} {line_width:.3} {fill} {}", path(&shape.elements), color(stroke)));
                }
                Item::Dashes { path: shape, line_width, color: stroke, lengths } if seen(stroke) => {
                    ink.push(format!("dashes {} {line_width:.3} {lengths:.3?} {}", path(&shape.elements), color(stroke)));
                }
                Item::Image { source, rect, color: fill } => {
                    ink.push(format!("image {source} {} {:.3} {:.3} {}", point(&Point::new(rect.x, rect.y)), rect.width, rect.height, color(fill)));
                }
                _ => {}
            }
        }
    }
    // The order of glyphs among themselves does not show, and differs between equivalent markup.
    for run in ink.chunk_by_mut(|left, right| left.starts_with("glyph ") && right.starts_with("glyph ")) {
        run.sort();
    }
    let extents = format!("{:.3} {:.3} {:.3}", formula.width, formula.ascent, formula.descent);
    Ok(Picture { ink, extents, missing })
}

/// `value`, with what rounds to zero at three places never written as `-0.000`.
fn unsigned_zero(value: f64) -> f64 {
    if value.abs() < 0.0005 { 0.0 } else { value }
}

/// Whether `left` and `right` draw alike (`same`) or unlike. A missing-character box, or markup
/// that cannot be laid out, is neither.
fn compare(fonts: &FontStack, images: &Images, left: &str, right: &str, same: bool, width: f64) -> Result<(), String> {
    let (left_picture, right_picture) = (picture(fonts, images, left, width)?, picture(fonts, images, right, width)?);
    if left_picture.missing || right_picture.missing {
        return Err(format!("a missing-character box: {left} and {right}"));
    }
    let alike = left_picture.ink == right_picture.ink;
    match same {
        true if !alike || left_picture.extents != right_picture.extents => Err(format!("drawn differently: {left} and {right}")),
        false if alike => Err(format!("drawn the same: {left} and {right}")),
        _ => Ok(()),
    }
}

fn text<'a>(row: &'a Value, key: &str) -> Option<&'a str> {
    row.get(key).map(|value| value.as_str().unwrap_or_else(|| panic!("{key} is not text: {row}")))
}

/// The comparisons a row stands for: (which gap field, left, right, whether they draw alike).
fn comparisons(row: &Value) -> Vec<(&'static str, String, String, bool)> {
    let markup = text(row, "markup").expect("markup");
    let set = text(row, "set");
    let with = markup.replace('@', set.unwrap_or(""));
    let plain = markup.replace('@', "");
    let (other, same) = match text(row, "same") {
        Some(same) => (same.to_string(), true),
        None => (text(row, "differs").map_or_else(|| plain.clone(), |other| other.replace('@', "")), false),
    };
    let mut result = vec![("gap", with.clone(), other, same)];
    if row.get("defaults").is_some() {
        let set = set.expect("defaults need set");
        result.push(("mstyleGap", format!("<mstyle {set}><mrow>{plain}</mrow></mstyle>"), with.clone(), true));
        result.push(("mathGap", format!("<math {set}>{plain}</math>"), with, true));
    }
    result
}

fn images(table: &Value) -> Images {
    let mut images = Images::new();
    for (source, size) in table["images"].as_object().expect("images") {
        images.insert(source.clone(), Image::new(size[0].as_f64().unwrap(), size[1].as_f64().unwrap()));
    }
    images
}

#[test]
fn each_row_draws_as_the_specification_expects() {
    let Some(data) = common::read_system_font("Supplemental/STIXTwoMath.otf") else { return };
    let fonts = FontStack::new(Arc::new(Face::new(Arc::from(data), 0, &[]).unwrap()));
    let table: Value = serde_json::from_str(TABLE).unwrap();
    let images = images(&table);
    let mut failures = Vec::new();
    for row in table["rows"].as_array().unwrap() {
        let name = format!("{} {} (MathML 3, {}): {}", text(row, "element").unwrap(), text(row, "attribute").unwrap_or(""), text(row, "section").unwrap(), text(row, "expects").unwrap());
        let width = row.get("width").map_or(f64::INFINITY, |width| width.as_f64().unwrap());
        let comparisons = comparisons(row);
        for field in ["mstyleGap", "mathGap"] {
            assert!(row.get(field).is_none() || comparisons.iter().any(|(found, ..)| *found == field), "{name}: {field} without defaults");
        }
        for (field, left, right, same) in comparisons {
            match (compare(&fonts, &images, &left, &right, same, width), text(row, field)) {
                (Ok(()), None) | (Err(_), Some(_)) => {}
                (Err(fault), None) => failures.push(format!("{name}\n    {fault}{}", if field == "gap" { String::new() } else { format!(" (the check {field} names)") })),
                (Ok(()), Some(gap)) => failures.push(format!("{name}\n    gap {gap} is closed: remove {field} from the row")),
            }
        }
    }
    assert!(failures.is_empty(), "{} rows of tests/fixtures/core/mathml3-attributes.json:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn a_missing_character_box_never_counts_as_drawn() {
    let Some(data) = common::read_system_font("Supplemental/STIXTwoMath.otf") else { return };
    let fonts = FontStack::new(Arc::new(Face::new(Arc::from(data), 0, &[]).unwrap()));
    for same in [true, false] {
        // A private-use character, which the font does not have.
        let fault = compare(&fonts, &Images::new(), "<mi>\u{F8FF}</mi>", if same { "<mi>\u{F8FF}</mi>" } else { "<mi>x</mi>" }, same, f64::INFINITY);
        assert!(fault.unwrap_err().starts_with("a missing-character box"));
    }
}

#[test]
fn every_element_has_a_row() {
    let table: Value = serde_json::from_str(TABLE).unwrap();
    for element in table["elements"].as_array().unwrap() {
        assert!(table["rows"].as_array().unwrap().iter().any(|row| row["element"] == *element), "{element} has no row");
    }
}

/// `doc/supported-attributes.md`, as the table has it.
fn document(table: &Value) -> String {
    let mut result = String::from(
        "# Supported presentation elements and attributes\n\n\
         This lists the elements and attributes of [MathML 3, chapter 3](https://www.w3.org/TR/MathML3/chapter3.html), and what Math Motif draws of each. \
         It is written from the table that tests them, `tests/fixtures/core/mathml3-attributes.json` ([developer guide](developer-guide.md#attribute-pairs)). \
         The [user guide](user-guide.md#supported-markup) describes how they are drawn.\n",
    );
    let rows = table["rows"].as_array().unwrap();
    for element in table["elements"].as_array().unwrap() {
        let element = element.as_str().unwrap();
        let mut attributes: Vec<&str> = Vec::new();
        for row in rows.iter().filter(|row| row["element"] == element) {
            let attribute = text(row, "attribute").unwrap_or("");
            if !attributes.contains(&attribute) {
                attributes.push(attribute);
            }
        }
        let mut drawn = Vec::new();
        let mut faults = Vec::new();
        for attribute in attributes {
            let label = if attribute.is_empty() { "the element".to_string() } else { format!("`{attribute}`") };
            let mut missed: Vec<String> = Vec::new();
            for row in rows.iter().filter(|row| row["element"] == element && text(row, "attribute").unwrap_or("") == attribute) {
                for (field, ..) in comparisons(row) {
                    if row.get(field).is_none() {
                        continue;
                    }
                    let expects = text(row, "expects").unwrap();
                    let missing = match field {
                        "mstyleGap" => format!("As a default from `mstyle`: {expects}"),
                        "mathGap" => format!("As a default from `math`: {expects}"),
                        _ => expects.to_string(),
                    };
                    if !missed.contains(&missing) {
                        missed.push(missing);
                    }
                }
            }
            if missed.is_empty() {
                drawn.push(label);
            } else {
                faults.extend(missed.into_iter().map(|missing| format!("- {label}: {missing}\n")));
            }
        }
        result.push_str(&format!("\n## `{element}`\n\n"));
        if !drawn.is_empty() {
            result.push_str(&format!("As the specification expects: {}.\n", drawn.join(", ")));
        }
        if !faults.is_empty() {
            let gap = if drawn.is_empty() { "" } else { "\n" };
            result.push_str(&format!("{gap}Not drawn as the specification expects:\n\n{}", faults.concat()));
        }
    }
    result.push_str("\n## Not in the table\n\n| Element | Attribute | Reason |\n| --- | --- | --- |\n");
    for omitted in table["omitted"].as_array().unwrap() {
        result.push_str(&format!("| {} | {} | {} |\n", text(omitted, "element").unwrap(), text(omitted, "attribute").unwrap(), text(omitted, "reason").unwrap()));
    }
    result
}

#[test]
fn the_document_agrees_with_the_table() {
    let expected = document(&serde_json::from_str(TABLE).unwrap());
    if std::env::var_os("UPDATE_SUPPORTED_ATTRIBUTES").is_some() {
        std::fs::write(common::repository().join("doc/supported-attributes.md"), &expected).unwrap();
        return;
    }
    assert!(
        DOCUMENT.replace("\r\n", "\n") == expected,
        "doc/supported-attributes.md is not what the table says; write it with UPDATE_SUPPORTED_ATTRIBUTES=1 cargo test --manifest-path src/Cargo.toml --test attribute_pairs"
    );
}
