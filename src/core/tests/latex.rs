#![cfg(feature = "latex")]

use mathml_motif::{
    Error,
    latex::parse,
    limits,
    speech::{Catalog, read},
};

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
    use mathml_motif::{
        font::{Face, FontStack},
        layout::{Style, layout},
    };
    use std::sync::Arc;
    let font = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/ExternalFixtures/fonts/MathMLBidiTest.ttf"),
    )
    .unwrap();
    let fonts = FontStack::new(Arc::new(Face::new(Arc::from(font), 0, &[]).unwrap()));
    for case in cases.as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let style = Style {
            display: case["display"].as_bool().unwrap(),
            ..Style::new(20.0)
        };
        let latex = parse(case["latex"].as_str().unwrap().as_bytes()).unwrap();
        let mathml =
            mathml_motif::mathml::parse(case["mathml"].as_str().unwrap().as_bytes()).unwrap();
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
