//! Font faces read from bytes, checked against CoreText.
//!
//! `fixtures/coretext-metrics.json` records CoreText's measurements of the test fonts in
//! `Tests/MathMLMotifTests/ExternalFixtures/fonts` and of the system's STIX Two Math, at a size
//! equal to units per em, made by `fixtures/coretext_metrics.swift`. Fonts that are not on this
//! machine are skipped and counted.

use std::path::PathBuf;
use std::sync::Arc;

use mathml_motif::font::{Face, MathKernCorner};
use read_fonts::types::Tag;
use read_fonts::{FontRef, TableProvider};
use serde_json::{Value, json};

mod common;

const FONT_DIRECTORY: &str = "Tests/MathMLMotifTests/ExternalFixtures/fonts";

/// CoreText reports vertical metrics through a point-size conversion that is off by a few
/// thousandths of a design unit.
const METRIC_TOLERANCE: f64 = 0.01;
/// CoreText's glyph bounds for CFF outlines are rounded to whole units.
const INK_TOLERANCE: f64 = 1.0;

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/coretext-metrics.json")).expect("fixture parses")
}

/// A project font, or with `system:`, a system font, which may be missing.
fn read(file: &str) -> Option<Vec<u8>> {
    match file.strip_prefix("system:") {
        Some(name) => common::read_system_font(&format!("Supplemental/{name}")),
        None => Some(std::fs::read(common::repository().join(FONT_DIRECTORY).join(file)).unwrap()),
    }
}

fn load(record: &Value) -> Option<Face> {
    let data = read(record["file"].as_str()?)?;
    let variations: Vec<(Tag, f64)> = record["variation"]
        .as_object()?
        .iter()
        .map(|(tag, value)| (Tag::new_checked(tag.as_bytes()).unwrap(), value.as_f64().unwrap()))
        .collect();
    Face::new(Arc::from(data), 0, &variations)
}

fn number(value: &Value) -> f64 {
    value.as_f64().expect("a number")
}

