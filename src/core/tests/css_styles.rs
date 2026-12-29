//! What a `style` attribute's CSS draws, with STIX Two Math at 20 points. `mathml3-attributes.json` has
//! more pairs, and `src/core/src/style.rs` tests what
//! is read of a `style`.

use std::sync::Arc;

use math_motif::Error;
use math_motif::display::{Color, DisplayList, Item, flatten};
use math_motif::font::{Face, FontStack};
use math_motif::layout::{Style, layout, lines};
use math_motif::mathml::{Node, parse};
use math_motif::speech::{self, Catalog};

mod common;

struct Fixture {
    fonts: FontStack,
}

impl Fixture {
    fn new() -> Option<Self> {
        let data: Arc<[u8]> = Arc::from(common::read_system_font("Supplemental/STIXTwoMath.otf")?);
        Some(Fixture { fonts: FontStack::new(Arc::new(Face::new(data, 0, &[]).unwrap())) })
    }

    fn lay_out(&self, body: &str) -> Result<DisplayList, Error> {
        layout(&parse(format!("<math>{body}</math>").as_bytes()).unwrap(), &self.fonts, &Style::new(20.0))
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
        assert!(
            formula
                .as_ref()
                .is_ok_and(|formula| formula.width.is_finite())
                || matches!(formula, Err(Error::LimitExceeded(_))),
            "{name} {value:?}"
        );
    }
}

#[test]
fn readings_are_the_same_in_any_style() {
    let read = |attribute: &str| speech::read(&parse(format!("<math {attribute}><msup><mi>x</mi><mn {attribute}>2</mn></msup></math>").as_bytes()).unwrap(), "en", &Catalog::new([])).text;
    for attribute in ["style='color:red;background:blue;font-size:2em;font-weight:bold;font-style:italic;font-family:Text'", "style='color'", "fontfamily='Text'"] {
        assert_eq!(read(attribute), read(""), "{attribute}");
    }
}

#[test]
fn a_style_reaches_elementary_math() {
    let Some(fixture) = Fixture::new() else { return };
    let body = "<mn>12</mn><msrow><mo>+</mo><mn>3</mn></msrow><msline/><mn>15</mn>";
    fixture.assert_same(&format!("<mstack style='color:red;font-size:2em;background:yellow'>{body}</mstack>"), &format!("<mstack mathcolor='red' mathsize='2em' mathbackground='yellow'>{body}</mstack>"));
    fixture.assert_same("<msrow style='font-size:2em'><mn>1</mn></msrow>", "<msrow mathsize='2em'><mn>1</mn></msrow>");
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

/// A formula is not to look different from one device to the next, so no font can be asked for.
#[test]
fn a_font_named_in_markup_has_no_effect() {
    let Some(fixture) = Fixture::new() else { return };
    let body = "<mi>x</mi><mo>+</mo><mn>12</mn><mtext>ab</mtext>";
    for attribute in ["fontfamily='Courier'", "fontfamily='monospace'", "style='font-family:Courier'", "style='font-family:sans-serif'"] {
        fixture.assert_same(&format!("<mstyle {attribute}>{body}</mstyle>"), &format!("<mstyle>{body}</mstyle>"));
        fixture.assert_same(&format!("<mn {attribute}>12</mn>"), "<mn>12</mn>");
    }
}
