//! How long arrows, bars, braces and accents are over and under a base, and how far from it.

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
    font("Supplemental/STIXTwoMath.otf")
}

fn font(file: &str) -> Option<FontStack> {
    let data = common::read_system_font(file)?;
    Some(FontStack::new(Arc::new(Face::new(Arc::from(data), 0, &[]).ok()?)))
}

/// The ink of the red `mo` over or under a base, and the base's box, both from the base's left edge.
fn stretched(fonts: &FontStack, base: &str, operator: &str, under: bool) -> (Rect, Rect) {
    drawn(fonts, base, &format!("<mo mathcolor='red'>{operator}</mo>"), under)
}

fn drawn(fonts: &FontStack, base: &str, operator: &str, under: bool) -> (Rect, Rect) {
    let name = if under { "munder" } else { "mover" };
    // An arrow is a label, not an accent, unless the markup says otherwise.
    let accent = match operator.contains("stretchy") {
        true if under => " accentunder='true'",
        true => " accent='true'",
        false => "",
    };
    let markup = format!("<math><{name}{accent}><mrow mathbackground='blue'>{base}</mrow>{operator}</{name}></math>");
    let formula = layout(&parse(markup.as_bytes()).unwrap(), fonts, &Style::new(EM)).unwrap();
    let mut commands: Vec<DrawCommand> = Vec::new();
    flatten(&formula.rows[0].items, Point::new(0.0, 0.0), &mut commands);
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
fn a_bar_covers_its_base_but_for_a_little_at_each_end() {
    let Some(fonts) = stix() else { return };
    for base in BASES {
        for (operator, under) in [("¯", false), ("‾", false), ("_", true)] {
            let (ink, covered) = stretched(&fonts, base, operator, under);
            for short in [ink.x, covered.width - ink.max_x()] {
                assert!((short - 0.04 * EM).abs() < 0.01 * EM, "{operator} on {base}: {ink:?} over {covered:?}");
            }
        }
    }
}

/// The ink of each red part of a formula, from left to right.
fn red_ink(fonts: &FontStack, body: &str, size: f64) -> Vec<Rect> {
    let formula = layout(&parse(format!("<math>{body}</math>").as_bytes()).unwrap(), fonts, &Style::new(size)).unwrap();
    let mut commands: Vec<DrawCommand> = Vec::new();
    flatten(&formula.rows[0].items, Point::new(0.0, 0.0), &mut commands);
    let red = math_motif::display::Color::parse("red").unwrap();
    let mut inks: Vec<Rect> = commands
        .iter()
        .filter_map(|command| {
            let ink = match command.item {
                Item::Glyphs(run) if run.color == red => run.ink,
                Item::Path { path, color, .. } if *color == red => path.bounds()?,
                Item::Rect(rect, color) if *color == red => *rect,
                _ => return None,
            };
            Some(ink.offset(command.origin.x, command.origin.y))
        })
        .collect();
    inks.sort_by(|a, b| a.x.total_cmp(&b.x));
    inks
}

fn covered(base: &str, operator: &str, under: bool) -> String {
    let (name, accent) = if under { ("munder", "accentunder") } else { ("mover", "accent") };
    format!("<{name} {accent}='true'><mrow>{base}</mrow><mo mathcolor='red'>{operator}</mo></{name}>")
}

/// Else a bar over A beside one over B is one over AB, which means something else.
#[test]
fn what_stretches_over_neighbors_stays_apart() {
    let pairs = [
        ("<mi>A</mi>", "<mi>B</mi>"),
        ("<mi>x</mi>", "<mi>y</mi>"),
        ("<mi>x</mi>", "<mi>A</mi>"),
        ("<mi>i</mi>", "<mi>l</mi>"),
        ("<mi>A</mi><mi>B</mi>", "<mi>C</mi><mi>D</mi>"),
        ("<mi>A</mi><mi>B</mi><mi>C</mi>", "<mi>D</mi>"),
        ("<mn>12</mn>", "<mn>34</mn>"),
    ];
    for file in ["Supplemental/STIXTwoMath.otf", "latinmodern-math.otf"] {
        let Some(fonts) = font(file) else { continue };
        for (first, second) in pairs {
            for (operator, under) in [("¯", false), ("_", true), ("→", false), ("↔", false), ("⏞", false), ("⏟", true), ("⎴", false)] {
                // The shortest arrow, brace or bracket a font has can be longer than a letter.
                let bar = matches!(operator, "¯" | "_");
                if !bar && first.matches("<mi>").count().min(second.matches("<mi>").count()) < 2 {
                    continue;
                }
                let both = covered(first, operator, under) + &covered(second, operator, under);
                for (body, size) in [(both.clone(), EM), (format!("<msup><mi>e</mi><mrow>{both}</mrow></msup>"), 0.7 * EM)] {
                    let inks = red_ink(&fonts, &body, EM);
                    let &[left, right] = inks.as_slice() else { panic!("{file}: {operator} on {first}, {second}: {inks:?}") };
                    let gap = (right.x - left.max_x()) / size;
                    assert!(gap >= if bar { 0.07 } else { 0.04 } && (!bar || gap <= 0.12), "{file}: {operator} on {first}, {second} at {size}: {gap} em");
                }
            }
        }
    }
}

#[test]
fn a_bar_over_several_letters_is_unbroken() {
    for file in ["Supplemental/STIXTwoMath.otf", "latinmodern-math.otf"] {
        let Some(fonts) = font(file) else { continue };
        for (operator, under) in [("¯", false), ("_", true)] {
            for base in &BASES[4..] {
                let inks = red_ink(&fonts, &covered(base, operator, under), EM);
                assert_eq!(inks.len(), 1, "{file}: {operator} on {base}: {inks:?}");
            }
        }
    }
}

/// The shortest bar that a font's parts make is longer than an *i*.
#[test]
fn a_bar_is_as_thick_over_a_narrow_letter_as_over_a_wide_one() {
    for file in ["Supplemental/STIXTwoMath.otf", "latinmodern-math.otf"] {
        let Some(fonts) = font(file) else { continue };
        for (operator, under) in [("¯", false), ("_", true)] {
            let thickness = |base: &str| red_ink(&fonts, &covered(base, operator, under), EM)[0].height;
            for base in ["<mi>i</mi>", "<mi>x</mi>", "<mo>,</mo>"] {
                assert!((thickness(base) - thickness("<mi>A</mi><mi>B</mi>")).abs() < 0.001 * EM, "{file}: {operator} on {base}");
            }
        }
    }
}

/// The letters keep their places: only the bars are shorter.
#[test]
fn bars_do_not_move_letters_apart() {
    let Some(fonts) = stix() else { return };
    let width = |body: &str| layout(&parse(format!("<math>{body}</math>").as_bytes()).unwrap(), &fonts, &Style::new(EM)).unwrap().rows[0].width;
    let barred = covered("<mi>A</mi>", "¯", false) + &covered("<mi>B</mi>", "¯", false);
    assert!((width(&barred) - width("<mi>A</mi><mi>B</mi>")).abs() < 1e-6);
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

/// A base `width` ems wide that draws nothing.
fn blank(width: f64) -> String {
    format!("<mspace width='{width}em'/>")
}

/// The longest of STIX Two Math are 2.39 em long, and those of Latin Modern Math 1.92 em or less.
#[test]
fn a_hat_or_tilde_covers_a_base_wider_than_the_longest_the_font_has() {
    for (file, longest) in [("Supplemental/STIXTwoMath.otf", 2.39), ("latinmodern-math.otf", 1.92)] {
        let Some(fonts) = font(file) else { continue };
        for operator in ["~", "˜", "\u{303}", "^", "ˆ", "\u{302}", "ˇ"] {
            for under in [false, true] {
                let font_made = red_ink(&fonts, &covered(&blank(longest), operator, under), EM)[0];
                for width in [longest + 0.1, 3.0, 6.0, 20.0] {
                    let (ink, covered) = drawn(&fonts, &blank(width), &format!("<mo mathcolor='red' stretchy='true'>{operator}</mo>"), under);
                    for short in [ink.x, covered.width - ink.max_x()] {
                        assert!((short - 0.04 * EM).abs() < 0.02 * EM, "{file}: {operator} on {width} em: {ink:?} over {covered:?}");
                    }
                    // Never flatter, and taller only by what it is longer.
                    let rise = (ink.height - font_made.height) / EM;
                    assert!((-0.001..=0.02 * (width - longest) + 0.005).contains(&rise), "{file}: {operator} on {width} em: {ink:?}, {font_made:?}");
                }
            }
        }
    }
}

/// It rises as it gets longer, so that it does not look like a bar, but only so far.
#[test]
fn a_long_tilde_or_hat_rises_a_little_with_its_length() {
    for file in ["Supplemental/STIXTwoMath.otf", "latinmodern-math.otf"] {
        let Some(fonts) = font(file) else { continue };
        for operator in ["~", "^", "ˇ"] {
            let height = |width: f64| red_ink(&fonts, &covered(&blank(width), operator, false), EM)[0].height / EM;
            assert!(height(9.0) > height(2.5) + 0.08, "{file}: {operator}: {} em, then {}", height(2.5), height(9.0));
            assert!(height(15.0) < 0.55 && (height(40.0) - height(20.0)).abs() < 0.01, "{file}: {operator}: {} em", height(15.0));
        }
    }
}

/// A longer base never has a shorter tilde, and none is longer than its base.
#[test]
fn a_tilde_grows_with_its_base() {
    let Some(fonts) = stix() else { return };
    let mut before = 0.0;
    for tenths in 6..60 {
        let width = f64::from(tenths) / 10.0;
        let ink = red_ink(&fonts, &covered(&blank(width), "~", false), EM)[0];
        assert!(ink.width >= before && ink.width <= width * EM, "{width} em: {ink:?}");
        before = ink.width;
    }
}

#[test]
fn a_tilde_the_font_has_is_drawn_as_its_glyph() {
    let Some(fonts) = stix() else { return };
    for (width, glyph) in [(0.7, true), (2.3, true), (2.42, true), (2.5, false), (6.0, false)] {
        for operator in ["~", "^"] {
            let formula = layout(&parse(format!("<math>{}</math>", covered(&blank(width), operator, false)).as_bytes()).unwrap(), &fonts, &Style::new(EM)).unwrap();
            let mut commands: Vec<DrawCommand> = Vec::new();
            flatten(&formula.rows[0].items, Point::new(0.0, 0.0), &mut commands);
            assert_eq!(commands.iter().any(|command| matches!(command.item, Item::Glyphs(_))), glyph, "{operator} on {width} em");
        }
    }
}

#[test]
fn long_tildes_over_neighbors_stay_apart() {
    let Some(fonts) = stix() else { return };
    let both = covered(&blank(3.0), "~", false) + &covered(&blank(4.0), "~", false);
    for (body, size) in [(both.clone(), EM), (format!("<msup><mi>e</mi><mrow>{both}</mrow></msup>"), 0.7 * EM)] {
        for direction in ["ltr", "rtl"] {
            let inks = red_ink(&fonts, &format!("<mrow dir='{direction}'>{body}</mrow>"), EM);
            let &[left, right] = inks.as_slice() else { panic!("{inks:?}") };
            let gap = (right.x - left.max_x()) / size;
            assert!((0.07..=0.12).contains(&gap), "{direction}, {size}: {gap} em");
        }
    }
}

/// As an arrow with labels is.
#[test]
fn a_tilde_with_a_label_is_no_shorter_than_it() {
    let Some(fonts) = stix() else { return };
    let ink = red_ink(&fonts, "<mover><mo mathcolor='red' stretchy='true'>~</mo><mspace width='4em'/></mover>", EM)[0];
    // The label is a script.
    assert!((ink.width - 4.0 * 0.7 * EM).abs() < 0.01 * EM, "{ink:?}");
}

/// Its parts overlap: drawn apart, their edges would be shaded apart too.
#[test]
fn what_is_assembled_over_a_base_is_one_shape() {
    let Some(fonts) = stix() else { return };
    for operator in ["¯", "→", "⏞"] {
        let markup = format!("<math><mover><mrow><mi>a</mi><mo>+</mo><mi>b</mi><mo>+</mo><mi>c</mi></mrow><mo mathcolor='red'>{operator}</mo></mover></math>");
        let formula = layout(&parse(markup.as_bytes()).unwrap(), &fonts, &Style::new(EM)).unwrap();
        let mut commands: Vec<DrawCommand> = Vec::new();
        flatten(&formula.rows[0].items, Point::new(0.0, 0.0), &mut commands);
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
    flatten(&formula.rows[0].items, Point::new(0.0, 0.0), &mut commands);
    let red = math_motif::display::Color::parse("red").unwrap();
    let ink = |arrow: bool| {
        commands.iter().filter_map(|command| match command.item {
            Item::Glyphs(run) if (run.color == red) == arrow => Some(run.ink.offset(command.origin.x, command.origin.y)),
            _ => None,
        }).reduce(|a, b| a.union(&b)).unwrap()
    };
    assert!(ink(true).width >= ink(false).width - 0.1 * EM, "{:?} under {:?}", ink(true), ink(false));
}

/// The space between a base and the accent over or under it.
fn gap(fonts: &FontStack, base: &str, operator: &str, stretchy: bool, under: bool) -> f64 {
    let (ink, covered) = drawn(fonts, base, &format!("<mo mathcolor='red' stretchy='{stretchy}'>{operator}</mo>"), under);
    if under { covered.y - ink.max_y() } else { ink.y - covered.max_y() }
}

/// Letters of each height, slanted and upright, and several of them.
const LETTERS: [&str; 11] = [
    "<mi>x</mi>",
    "<mi>a</mi>",
    "<mi>v</mi>",
    "<mi>f</mi>",
    "<mi>A</mi>",
    "<mi>h</mi>",
    "<mi>i</mi>",
    "<mi>j</mi>",
    "<mi>ı</mi>",
    "<mi>A</mi><mi>B</mi>",
    "<mi>x</mi><mo>+</mo><mi>y</mi>",
];

/// STIX Two Math makes its accents for letters 0.48 em tall: its hat starts at 0.521 em, its dot at 0.56 em.
#[test]
fn an_accent_is_as_far_from_a_letter_as_the_font_makes_it() {
    let Some(fonts) = stix() else { return };
    for (operator, under, expected) in [
        ("^", false, 0.041),
        ("~", false, 0.053),
        ("˙", false, 0.08),
        ("¨", false, 0.08),
        ("¯", false, 0.075),
        ("‾", false, 0.075),
        ("→", false, 0.1),
        ("⏞", false, 0.108),
        // The font does not make a period as an accent.
        (".", false, 0.068),
        ("^", true, 0.041),
        ("_", true, 0.077),
        ("⏟", true, 0.062),
    ] {
        for base in LETTERS {
            for stretchy in [false, true] {
                let gap = gap(&fonts, base, operator, stretchy, under) / EM;
                assert!((gap - expected).abs() < 0.005, "{operator} on {base}, stretchy {stretchy}: {gap} em");
            }
        }
    }
}

#[test]
fn no_accent_touches_its_base() {
    for file in ["Supplemental/STIXTwoMath.otf", "latinmodern-math.otf"] {
        let Some(fonts) = font(file) else { continue };
        for operator in ["^", "~", "ˇ", "˘", "´", "`", "˙", "¨", ".", "¯", "‾", "_", "→", "←", "↔", "⇀", "⇒", "⏞", "⏟", "⏜"] {
            for base in LETTERS.iter().chain(&BASES).chain(&["<mover accent='true'><mi>x</mi><mo>^</mo></mover>", "<mo>−</mo>", ""]) {
                for (stretchy, under) in [(false, false), (true, false), (false, true), (true, true)] {
                    if operator == "‾" && file.starts_with("latin") {
                        continue; // The font has no such glyph.
                    }
                    let gap = gap(&fonts, base, operator, stretchy, under) / EM;
                    assert!(gap >= 0.02, "{file}: {operator} on {base}, stretchy {stretchy}, under {under}: {gap} em");
                }
            }
        }
    }
}

/// Close to the minus sign, the bar would make an equals sign.
#[test]
fn a_bar_over_a_minus_is_as_high_as_over_a_letter() {
    let Some(fonts) = stix() else { return };
    let height = |base: &str| drawn(&fonts, base, "<mo mathcolor='red' stretchy='true'>¯</mo>", false).0.y;
    assert!((height("<mo>−</mo>") - height("<mi>x</mi>")).abs() < 0.002 * EM);
}
