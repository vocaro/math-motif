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
