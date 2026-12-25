//! `align` on `munder`, `mover` and `munderover` (MathML 3 §3.4.4), in formulas of both
//! directions. Each part of a formula is found by the color of its `mathbackground`.

use std::sync::Arc;

use math_motif::display::{Color, Item};
use math_motif::font::{Face, FontStack};
use math_motif::layout::{Formula, MathBox, Style, layout, lines};
use math_motif::mathml::parse;

mod common;

const BASE: &str = "#ff0000";
const UNDER: &str = "#00ff00";
const OVER: &str = "#0000ff";
const NEIGHBOR: &str = "#ffff00";

/// A font with no MATH table; the geometry of `mspace` does not depend on it.
fn plain_font() -> FontStack {
    let path = common::repository().join("tests/fixtures/ExternalFixtures/fonts/MathMLBidiTest.ttf");
    FontStack::new(Arc::new(Face::new(Arc::from(std::fs::read(path).unwrap()), 0, &[]).unwrap()))
}

fn stix() -> Option<FontStack> {
    let data = common::read_system_font("Supplemental/STIXTwoMath.otf")?;
    Some(FontStack::new(Arc::new(Face::new(Arc::from(data), 0, &[])?)))
}

fn lay_out(fonts: &FontStack, markup: &str) -> Formula {
    layout(&parse(markup.as_bytes()).unwrap(), fonts, &Style::new(20.0)).unwrap()
}

/// The left and right edges of each rectangle of `color`, from left to right.
fn edges(content: &MathBox, color: &str) -> Vec<(f64, f64)> {
    fn walk(items: &[Item], x: f64, color: Color, found: &mut Vec<(f64, f64)>) {
        for item in items {
            match item {
                Item::Rect(rect, painted) if *painted == color => found.push((x + rect.x, x + rect.x + rect.width)),
                Item::Group { items, at, .. } => walk(items, x + at.x, color, found),
                _ => {}
            }
        }
    }
    let mut found = Vec::new();
    walk(&content.items, 0.0, Color::parse(color).unwrap(), &mut found);
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found
}

fn space(width: u32, color: &str) -> String {
    format!("<mspace width='{width}px' height='8px' mathbackground='{color}'/>")
}

/// Whether `script` is set against `base` as `align` says.
fn assert_aligned(align: &str, base: (f64, f64), script: (f64, f64), context: &str) {
    let (expected, actual) = match align {
        "left" => (base.0, script.0),
        "right" => (base.1, script.1),
        _ => ((base.0 + base.1) / 2.0, (script.0 + script.1) / 2.0),
    };
    assert!((expected - actual).abs() < 1e-9, "{context}: base {base:?}, script {script:?}");
}

