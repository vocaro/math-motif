#![cfg(feature = "latex")]

use math_motif::{
    Error,
    latex::parse,
    limits,
    mathml::Node,
    operator::{Form, entry},
    speech::{Catalog, read},
};

fn only(input: &str) -> Node {
    let mut root = parse(input.as_bytes()).unwrap_or_else(|error| panic!("{input}: {error:?}"));
    assert_eq!(root.children.len(), 1, "{input}");
    root.children.pop().unwrap()
}

fn unsupported(name: &str) -> Result<Node, Error> {
    Err(Error::Unsupported(name.into()))
}

#[test]
fn symbols_by_class() {
    for (command, tag, text) in [
        ("varnothing", "mi", "∅"),
        ("square", "mi", "□"),
        ("beth", "mi", "ℶ"),
        ("nexists", "mo", "∄"),
        ("boxplus", "mo", "⊞"),
        ("ltimes", "mo", "⋉"),
        ("subseteqq", "mo", "⫅"),
        ("nVdash", "mo", "⊮"),
        ("rightleftharpoons", "mo", "⇌"),
        ("|", "mo", "‖"),
        ("lbrace", "mo", "{"),
        ("dotsb", "mo", "⋯"),
        ("dotsc", "mo", "…"),
        ("backslash", "mo", "\\"),
    ] {
        let node = only(&format!("\\{command}"));
        assert_eq!((node.name.as_str(), node.text.as_str()), (tag, text), "{command}");
    }
    let limits = only(r"\projlim_n");
    assert_eq!(limits.name, "munder");
}

#[test]
fn added_operators_are_spaced_as_latex_spaces_them() {
    let width = |node: &Node, name: &str, default: u8| {
        node.attributes.get(name).map_or(f64::from(default) / 18.0, |value| value.trim_end_matches("em").parse().unwrap())
    };
    for (command, expected) in [
        ("lesssim", 5.0),
        ("therefore", 5.0),
        ("smile", 5.0),
        ("hookrightarrow", 5.0),
        ("Vdash", 5.0),
        ("bmod", 5.0),
        ("iff", 10.0),
        ("implies", 10.0),
        ("impliedby", 10.0),
        ("boxplus", 4.0),
        ("bigcirc", 4.0),
        ("backslash", 0.0),
        ("lmoustache", 0.0),
    ] {
        let node = only(&format!("\\{command}"));
        let listed = entry(&node.text, Form::Infix);
        for (name, default) in [("lspace", listed.lspace), ("rspace", listed.rspace)] {
            assert!((width(&node, name, default) - expected / 18.0).abs() < 0.001, "{command} {name}");
        }
    }
}

#[test]
fn not_gives_the_negated_character_or_an_error() {
    for (input, text) in [
        (r"\not=", "≠"),
        (r"\not <", "≮"),
        (r"\not\leq", "≰"),
        (r"\not\ni", "∌"),
        (r"\not{\sim}", "≁"),
        (r"\not\Rightarrow", "⇏"),
        (r"\not\mid", "∤"),
        (r"\not\exists", "∄"),
        (r"\not\models", "⊭"),
    ] {
        assert_eq!(only(input), Node::new("mo").with_text(text), "{input}");
    }
    assert_eq!(only(r"\not=_x").name, "msub");
    assert_eq!(parse(br"a\not b"), unsupported(r"\not b"));
    assert_eq!(parse(br"\not\alpha"), unsupported(r"\not \alpha"));
    assert_eq!(parse(br"\not\leqslant"), unsupported(r"\not \leqslant"));
    assert_eq!(parse(br"\not\iff"), unsupported(r"\not \iff"));
    assert_eq!(parse(br"\not\lvert"), unsupported(r"\not \lvert"));
    assert_eq!(parse(br"\not\unknown"), unsupported(r"\unknown"));
}

