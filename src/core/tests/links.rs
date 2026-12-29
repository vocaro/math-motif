//! What each part of a drawing is of, and where in the markup that is written: the links of a layout
//! ([`Style::links`]) and the maps of the parsers, with STIX Two Math at 20 points.

use std::ops::Range;
use std::sync::Arc;

use common::links::{elements, problems};
use math_motif::display::{DisplayList, Item, PlacedElement, Row, flatten};
use math_motif::font::{Face, FontStack};
use math_motif::geometry::{Point, Rect};
use math_motif::layout::{Image, Images, Links, Style, lines};
use math_motif::mathml::{Node, parse};
use math_motif::{latex, limits};
use serde_json::Value;

mod common;

fn stix() -> Option<FontStack> {
    let data = common::read_system_font("Supplemental/STIXTwoMath.otf")?;
    Some(FontStack::new(Arc::new(Face::new(Arc::from(data), 0, &[]).ok()?)))
}

fn formula(markup: &str) -> Node {
    let markup = if markup.starts_with("<math") { markup.to_string() } else { format!("<math>{markup}</math>") };
    parse(markup.as_bytes()).unwrap()
}

fn golden_images(golden: &Value) -> Images {
    let of = |entry: &Value| {
        let number = |name: &str| entry[name].as_f64();
        let mut image = Image::new(number("width").unwrap(), number("height").unwrap());
        image.italic_correction = number("italicCorrection");
        image.stretch_direction = match entry["stretchDirection"].as_str() {
            Some("horizontal") => Some(math_motif::layout::StretchDirection::Horizontal),
            Some("vertical") => Some(math_motif::layout::StretchDirection::Vertical),
            _ => None,
        };
        image
    };
    golden["images"].as_object().unwrap().iter().map(|(name, entry)| (name.clone(), of(entry))).collect()
}

/// The formulas that the other tests lay out: those of the golden file, and the ones of the corpora and
/// of the input formats.
#[test]
fn links_hold_for_every_formula_of_the_fixtures() {
    let Some(fonts) = stix() else { return };
    let golden: Value = serde_json::from_str(&common::golden::read("layout.json")).unwrap();
    let images = golden_images(&golden);
    let read = |name: &str| -> Value { serde_json::from_str(&std::fs::read_to_string(common::repository().join("tests/fixtures").join(name)).unwrap()).unwrap() };
    let mut cases = Vec::new();
    for case in golden["cases"].as_array().unwrap() {
        cases.push((case["id"].as_str().unwrap().to_string(), case["markup"].as_str().unwrap().to_string(), case["maximumWidth"].as_f64()));
    }
    for corpus in ["corpora/openstax-precalculus/manifest.json", "corpora/sre-mathspeak/manifest.json"] {
        for case in read(corpus)["cases"].as_array().unwrap() {
            cases.push((case["id"].as_str().unwrap().to_string(), case["markup"].as_str().unwrap().to_string(), None));
        }
    }
    for case in read("formulas/input-formats.json").as_array().unwrap() {
        cases.push((case["name"].as_str().unwrap().to_string(), case["mathml"].as_str().unwrap().to_string(), None));
    }
    let mut found = Vec::new();
    for (id, markup, width) in &cases {
        let Ok(root) = parse(markup.as_bytes()) else { continue };
        for width in [width.unwrap_or(f64::INFINITY), 60.0] {
            found.extend(problems(&root, &fonts, &Style::new(20.0).with_images(&images), width, None).into_iter().map(|problem| format!("{id} at {width}: {problem}")));
        }
    }
    assert!(cases.len() > 900, "{} cases", cases.len());
    assert!(found.is_empty(), "{} problems:\n{}", found.len(), found[..found.len().min(60)].join("\n"));
}

