//! How long arrows, bars, braces and accents are over and under a base.

mod common;

use std::sync::Arc;

use math_motif::display::{DrawCommand, Item, flatten};
use math_motif::font::{Face, FontStack};
use math_motif::geometry::{Point, Rect};
use math_motif::layout::{Style, layout};
use math_motif::mathml::parse;

/// The font size: an em.
const EM: f64 = 100.0;

const BASES: [&str; 9] = [
    "<mi>x</mi>",
    "<mi>i</mi>",
    "<mi>f</mi>",
    "<mi>M</mi>",
    "<mi>A</mi><mi>B</mi>",
    "<mi>A</mi><mi>B</mi><mi>C</mi>",
    "<mi>x</mi><mo>+</mo><mi>y</mi>",
    "<mfrac><mi>a</mi><mi>b</mi></mfrac><mo>+</mo><mi>c</mi>",
    "<mi>a</mi><mo>+</mo><mi>b</mi><mo>+</mo><mi>c</mi><mo>+</mo><mi>d</mi>",
];

fn stix() -> Option<FontStack> {
    let data = common::read_system_font("Supplemental/STIXTwoMath.otf")?;
    Some(FontStack::new(Arc::new(Face::new(Arc::from(data), 0, &[])?)))
}

/// The ink of the red `mo` over or under a base, and the base's box, both from the base's left edge.
fn stretched(fonts: &FontStack, base: &str, operator: &str, under: bool) -> (Rect, Rect) {
    drawn(fonts, base, &format!("<mo mathcolor='red'>{operator}</mo>"), under)
}

fn drawn(fonts: &FontStack, base: &str, operator: &str, under: bool) -> (Rect, Rect) {
    let name = if under { "munder" } else { "mover" };
    // An arrow is a label, not an accent, unless the markup says otherwise.
    let accent = if operator.contains("stretchy") { " accent='true'" } else { "" };
    let markup = format!("<math><{name}{accent}><mrow mathbackground='blue'>{base}</mrow>{operator}</{name}></math>");
    let formula = layout(&parse(markup.as_bytes()).unwrap(), fonts, &Style::new(EM)).unwrap();
    let mut commands: Vec<DrawCommand> = Vec::new();
    flatten(&formula.root.items, Point::new(0.0, 0.0), &mut commands);
    let red = math_motif::display::Color::parse("red").unwrap();
    let blue = math_motif::display::Color::parse("blue").unwrap();
    let (mut ink, mut covered) = (None, None);
    for command in commands {
        let (x, y) = (command.origin.x, command.origin.y);
        match command.item {
            Item::Glyphs(run) if run.color == red => ink = Some(run.ink.offset(x, y)),
            Item::Path { path, color, .. } if *color == red => ink = path.bounds().map(|bounds| bounds.offset(x, y)),
            Item::Rect(rect, color) if *color == red => ink = Some(rect.offset(x, y)),
            Item::Rect(rect, color) if *color == blue => covered = Some(rect.offset(x, y)),
            _ => {}
        }
    }
    let covered = covered.expect("the base's background");
    (ink.expect("the operator").offset(-covered.x, 0.0), covered.offset(-covered.x, 0.0))
}

#[test]
fn what_stretches_over_a_base_is_no_longer_than_it() {
    let Some(fonts) = stix() else { return };
    for base in BASES {
        for (operator, under) in [("→", false), ("←", false), ("↔", false), ("⟶", false), ("^", false), ("~", false), ("¯", false), ("_", true), ("⏞", false), ("⏟", true)] {
            let (ink, covered) = stretched(&fonts, base, operator, under);
            // The smallest arrow and brace a font has can be longer than a narrow letter.
            let smallest = match operator {
                "↔" => 0.5 * EM,
                "→" | "←" | "⟶" => 0.44 * EM,
                "⏞" | "⏟" => 0.64 * EM,
                _ => 0.0,
            };
            assert!(ink.width <= covered.width.max(smallest) + 0.05 * EM, "{operator} on {base}: {ink:?} over {covered:?}");
        }
    }
}

