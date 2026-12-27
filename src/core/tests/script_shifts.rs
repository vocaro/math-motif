//! `subscriptshift` and `superscriptshift`, the least shifts of scripts (MathML 3 3.4.1.2 and
//! 3.4.2.2), with STIX Two Math at 20 points.

use std::sync::Arc;

use math_motif::display::{Color, DisplayList, Item};
use math_motif::font::{Face, FontStack};
use math_motif::geometry::{Point, Rect};
use math_motif::layout::{Style, layout};
use math_motif::mathml::parse;

mod common;

const ELEMENTS: [&str; 4] = ["msub", "msup", "msubsup", "mmultiscripts"];

fn stix() -> Option<FontStack> {
    let data = common::read_system_font("Supplemental/STIXTwoMath.otf")?;
    let face = Arc::new(Face::new(Arc::from(data), 0, &[]).ok()?);
    Some(FontStack::new(face))
}

fn lay_out(fonts: &FontStack, markup: &str) -> DisplayList {
    layout(&parse(format!("<math>{markup}</math>").as_bytes()).unwrap(), fonts, &Style::new(20.0)).unwrap()
}

/// The backgrounds of one color, in the formula's coordinates, y up.
fn rects(formula: &DisplayList, color: &str) -> Vec<Rect> {
    fn walk(items: &[Item], origin: Point, color: Color, found: &mut Vec<Rect>) {
        for item in items {
            match item {
                Item::Rect(rect, fill) if *fill == color => found.push(Rect { x: origin.x + rect.x, y: origin.y + rect.y, ..*rect }),
                Item::Group { items, at, .. } => walk(items, Point::new(origin.x + at.x, origin.y + at.y), color, found),
                _ => {}
            }
        }
    }
    let mut found = Vec::new();
    walk(&formula.rows[0].items, Point::new(0.0, 0.0), Color::parse(color).unwrap(), &mut found);
    found
}

/// A script that is a box standing on its baseline.
fn script(color: &str) -> String {
    format!("<mspace width='5px' height='5px' mathbackground='{color}'/>")
}

/// `element` with a red subscript, a blue superscript, or both, as it takes them, and in
/// `mmultiscripts` the same again in green and gray before the base.
fn element(element: &str, attributes: &str) -> String {
    let (sub, sup) = (script("red"), script("blue"));
    let children = match element {
        "msub" => sub,
        "msup" => sup,
        "msubsup" => format!("{sub}{sup}"),
        _ => format!("{sub}{sup}<mprescripts/>{}{}", script("green"), script("gray")),
    };
    format!("<{element} {attributes}><mi>x</mi>{children}</{element}>")
}

/// How far below the baseline the subscripts stand, and above it the superscripts.
fn shifts(formula: &DisplayList) -> (Option<f64>, Option<f64>) {
    let shift = |colors: [&str; 2], sign: f64| {
        let found: Vec<f64> = colors.iter().flat_map(|color| rects(formula, color)).map(|rect| sign * rect.y).collect();
        assert!(found.iter().all(|shift| (shift - found[0]).abs() < 1e-9), "scripts on one side share a baseline: {found:?}");
        found.first().copied()
    };
    (shift(["red", "green"], -1.0), shift(["blue", "gray"], 1.0))
}

fn near(actual: Option<f64>, expected: f64, what: &str) {
    let actual = actual.unwrap_or_else(|| panic!("{what}: no script"));
    assert!((actual - expected).abs() < 1e-9, "{what}: {actual} != {expected}");
}

#[test]
fn a_longer_length_raises_the_shift_on_each_element() {
    let Some(fonts) = stix() else { return };
    for name in ELEMENTS {
        let automatic = lay_out(&fonts, &element(name, ""));
        let (auto_sub, auto_sup) = shifts(&automatic);
        let formula = lay_out(&fonts, &element(name, "subscriptshift='2em' superscriptshift='3em'"));
        let (sub, sup) = shifts(&formula);
        if auto_sub.is_some() {
            near(sub, 40.0, name);
            near(Some(formula.rows[0].descent), 40.0, name);
        }
        if auto_sup.is_some() {
            near(sup, 60.0, name);
            near(Some(formula.rows[0].ascent), 65.0, name);
        }
        assert_eq!(formula.rows[0].width, automatic.rows[0].width, "{name}");

        // Each attribute moves its own scripts only.
        let (sub, sup) = shifts(&lay_out(&fonts, &element(name, "subscriptshift='2em'")));
        assert_eq!(sup, auto_sup, "{name}");
        assert_eq!(sub, auto_sub.map(|_| 40.0), "{name}");
        let (sub, sup) = shifts(&lay_out(&fonts, &element(name, "superscriptshift='3em'")));
        assert_eq!(sub, auto_sub, "{name}");
        assert_eq!(sup, auto_sup.map(|_| 60.0), "{name}");
    }
}