#[test]
fn faces_match_coretext() {
    let fixture = fixture();
    let fonts = fixture["fonts"].as_array().unwrap();
    let (mut checked, mut skipped) = (0, 0);
    let mut failures = Vec::new();
    for record in fonts {
        let file = record["file"].as_str().unwrap();
        let label = format!("{file} {}", record["variation"]);
        let Some(face) = load(record) else {
            assert!(file.starts_with("system:"), "{label}: a project font must load");
            skipped += 1;
            continue;
        };
        checked += 1;
        assert_eq!(face.units_per_em(), number(&record["unitsPerEm"]), "{label}");
        if record["variation"].as_object().unwrap().is_empty() {
            assert_eq!(face.postscript_name().as_deref(), record["postScriptName"].as_str(), "{label}");
        }
        let (ascent, descent) = face.vertical_metrics();
        for (name, ours, theirs) in [
            ("ascent", ascent, number(&record["ascent"])),
            ("descent", descent, number(&record["descent"])),
            ("x-height", face.x_height(), number(&record["xHeight"])),
        ] {
            if (ours - theirs).abs() > METRIC_TOLERANCE {
                failures.push(format!("{label}: {name} {ours} vs CoreText {theirs}"));
            }
        }
        for character in record["characters"].as_array().unwrap() {
            let scalar = char::from_u32(character["scalar"].as_u64().unwrap() as u32).unwrap();
            let expected = character["glyph"].as_u64().unwrap() as u16;
            if face.glyph(scalar) != Some(expected) {
                failures.push(format!("{label}: U+{:04X} {:?} vs CoreText {expected}", scalar as u32, face.glyph(scalar)));
            }
        }
        for glyph in record["glyphs"].as_array().unwrap() {
            let id = glyph["glyph"].as_u64().unwrap() as u16;
            let advance = face.advance(id).unwrap_or(f64::NAN);
            if (advance - number(&glyph["advance"])).abs() > METRIC_TOLERANCE {
                failures.push(format!("{label}: glyph {id} advance {advance} vs CoreText {}", glyph["advance"]));
            }
            let ink: Vec<f64> = glyph["ink"].as_array().unwrap().iter().map(number).collect();
            let ours = face.ink(id).unwrap_or_default();
            let ours = [ours.x, ours.y, ours.width, ours.height];
            if ours.iter().zip(&ink).any(|(a, b)| (a - b).abs() > INK_TOLERANCE) {
                failures.push(format!("{label}: glyph {id} ink {ours:?} vs CoreText {ink:?}"));
            }
        }
    }
    eprintln!("checked {checked} faces, skipped {skipped} not installed here");
    assert!(checked >= 40 - skipped && checked > 0);
    assert!(failures.is_empty(), "{} differences:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn math_tables_load_from_faces() {
    let data = read("fraction-axisheight7000-rulethickness1000.otf").unwrap();
    let face = Face::new(Arc::from(data), 0, &[]).unwrap();
    let table = face.math_table(None).expect("a MATH table");
    // The WPT font's name gives its constants in design units.
    assert_eq!(table.constants().axis_height * face.units_per_em(), 7000.0);
    assert_eq!(table.constants().fraction_rule_thickness * face.units_per_em(), 1000.0);

    let ahem = read("Ahem.ttf").unwrap();
    assert!(Face::new(Arc::from(ahem), 0, &[]).unwrap().math_table(None).is_none());
    assert!(Face::new(Arc::from(vec![0u8; 12]), 0, &[]).is_none());
}

#[test]
fn variations_reach_the_math_table() {
    let data: Arc<[u8]> = Arc::from(read("MathMLVariationTest.ttf").unwrap());
    let regular = Face::new(data.clone(), 0, &[]).unwrap().math_table(None).unwrap();
    let heavy = Face::new(data.clone(), 0, &[(Tag::new(b"wght"), 900.0)]).unwrap().math_table(None).unwrap();
    // The project's variable test font varies its MATH values with weight.
    let moved = regular.constants() != heavy.constants()
        || (0..8u16).any(|glyph| {
            regular.italics_correction(glyph, None) != heavy.italics_correction(glyph, None)
                || regular.kern(glyph, MathKernCorner::TopRight, 0.0, None)
                    != heavy.kern(glyph, MathKernCorner::TopRight, 0.0, None)
        });
    assert!(moved, "weight 900 changes some MATH value");
    let unknown = Face::new(data, 0, &[(Tag::new(b"zzzz"), 1.0), (Tag::new(b"wght"), f64::NAN)]).unwrap();
    assert_eq!(unknown.math_table(None).unwrap().constants(), regular.constants());
}

#[test]
fn installed_stix_two_math_has_its_math_table() {
    let Some(data) = read("system:STIXTwoMath.otf") else {
        eprintln!("STIX Two Math is not installed here");
        return;
    };
    let face = Face::new(Arc::from(data), 0, &[]).unwrap();
    let table = face.math_table(None).unwrap();
    let c = table.constants();
    assert!(c.axis_height > 0.2 && c.axis_height < 0.3, "{}", c.axis_height);
    assert!(c.fraction_rule_thickness > 0.0);
    let paren = face.glyph('(').unwrap();
    let construction = table.construction(paren, true, None).expect("a stretchy parenthesis");
    assert!(construction.variants.len() > 1);
    assert!(!construction.parts.is_empty());
}

/// The SHA-256 of `data`, by the system's tool: `shasum`, or `sha256sum` where there is none, as on Android.
fn sha256(data: &[u8]) -> Option<String> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let spawn = |tool: &str, arguments: &[&str]| Command::new(tool).args(arguments).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().ok();
    let mut tool = spawn("shasum", &["-a", "256"]).or_else(|| spawn("sha256sum", &[]))?;
    tool.stdin.take()?.write_all(data).ok()?;
    let output = tool.wait_with_output().ok()?;
    String::from_utf8(output.stdout).ok()?.split_whitespace().next().map(str::to_string)
}

