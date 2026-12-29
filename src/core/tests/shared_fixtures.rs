//! The cases that the Swift, Kotlin, C# and C++ tests share, in
//! `tests/fixtures/formulas`, whose README.md says what each column means. What a
//! binding checks of a case is checked here of the core's own layout, except the pixels: the core
//! draws none, so the ink of its drawing commands stands in for them.
//!
//! A line that does not read as a case fails its test with the file's name and the line's number.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use math_motif::Error;
use math_motif::display::{DisplayList, flatten};
use math_motif::font::{Face, FontStack, Tag};
use math_motif::geometry::{Point, Rect};
use math_motif::layout::{Image, Images, StretchDirection, Style, lines};
use math_motif::mathml::{Node, parse};
use math_motif::speech::{Catalog, read};

mod common;

const LAYOUT: &str = "shared-layout.tsv";
const ADVERSARIAL: &str = "shared-adversarial.tsv";

/// How many cases each file has. Each binding's test has the same numbers, so a case that is added
/// or removed changes them in all five.
const LAYOUT_CASES: usize = 29;
const ADVERSARIAL_CASES: usize = 81;

/// How far a measure may be from its reference, as in the bindings' tests.
const TOLERANCE: f64 = 0.01;

/// One line of `shared-layout.tsv`.
#[derive(Debug)]
struct LayoutCase {
    id: String,
    font: String,
    weight: Option<f64>,
    maximum_width: Option<f64>,
    first_row_maximum_width: Option<f64>,
    markup: String,
    /// The formula's width, ascent, descent, axis height and widest unbreakable width, then each
    /// row's origin (y down), width, ascent and descent.
    geometry: Vec<[f64; 5]>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Format {
    Xml,
    Latex,
}

/// One line of `shared-adversarial.tsv`.
#[derive(Debug)]
struct AdversarialCase {
    id: String,
    format: Format,
    /// `None` for `bounded`: a layout or any of the core's errors.
    outcome: Option<&'static str>,
    markup: String,
}

fn number(text: &str) -> Result<f64, String> {
    text.parse().ok().filter(|value: &f64| value.is_finite()).ok_or_else(|| format!("{text:?} is not a number"))
}

fn optional_number(text: &str) -> Result<Option<f64>, String> {
    if text == "-" { Ok(None) } else { number(text).map(Some) }
}

fn layout_case(fields: [&str; 7]) -> Result<LayoutCase, String> {
    let [id, font, weight, maximum_width, first_row_maximum_width, markup, geometry] = fields;
    let metrics = |segment: &str| {
        let values = segment.split(',').map(number).collect::<Result<Vec<_>, _>>()?;
        <[f64; 5]>::try_from(values).map_err(|values| format!("{} metrics in {segment:?}, not 5", values.len()))
    };
    let geometry = geometry.split(';').map(metrics).collect::<Result<Vec<_>, _>>()?;
    if geometry.len() < 2 {
        return Err("no row in the geometry".into());
    }
    Ok(LayoutCase {
        id: id.into(),
        font: font.into(),
        weight: optional_number(weight)?,
        maximum_width: optional_number(maximum_width)?,
        first_row_maximum_width: optional_number(first_row_maximum_width)?,
        markup: markup.into(),
        geometry,
    })
}

fn adversarial_case(fields: [&str; 7]) -> Result<AdversarialCase, String> {
    let [id, format, outcome, prefix, repeated, suffix, count] = fields;
    let count: usize = count.parse().map_err(|_| format!("{count:?} is not a count"))?;
    Ok(AdversarialCase {
        id: id.into(),
        format: match format {
            "xml" => Format::Xml,
            "latex" => Format::Latex,
            _ => return Err(format!("unknown format {format:?}")),
        },
        outcome: match outcome {
            "bounded" => None,
            "layout" => Some("layout"),
            "invalid" => Some("invalid"),
            "limit" => Some("limit"),
            _ => return Err(format!("unknown outcome {outcome:?}")),
        },
        markup: format!("{prefix}{}{suffix}", repeated.repeat(count)),
    })
}

/// Every line of `text` as a case, or what is wrong with the first line that is not one.
fn cases<Case>(file: &str, text: &str, read_case: impl Fn([&str; 7]) -> Result<Case, String>) -> Result<Vec<Case>, String> {
    let mut ids = HashSet::new();
    let mut cases = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let fail = |reason: String| format!("{file}:{}: {reason}", index + 1);
        let fields = line.split('\t').collect::<Vec<_>>();
        let fields = <[&str; 7]>::try_from(fields).map_err(|fields| fail(format!("{} fields, not 7", fields.len())))?;
        if fields[0].is_empty() || !ids.insert(fields[0]) {
            return Err(fail(format!("the case ID {:?} is empty or taken", fields[0])));
        }
        cases.push(read_case(fields).map_err(fail)?);
    }
    Ok(cases)
}