/// What a command draws, by the kind of it.
fn kind(item: &Item) -> &'static str {
    match item {
        Item::Glyphs(_) => "glyphs",
        Item::Rect(..) => "rect",
        Item::Path { .. } | Item::Dashes { .. } => "path",
        Item::Image { .. } => "image",
        _ => "other",
    }
}

fn laid_out(root: &Node, fonts: &FontStack, links: Links, width: f64) -> DisplayList {
    lines(root, fonts, &Style::new(20.0).with_script_forms(true).with_links(links), width, None).unwrap()
}

/// What each link of a row is of, in the order drawn: the kind of the command, the element with its index, and
/// the text it draws, if any.
fn linked(root: &Node, row: &Row) -> Vec<String> {
    let nodes = elements(root);
    let mut commands = Vec::new();
    flatten(&row.items, Point::default(), &mut commands);
    let of = |link: &math_motif::display::Link| {
        let node = nodes[link.element];
        let text = link.text.clone().map(|range| format!(" {:?}", &node.text[range])).unwrap_or_default();
        format!("{} {}{}{text}", kind(commands[link.command].item), node.name, link.element)
    };
    row.links.iter().map(of).collect()
}

/// The links of the only row of `markup`, without order.
fn sorted(markup: &str, fonts: &FontStack, links: Links) -> Vec<String> {
    let root = formula(markup);
    let layout = laid_out(&root, fonts, links, f64::INFINITY);
    assert_eq!(layout.rows.len(), 1, "{markup}");
    assert_eq!(problems(&root, fonts, &Style::new(20.0).with_script_forms(true), f64::INFINITY, None), [] as [String; 0], "{markup}");
    let mut found = linked(&root, &layout.rows[0]);
    found.sort();
    found
}

#[track_caller]
fn assert_links(markup: &str, fonts: &FontStack, expected: &[&str]) {
    let mut expected = expected.to_vec();
    expected.sort();
    assert_eq!(sorted(markup, fonts, Links::Characters), expected, "{markup}");
}

/// Which elements have a box, each once.
fn boxed(root: &Node, row: &Row) -> Vec<String> {
    let nodes = elements(root);
    let mut found: Vec<String> = row.elements.iter().map(|place| place.index.unwrap()).map(|index| format!("{}{index}", nodes[index].name)).collect();
    found.dedup();
    found
}

#[test]
fn every_part_of_a_fraction_a_root_and_scripts_leads_to_its_element() {
    let Some(fonts) = stix() else { return };
    assert_links("<mfrac><mi>a</mi><mn>2</mn></mfrac>", &fonts, &["glyphs mi2 \"a\"", "glyphs mn3 \"2\"", "rect mfrac1"]);
    // The sign and the bar over the radicand are one outline.
    let root = sorted("<mroot><mi>a</mi><mn>3</mn></mroot>", &fonts, Links::Characters);
    assert_eq!(root, ["glyphs mi2 \"a\"", "glyphs mn3 \"3\"", "path mroot1"]);
    assert_links("<msubsup><mi>x</mi><mi>i</mi><mrow><mi>n</mi><mo>+</mo></mrow></msubsup>", &fonts, &["glyphs mi2 \"x\"", "glyphs mi3 \"i\"", "glyphs mi5 \"n\"", "glyphs mo6 \"+\""]);
    assert_links("<mover accent='true'><mi>x</mi><mo>^</mo></mover>", &fonts, &["glyphs mi2 \"x\"", "glyphs mo3 \"^\""]);
}

