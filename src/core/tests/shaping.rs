//! Shaping, checked against CoreText.
//!
//! `tests/fixtures/coretext/coretext-shaping.json` records how CoreText shapes each case as the Swift engine
//! does, at a size equal to units per em, made by `tests/fixtures/coretext/coretext_shaping.swift`. Glyphs from
//! the case's own font must match CoreText's in identity, position and cluster. Glyphs CoreText
//! takes from its fallback cascade must come from a fallback here too, though the system may
//! choose another font for them. Fonts not on this machine are skipped and counted.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use math_motif::font::{Face, Fallback, FontStack, Tag};
use math_motif::internals::text::{BaseDirection, shape};
use serde_json::Value;

/// Positions within a hundredth of a design unit: CoreText reports them as floating point.
const TOLERANCE: f64 = 0.01;

fn fixture() -> Value {
    serde_json::from_str(include_str!("../../../tests/fixtures/coretext/coretext-shaping.json")).expect("fixture parses")
}

mod common;

/// A project font, by its path in the repository.
fn path(font: &str) -> PathBuf {
    common::repository().join(font)
}

fn load(font: &str) -> Option<Arc<Face>> {
    load_at(font, &[])
}

fn load_at(font: &str, variations: &[(Tag, f64)]) -> Option<Arc<Face>> {
    let data = match font.strip_prefix("system:") {
        Some(name) => common::read_system_font(name)?,
        None => std::fs::read(path(font)).ok()?,
    };
    Face::new(Arc::from(data), 0, variations).ok().map(Arc::new)
}

#[cfg(feature = "system-fonts")]
fn system() -> Option<Arc<dyn Fallback>> {
    static FONTS: OnceLock<Arc<math_motif::font::SystemFonts>> = OnceLock::new();
    Some(FONTS.get_or_init(|| Arc::new(math_motif::font::SystemFonts::new())).clone())
}

#[cfg(not(feature = "system-fonts"))]
fn system() -> Option<Arc<dyn Fallback>> {
    None
}

/// A UTF-16 offset into `text` as a UTF-8 byte offset.
fn byte_offset(text: &str, utf16: usize) -> usize {
    let mut units = 0;
    for (offset, character) in text.char_indices() {
        if units >= utf16 {
            return offset;
        }
        units += character.len_utf16();
    }
    text.len()
}

/// One glyph as drawn: its font, glyph, origin and cluster.
#[derive(Debug, Clone, PartialEq)]
struct Drawn {
    font: String,
    glyph: u16,
    x: f64,
    y: f64,
    cluster: usize,
}

fn direction(name: &str) -> BaseDirection {
    match name {
        "ltr" => BaseDirection::LeftToRight,
        "rtl" => BaseDirection::RightToLeft,
        _ => BaseDirection::Natural,
    }
}