#[test]
fn malformed_unsupported_and_bounded() {
    for input in [r"\not", r"{\not}", r"\not\", r"\pmod", r"{\bmod", r"\pmod{n", r"\pod}"] {
        assert!(matches!(parse(input.as_bytes()), Err(Error::InvalidMarkup(_))), "{input}");
    }
    for name in [r"\nleqslant", r"\varliminf", r"\lvertx"] {
        assert_eq!(parse(name.as_bytes()), unsupported(name));
    }
    for command in [r"\not", r"\pmod"] {
        assert_eq!(parse(command.repeat(limits::DEPTH + 1).as_bytes()), Err(Error::LimitExceeded), "{command}");
        assert_eq!(parse(command.repeat(100_000).as_bytes()), Err(Error::LimitExceeded), "{command}");
    }
}

#[test]
fn readings() {
    for (input, reading) in [
        (r"a\not=b", "a is not equal to b"),
        (r"\lvert x\rvert", "vertical bar x vertical bar"),
        (r"a\bmod n", "a mod n"),
        (r"b\pmod n", "b open paren mod n close paren"),
    ] {
        assert_eq!(read(&parse(input.as_bytes()).unwrap(), "en", Catalog::standard()).text, reading, "{input}");
    }
}

#[test]
fn colors() {
    for (input, color) in [
        (r"\textcolor{red}x", "red"),
        (r"\textcolor{ orange }x", "#FF8000"),
        (r"\textcolor{green}x", "#00FF00"),
        (r"\textcolor{#0aF}x", "#0aF"),
        (r"\textcolor{#0a0B0c}x", "#0a0B0c"),
        (r"\textcolor[rgb]{1, .5,0}x", "#FF8000"),
        (r"\textcolor[RGB]{255,0,16}x", "#FF0010"),
        (r"\color[gray]{0.5}x", "#808080"),
        (r"\color [HTML] {ff00aa}x", "#FF00AA"),
    ] {
        let node = only(input);
        assert_eq!((node.name.as_str(), node.attributes["mathcolor"].as_str()), ("mstyle", color), "{input}");
        assert!(math_motif::display::Color::parse(color).is_some(), "{color}");
    }
    for (input, name) in [
        (r"\color{reddish}x", r"\color{reddish}"),
        (r"\textcolor{Red}x", r"\textcolor{Red}"),
        (r"\color{red!50}x", r"\color{red!50}"),
        (r"\color[cmyk]{0,0,0,1}x", r"\color[cmyk]"),
        (r"\tag{1}", r"\tag"),
        (r"\cancelto{0}{x}", r"\cancelto"),
    ] {
        assert_eq!(parse(input.as_bytes()), unsupported(name), "{input}");
    }
}

#[test]
fn color_applies_to_the_rest_of_its_group() {
    let outer = parse(br"{a\color{red}b\color{blue}c}d").unwrap();
    assert_eq!(outer.children.len(), 2);
    let red = &outer.children[0].children[1];
    assert_eq!(red.children[1].attributes["mathcolor"], "blue");
    // A bracket ends an index, but not a group inside one.
    let root = only(r"\sqrt[{\color{red}a]}\color{blue}n]{x}");
    assert_eq!(root.children[1].children[0].children[1].text, "]");
    assert_eq!(root.children[1].children[1].attributes["mathcolor"], "blue");
    assert_eq!(only(r"\sqrt[3]{\color{red}[a]}").children[0].children.len(), 3);
    assert_eq!(only(r"\begin{matrix}\color{red}a\\b\end{matrix}").children[1].children[0].children[0].name, "mi");
}

#[test]
fn malformed_and_deep_decorations() {
    for input in [
        r"\color",
        r"\color{red",
        r"\color red",
        r"\color{}x",
        r"\color{#12}x",
        r"\color{#ggg}x",
        r"\color[HTML]{#ff0000}x",
        r"\color[HTML]{ééé}x",
        r"\color[rgb]{1,2,0}x",
        r"\color[rgb]{1,0}x",
        r"\color[rgb]{1,0,0,0}x",
        r"\color[rgb]{NaN,0,-1}x",
        r"\color[RGB]{256,0,0}x",
        r"\color[RGB{1,0,0}x",
        r"\textcolor{red}",
        r"{\textcolor{red}}",
        r"\cancel",
        r"\boxed}",
        r"\hphantom",
        r"{x\color{red}y",
    ] {
        assert!(matches!(parse(input.as_bytes()), Err(Error::InvalidMarkup(_))), "{input}");
    }
    for command in [r"\color{red}", r"\textcolor{red}", r"\cancel", r"\boxed", r"\phantom", r"\hphantom", r"\vphantom"] {
        let input = format!("{}x", command.repeat(100_000));
        assert_eq!(parse(input.as_bytes()), Err(Error::LimitExceeded), "{command}");
    }
}

#[test]
fn phantoms_keep_their_dimensions() {
    use math_motif::{
        font::{Face, FontStack},
        layout::{Style, layout},
    };
    use std::sync::Arc;
    let font = include_bytes!("../../../tests/fixtures/ExternalFixtures/fonts/MathMLBidiTest.ttf");
    let fonts = FontStack::new(Arc::new(Face::new(Arc::from(font.as_slice()), 0, &[]).unwrap()));
    let size = |input: &str| {
        let root = layout(&parse(input.as_bytes()).unwrap(), &fonts, &Style::new(20.0)).unwrap().root;
        (root.width, root.ascent, root.descent)
    };
    let (width, ascent, descent) = size(r"\frac{a}{b}");
    assert!(width > 0.0 && ascent > 0.0 && descent > 0.0);
    assert_eq!(size(r"\phantom{\frac{a}{b}}"), (width, ascent, descent));
    // A formula also covers the ink that its phantoms hide, so each is compared by the dimension it
    // keeps, and by the place of what follows it.
    assert_eq!(size(r"\hphantom{\frac{a}{b}}").0, width);
    let (_, ascent_kept, descent_kept) = size(r"\vphantom{\frac{a}{b}}");
    assert_eq!((ascent_kept, descent_kept), (ascent, descent));
    let letter = size("x").0;
    assert!((size(r"\hphantom{\frac{a}{b}}x").0 - width - letter).abs() < 0.001);
    assert!((size(r"\vphantom{\frac{a}{b}}xxx").0 - size("xxx").0).abs() < 0.001);
    assert_eq!(read(&parse(br"a\phantom{b}c").unwrap(), "en", Catalog::standard()).text, "a c");
}