fn load<Case>(file: &str, read_case: impl Fn([&str; 7]) -> Result<Case, String>) -> Vec<Case> {
    let path = common::repository().join("tests/fixtures/formulas").join(file);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    cases(file, &text, read_case).unwrap_or_else(|error| panic!("{error}"))
}

/// The repository's own font `name`, with nothing to fall back to: the bindings' tests cover the
/// platforms' fallback.
fn repository_font(name: &str, weight: Option<f64>) -> FontStack {
    let path = common::repository().join("tests/fixtures/fonts").join(name);
    let data = std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let variations: Vec<_> = weight.map(|weight| (Tag::new(b"wght"), weight)).into_iter().collect();
    FontStack::new(Arc::new(Face::new(Arc::from(data), 0, &variations).unwrap_or_else(|_| panic!("{name} is not a font"))))
}

/// What the formula draws, from the left end of its first row's baseline, y up.
fn ink(layout: &DisplayList) -> Option<Rect> {
    let rows = layout.rows.iter().filter_map(|row| Some(common::drawn::row_ink(row)?.offset(row.origin.x, row.origin.y)));
    rows.reduce(|ink, row| ink.union(&row))
}

/// What is wrong with the layout of `case`.
fn check_layout(case: &LayoutCase, fonts: &FontStack, images: &Images) -> Result<(), String> {
    let node = parse(case.markup.as_bytes()).map_err(|error| error.to_string())?;
    let style = Style::new(20.0).with_images(images);
    let lay_out = || lines(&node, fonts, &style, case.maximum_width.unwrap_or(f64::INFINITY), case.first_row_maximum_width).map_err(|error| error.to_string());
    let layout = lay_out()?;
    let mut actual = vec![[layout.width, layout.ascent, layout.descent, layout.axis_height, layout.widest_unbreakable_width]];
    actual.extend(layout.rows.iter().map(|row| [row.origin.x, -row.origin.y, row.width, row.ascent, row.descent]));
    let near = |a: &f64, b: &f64| (a - b).abs() <= TOLERANCE;
    if actual.len() != case.geometry.len() || !actual.iter().flatten().zip(case.geometry.iter().flatten()).all(|(a, b)| near(a, b)) {
        return Err(format!("measures {actual:.4?}, reference {:.4?}", case.geometry));
    }
    let drawn = ink(&layout).ok_or("no ink")?;
    let within = drawn.x >= -TOLERANCE && drawn.max_x() <= layout.width + TOLERANCE && drawn.y >= -layout.descent - TOLERANCE && drawn.max_y() <= layout.ascent + TOLERANCE;
    if !within {
        return Err(format!("the ink {drawn:?} is outside the layout"));
    }
    if ink(&lay_out()?) != Some(drawn) {
        return Err("a second layout has other ink".into());
    }
    Ok(())
}

