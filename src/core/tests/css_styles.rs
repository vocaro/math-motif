//! What a `style` attribute's CSS and the deprecated `fontfamily` draw, with STIX Two Math at 20 points.
//! `mathml3-attributes.json` has the pairs that need no other font, and `src/core/src/style.rs` tests what
//! is read of a `style`.

use std::sync::{Arc, Mutex};

use math_motif::Error;
use math_motif::display::{Color, DisplayList, Item, flatten};
use math_motif::font::{Face, Fallback, FontStack};
use math_motif::layout::{Style, layout, lines};
use math_motif::mathml::{Node, parse};
use math_motif::speech::{self, Catalog};

mod common;

/// One installed font of the names `Text`, with a face for each style, and the lookups asked of it. The
/// faces are Arial's regular one, each apart from the others.
struct Installed {
    faces: [Arc<Face>; 4],
    asked: Mutex<Vec<(String, bool, bool)>>,
}

impl Fallback for Installed {
    fn face_for(&self, _: char) -> Option<Arc<Face>> {
        None
    }

    fn face_named(&self, name: &str, bold: bool, italic: bool) -> Option<Arc<Face>> {
        self.asked.lock().unwrap().push((name.to_string(), bold, italic));
        (name == "Text").then(|| self.faces[usize::from(bold) + 2 * usize::from(italic)].clone())
    }
}

struct Fixture {
    fonts: FontStack,
    installed: Arc<Installed>,
}

impl Fixture {
    fn new() -> Option<Self> {
        let math = common::read_system_font("Supplemental/STIXTwoMath.otf")?;
        let text: Arc<[u8]> = Arc::from(common::read_system_font("Supplemental/Arial.ttf").or_else(|| common::read_system_font("LiberationSans-Regular.ttf"))?);
        let face = |data: Arc<[u8]>| Arc::new(Face::new(data, 0, &[]).unwrap());
        let installed = Arc::new(Installed { faces: std::array::from_fn(|_| face(text.clone())), asked: Mutex::default() });
        Some(Fixture { fonts: FontStack::new(face(Arc::from(math))).with_fallback(installed.clone()), installed })
    }

    fn lay_out(&self, body: &str) -> Result<DisplayList, Error> {
        layout(&parse(format!("<math>{body}</math>").as_bytes()).unwrap(), &self.fonts, &Style::new(20.0))
    }

    /// Each glyph `body` draws, from left to right, as the character it is (`?` for a larger variant of one)
    /// and the font it is of: `math`, or `text` with its style.
    fn glyphs(&self, body: &str) -> Vec<String> {
        let formula = self.lay_out(body).unwrap();
        let mut commands = Vec::new();
        flatten(&formula.rows[0].items, formula.rows[0].origin, &mut commands);
        let mut found = Vec::new();
        for command in commands {
            let Item::Glyphs(run) = command.item else { continue };
            let face = &formula.fonts[run.font];
            let name = match self.installed.faces.iter().position(|known| Arc::ptr_eq(known, face)) {
                Some(index) => ["text", "text bold", "text italic", "text bold italic"][index],
                None => "math",
            };
            for (&glyph, position) in run.glyphs.iter().zip(&run.positions) {
                let character = (0x20u32..0x500).chain(0x2000..0x2300).chain(0x1D400..0x1D800).filter_map(char::from_u32).find(|&character| face.glyph(character) == Some(glyph)).unwrap_or('?');
                found.push((command.origin.x + position.x, format!("{character} {name}")));
            }
        }
        found.sort_by(|left, right| left.0.total_cmp(&right.0));
        found.into_iter().map(|(_, glyph)| glyph).collect()
    }

    fn assert_glyphs(&self, body: &str, expected: &[&str]) {
        assert_eq!(self.glyphs(body), expected, "{body}");
    }

    fn assert_same(&self, body: &str, expected: &str) {
        let drawn = |body: &str| {
            let formula = self.lay_out(body).unwrap();
            let mut commands = Vec::new();
            flatten(&formula.rows[0].items, formula.rows[0].origin, &mut commands);
            let items: Vec<_> = commands.iter().map(|command| format!("{:?} {:?}", command.origin, command.item)).collect();
            (items, [formula.width, formula.ascent, formula.descent].map(f64::to_bits))
        };
        assert_eq!(drawn(body), drawn(expected), "{body}\n{expected}");
    }
}

