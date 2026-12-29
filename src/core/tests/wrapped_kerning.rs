//! An `mrow` or an `mstyle` of one element is that element (MathML 3, 3.3.1): a single letter in one is
//! kerned as the letter alone, as a script and as a base.
#![cfg(feature = "mathml")]

mod common;

use std::sync::Arc;

use math_motif::display::{DisplayList, Item};
use math_motif::font::{Face, FontStack};
use math_motif::geometry::Point;
use math_motif::layout::{Style, lines};
use math_motif::mathml::{Node, parse};

const FONTS: [&str; 2] = ["Supplemental/STIXTwoMath.otf", "latinmodern-math.otf"];

fn font(file: &str) -> Option<FontStack> {
    let data = common::read_system_font(file)?;
    Some(FontStack::new(Arc::new(Face::new(Arc::from(data), 0, &[]).unwrap())))
}

fn lay_out(fonts: &FontStack, root: &Node, width: f64) -> DisplayList {
    lines(root, fonts, &Style::new(40.0), width, None).unwrap()
}

fn markup(dir: &str, body: &str) -> Node {
    parse(format!("<math dir='{dir}'>{body}</math>").as_bytes()).unwrap()
}

/// How two layouts differ in their sizes or in what they draw and where, if they do. Backgrounds do not count.
fn difference(bare: &DisplayList, wrapped: &DisplayList) -> Option<String> {
    let sizes = |list: &DisplayList| {
        let rows = list.rows.iter().flat_map(|row| [row.origin.x, row.origin.y, row.width, row.ascent, row.descent]);
        [list.width, list.ascent, list.descent].into_iter().chain(rows).collect::<Vec<f64>>()
    };
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    let (one, other) = (sizes(bare), sizes(wrapped));
    if one.len() != other.len() || one.iter().zip(&other).any(|(a, b)| !near(*a, *b)) {
        return Some(format!("sizes {one:.2?}, wrapped {other:.2?}"));
    }
    let drawn = |list: &DisplayList| {
        let commands = list.draw_commands(Point::default());
        commands.into_iter().filter(|command| !matches!(command.item, Item::Rect(..))).map(|command| (command.item.clone(), command.origin)).collect::<Vec<_>>()
    };
    let (one, other) = (drawn(bare), drawn(wrapped));
    let same = one.len() == other.len() && one.iter().zip(&other).all(|(a, b)| a.0 == b.0 && near(a.1.x, b.1.x) && near(a.1.y, b.1.y));
    (!same).then(|| format!("drawn {one:.2?}, wrapped {other:.2?}"))
}

/// Everything that kerns a base with a script. `B` is the base and `S` a script.
const FORMS: [&str; 7] = [
    "<msub>BS</msub>",
    "<msup>BS</msup>",
    "<msubsup>BSS</msubsup>",
    "<mmultiscripts>BSS</mmultiscripts>",
    "<mmultiscripts>B<mprescripts/>SS</mmultiscripts>",
    "<mmultiscripts>BSSSS<mprescripts/>SSSS</mmultiscripts>",
    "<mrow><mi>a</mi><mo>+</mo><msup><msub>BS</msub>S</msup><mo>+</mo><msup>BS</msup></mrow>",
];

const WRAPPERS: [&str; 9] = [
    "<mrow>P</mrow>",
    "<mstyle>P</mstyle>",
    "<mrow><mstyle><mrow>P</mrow></mstyle></mrow>",
    "<mstyle><mstyle>P</mstyle></mstyle>",
    "<semantics><mrow>P</mrow></semantics>",
    "<mrow><semantics>P</semantics></mrow>",
    "<mrow mathbackground='yellow'><mstyle mathbackground='red'>P</mstyle></mrow>",
    "<mrow dir='ltr'>P</mrow>",
    "<mrow dir='rtl'>P</mrow>",
];

/// Letters whose corners the fonts cut in, or that lean, an operator and a digit.
const PARTS: [&str; 8] = ["<mi>V</mi>", "<mi>A</mi>", "<mi>x</mi>", "<mi>f</mi>", "<mi>j</mi>", "<mi mathvariant='normal'>T</mi>", "<mn>4</mn>", "<mo>∫</mo>"];

#[test]
fn a_wrapped_letter_is_kerned_as_the_letter_alone() {
    let (mut count, mut found) = (0, Vec::new());
    for fonts in FONTS.into_iter().filter_map(font) {
        for dir in ["ltr", "rtl"] {
            for form in FORMS {
                for (base, script) in PARTS.into_iter().flat_map(|base| PARTS.map(|script| (base, script))) {
                    let fill = |base: &str, script: &str| lay_out(&fonts, &markup(dir, &form.replace('B', base).replace('S', script)), f64::INFINITY);
                    let bare = fill(base, script);
                    for wrapper in WRAPPERS {
                        // A right-to-left integral sign is another glyph, mirrored.
                        if wrapper.contains("dir=") && (base.contains('∫') || script.contains('∫')) {
                            continue;
                        }
                        let (wrapped_base, wrapped_script) = (wrapper.replace('P', base), wrapper.replace('P', script));
                        for (base, script) in [(wrapped_base.as_str(), script), (base, wrapped_script.as_str()), (wrapped_base.as_str(), wrapped_script.as_str())] {
                            count += 1;
                            found.extend(difference(&bare, &fill(base, script)).map(|found| format!("{dir} {form} of {base} and {script}: {found}")));
                        }
                    }
                }
            }
        }
    }
    assert!(found.is_empty(), "{} of {count}, as\n{}", found.len(), found[..found.len().min(8)].join("\n"));
}