#[test]
fn shaping_matches_coretext() {
    let fixture = fixture();
    let (mut checked, mut skipped, mut fallback_glyphs, mut fallback_names_differ) = (0, 0, 0, 0);
    let mut failures = Vec::new();
    for case in fixture["cases"].as_array().unwrap() {
        let font = case["font"].as_str().unwrap();
        let text = case["text"].as_str().unwrap();
        let label = format!("{font} {text:?} {} ssty {}", case["direction"], case["scriptLevel"]);
        // CoreText applies `ssty` only where the font registers it for the text's own script;
        // here a script level shapes as `math`, which `ssty_selects_script_forms` checks.
        if case["scriptLevel"].as_u64().unwrap() > 0 {
            continue;
        }
        let variations: Vec<(Tag, f64)> = case["variation"].as_object().unwrap().iter()
            .map(|(tag, value)| (Tag::new(tag.as_bytes().try_into().unwrap()), value.as_f64().unwrap()))
            .collect();
        let Some(face) = load_at(font, &variations) else {
            assert!(font.starts_with("system:"), "{label}: a project font must load");
            skipped += 1;
            continue;
        };
        checked += 1;
        // CoreText names a variable font's instance; the case's own font is the one it was given.
        let primary = case["postScriptName"].as_str().unwrap().to_string();
        let mut fonts = FontStack::new(face.clone());
        if let Some(fallback) = system() {
            fonts = fonts.with_fallback(fallback);
        }
        let size = case["unitsPerEm"].as_f64().unwrap();
        let line = shape(text, &fonts, size, direction(case["direction"].as_str().unwrap()),
                         case["scriptLevel"].as_u64().unwrap() as u8);

        // CoreText does not always list a line's runs left to right: order them by position.
        let mut runs: Vec<&Value> = case["runs"].as_array().unwrap().iter().collect();
        runs.sort_by(|a, b| {
            let x = |run: &Value| run["positions"][0][0].as_f64().unwrap();
            x(a).total_cmp(&x(b))
        });
        let theirs: Vec<Drawn> = runs.into_iter().flat_map(|run| {
            let font = run["font"].as_str().unwrap().to_string();
            let glyphs = run["glyphs"].as_array().unwrap().clone();
            let positions = run["positions"].as_array().unwrap().clone();
            let indices = run["indices"].as_array().unwrap().clone();
            (0..glyphs.len()).map(move |index| Drawn {
                font: font.clone(),
                glyph: glyphs[index].as_u64().unwrap() as u16,
                x: positions[index][0].as_f64().unwrap(),
                y: positions[index][1].as_f64().unwrap(),
                cluster: byte_offset(text, indices[index].as_u64().unwrap() as usize),
            })
        }).collect();
        let ours: Vec<Drawn> = line.runs.iter().flat_map(|run| {
            let font = if Arc::ptr_eq(&run.face, &face) { primary.clone() } else { run.face.postscript_name().unwrap_or_default() };
            (0..run.glyphs.len()).map(move |index| Drawn {
                font: font.clone(),
                glyph: run.glyphs[index],
                x: run.positions[index].x,
                y: run.positions[index].y,
                cluster: run.clusters[index],
            })
        }).collect();

        // Glyphs of the case's own font, in visual order, with their position from the start
        // of their stretch of that font: fallback glyphs before them may differ in width.
        let own = |glyphs: &[Drawn]| -> Vec<(u16, f64, f64, usize)> {
            let mut result = Vec::new();
            let mut start: Option<f64> = None;
            for glyph in glyphs {
                if glyph.font == primary {
                    let origin = *start.get_or_insert(glyph.x);
                    result.push((glyph.glyph, glyph.x - origin, glyph.y, glyph.cluster));
                } else {
                    start = None;
                }
            }
            result
        };
        let (expected, actual) = (own(&theirs), own(&ours));
        if expected.len() != actual.len() {
            failures.push(format!("{label}: {} glyphs of {primary} vs CoreText {}\n  ours {ours:?}\n  theirs {theirs:?}",
                                  actual.len(), expected.len()));
            continue;
        }
        for (index, (a, b)) in actual.iter().zip(&expected).enumerate() {
            if a.0 != b.0 || (a.1 - b.1).abs() > TOLERANCE || (a.2 - b.2).abs() > TOLERANCE || a.3 != b.3 {
                failures.push(format!("{label}: glyph {index} {a:?} vs CoreText {b:?}"));
            }
        }
        let theirs_fallback: Vec<usize> = theirs.iter().filter(|g| g.font != primary).map(|g| g.cluster).collect();
        let ours_fallback: Vec<&Drawn> = ours.iter().filter(|g| g.font != primary).collect();
        fallback_glyphs += theirs_fallback.len();
        for cluster in &theirs_fallback {
            match ours_fallback.iter().find(|g| g.cluster == *cluster) {
                None => failures.push(format!("{label}: cluster {cluster} falls back in CoreText, not here")),
                Some(g) if theirs.iter().any(|t| t.cluster == *cluster && t.font != g.font) => fallback_names_differ += 1,
                Some(_) => {}
            }
        }
        if theirs_fallback.is_empty() {
            let width = case["width"].as_f64().unwrap();
            if (line.width - width).abs() > TOLERANCE {
                failures.push(format!("{label}: width {} vs CoreText {width}", line.width));
            }
        }
    }
    eprintln!("checked {checked} cases, skipped {skipped} whose fonts are not here; \
               {fallback_glyphs} fallback glyphs, {fallback_names_differ} from another font than CoreText's");
    assert!(checked > 0);
    assert!(failures.is_empty(), "{} differences:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn empty_and_unshapeable_text() {
    let face = load("tests/fixtures/fonts/Ahem.ttf").unwrap();
    let fonts = FontStack::new(face);
    let line = shape("", &fonts, 10.0, BaseDirection::Natural, 0);
    assert_eq!(line.width, 0.0);
    assert!(line.runs.is_empty());
    // Ahem lacks Arabic and has no fallback here: its .notdef is drawn.
    let line = shape("سلام", &fonts, 10.0, BaseDirection::Natural, 0);
    assert!(line.runs.iter().all(|run| run.glyphs.iter().all(|&glyph| glyph == 0)));
    assert!(line.runs.iter().all(|run| run.right_to_left));
}

#[test]
fn ssty_selects_script_forms() {
    let Some(face) = load("system:Supplemental/STIXTwoMath.otf") else { return };
    let fonts = FontStack::new(face);
    let glyphs = |text: &str, level| shape(text, &fonts, 1000.0, BaseDirection::Natural, level)
        .runs.iter().flat_map(|run| run.glyphs.clone()).collect::<Vec<_>>();
    // STIX Two Math's `ssty` is an alternate substitution under the `math` script: level 1
    // selects the first alternate and level 2 the second.
    for text in ["x", "𝑥", "2", "∂", "α", "+"] {
        let (base, first, second) = (glyphs(text, 0), glyphs(text, 1), glyphs(text, 2));
        assert_ne!(base, first, "{text} at level 1");
        assert_ne!(first, second, "{text} at level 2");
        // Levels past 2 are level 2.
        assert_eq!(second, glyphs(text, 7), "{text} past level 2");
    }
    // Arabic keeps its own script, and its joining, at a script level.
    let Some(arabic) = load("system:NotoSansArabic-Regular.ttf") else { return };
    let arabic = FontStack::new(arabic);
    let joined = |level| shape("سلام", &arabic, 1000.0, BaseDirection::Natural, level).runs[0].glyphs.clone();
    assert_eq!(joined(0), joined(1));
}

/// A face keeps how it shapes each script, direction and level, for a limited number of them: text is
/// shaped as by a face that has shaped nothing else.
#[test]
fn shaping_does_not_depend_on_what_a_face_shaped_before() {
    let used = FontStack::new(load("tests/fixtures/fonts/MathMLBidiTest.ttf").unwrap());
    let texts = ["AB", "אב", "بت", "αβ", "бг", "ab", "กข", "अआ", "가나", "あい", "漢字", "աբ"];
    for _ in 0..2 {
        for text in texts {
            for level in 0..3 {
                for direction in [BaseDirection::LeftToRight, BaseDirection::RightToLeft] {
                    let fresh = FontStack::new(load("tests/fixtures/fonts/MathMLBidiTest.ttf").unwrap());
                    let drawn = |fonts: &FontStack| {
                        let line = shape(text, fonts, 20.0, direction, level);
                        (line.width, line.runs.into_iter().map(|run| (run.glyphs, run.positions, run.right_to_left)).collect::<Vec<_>>())
                    };
                    assert_eq!(drawn(&used), drawn(&fresh), "{text} at level {level}");
                }
            }
        }
    }
}

#[test]
fn marks_and_joiners_keep_their_base_face() {
    let Some(face) = load("system:Supplemental/STIXTwoMath.otf") else { return };
    let ahem = load("tests/fixtures/fonts/Ahem.ttf").unwrap();
    // Ahem first: it has `x` but not the combining circumflex, which must stay with its `x`.
    let fonts = FontStack::new(ahem.clone()).with_face(face);
    let line = shape("x\u{0302}", &fonts, 1000.0, BaseDirection::Natural, 0);
    assert_eq!(line.runs.len(), 1);
    assert!(Arc::ptr_eq(&line.runs[0].face, &ahem));
}

#[test]
fn control_characters_take_no_room() {
    let Some(face) = load("system:Supplemental/STIXTwoMath.otf") else { return };
    let fonts = FontStack::new(face);
    let glyphs = |text: &str| shape(text, &fonts, 20.0, BaseDirection::Natural, 0).runs.iter().flat_map(|run| run.glyphs.clone()).collect::<Vec<_>>();
    assert_eq!(glyphs("a\u{0}b\u{1f}\u{7f}c\u{85}"), glyphs("abc"));
    assert!(glyphs("\u{0}").is_empty());
}

#[test]
fn a_mark_without_a_base_has_room_of_its_own() {
    let Some(face) = load("system:Supplemental/STIXTwoMath.otf") else { return };
    let fonts = FontStack::new(face);
    let line = shape("\u{301}", &fonts, 20.0, BaseDirection::Natural, 0);
    // As CoreText draws it: 5.68 points wide, with its ink from the line's start.
    assert!((line.width - 5.68).abs() < 0.001 && line.ink.unwrap().x.abs() < 0.001, "{} {:?}", line.width, line.ink);
    assert_eq!(shape("a\u{301}", &fonts, 20.0, BaseDirection::Natural, 0).width, shape("a", &fonts, 20.0, BaseDirection::Natural, 0).width);
}

#[cfg(target_os = "macos")]
#[test]
fn system_fallback_joins_emoji_and_has_the_math_alphabets() {
    let Some(fallback) = system() else { return };
    let fonts = FontStack::new(load("tests/fixtures/fonts/Ahem.ttf").unwrap()).with_fallback(fallback);
    let family = shape("👨\u{200d}👩\u{200d}👧", &fonts, 20.0, BaseDirection::Natural, 0);
    assert_eq!(family.runs.iter().map(|run| run.glyphs.len()).sum::<usize>(), 1);
    // Double-struck, script and fraktur letters.
    for letter in ["𝔸", "𝒜", "𝔄"] {
        assert!(shape(letter, &fonts, 20.0, BaseDirection::Natural, 0).runs[0].glyphs[0] != 0, "{letter}");
    }
}

#[test]
fn shaping_is_shareable_across_threads() {
    let Some(face) = load("system:Supplemental/STIXTwoMath.otf") else { return };
    let fonts = Arc::new(FontStack::new(face));
    let expected = shape("∑x+𝑦", &fonts, 12.0, BaseDirection::Natural, 0).width;
    let threads: Vec<_> = (0..16).map(|_| {
        let fonts = fonts.clone();
        std::thread::spawn(move || (0..50).map(|_| shape("∑x+𝑦", &fonts, 12.0, BaseDirection::Natural, 0).width).collect::<Vec<_>>())
    }).collect();
    for thread in threads {
        assert!(thread.join().unwrap().iter().all(|&width| width == expected));
    }
}

/// HarfBuzz spaces text by a font's `trak` table where there is a `STAT` too; CoreText does not.
#[test]
fn text_is_not_tracked() {
    let plain = std::fs::read(path("tests/fixtures/fonts/MathMLBidiTest.ttf")).unwrap();
    let count = u16::from_be_bytes([plain[4], plain[5]]);
    // One track, of 500 units at every size.
    let trak = [0u16, 1, 0, 12, 0, 0, 1, 1, 0, 32, 0, 0, 0, 36, 0, 0, 0, 12, 500, 0];
    let trak: Vec<u8> = trak.iter().flat_map(|value| value.to_be_bytes()).collect();
    let added = [(b"STAT", vec![0, 1, 0, 1, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2]), (b"trak", trak)];
    let mut records: Vec<([u8; 4], Vec<u8>)> = plain[12..12 + 16 * count as usize]
        .chunks(16)
        .map(|record| {
            let number = |at: usize| u32::from_be_bytes(record[at..at + 4].try_into().unwrap()) as usize;
            (record[..4].try_into().unwrap(), plain[number(8)..number(8) + number(12)].to_vec())
        })
        .filter(|(tag, _)| !added.iter().any(|(other, _)| *other == tag))
        .collect();
    records.extend(added.into_iter().map(|(tag, data)| (*tag, data)));
    records.sort();
    let mut tracked = plain[..4].to_vec();
    tracked.extend((records.len() as u16).to_be_bytes());
    tracked.extend([0; 6]);
    let mut offset = 12 + 16 * records.len();
    for (tag, data) in &records {
        tracked.extend(tag);
        tracked.extend([0; 4]);
        tracked.extend((offset as u32).to_be_bytes());
        tracked.extend((data.len() as u32).to_be_bytes());
        offset += data.len().next_multiple_of(4);
    }
    for (_, data) in &records {
        tracked.extend(data);
        tracked.resize(tracked.len().next_multiple_of(4), 0);
    }
    let width = |bytes: Vec<u8>| {
        let fonts = FontStack::new(Arc::new(Face::new(Arc::from(bytes), 0, &[]).unwrap()));
        shape("abc", &fonts, 1000.0, BaseDirection::Natural, 0).width
    };
    assert_eq!(width(tracked), width(plain));
}

/// A font that is copied to shape with keeps the tables that share bytes shared, and one whose tables
/// overlap to more than the file is refused.
#[test]
fn a_font_with_overlapping_tables_is_not_copied_past_its_size() {
    let plain = std::fs::read(path("tests/fixtures/fonts/MathMLBidiTest.ttf")).unwrap();
    let count = u16::from_be_bytes([plain[4], plain[5]]) as usize;
    let font = |shift: usize| {
        const ADDED: usize = 200;
        let mut records: Vec<([u8; 4], usize, usize)> = plain[12..12 + 16 * count].chunks(16).map(|record| {
            let number = |at: usize| u32::from_be_bytes(record[at..at + 4].try_into().unwrap()) as usize;
            (record[..4].try_into().unwrap(), number(8) + 16 * (ADDED + 2), number(12))
        }).filter(|(tag, ..)| ![b"STAT", b"trak"].contains(&tag)).collect();
        let start = 12 + 16 * (count + ADDED + 2);
        let length = plain.len() - 12 - 16 * count;
        records.extend((0..ADDED).map(|index| ([b'z', b'z', b'0' + (index / 64) as u8, b'0' + (index % 64) as u8], start + index * shift, length - index * shift)));
        records.extend([(*b"STAT", start, 20), (*b"trak", start, 20)]);
        records.sort();
        let mut file = plain[..4].to_vec();
        file.extend((records.len() as u16).to_be_bytes());
        file.extend([0; 6]);
        for (tag, offset, length) in records {
            file.extend(tag);
            file.extend([0; 4]);
            file.extend((offset as u32).to_be_bytes());
            file.extend((length as u32).to_be_bytes());
        }
        file.resize(start, 0);
        file.extend(&plain[12 + 16 * count..]);
        Face::new(Arc::from(file), 0, &[]).map(|_| ())
    };
    assert_eq!(font(0), Ok(()));
    assert_eq!(font(1), Err(math_motif::Error::FontUnavailable));
}