#[test]
fn a_stretched_operator_has_all_of_its_text() {
    let Some(fonts) = stix() else { return };
    let tall = "<mtable><mtr><mtd><mi>a</mi></mtd></mtr><mtr><mtd><mi>b</mi></mtd></mtr><mtr><mtd><mi>c</mi></mtd></mtr><mtr><mtd><mi>d</mi></mtd></mtr></mtable>";
    let found = sorted(&format!("<mrow><mo>(</mo>{tall}<mo>)</mo></mrow>"), &fonts, Links::Characters);
    let of = |found: &[String], element: &str| found.iter().filter(|link| link.contains(element)).cloned().collect::<Vec<_>>();
    let pieces = of(&found, " mo2");
    assert!(!pieces.is_empty() && pieces.iter().all(|link| link.ends_with(" mo2 \"(\"")), "{found:?}");
    // The font has no brace as wide as this, and lines draw it.
    let sum = "<mover><mrow><mi>a</mi><mo>+</mo><mi>b</mi><mo>+</mo><mi>c</mi><mo>+</mo><mi>d</mi></mrow><mo>&#x23DE;</mo></mover>";
    assert_eq!(of(&sorted(sum, &fonts, Links::Characters), " mo10"), ["path mo10 \"\u{23DE}\""]);
    assert_eq!(of(&sorted(sum, &fonts, Links::Elements), " mo10"), ["path mo10"]);
}

#[test]
fn a_table_and_a_stack_have_their_lines() {
    let Some(fonts) = stix() else { return };
    let table = "<mtable frame='solid' columnlines='solid'><mtr><mtd><mi>a</mi></mtd><mtd mathbackground='red'><mi>b</mi></mtd></mtr></mtable>";
    let found = sorted(table, &fonts, Links::Characters);
    assert!(found.contains(&"glyphs mi4 \"a\"".to_string()) && found.contains(&"glyphs mi6 \"b\"".to_string()) && found.contains(&"rect mtd5".to_string()), "{found:?}");
    assert!(found.iter().any(|link| link.ends_with(" mtable1")), "{found:?}");
    assert_links("<mstack><mn>12</mn><msrow><mo>+</mo><mn>3</mn></msrow><msline/><mn>15</mn></mstack>", &fonts, &[
        "glyphs mn2 \"1\"", "glyphs mn2 \"2\"", "glyphs mo4 \"+\"", "glyphs mn5 \"3\"", "rect msline6", "glyphs mn7 \"1\"", "glyphs mn7 \"5\"",
    ]);
    let crossed = sorted("<mstack><mscarries crossout='updiagonalstrike'><mn>1</mn><none/></mscarries><mn>23</mn></mstack>", &fonts, Links::Characters);
    assert!(crossed.contains(&"glyphs mn3 \"1\"".to_string()), "{crossed:?}");
    assert!(crossed.iter().any(|link| link.ends_with(" mscarries2") && link.starts_with("path")), "{crossed:?}");
}

/// What a layout adds or rewrites is of the nearest element of the formula.
#[test]
fn what_is_added_is_of_an_element_that_is_written() {
    let Some(fonts) = stix() else { return };
    assert_links("<mfenced open='[' close=')'><mi>x</mi><mi>y</mi></mfenced>", &fonts, &["glyphs mfenced1", "glyphs mi2 \"x\"", "glyphs mfenced1", "glyphs mi3 \"y\"", "glyphs mfenced1"]);
    assert_links("<ms>q</ms>", &fonts, &["glyphs ms1", "glyphs ms1 \"q\"", "glyphs ms1"]);
    // Content MathML: the sign is of the operator that it is made from, and brackets of the `apply`.
    assert_links("<apply><plus/><ci>x</ci><cn>12</cn></apply>", &fonts, &["glyphs ci3 \"x\"", "glyphs plus2", "glyphs cn4 \"1\"", "glyphs cn4 \"2\""]);
    assert_links("<semantics><mi>x</mi><annotation>y</annotation></semantics><mi>z</mi>", &fonts, &["glyphs mi2 \"x\"", "glyphs mi4 \"z\""]);
    assert_links("<maction selection='2'><mi>x</mi><mi>y</mi></maction>", &fonts, &["glyphs mi3 \"y\""]);
    assert_links("<menclose notation='box'><mi>x</mi></menclose>", &fonts, &["glyphs mi2 \"x\"", "path menclose1"]);
}