#[test]
fn shared_layouts_have_the_reference_geometry() {
    let cases = load(LAYOUT, layout_case);
    assert_eq!(cases.len(), LAYOUT_CASES, "{LAYOUT}: change the count here and in the four bindings' tests");
    let icon = Image::new(8.0, 4.0).with_stretch_direction(StretchDirection::Horizontal).with_italic_correction(2.0).with_top_accent_attachment(4.0);
    let images = Images::from([("shared-icon".to_string(), icon)]);
    let mut fonts = HashMap::new();
    let mut failures = Vec::new();
    for case in &cases {
        let fonts = fonts.entry((&case.font, case.weight.map(f64::to_bits))).or_insert_with(|| repository_font(&case.font, case.weight));
        if let Err(reason) = check_layout(case, fonts, &images) {
            failures.push(format!("{}: {reason}", case.id));
        }
    }
    assert!(failures.is_empty(), "{} of {} cases:\n{}", failures.len(), cases.len(), failures.join("\n"));
    println!("{LAYOUT}: {} cases", cases.len());
}

#[cfg(feature = "latex")]
fn parse_latex(markup: &str) -> Option<Result<Node, Error>> {
    Some(math_motif::latex::parse(markup.as_bytes()))
}

/// `None`: this build of the core does not read LaTeX.
#[cfg(not(feature = "latex"))]
fn parse_latex(_markup: &str) -> Option<Result<Node, Error>> {
    None
}

/// The cases that a build without the `latex` feature cannot run.
fn latex_cases() -> Vec<String> {
    let named = ["latex-accepted", "latex-missing-argument", "latex-token-budget", "latex-byte-budget"];
    named.map(String::from).into_iter().chain((0..24).map(|index| format!("latex-mutation-{index:02}"))).collect()
}

/// Reads, lays out and flattens for drawing what `node` is, or says why the core refuses it.
fn outcome(id: &str, node: Result<Node, Error>, fonts: &FontStack) -> &'static str {
    let laid_out = node.and_then(|node| {
        let reading = || read(&node, "en", Catalog::standard()).text;
        assert_eq!(reading(), reading(), "{id}");
        lines(&node, fonts, &Style::new(20.0), f64::INFINITY, None)
    });
    match laid_out {
        Ok(layout) => {
            let extents = [layout.width, layout.ascent, layout.descent];
            assert!(extents.iter().all(|extent| (0.0..=50_000.0).contains(extent)), "{id}: {extents:?}");
            let mut commands = Vec::new();
            for row in &layout.rows {
                flatten(&row.items, Point::new(8.0 + row.origin.x, row.origin.y - 24.0), &mut commands);
            }
            assert!(commands.iter().all(|command| command.origin.x.is_finite() && command.origin.y.is_finite()), "{id}");
            "layout"
        }
        Err(Error::InvalidMarkup(_)) => "invalid",
        Err(Error::LimitExceeded(_)) => "limit",
        Err(Error::Unsupported(_)) => "unsupported",
        Err(error) => panic!("{id}: {error}"),
    }
}