/// The three elements with a base and scripts of these widths, and the colors of their scripts.
fn elements(attributes: &str, base: u32, under: u32, over: u32) -> [(String, Vec<&'static str>); 3] {
    let (base, under_box, over_box) = (space(base, BASE), space(under, UNDER), space(over, OVER));
    [
        (format!("<munder {attributes}>{base}{under_box}</munder>"), vec![UNDER]),
        (format!("<mover {attributes}>{base}{over_box}</mover>"), vec![OVER]),
        (format!("<munderover {attributes}>{base}{under_box}{over_box}</munderover>"), vec![UNDER, OVER]),
    ]
}

#[test]
fn align_sets_scripts_against_the_physical_sides_of_the_base() {
    let fonts = plain_font();
    // Scripts narrower than the base, wider than it, and one of each.
    for (base, under, over) in [(60, 10, 20), (10, 40, 60), (30, 10, 70)] {
        for direction in ["ltr", "rtl"] {
            for align in ["left", "center", "right"] {
                for (element, scripts) in elements(&format!("align='{align}'"), base, under, over) {
                    let markup = format!("<math dir='{direction}'>{element}</math>");
                    let formula = lay_out(&fonts, &markup);
                    let base = edges(&formula.root, BASE)[0];
                    for color in scripts {
                        assert_aligned(align, base, edges(&formula.root, color)[0], &markup);
                    }
                    // The formula is as wide as its widest part, wherever the others are.
                    let drawn = [BASE, UNDER, OVER].iter().flat_map(|color| edges(&formula.root, color));
                    let (left, right) = drawn.fold((f64::MAX, f64::MIN), |(left, right), part| (left.min(part.0), right.max(part.1)));
                    assert!((right - left - formula.root.width).abs() < 1e-9, "{markup}");
                }
            }
        }
    }
}

#[test]
fn center_and_invalid_values_are_the_default() {
    let fonts = plain_font();
    for direction in ["ltr", "rtl"] {
        let drawn = |element: &str| {
            let formula = lay_out(&fonts, &format!("<math dir='{direction}'>{element}</math>"));
            (format!("{:?}", formula.root.items), formula.root.width)
        };
        let expected = elements("", 30, 10, 70).map(|(element, _)| drawn(&element));
        for value in ["center", "", "middle", "leading"] {
            let found = elements(&format!("align='{value}'"), 30, 10, 70).map(|(element, _)| drawn(&element));
            assert_eq!(found, expected, "{value}");
        }
        // Case and surrounding space do not matter, as for `numalign`.
        let [first, ..] = elements("align=' LEFT '", 30, 10, 70);
        let [second, ..] = elements("align='left'", 30, 10, 70);
        assert_eq!(drawn(&first.0), drawn(&second.0));
    }
}

#[test]
fn align_replaces_the_offsets_of_accents_and_slanted_limits() {
    let Some(fonts) = stix() else { return };
    let part = |element: &str, text: &str, color: &str| format!("<{element} mathbackground='{color}'>{text}</{element}>");
    for (node, markup) in [
        ("mover", format!("{}{}", part("mi", "f", BASE), part("mo", "^", OVER))),
        ("munderover", format!("{}{}{}", part("mo", "∫", BASE), part("mn", "0", UNDER), part("mi", "n", OVER))),
        // A stretchy script covers the base, and a stretchy base the script.
        ("mover", format!("{}{}", space(90, BASE), part("mo", "→", OVER))),
        ("mover", format!("{}{}", part("mo", "→", BASE), space(90, OVER))),
    ] {
        for direction in ["ltr", "rtl"] {
            for align in ["left", "right"] {
                let markup = format!("<math dir='{direction}' display='block'><{node} align='{align}'>{markup}</{node}></math>");
                let formula = lay_out(&fonts, &markup);
                let base = edges(&formula.root, BASE)[0];
                for color in [UNDER, OVER] {
                    for script in edges(&formula.root, color) {
                        assert_aligned(align, base, script, &markup);
                    }
                }
            }
        }
    }
}

#[test]
fn movable_limits_ignore_align() {
    let Some(fonts) = stix() else { return };
    for direction in ["ltr", "rtl"] {
        for (node, scripts) in [("munder", "<mn>1</mn>"), ("mover", "<mn>2</mn>"), ("munderover", "<mn>1</mn><mn>2</mn>")] {
            let drawn = |attributes: &str| {
                let formula = lay_out(&fonts, &format!("<math dir='{direction}'><{node} {attributes}><mo>∑</mo>{scripts}</{node}></math>"));
                format!("{:?}", formula.root.items)
            };
            assert_eq!(drawn("align='left'"), drawn(""), "{node}");
            assert_eq!(drawn("align='right'"), drawn(""), "{node}");
        }
    }
}

#[test]
fn each_part_of_a_broken_base_keeps_its_scripts_aligned() {
    let fonts = plain_font();
    for direction in ["ltr", "rtl"] {
        for align in ["left", "center", "right"] {
            for width in [10, 90] {
                let base = format!("<mrow>{}<mspace linebreak='newline'/>{}</mrow>", space(40, BASE), space(60, BASE));
                let under_over = format!("<munderover align='{align}'>{base}{}{}</munderover>", space(width, UNDER), space(width, OVER));
                let markup = format!("<math dir='{direction}'>{}{under_over}{}</math>", space(5, NEIGHBOR), space(5, NEIGHBOR));
                let broken = lines(&parse(markup.as_bytes()).unwrap(), &fonts, &Style::new(20.0), 1000.0, None).unwrap();
                assert_eq!(broken.rows.len(), 2, "{markup}");
                for (index, row) in broken.rows.iter().enumerate() {
                    let base = edges(&row.content, BASE)[0];
                    for color in [UNDER, OVER] {
                        assert_aligned(align, base, edges(&row.content, color)[0], &markup);
                    }
                    // Each part abuts the neighbor before it on the first line, and after it on the
                    // second.
                    let drawn = [BASE, UNDER, OVER].iter().flat_map(|color| edges(&row.content, color));
                    let (left, right) = drawn.fold((f64::MAX, f64::MIN), |(left, right), part| (left.min(part.0), right.max(part.1)));
                    let neighbor = edges(&row.content, NEIGHBOR)[0];
                    let gap = if (index == 0) != (direction == "rtl") { left - neighbor.1 } else { neighbor.0 - right };
                    assert!(gap.abs() < 1e-9, "{markup}: line {index}, gap {gap}");
                }
            }
        }
    }
}