/// A drawing of several characters is of them all, and a mark with a glyph of its own is of itself.
#[test]
fn characters_that_share_a_glyph_share_a_link() {
    let Some(fonts) = stix() else { return };
    let letters = |text: &str| sorted(&format!("<mtext>{text}</mtext>"), &fonts, Links::Characters).into_iter().map(|link| link.trim_start_matches("glyphs mtext1 ").to_string()).collect::<Vec<_>>();
    assert_eq!(letters("a\u{1D538}b"), ["\"a\"", "\"b\"", "\"\u{1D538}\""]);
    // A letter and its mark, whether the font draws one glyph for both or one for each.
    let marked = letters("e\u{301}x");
    assert!(marked == [format!("{:?}", "e\u{301}"), "\"x\"".to_string()] || marked == ["\"e\"".to_string(), format!("{:?}", "\u{301}"), "\"x\"".to_string()], "{marked:?}");
    let ligature = letters("office");
    let characters: usize = ligature.iter().map(|part| part.chars().count() - 2).sum();
    assert_eq!(characters, "office".len(), "each character once: {ligature:?}");
    // White space that is drawn as one space is all of it.
    assert_links("<mtext>a \n b</mtext>", &fonts, &["glyphs mtext1 \"a\"", "glyphs mtext1 \" \\n \"", "glyphs mtext1 \"b\""]);
}

#[test]
fn an_image_and_its_alternative_are_of_the_glyph_element() {
    let Some(fonts) = stix() else { return };
    let root = formula("<mi>a<mglyph src='s' alt='t'/></mi><mtext>b<mglyph alt='uv'/>c</mtext>");
    let images: Images = [("s".to_string(), Image::new(10.0, 10.0))].into_iter().collect();
    let layout = lines(&root, &fonts, &Style::new(20.0).with_images(&images).with_links(Links::Characters), f64::INFINITY, None).unwrap();
    let found = linked(&root, &layout.rows[0]);
    for expected in ["glyphs mi1 \"a\"", "image mglyph2", "glyphs mtext3 \"b\"", "glyphs mglyph4", "glyphs mtext3 \"c\""] {
        assert!(found.iter().any(|link| link == expected), "{expected}: {found:?}");
    }
    assert_eq!(boxed(&root, &layout.rows[0]), ["math0", "mi1", "mglyph2", "mtext3", "mglyph4"]);
}

/// An element that breaks over rows is on each, and an operator that is repeated is drawn and linked twice.
#[test]
fn a_broken_formula_has_its_elements_on_every_row() {
    let Some(fonts) = stix() else { return };
    let root = formula("<mrow><mi>a</mi><mo linebreak='newline' linebreakstyle='duplicate'>=</mo><mi>b</mi></mrow>");
    let layout = laid_out(&root, &fonts, Links::Characters, f64::INFINITY);
    let rows: Vec<_> = layout.rows.iter().map(|row| linked(&root, row)).collect();
    assert_eq!(rows, [["glyphs mi2 \"a\"", "glyphs mo3 \"=\""], ["glyphs mo3 \"=\"", "glyphs mi4 \"b\""]]);
    let boxes: Vec<_> = layout.rows.iter().map(|row| boxed(&root, row)).collect();
    assert_eq!(boxes, [["math0", "mrow1", "mi2", "mo3"], ["math0", "mrow1", "mo3", "mi4"]]);
    // A sign that is shown only where a line breaks is no text, and nothing where it does not.
    let times = "<mi>a</mi><mo linebreak='newline' linebreakmultchar='&#xB7;'>&#x2062;</mo><mi>b</mi>";
    let root = formula(times);
    let layout = laid_out(&root, &fonts, Links::Characters, f64::INFINITY);
    let signs: Vec<_> = layout.rows.iter().flat_map(|row| linked(&root, row)).filter(|link| link.contains("mo2")).collect();
    assert_eq!(signs, ["glyphs mo2"]);
    assert_links(&times.replace("newline", "auto"), &fonts, &["glyphs mi1 \"a\"", "glyphs mi3 \"b\""]);
}