#[test]
fn a_named_font_draws_the_text_of_each_token() {
    let Some(fixture) = Fixture::new() else { return };
    for name in ["fontfamily='Text'", "style='font-family:Text'", "style='font-family: Nowhere, \"Text\", serif'"] {
        fixture.assert_glyphs(&format!("<mn {name}>1</mn>"), &["1 text"]);
        fixture.assert_glyphs(&format!("<mo {name}>+</mo>"), &["+ text"]);
        fixture.assert_glyphs(&format!("<mtext {name}>ab</mtext>"), &["a text", "b text"]);
        fixture.assert_glyphs(&format!("<ms {name}>a</ms>"), &["\" text", "a text", "\" text"]);
        fixture.assert_glyphs(&format!("<mi {name}>ab</mi>"), &["a text", "b text"]);
        // A single letter is in the font's italic.
        fixture.assert_glyphs(&format!("<mi {name}>x</mi>"), &["x text italic"]);
        fixture.assert_glyphs(&format!("<mstyle {name}><mrow><mi>x</mi><mn>2</mn></mrow></mstyle><mn>1</mn>"), &["x text italic", "2 text", "1 math"]);
    }
}

#[test]
fn the_font_is_asked_for_in_the_style_in_effect() {
    let Some(fixture) = Fixture::new() else { return };
    fixture.assert_glyphs("<mn fontfamily='Text' fontweight='bold'>1</mn>", &["1 text bold"]);
    fixture.assert_glyphs("<mn fontfamily='Text' mathvariant='bold-italic'>1</mn>", &["1 text bold italic"]);
    fixture.assert_glyphs("<mstyle style='font-family:Text;font-weight:bold'><mi>x</mi><mi mathvariant='normal'>y</mi></mstyle>", &["x text bold italic", "y text bold"]);
    // An alphabet of its own is the math font's.
    fixture.assert_glyphs("<mi fontfamily='Text' mathvariant='fraktur'>x</mi>", &["\u{1D535} math"]);
}

#[test]
fn signs_stay_upright_and_letters_clear_what_follows() {
    let Some(fixture) = Fixture::new() else { return };
    fixture.assert_glyphs("<mstyle fontfamily='Text' fontstyle='italic'><mo>+</mo><mo>lim</mo></mstyle>", &["+ text", "l text italic", "i text italic", "m text italic"]);
    fixture.assert_glyphs("<mo style='font-family:Text;font-weight:bold;font-style:italic'>+</mo>", &["+ text bold"]);
    // The letter's ink passes its advance.
    let face = &fixture.installed.faces[0];
    let glyph = face.glyph('f').unwrap();
    let bounds = face.ink(glyph).unwrap();
    let (ink, advance) = (bounds.x + bounds.width, face.advance(glyph).unwrap());
    assert!(ink > advance);
    let width = |body: &str| fixture.lay_out(body).unwrap().width;
    let taken = width("<mi fontfamily='Text'>f</mi><mspace width='1em'/>") - width("<mspace width='1em'/>");
    assert!((taken - ink * 20.0 / face.units_per_em()).abs() < 1e-6, "{taken}");
}

#[test]
fn what_a_font_lacks_is_the_math_fonts() {
    let Some(fixture) = Fixture::new() else { return };
    fixture.assert_glyphs("<mrow style='font-family:Text'><mi>x</mi><mo>\u{2208}</mo></mrow>", &["x text italic", "\u{2208} math"]);
    // Operators that grow, and accents, are the math font's whatever their size.
    let body = "<mover accent='true'><mi>v</mi><mo>^</mo></mover><mo>(</mo><mo>\u{2211}</mo>";
    let plain = fixture.glyphs(body);
    let named = fixture.glyphs(&format!("<mstyle fontfamily='Text'>{body}</mstyle>"));
    assert_eq!(named.iter().filter(|glyph| glyph.ends_with(" math")).count(), plain.len() - 1, "{named:?}");
    // So is the rule of a fraction, and its place.
    let fraction = |attribute: &str| fixture.lay_out(&format!("<mfrac {attribute}><mn>1</mn><mn>1</mn></mfrac>")).unwrap().axis_height;
    assert_eq!(fraction(""), fraction("fontfamily='Text'"));
}