#[test]
fn a_shorter_or_invalid_length_changes_nothing() {
    let Some(fonts) = stix() else { return };
    let values = [
        "0", "0em", "1px", "0.01em", "1%", "0.5", "-5em", "-200%", "negativethinmathspace", // shorter
        "", " ", "big", "5xx", "em", "NaN", "inf", "1e3em", "1.2.3em", "2height", "200%width", // invalid
    ];
    for name in ELEMENTS {
        let automatic = lay_out(&fonts, &element(name, ""));
        for value in values {
            let formula = lay_out(&fonts, &element(name, &format!("subscriptshift='{value}' superscriptshift='{value}'")));
            assert_eq!(shifts(&formula), shifts(&automatic), "{name} {value}");
            assert_eq!(
                (formula.rows[0].width, formula.rows[0].ascent, formula.rows[0].descent),
                (automatic.rows[0].width, automatic.rows[0].ascent, automatic.rows[0].descent),
                "{name} {value}"
            );
        }
    }
}

#[test]
fn units_resolve_against_the_element_and_the_automatic_shift() {
    let Some(fonts) = stix() else { return };
    let ex = rects(&lay_out(&fonts, "<mspace width='1px' height='1ex' mathbackground='red'/>"), "red")[0].height;
    let (auto_sub, auto_sup) = shifts(&lay_out(&fonts, &element("msubsup", "")));
    let (auto_sub, auto_sup) = (auto_sub.unwrap(), auto_sup.unwrap());
    for (value, sub_expected, sup_expected) in [
        ("5ex", 5.0 * ex, 5.0 * ex),
        ("30pt", 40.0, 40.0),
        ("200%", 2.0 * auto_sub, 2.0 * auto_sup),
        ("3", 3.0 * auto_sub, 3.0 * auto_sup),
    ] {
        let (sub, sup) = shifts(&lay_out(&fonts, &element("msubsup", &format!("subscriptshift='{value}' superscriptshift='{value}'"))));
        near(sub, sub_expected, value);
        near(sup, sup_expected, value);
    }
    // The element's own size, whether it sets it or is a script itself.
    let (_, sup) = shifts(&lay_out(&fonts, &element("msup", "mathsize='40px' superscriptshift='2em'")));
    near(sup, 80.0, "mathsize");
    let small = rects(&lay_out(&fonts, "<mstyle scriptlevel='1'><mspace width='1em' height='1px' mathbackground='red'/></mstyle>"), "red")[0].width;
    assert!(small < 20.0);
    let inner = format!("<msup superscriptshift='2em'>{}{}</msup>", script("green"), script("blue"));
    let formula = lay_out(&fonts, &format!("<msub><mi>y</mi>{inner}</msub>"));
    near(Some(rects(&formula, "blue")[0].y - rects(&formula, "green")[0].y), 2.0 * small, "script level");
}

/// Scripts too tall to sit at their own shifts are first spread apart, and a longer length then
/// moves one of them farther from the base.
#[test]
fn a_raised_shift_keeps_the_gap_between_scripts() {
    let Some(fonts) = stix() else { return };
    let tall = |attributes: &str| {
        lay_out(&fonts, &format!("<msubsup {attributes}><mi>x</mi><mspace width='5px' height='20px' mathbackground='red'/><mspace width='5px' height='5px' depth='15px' mathbackground='blue'/></msubsup>"))
    };
    let gap = |formula: &DisplayList| rects(formula, "blue")[0].y - rects(formula, "red")[0].max_y();
    let automatic = tall("");
    let (sub, sup) = (rects(&automatic, "red")[0].y, rects(&automatic, "blue")[0].y);
    for attributes in ["subscriptshift='4em'", "superscriptshift='4em'", "subscriptshift='4em' superscriptshift='4em'"] {
        let formula = tall(attributes);
        assert!(gap(&formula) > gap(&automatic), "{attributes}");
        if !attributes.contains("subscriptshift") {
            assert_eq!(rects(&formula, "red")[0].y, sub, "{attributes}");
        }
        if !attributes.contains("superscriptshift") {
            assert_eq!(rects(&formula, "blue")[0].y, sup, "{attributes}");
        }
    }
    let short = tall("subscriptshift='1px' superscriptshift='1px'");
    assert_eq!(gap(&short), gap(&automatic));
}

#[test]
fn prescripts_take_the_shifts_without_postscripts() {
    let Some(fonts) = stix() else { return };
    let markup = format!("<mmultiscripts subscriptshift='2em' superscriptshift='3em'><mi>x</mi><mprescripts/>{}{}</mmultiscripts>", script("green"), script("gray"));
    let (sub, sup) = shifts(&lay_out(&fonts, &markup));
    near(sub, 40.0, "presubscript");
    near(sup, 60.0, "presuperscript");
}

#[test]
fn a_hostile_length_is_bounded() {
    let Some(fonts) = stix() else { return };
    for value in ["99999999999999em", "99999999999999%", "99999999999999"] {
        let (sub, sup) = shifts(&lay_out(&fonts, &element("msubsup", &format!("subscriptshift='{value}' superscriptshift='{value}'"))));
        near(sub, 20_000.0, value);
        near(sup, 20_000.0, value);
    }
}

/// `munder`, `mover` and `munderover` do not have these attributes, even as side limits.
#[test]
fn limits_set_as_scripts_take_no_shifts() {
    let Some(fonts) = stix() else { return };
    let markup = |attributes: &str| format!("<munderover {attributes}><mo>∑</mo>{}{}</munderover>", script("red"), script("blue"));
    let plain = shifts(&lay_out(&fonts, &markup("")));
    assert_eq!(shifts(&lay_out(&fonts, &markup("subscriptshift='3em' superscriptshift='3em'"))), plain);
}