#[test]
fn a_bar_is_as_long_as_its_base_and_centered_on_it() {
    let Some(fonts) = stix() else { return };
    for base in BASES {
        for (operator, under) in [("¯", false), ("‾", false), ("_", true)] {
            let (ink, covered) = stretched(&fonts, base, operator, under);
            assert!(ink.x.abs() < 0.01 * EM && (ink.max_x() - covered.width).abs() < 0.01 * EM, "{operator} on {base}: {ink:?} over {covered:?}");
        }
    }
}

#[test]
fn an_arrow_reaches_both_ends_of_several_letters() {
    let Some(fonts) = stix() else { return };
    for base in &BASES[4..] {
        for operator in ["→", "←", "⟶"] {
            let (ink, covered) = stretched(&fonts, base, operator, false);
            assert!(ink.x.abs() < 0.05 * EM && (ink.max_x() - covered.width).abs() < 0.05 * EM, "{operator} on {base}: {ink:?} over {covered:?}");
        }
    }
}

#[test]
fn an_accent_that_does_not_stretch_is_no_wider_than_a_letter() {
    let Some(fonts) = stix() else { return };
    for (operator, widest) in [("^", 0.3), ("~", 0.33), ("→", 0.44), ("←", 0.44)] {
        for base in BASES {
            let (ink, _) = drawn(&fonts, base, &format!("<mo mathcolor='red' stretchy='false'>{operator}</mo>"), false);
            assert!(ink.width <= widest * EM, "{operator} on {base}: {ink:?}");
        }
    }
}

/// Its parts overlap: drawn apart, their edges would be shaded apart too.
#[test]
fn what_is_assembled_over_a_base_is_one_shape() {
    let Some(fonts) = stix() else { return };
    for operator in ["¯", "→", "⏞"] {
        let markup = format!("<math><mover><mrow><mi>a</mi><mo>+</mo><mi>b</mi><mo>+</mo><mi>c</mi></mrow><mo mathcolor='red'>{operator}</mo></mover></math>");
        let formula = layout(&parse(markup.as_bytes()).unwrap(), &fonts, &Style::new(EM)).unwrap();
        let mut commands: Vec<DrawCommand> = Vec::new();
        flatten(&formula.root.items, Point::new(0.0, 0.0), &mut commands);
        let red = math_motif::display::Color::parse("red").unwrap();
        let paths = commands.iter().filter(|command| matches!(command.item, Item::Path { color, fill: true, .. } if *color == red)).count();
        let runs = commands.iter().filter(|command| matches!(command.item, Item::Glyphs(run) if run.color == red)).count();
        assert_eq!((paths, runs), (1, 0), "{operator}");
    }
}

/// An arrow with labels is an operator of its row, and covers them.
#[test]
fn an_arrow_with_a_label_is_no_shorter_than_it() {
    let Some(fonts) = stix() else { return };
    let markup = "<math><mover><mo mathcolor='red'>→</mo><mrow><mi>x</mi><mo>+</mo><mi>y</mi><mo>+</mo><mi>z</mi></mrow></mover></math>";
    let formula = layout(&parse(markup.as_bytes()).unwrap(), &fonts, &Style::new(EM)).unwrap();
    let mut commands: Vec<DrawCommand> = Vec::new();
    flatten(&formula.root.items, Point::new(0.0, 0.0), &mut commands);
    let red = math_motif::display::Color::parse("red").unwrap();
    let ink = |arrow: bool| {
        commands.iter().filter_map(|command| match command.item {
            Item::Glyphs(run) if (run.color == red) == arrow => Some(run.ink.offset(command.origin.x, command.origin.y)),
            _ => None,
        }).reduce(|a, b| a.union(&b)).unwrap()
    };
    assert!(ink(true).width >= ink(false).width - 0.1 * EM, "{:?} under {:?}", ink(true), ink(false));
}