#[test]
fn a_font_that_is_not_installed_changes_nothing() {
    let Some(fixture) = Fixture::new() else { return };
    let body = "<mi>x</mi><mo>+</mo><mn>12</mn><mtext>ab</mtext>";
    for attribute in ["fontfamily='Nowhere'", "style='font-family:Nowhere, \"No, where\"'", "fontfamily=''", "fontfamily='\"Text'", "fontfamily='Text,'", "style='font-family:Text}'", "fontfamily='te\\78t'", "fontfamily='text'"] {
        fixture.assert_same(&format!("<mstyle {attribute}>{body}</mstyle>"), &format!("<mstyle>{body}</mstyle>"));
    }
    // The nearest list counts, whatever comes of it, but one that is malformed is no list.
    fixture.assert_glyphs("<mstyle fontfamily='Text'><mn>1</mn><mn fontfamily='Nowhere'>2</mn><mn fontfamily='Text,'>3</mn><mn style='font-family:math'>4</mn></mstyle>", &["1 text", "2 math", "3 text", "4 math"]);
    // The math font by its own name is the math font.
    fixture.assert_same("<mi style='font-family:STIX Two Math, math'>x</mi>", "<mi>x</mi>");
}

#[test]
fn generic_families_are_the_math_fonts_alphabets() {
    let Some(fixture) = Fixture::new() else { return };
    fixture.assert_glyphs("<mrow style='font-family:sans-serif'><mi>x</mi><mi mathvariant='normal'>A</mi><mn>1</mn><mi>\u{3B3}</mi></mrow>", &["\u{1D639} math", "\u{1D5A0} math", "\u{1D7E3} math", "\u{1D6FE} math"]);
    fixture.assert_glyphs("<mrow style='font-family:sans-serif;font-weight:bold;font-style:italic'><mi>x</mi><mn>1</mn></mrow>", &["\u{1D66D} math", "\u{1D7ED} math"]);
    fixture.assert_glyphs("<mrow style='font-family:monospace;font-weight:bold'><mi>x</mi><mn>1</mn></mrow>", &["\u{1D6A1} math", "\u{1D7F7} math"]);
    // A font listed before is asked first, and quotes make a name of a generic family's.
    fixture.assert_glyphs("<mn style='font-family:Text, monospace'>1</mn>", &["1 text"]);
    fixture.assert_glyphs("<mn style='font-family:Nowhere, monospace'>1</mn>", &["\u{1D7F7} math"]);
    fixture.assert_glyphs("<mn style='font-family:\"monospace\"'>1</mn>", &["1 math"]);
}

#[test]
fn a_weight_combines_with_the_variant() {
    let Some(fixture) = Fixture::new() else { return };
    let same = |body: &str, expected: &str| fixture.assert_same(body, expected);
    same("<mrow style='font-weight:bold'><mi mathvariant='script'>L</mi><mi>x</mi></mrow>", "<mrow><mi mathvariant='bold-script'>L</mi><mi mathvariant='bold-italic'>x</mi></mrow>");
    // `normal` takes away the weight in effect at the element, and leaves what is within its own.
    same("<mrow style='font-weight:bold'><mn style='font-weight:normal'>1</mn></mrow>", "<mrow><mn>1</mn></mrow>");
    same("<mn mathvariant='bold' style='font-weight:normal'>1</mn>", "<mn>1</mn>");
    same("<mn fontweight='bold' style='font-weight:normal'>1</mn>", "<mn>1</mn>");
    same("<mrow style='font-weight:normal'><mn mathvariant='bold'>1</mn></mrow>", "<mrow><mn mathvariant='bold'>1</mn></mrow>");
    same("<mrow style='font-weight:bold'><mn fontweight='normal'>1</mn></mrow>", "<mrow><mn>1</mn></mrow>");
    // The slant a letter has by itself is no `font-style` (MathML Core, 3.2.2).
    same("<mi style='font-style:normal'>x</mi>", "<mi>x</mi>");
    same("<mi mathvariant='italic' style='font-style:normal'>ab</mi>", "<mi>ab</mi>");
}

#[test]
fn a_color_function_is_read_wherever_a_color_is() {
    let Some(fixture) = Fixture::new() else { return };
    let table = |attribute: &str| format!("<mtable><mtr {attribute}><mtd><mi>x</mi></mtd></mtr></mtable>");
    for (name, blue) in [("mathcolor", "mathcolor"), ("color", "mathcolor"), ("mathbackground", "mathbackground"), ("background", "mathbackground")] {
        for value in ["rgb(0,0,255)", "rgba(0% 0% 100% / 1)"] {
            fixture.assert_same(&format!("<mi {name}='{value}'>x</mi><mi>y</mi>"), &format!("<mi {blue}='blue'>x</mi><mi>y</mi>"));
        }
    }
    for value in ["rgb(0, 0, 255)", "rgb(0 0 255)", "RGBA(0%,0%,100%,100%)"] {
        fixture.assert_same(&format!("<mrow style='color:{value};background:{value}'><mi>x</mi></mrow>"), "<mrow mathcolor='blue' mathbackground='blue'><mi>x</mi></mrow>");
        fixture.assert_same(&table(&format!("style='background-color:{value}'")), &table("mathbackground='blue'"));
    }
    // A malformed one leaves the color around it.
    for value in ["rgb(0,0%,255)", "rgb(0,0,255", "rgb(0 0 255 1)"] {
        fixture.assert_same(&format!("<mrow mathcolor='red'><mi mathcolor='{value}'>x</mi><mi style='color:{value}'>y</mi></mrow>"), "<mrow mathcolor='red'><mi>x</mi><mi>y</mi></mrow>");
    }
}

