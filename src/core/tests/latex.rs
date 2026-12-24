#![cfg(feature = "latex")]

use math_motif::{
    Error,
    latex::parse,
    limits,
    speech::{Catalog, read},
};

mod common;

#[test]
fn fractions_scripts_radicals_and_matrices() {
    let fraction = parse(br"\frac{a}{b^2}").unwrap();
    assert_eq!(fraction.children[0].name, "mfrac");
    assert_eq!(fraction.children[0].children[1].name, "msup");
    assert_eq!(parse(br"x^2_i").unwrap(), parse(br"x_i^2").unwrap());
    assert_eq!(parse(br"\sqrt[3]{x}").unwrap().children[0].name, "mroot");
    let matrix = parse(br"\begin{matrix}a&b\\c&d\end{matrix}").unwrap();
    assert_eq!(matrix.children[0].name, "mtable");
    assert_eq!(matrix.children[0].children.len(), 2);
    assert_eq!(
        matrix.children[0].children[1].children[1].children[0].text,
        "d"
    );
    assert!(!read(&fraction, "en", Catalog::standard()).text.is_empty());
}

#[cfg(feature = "rust-xml")]
#[test]
fn equivalent_mathml_has_identical_tree_and_speech() {
    let cases: serde_json::Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/core/input-formats.json"
    ))
    .unwrap();
    use math_motif::{
        font::{Face, FontStack},
        layout::{Style, layout},
    };
    use std::sync::Arc;
    let font = include_bytes!("../../../tests/fixtures/ExternalFixtures/fonts/MathMLBidiTest.ttf");
    let fonts = FontStack::new(Arc::new(
        Face::new(Arc::from(font.as_slice()), 0, &[]).unwrap(),
    ));
    for case in cases.as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let style = Style {
            display: case["display"].as_bool().unwrap(),
            ..Style::new(20.0)
        };
        let latex = parse(case["latex"].as_str().unwrap().as_bytes()).unwrap();
        let mathml =
            math_motif::mathml::parse(case["mathml"].as_str().unwrap().as_bytes()).unwrap();
        assert_eq!(latex, mathml, "{name}");
        let drawn_latex = layout(&latex, &fonts, &style).unwrap().root;
        let drawn_mathml = layout(&mathml, &fonts, &style).unwrap().root;
        assert_eq!(drawn_latex.items, drawn_mathml.items);
        assert_eq!(drawn_latex.width, drawn_mathml.width);
        assert_eq!(
            read(&latex, "en", Catalog::standard()).text,
            read(&mathml, "en", Catalog::standard()).text
        );
    }
}

#[test]
fn math_alphabet_arguments() {
    let tokens = |input: &str| -> Vec<(String, Option<String>)> {
        parse(input.as_bytes())
            .unwrap()
            .children
            .iter()
            .map(|node| (node.text.clone(), node.attributes.get("mathvariant").cloned()))
            .collect()
    };
    let token = |text: &str, variant: &str| {
        (text.to_string(), (!variant.is_empty()).then(|| variant.to_string()))
    };
    // An argument is one token or one group, as for `\frac`.
    assert_eq!(tokens(r"\mathbf xy"), [token("x", "bold"), token("y", "")]);
    assert_eq!(tokens(r"\mathbf12"), [token("1", "bold"), token("2", "")]);
    // The innermost command wins, and `\mathrm` spells words only from typed letters.
    let nested = parse(br"\mathbf{a\mathit{b}}").unwrap();
    assert_eq!(nested.children[0].children[1].attributes["mathvariant"], "italic");
    assert_eq!(tokens(r"\mathrm kg"), [token("k", "normal"), token("g", "")]);
    let word = parse(br"\mathrm{k g\alpha m^2}").unwrap();
    let parts = &word.children[0].children;
    assert_eq!(parts.len(), 3);
    assert_eq!(parts[0].text, "kg");
    assert_eq!(parts[1].text, "α");
    assert_eq!(parts[2].name, "msup");
    for input in [r"\mathbf", r"{\mathbf}", r"\mathbb{R", r"\mathbf^2"] {
        assert!(
            matches!(parse(input.as_bytes()), Err(Error::InvalidMarkup(_))),
            "{input}"
        );
    }
    for input in [r"\mathbold{x}", r"\mathbf{\unknown}", r"\iiiiint", r"\idotsint"] {
        assert!(
            matches!(parse(input.as_bytes()), Err(Error::Unsupported(_))),
            "{input}"
        );
    }
    let deep = format!("{}x", r"\mathbf ".repeat(limits::DEPTH));
    assert_eq!(parse(deep.as_bytes()), Err(Error::LimitExceeded));
}

#[test]
fn integrals_enlarge_in_display_style_and_are_read() {
    use math_motif::{
        font::{Face, FontStack},
        layout::{Style, layout},
    };
    use std::sync::Arc;
    let Some(font) = common::read_system_font("Supplemental/STIXTwoMath.otf") else {
        return;
    };
    let fonts = FontStack::new(Arc::new(Face::new(Arc::from(font), 0, &[]).unwrap()));
    let height = |input: &str, display: bool| {
        let style = Style {
            display,
            ..Style::new(20.0)
        };
        let formula = parse(input.as_bytes()).unwrap();
        let root = layout(&formula, &fonts, &style).unwrap().root;
        root.ascent + root.descent
    };
    for command in ["int", "iint", "iiint", "iiiint", "oint", "oiint", "oiiint"] {
        let input = format!("\\{command}_D f");
        assert!(height(&input, true) > height(&input, false), "{command}");
    }
    let formula = parse(br"\oint_C\mathbf F").unwrap();
    assert_eq!(
        read(&formula, "en", Catalog::standard()).text,
        "the contour integral sub C F"
    );
}

#[test]
fn malformed_unsupported_and_bounded() {
    for input in [
        r"\frac{a}",
        "x^^2",
        "{x",
        "x}",
        r"\begin{matrix}x\end{pmatrix}",
        r"\left( x",
        r"x\right)",
        r"\left x\right)",
    ] {
        assert!(
            matches!(parse(input.as_bytes()), Err(Error::InvalidMarkup(_))),
            "{input}"
        );
    }
    assert!(matches!(parse(br"\def{x}"), Err(Error::Unsupported(_))));
    assert_eq!(
        parse(&vec![b'x'; limits::NODES + 1]),
        Err(Error::LimitExceeded)
    );
    assert_eq!(
        parse(&vec![b' '; limits::MARKUP_BYTES + 1]),
        Err(Error::LimitExceeded)
    );
    let nested = format!(
        "{}x{}",
        "{".repeat(limits::DEPTH),
        "}".repeat(limits::DEPTH)
    );
    assert_eq!(parse(nested.as_bytes()), Err(Error::LimitExceeded));
}