/// Every record of STIX Two Math's MATH table as fontTools decodes it
/// (`tools/externalvalidation/font_oracle.py`), and that no other glyph has one. An installed font
/// that is not the oracle's is skipped, or fails with MATHML_REQUIRE_FONT_ORACLE=1; MATHML_FONT_ORACLE
/// names another oracle.
#[test]
fn the_math_table_agrees_with_fonttools() {
    let Some(data) = read("system:STIXTwoMath.otf") else {
        eprintln!("STIX Two Math is not installed here");
        return;
    };
    let oracle = std::env::var("MATHML_FONT_ORACLE").map(PathBuf::from).unwrap_or_else(|_| {
        common::repository().join("Tests/MathMLMotifTests/ExternalFixtures/stix-fonttools.json")
    });
    let oracle: Value = serde_json::from_slice(&std::fs::read(oracle).unwrap()).unwrap();
    let math = FontRef::new(&data).unwrap().data_for_tag(Tag::new(b"MATH")).unwrap().as_bytes().to_vec();
    if sha256(&math).as_deref() != oracle["mathSHA256"].as_str() {
        let message = "the installed STIX Two Math is not the oracle's: make a new one with font_oracle.py and name it in MATHML_FONT_ORACLE";
        assert!(std::env::var("MATHML_REQUIRE_FONT_ORACLE").as_deref() != Ok("1"), "{message}");
        eprintln!("{message}");
        return;
    }
    let face = Face::new(Arc::from(data), 0, &[]).unwrap();
    assert_eq!(face.postscript_name().as_deref(), oracle["postScriptName"].as_str());
    assert_eq!(face.units_per_em(), number(&oracle["unitsPerEm"]));
    assert_eq!(u64::from(face.glyph_count()), oracle["glyphCount"].as_u64().unwrap());
    let table = face.math_table(None).unwrap();
    // The fields by their names in the specification: `axis_height: 0.258` is axisHeight.
    let constants = format!("{:?}", table.constants());
    let fields = constants.split_once('{').unwrap().1.trim_end_matches('}').split(',').filter(|field| !field.trim().is_empty());
    let mut found = 0;
    for field in fields {
        let (name, value) = field.split_once(':').unwrap();
        let mut words = name.trim().split('_');
        let mut name = words.next().unwrap().to_string();
        words.for_each(|word| name.extend(word[..1].to_uppercase().chars().chain(word[1..].chars())));
        let value: f64 = value.trim().parse().unwrap();
        assert!((value - number(&oracle["constants"][&name])).abs() <= 1e-12, "{name}: {value}");
        found += 1;
    }
    assert_eq!(found, oracle["constants"].as_object().unwrap().len());
    assert_eq!(table.min_connector_overlap(), number(&oracle["minConnectorOverlap"]));
    for glyph in 0..face.glyph_count() as u16 {
        let key = glyph.to_string();
        assert_eq!(table.italics_correction(glyph, None), oracle["italics"][&key].as_f64(), "italics of glyph {glyph}");
        assert_eq!(table.top_accent_attachment(glyph, None), oracle["accents"][&key].as_f64(), "accent of glyph {glyph}");
        for (vertical, direction) in [(false, "horizontal"), (true, "vertical")] {
            let expected = &oracle[direction][&key];
            let actual = table.construction(glyph, vertical, None).map(|construction| {
                let variants: Vec<Value> = construction.variants.iter().map(|variant| json!([variant.glyph, variant.advance])).collect();
                let parts: Vec<Value> = construction
                    .parts
                    .iter()
                    .map(|part| json!([part.glyph, part.start_connector, part.end_connector, part.full_advance, part.is_extender]))
                    .collect();
                json!([construction.assembly_italics_correction, variants, parts])
            });
            let expected = (!expected.is_null()).then(|| {
                let list = |name: &str, fields: &[&str]| -> Vec<Value> {
                    let records = expected[name].as_array().unwrap().iter();
                    records.map(|record| fields.iter().map(|field| if *field == "glyph" || *field == "isExtender" { record[*field].clone() } else { json!(number(&record[*field])) }).collect()).collect()
                };
                json!([
                    number(&expected["assemblyItalicsCorrection"]),
                    list("variants", &["glyph", "advance"]),
                    list("parts", &["glyph", "startConnector", "endConnector", "fullAdvance", "isExtender"])
                ])
            });
            assert_eq!(actual, expected, "glyph {glyph}, {direction}");
        }
    }
}