#[test]
fn a_background_stays_on_its_element() {
    let Some(fixture) = Fixture::new() else { return };
    let yellow = Color::parse("yellow").unwrap();
    let count = |body: &str| {
        let formula = fixture.lay_out(body).unwrap();
        let mut commands = Vec::new();
        flatten(&formula.rows[0].items, formula.rows[0].origin, &mut commands);
        commands.iter().filter(|command| matches!(command.item, Item::Rect(_, color) if *color == yellow)).count()
    };
    assert_eq!(count("<mrow style='background:yellow'><mi>x</mi><mi>y</mi></mrow>"), 1);
    assert_eq!(count("<mrow mathbackground='yellow' style='background:none'><mi>x</mi></mrow>"), 0);
    assert_eq!(count("<mi background='yellow' style='background-color:transparent'>x</mi>"), 0);
    assert_eq!(count("<mrow style='background:yellow url(x)'><mi>x</mi></mrow>"), 0);
    assert_eq!(count("<mtable><mtr style='background:yellow'><mtd><mi>x</mi></mtd></mtr></mtable>"), 1);
}

#[test]
fn a_style_reaches_elementary_math_and_wrapped_text() {
    let Some(fixture) = Fixture::new() else { return };
    let body = "<mn>12</mn><msrow><mo>+</mo><mn>3</mn></msrow><msline/><mn>15</mn>";
    fixture.assert_same(&format!("<mstack style='color:red;font-size:2em;background:yellow'>{body}</mstack>"), &format!("<mstack mathcolor='red' mathsize='2em' mathbackground='yellow'>{body}</mstack>"));
    fixture.assert_same("<msrow style='font-size:2em'><mn>1</mn></msrow>", "<msrow mathsize='2em'><mn>1</mn></msrow>");
    let stack = fixture.glyphs(&format!("<mstack style='font-family:Text'>{body}</mstack>"));
    assert!(stack.iter().all(|glyph| glyph.ends_with(" text")), "{stack:?}");
    // Words are drawn alike on one line and on several, also from right to left, where equal texts are
    // shaped once for each font.
    for text in ["ab ab ab ab", "\u{5D0}\u{5D1} \u{5D0}\u{5D1} \u{5D0}\u{5D1}"] {
        let markup = format!("<math><mtext>{text}</mtext><mtext fontfamily='Text'>{text}</mtext></math>");
        let formula = lines(&parse(markup.as_bytes()).unwrap(), &fixture.fonts, &Style::new(20.0), 40.0, None).unwrap();
        assert!(formula.rows.len() > 2, "{text}");
        assert!(formula.fonts.iter().any(|face| Arc::ptr_eq(face, &fixture.installed.faces[0])), "{text}");
    }
}

#[test]
fn a_formula_asks_for_a_bounded_number_of_fonts() {
    let Some(fixture) = Fixture::new() else { return };
    let tokens: String = (0..500).map(|index| format!("<mn fontfamily='A{index}, B{index}'>1</mn>")).collect();
    fixture.lay_out(&tokens).unwrap();
    assert_eq!(fixture.installed.asked.lock().unwrap().len(), 64);
}

#[test]
fn any_style_lays_out() {
    let Some(fixture) = Fixture::new() else { return };
    const PARTS: &[&str] = &[
        "color", "background", "font-size", "font-weight", "font-style", "font-family", ":", ":", ":", ";", ";", "red", "#12", "2em", "-1e9em", "9999999em", "bold", "italic",
        "normal", "Text", "monospace", "none", ",", "\"", "'", "(", ")", "\\", "!important", "!", " ", "/*", "\u{E9}", "\u{0}", "\u{10FFFF}", "%", "50%", "url(",
    ];
    // A linear congruential generator, so that a failure can be run again.
    let mut state = 147u64;
    let mut next = |count: usize| {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) as usize % count
    };
    for _ in 0..4_000 {
        let value: String = (0..next(16)).map(|_| PARTS[next(PARTS.len())]).collect();
        let name = ["style", "fontfamily"][next(2)];
        let tokens = ["mi", "mn", "mo", "mtext", "ms"].map(|token| Node::new(token).with_attribute(name, value.clone()).with_text("x1+"));
        let root = Node::new("math").with_attribute(name, value.clone()).with_children(tokens.to_vec());
        let formula = lines(&root, &fixture.fonts, &Style::new(20.0), 50.0, None);
        assert!(formula.as_ref().is_ok_and(|formula| formula.width.is_finite()) || matches!(formula, Err(Error::LimitExceeded(_))), "{name} {value:?}");
    }
}