/// A phantom has its own box and nothing in it, and a box that reserves room (`mpadded` around an empty `mi`)
/// the size that is asked for.
#[test]
fn what_draws_nothing_has_its_box() {
    let Some(fonts) = stix() else { return };
    let root = formula("<mi>x</mi><mphantom><mi>y</mi></mphantom><mspace width='1em'/><mpadded id='blank' width='30px' height='10px' depth='5px'><mi/></mpadded>");
    let row = &laid_out(&root, &fonts, Links::Elements, f64::INFINITY).rows[0];
    assert_eq!(linked(&root, row), ["glyphs mi1"]);
    let found = boxed(&root, row);
    assert!(!found.contains(&"mi3".to_string()), "{found:?}");
    for name in ["mphantom2", "mspace4", "mpadded5"] {
        assert!(found.contains(&name.to_string()), "{name}: {found:?}");
    }
    let place = |index: usize| -> &PlacedElement { row.elements.iter().find(|place| place.index == Some(index)).unwrap() };
    let blank = place(5);
    assert_eq!(blank.id.as_deref(), Some("blank"));
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
    let Rect { y, width, height, .. } = blank.frame;
    assert!(near(width, 30.0) && near(y, -5.0) && near(height, 15.0), "{blank:?}");
    assert!(near(place(4).frame.width, 20.0), "{:?}", place(4));
    // Without links, only what draws something has a place, and a blank.
    let plain = laid_out(&root, &fonts, Links::Off, f64::INFINITY);
    let places: Vec<_> = plain.rows[0].elements.iter().map(|place| (place.id.as_deref(), place.frame, place.index)).collect();
    assert_eq!(places, [(Some("blank"), blank.frame, None)]);
}

/// No more links than there are commands, or glyphs and commands without any.
#[test]
fn links_are_no_more_than_what_is_drawn() {
    let Some(fonts) = stix() else { return };
    let term = "<mfrac><mi>abc</mi><msqrt><mn>123</mn></msqrt></mfrac><mo>+</mo>";
    let root = formula(&term.repeat(200));
    for setting in [Links::Elements, Links::Characters] {
        let layout = laid_out(&root, &fonts, setting, 300.0);
        for row in &layout.rows {
            let mut commands = Vec::new();
            flatten(&row.items, Point::default(), &mut commands);
            let glyphs: usize = commands.iter().map(|command| if let Item::Glyphs(run) = command.item { run.glyphs.len() } else { 1 }).sum();
            assert!(row.links.len() <= if setting == Links::Elements { commands.len() } else { glyphs });
        }
        let placed: usize = layout.rows.iter().map(|row| row.elements.len()).sum();
        assert!(placed <= elements(&root).len() + layout.rows.len(), "{placed}");
    }
    assert!(elements(&root).len() < limits::NODES);
}

/// From a glyph to the letters of the markup, for both input languages.
#[test]
fn a_glyph_leads_to_the_markup() {
    let Some(fonts) = stix() else { return };
    let latex = r"\frac{\alpha}{b}+\sqrt{\text{é\&}}";
    let (root, map) = latex::parse_with_source(latex.as_bytes()).unwrap();
    let layout = laid_out(&root, &fonts, Links::Characters, f64::INFINITY);
    let mut found: Vec<&str> = layout.rows[0].links.iter().map(|link| {
        let place: Range<usize> = match &link.text {
            Some(text) => map.text(link.element, text.clone()).unwrap(),
            None => map.element(link.element).unwrap(),
        };
        &latex[place]
    }).collect();
    found.sort();
    found.dedup();
    assert_eq!(found, ["+", r"\&", r"\alpha", r"\frac{\alpha}{b}", r"\sqrt{\text{é\&}}", "b", "é"]);
}