/// The font does kern the letters the other tests compare, and more than one part is not kerned.
#[test]
fn only_a_letter_alone_is_kerned() {
    let Some(fonts) = font(FONTS[0]) else { return };
    let width = |script: &str| lay_out(&fonts, &markup("ltr", &format!("<msub><mi>V</mi>{script}</msub>")), f64::INFINITY).width;
    let unkerned = width("<mpadded lspace='0'><mi>x</mi></mpadded>");
    assert!(width("<mrow><mi>x</mi></mrow>") < unkerned - 5.0);
    for space in ["<mspace/>", "<mspace width='1pt'/>"] {
        assert!(width(&format!("<mrow><mi>x</mi>{space}</mrow>")) >= unkerned - 1e-6, "{space}");
    }
}

/// An `mstyle` that changes the letter is kerned with the glyph that is drawn, at its size.
#[test]
fn a_styled_letter_is_kerned_with_the_glyph_drawn() {
    let Some(fonts) = font(FONTS[0]) else { return };
    let mut widths = Vec::new();
    for style in ["mathvariant='bold'", "mathvariant='normal'", "mathvariant='double-struck'", "mathvariant='italic'", "mathsize='150%'", "mathsize='30pt'", "mathcolor='red'"] {
        for dir in ["ltr", "rtl"] {
            for form in FORMS {
                for (base, script) in [("mi>V", "mi>x"), ("mi>A", "mi>V"), ("mn>1", "mn>7"), ("mi>T", "mi>A")] {
                    let part = |tag: &str, how: usize| {
                        let name = &tag[..2];
                        [format!("<{tag}</{name}>"), format!("<{name} {style}>{}</{name}>", &tag[3..]), format!("<mstyle {style}><{tag}</{name}></mstyle>")][how].clone()
                    };
                    let fill = |b: usize, s: usize| lay_out(&fonts, &markup(dir, &form.replace('B', &part(base, b)).replace('S', &part(script, s))), f64::INFINITY);
                    for (alone, wrapped) in [((1, 0), (2, 0)), ((0, 1), (0, 2)), ((1, 1), (2, 2))] {
                        let (alone, wrapped) = (fill(alone.0, alone.1), fill(wrapped.0, wrapped.1));
                        assert_eq!(difference(&alone, &wrapped), None, "{style} {dir} {form} {base} {script}");
                        widths.push(wrapped.width);
                    }
                }
            }
        }
    }
    widths.sort_by(f64::total_cmp);
    widths.dedup();
    assert!(widths.len() > 50, "the styles change little");
}

/// Lines break in the same places and are as wide, whether a letter is wrapped or not.
#[test]
fn a_wrapped_letter_breaks_as_the_letter_alone() {
    let Some(fonts) = font(FONTS[0]) else { return };
    let sum = "<msub>BS</msub><mo>+</mo><msup>BS</msup><mo>=</mo><msubsup>BSS</msubsup><mo>-</mo><mmultiscripts>BSS<mprescripts/>SS</mmultiscripts>";
    let grouped = format!("<mtable groupalign='{{right left}}'><mtr><mtd><maligngroup/><msub>BS</msub><maligngroup/><mo>=</mo><msup>BS</msup></mtd></mtr><mtr><mtd><maligngroup/><mi>a</mi><maligngroup/>{sum}</mtd></mtr></mtable>");
    let mut rows = std::collections::BTreeSet::new();
    for body in [sum.to_string(), format!("<msup><mrow><mo>(</mo>{sum}<mo>)</mo></mrow><mn>2</mn></msup>"), grouped] {
        for dir in ["ltr", "rtl"] {
            for width in [60.0, 90.0, 130.0, 200.0, 300.0, 1000.0] {
                let fill = |base: &str, script: &str| lay_out(&fonts, &markup(dir, &body.replace('B', base).replace('S', script)), width);
                let bare = fill("<mi>V</mi>", "<mi>x</mi>");
                rows.insert(bare.rows.len());
                for wrapper in ["<mrow>P</mrow>", "<mstyle><mrow>P</mrow></mstyle>"] {
                    let wrapped = fill(&wrapper.replace('P', "<mi>V</mi>"), &wrapper.replace('P', "<mi>x</mi>"));
                    assert_eq!(difference(&bare, &wrapped), None, "{dir} {width} {wrapper} {body}");
                    assert!((bare.widest_unbreakable_width - wrapped.widest_unbreakable_width).abs() < 1e-6, "{dir} {width} {body}");
                }
            }
        }
    }
    assert!(rows.len() > 2, "no line broke");
}

#[cfg(feature = "latex")]
#[test]
fn braces_around_a_letter_change_nothing() {
    use math_motif::latex;
    let Some(fonts) = font(FONTS[0]) else { return };
    let lay_out = |source: &str| lay_out(&fonts, &latex::parse(source.as_bytes()).unwrap(), f64::INFINITY);
    for (bare, braced) in [("V_x", "V_{x}"), ("V_x", "{V}_x"), ("V_x", "{{V}}_{{x}}"), ("A^x_V", "{A}^{x}_{V}"), (r"\mathbf V_x", r"{\mathbf{V}}_{x}"), (r"V_\mathrm A", r"V_{\mathrm{A}}")] {
        assert_eq!(difference(&lay_out(bare), &lay_out(braced)), None, "{braced}");
    }
}