#[test]
fn readings_are_the_same_in_any_style() {
    let read = |attribute: &str| speech::read(&parse(format!("<math {attribute}><msup><mi>x</mi><mn {attribute}>2</mn></msup></math>").as_bytes()).unwrap(), "en", &Catalog::new([])).text;
    for attribute in ["style='color:red;background:blue;font-size:2em;font-weight:bold;font-style:italic;font-family:Text'", "style='color'", "fontfamily='Text'"] {
        assert_eq!(read(attribute), read(""), "{attribute}");
    }
}

/// The digits of a slanted style, which Unicode lacks, are upright ones drawn slanted, but a text
/// font has its own.
#[test]
fn only_the_math_fonts_digits_are_slanted() {
    let Some(fixture) = Fixture::new() else { return };
    let is_slanted = |body: &str| {
        let formula = fixture.lay_out(body).unwrap();
        let mut commands = Vec::new();
        flatten(&formula.rows[0].items, formula.rows[0].origin, &mut commands);
        let leans: Vec<bool> = commands.iter().filter_map(|command| if let Item::Glyphs(run) = command.item { Some(run.glyph_transform.as_ref().is_some_and(|transform| transform.c != 0.0)) } else { None }).collect();
        assert!(!leans.is_empty() && leans.iter().all(|lean| *lean == leans[0]), "{body}");
        leans[0]
    };
    for body in [
        "<mn style='font-style:italic'>12</mn>",
        "<mi style='font-style:italic'>1</mi>",
        "<mn style='font-style:italic;font-weight:bold'>12</mn>",
        "<mn style='font-style:italic;font-family:sans-serif'>12</mn>",
        "<mn style='font-style:italic;font-weight:bold;font-family:sans-serif'>12</mn>",
        "<mn mathvariant='sans-serif-italic' style='font-family:Text'>12</mn>",
        "<mn style='font-style:italic;font-family:Missing'>12</mn>",
        "<mo mathvariant='italic'>12</mo>",
    ] {
        assert!(is_slanted(body), "{body}");
    }
    for body in [
        "<mi>1</mi>",
        "<mi style='font-weight:bold'>1</mi>",
        "<mi style='font-family:sans-serif'>1</mi>",
        "<mn style='font-style:italic;font-family:Text'>12</mn>",
        "<mn mathvariant='bold-italic' style='font-family:Text'>12</mn>",
        "<mn style='font-style:italic;font-family:monospace'>12</mn>",
        "<mn mathvariant='italic' style='font-style:normal'>12</mn>",
    ] {
        assert!(!is_slanted(body), "{body}");
    }
    fixture.assert_glyphs("<mi style='font-weight:bold'>1</mi>", &["𝟏 math"]);
}

/// Digits, which have no italic form, are slanted by a `style` as by a `mathvariant`.
#[test]
fn a_slant_is_that_of_the_variant() {
    let Some(fixture) = Fixture::new() else { return };
    let same = |body: &str, expected: &str| fixture.assert_same(body, expected);
    same("<mn style='font-style:italic'>12</mn>", "<mn mathvariant='italic'>12</mn>");
    same("<mn style='font-style:italic;font-weight:bold'>12</mn>", "<mn mathvariant='bold-italic'>12</mn>");
    same("<mi style='font-style:italic'>1</mi>", "<mi mathvariant='italic'>1</mi>");
    same("<mo style='font-style:italic'>+</mo>", "<mo>+</mo>");
    same("<mo style='font-weight:bold'>lim</mo>", "<mo mathvariant='bold'>lim</mo>");
    // A single digit in an `mi` is not slanted by the letter's own italic.
    same("<mi style='font-weight:bold'>1</mi>", "<mi mathvariant='bold'>1</mi>");
    same("<mn mathvariant='italic' style='font-style:normal'>12</mn>", "<mn>12</mn>");
}