fn check_adversarial(fonts: &FontStack) {
    let cases = load(ADVERSARIAL, adversarial_case);
    assert_eq!(cases.len(), ADVERSARIAL_CASES, "{ADVERSARIAL}: change the count here and in the four bindings' tests");
    let (mut layouts, mut refusals, mut skipped, mut failures) = (0, 0, Vec::new(), Vec::new());
    for case in &cases {
        let node = match case.format {
            Format::Xml => parse(case.markup.as_bytes()),
            Format::Latex => match parse_latex(&case.markup) {
                Some(node) => node,
                None => {
                    skipped.push(case.id.clone());
                    continue;
                }
            },
        };
        let outcome = outcome(&case.id, node, fonts);
        if outcome == "layout" { layouts += 1 } else { refusals += 1 }
        if case.outcome.is_some_and(|expected| expected != outcome) {
            failures.push(format!("{}: {outcome}, not {}", case.id, case.outcome.unwrap()));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert_eq!(skipped, if cfg!(feature = "latex") { Vec::new() } else { latex_cases() });
    assert!(layouts >= 12 && refusals >= 12, "{layouts} layouts, {refusals} refusals");
    println!("{ADVERSARIAL}: {layouts} layouts, {refusals} refusals, {} skipped", skipped.len());
}

/// In Ahem, as the Kotlin, C# and C++ tests lay them out.
#[test]
fn shared_adversarial_markup_has_its_outcome() {
    check_adversarial(&repository_font("Ahem.ttf", None));
}

/// In STIX Two Math, as the Swift tests lay them out: a font with a MATH table.
#[test]
fn shared_adversarial_markup_has_its_outcome_in_a_math_font() {
    let Some(data) = common::read_system_font("Supplemental/STIXTwoMath.otf") else { return };
    check_adversarial(&FontStack::new(Arc::new(Face::new(Arc::from(data), 0, &[]).unwrap())));
}

#[test]
fn a_line_that_is_not_a_case_is_refused_by_its_number() {
    let layout = |line: &str| cases("f.tsv", &format!("a\tF\t-\t-\t-\t<math/>\t1,2,3,4,5;1,2,3,4,5\n{line}\n"), layout_case).unwrap_err();
    for (line, reason) in [
        ("", "1 fields, not 7"),
        ("# a comment", "1 fields, not 7"),
        ("b\tF\t-\t-\t-\t<math/>\t1,2,3,4,5;1,2,3,4,5\t", "8 fields, not 7"),
        ("a\tF\t-\t-\t-\t<math/>\t1,2,3,4,5;1,2,3,4,5", "the case ID \"a\" is empty or taken"),
        ("b\tF\tbold\t-\t-\t<math/>\t1,2,3,4,5;1,2,3,4,5", "\"bold\" is not a number"),
        ("b\tF\t-\tinf\t-\t<math/>\t1,2,3,4,5;1,2,3,4,5", "\"inf\" is not a number"),
        ("b\tF\t-\t-\t-\t<math/>\t1,2,3,4,5;1,2,3,4", "4 metrics in \"1,2,3,4\", not 5"),
        ("b\tF\t-\t-\t-\t<math/>\t1,2,3,4,5", "no row in the geometry"),
    ] {
        assert_eq!(layout(line), format!("f.tsv:2: {reason}"));
    }
    let adversarial = |line: &str| cases("f.tsv", line, adversarial_case).unwrap_err();
    for (line, reason) in [
        ("a\thtml\tbounded\tx\t\t\t0", "unknown format \"html\""),
        ("a\txml\tcrash\tx\t\t\t0", "unknown outcome \"crash\""),
        ("a\txml\tbounded\tx\t\t\t-1", "\"-1\" is not a count"),
    ] {
        assert_eq!(adversarial(line), format!("f.tsv:1: {reason}"));
    }
}

/// The words of a `piecewise` are drawn as the Presentation MathML of the case is that has them.
#[test]
fn the_shared_languages_draw_their_words() {
    let cases = include_str!("../../../tests/fixtures/formulas/shared-languages.tsv");
    assert_eq!(cases.lines().count(), 28);
    let fonts = FontStack::new(Arc::new(Face::new(Arc::from(&include_bytes!("../../../tests/fixtures/fonts/Ahem.ttf")[..]), 0, &[]).unwrap()));
    // The size, and each thing drawn at its place.
    let drawn = |markup: &str, style: &Style| {
        let layout = lines(&parse(markup.as_bytes()).unwrap(), &fonts, style, f64::INFINITY, None).unwrap();
        let mut items = Vec::new();
        flatten(&layout.rows[0].items, Point::default(), &mut items);
        format!("{} {} {} {items:?}", layout.width, layout.ascent, layout.descent)
    };
    for line in cases.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        let [id, locale, markup, expected] = fields[..] else { panic!("{line:?} is not a case") };
        let plain = Style::new(20.0);
        let style = if locale == "-" { plain } else { plain.with_locale(locale) };
        assert_eq!(drawn(markup, &style), drawn(expected, &plain), "{id}");
    }
}
