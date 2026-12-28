#![cfg(feature = "latex")]

use std::sync::Arc;

use math_motif::{
    Error,
    font::{Face, FontStack},
    latex::parse,
    layout::{Style, layout},
    limits::{self, Limit},
    mathml::Node,
};

mod common;

fn tree(input: &str) -> Vec<Node> {
    parse(input.as_bytes()).unwrap_or_else(|error| panic!("{input}: {error:?}")).children.clone()
}

fn one(input: &str) -> Node {
    let mut children = tree(input);
    assert_eq!(children.len(), 1, "{input}");
    children.remove(0)
}

fn names(nodes: &[Node]) -> Vec<&str> {
    nodes.iter().map(|node| node.name.as_str()).collect()
}

fn attribute<'a>(node: &'a Node, name: &str) -> Option<&'a str> {
    node.attributes.get(name).map(String::as_str)
}

fn assert_invalid(inputs: &[&str]) {
    for input in inputs {
        assert!(matches!(parse(input.as_bytes()), Err(Error::InvalidMarkup(_))), "{input}: {:?}", parse(input.as_bytes()));
    }
}

#[test]
fn primes_are_superscripts() {
    for (input, text) in [("f'", "′"), ("f''", "″"), ("f'''", "‴"), ("f''''", "⁗"), ("f'''''", "′′′′′")] {
        let node = one(input);
        assert_eq!(node.name, "msup", "{input}");
        assert_eq!(node.children[1], Node::new("mo").with_text(text), "{input}");
    }
    // The subscript goes first in the tree in either order.
    assert_eq!(one("f_1'").name, "msubsup");
    assert_eq!(one("f_1'"), one("f'_1"));
    // A superscript right after primes is one with them.
    assert_eq!(one("f'^2"), one(r"f^{\prime 2}"));
    assert_eq!(one("f_1'^2"), one("f'^2_1"));
    assert_eq!(names(&one("f'^{n+1}").children[1].children), ["mo", "mrow"]);
    assert_eq!(names(&one(r"\sum'_{n}").children), ["mo", "mi", "mo"]);
    assert_invalid(&["f^2'", "f'^2'", "f'_1'", "f'_1^2", "f'^2^3", "f'^", "'", "{'}", "x^'", r"\frac'a"]);
}

#[test]
fn limits_go_where_a_command_puts_them() {
    for operator in [r"\sum", r"\int", r"\lim", r"\Pr", r"\log"] {
        assert_eq!(one(&format!(r"{operator}\limits_a^b")).name, "munderover", "{operator}");
        assert_eq!(one(&format!(r"{operator}\nolimits_a^b")).name, "msubsup", "{operator}");
        assert_eq!(one(&format!(r"{operator}\limits_a")).name, "munder", "{operator}");
        assert_eq!(one(&format!(r"{operator}\limits^b")).name, "mover", "{operator}");
        // The last command counts, before a script or after.
        assert_eq!(one(&format!(r"{operator}\limits_a\nolimits^b")).name, "msubsup", "{operator}");
        assert_eq!(one(&format!(r"{operator} \nolimits \limits_a^b")).name, "munderover", "{operator}");
    }
    assert_eq!(attribute(&one(r"\sum\limits_a").children[0], "movablelimits"), Some("false"));
    assert_eq!(attribute(&one(r"\int\limits_a").children[0], "movablelimits"), None);
    assert_eq!(one(r"\int\limits").name, "mo");
    assert_invalid(&[r"x\limits_a", r"+\nolimits_a", r"\alpha\limits", r"\limits_a", r"{\limits}", r"\frac\limits ab", r"\mathrm{ab}\limits_x"]);
    assert!(matches!(parse(br"\sum\limitsx"), Err(Error::Unsupported(name)) if name == r"\limitsx"));
}

#[test]
fn styles_apply_to_the_rest_of_their_group() {
    let style = |input: &str| {
        let node = one(input);
        assert_eq!(node.name, "mstyle", "{input}");
        (attribute(&node, "displaystyle").unwrap().to_string(), attribute(&node, "scriptlevel").unwrap().to_string())
    };
    let pair = |display: &str, level: &str| (display.to_string(), level.to_string());
    assert_eq!(style(r"\displaystyle x"), pair("true", "0"));
    assert_eq!(style(r"\textstyle x"), pair("false", "0"));
    assert_eq!(style(r"\scriptstyle x"), pair("false", "1"));
    assert_eq!(style(r"\scriptscriptstyle x"), pair("false", "2"));

    assert_eq!(names(&tree(r"a{b\textstyle c+d}e")), ["mi", "mrow", "mi"]);
    assert_eq!(names(&tree(r"a{b\textstyle c+d}e")[1].children), ["mi", "mstyle"]);
    let fenced = one(r"\left(a\textstyle b c\middle|d\right)");
    assert_eq!(names(&fenced.children), ["mo", "mi", "mstyle", "mo", "mi", "mo"]);
    let matrix = one(r"\begin{matrix}\displaystyle a b&c\\\textstyle d&e\end{matrix}");
    for (row, columns) in [(0, ["mstyle", "mi"]), (1, ["mstyle", "mi"])] {
        let cells = &matrix.children[row].children;
        assert_eq!([0, 1].map(|cell| cells[cell].children[0].name.as_str()), columns);
        assert!(cells.iter().all(|cell| cell.children.len() == 1));
    }
    let root = one(r"\sqrt[\textstyle n+1]{x]}");
    assert_eq!((root.name.as_str(), root.children[1].name.as_str(), root.children[1].children.len()), ("mroot", "mstyle", 3));
    // Within a group of the index, `]` is an ordinary bracket again.
    let root = one(r"\sqrt[{\textstyle [n]}m]{x}");
    assert_eq!(names(&root.children[1].children), ["mstyle", "mi"]);
    let nested = one(r"\displaystyle a\textstyle b");
    assert_eq!(names(&nested.children), ["mi", "mstyle"]);

    assert_invalid(&[r"\sqrt\displaystyle x", r"x^\textstyle y", r"\frac\displaystyle{a}{b}", r"\displaystyle x}", r"{\displaystyle x", r"\displaystyle^2"]);
}

#[test]
fn binomials_and_continued_fractions() {
    let binomial = one(r"\binom{n}{k}");
    assert_eq!(names(&binomial.children), ["mo", "mfrac", "mo"]);
    let stack = |input: &str| one(input).children[1].clone();
    assert_eq!(attribute(&stack(r"\binom nk"), "linethickness"), Some("0"));
    assert_eq!(attribute(&stack(r"\binom nk"), "displaystyle"), None);
    assert_eq!(attribute(&stack(r"\dbinom nk"), "displaystyle"), Some("true"));
    assert_eq!(attribute(&stack(r"\tbinom nk"), "displaystyle"), Some("false"));
    assert_eq!(one(r"\binom nk^2").name, "msup");

    assert_eq!(attribute(&one(r"\cfrac{1}{x}"), "displaystyle"), Some("true"));
    assert_eq!(one(r"\cfrac[c]{1}{x}"), one(r"\cfrac{1}{x}"));
    assert_eq!(attribute(&one(r"\cfrac[l]{1}{x}"), "numalign"), Some("left"));
    assert_eq!(attribute(&one(r"\cfrac [r] {1}{x}"), "numalign"), Some("right"));
    assert_invalid(&[r"\binom{n}", r"\binom", r"\cfrac{1}", r"\cfrac[x]{1}{2}", r"\cfrac[l{1}{2}"]);
}

#[test]
fn delimiters_and_their_sizes() {
    for (command, text) in [
        ("/", "/"),
        (r"\backslash", "\\"),
        (r"\uparrow", "↑"),
        (r"\downarrow", "↓"),
        (r"\updownarrow", "↕"),
        (r"\Uparrow", "⇑"),
        (r"\Downarrow", "⇓"),
        (r"\Updownarrow", "⇕"),
        (r"\lvert", "|"),
        (r"\rvert", "|"),
        (r"\lVert", "‖"),
        (r"\rVert", "‖"),
        (r"\|", "‖"),
        (r"\lbrace", "{"),
        (r"\rbrace", "}"),
        (r"\lbrack", "["),
        (r"\rgroup", "⟯"),
    ] {
        let fenced = one(&format!(r"\left{command} a\middle{command} b\right{command}"));
        assert_eq!(names(&fenced.children), ["mo", "mi", "mo", "mi", "mo"], "{command}");
        for index in [0, 2, 4] {
            assert_eq!(fenced.children[index].text, text);
            assert_eq!(attribute(&fenced.children[index], "stretchy"), Some("true"));
        }
        for (prefix, size) in [("big", "1.2em"), ("Big", "1.8em"), ("bigg", "2.4em"), ("Bigg", "3em")] {
            for (suffix, form) in [("", None), ("l", Some("prefix")), ("r", Some("postfix")), ("m", Some("infix"))] {
                let node = one(&format!(r"\{prefix}{suffix}{command}"));
                assert_eq!((node.name.as_str(), node.text.as_str()), ("mo", text));
                assert_eq!(attribute(&node, "form"), form);
                assert_eq!((attribute(&node, "minsize"), attribute(&node, "maxsize")), (Some(size), Some(size)));
            }
        }
    }
    assert_eq!(one(r"\big{(}"), one(r"\big("));
    assert_eq!(one(r"\bigl."), Node::new("mrow"));
    assert_eq!(names(&tree(r"\bigl(x\bigr)^2")), ["mo", "mi", "msup"]);
    // Each pair has its own middle delimiters, and one that is "." draws nothing.
    let nested = one(r"\left(\left[a\middle|b\right]\middle/c\middle.d\right)");
    assert_eq!(names(&nested.children), ["mo", "mrow", "mo", "mi", "mi", "mo"]);
    assert_eq!(names(&nested.children[1].children), ["mo", "mi", "mo", "mi", "mo"]);

    assert_invalid(&[
        r"a\middle|b",
        r"\middle|",
        r"\left(a\middle|b",
        r"\left(a\middle",
        r"\left({a\middle|b}\right)",
        r"\left(\sqrt[a\middle|b]{c}\right)",
        r"\left(\begin{matrix}a\middle|b\end{matrix}\right)",
        r"\left(\frac\middle|b\right)",
        r"\left(a\middle x b\right)",
        r"\left\alpha x\right)",
        r"\big",
        r"\big x",
        r"\big{(",
        r"\big{(x}",
    ]);
    assert!(matches!(parse(br"\left\ulcorner x\right."), Err(Error::Unsupported(name)) if name == r"\ulcorner"));
    assert!(matches!(parse(br"\bigx("), Err(Error::Unsupported(name)) if name == r"\bigx"));
}

#[test]
fn a_tie_is_a_space() {
    assert_eq!(tree("a~b"), tree(r"a\ b"));
    assert_eq!(names(&one(r"\mathrm{a~b}").children), ["mi", "mspace", "mi"]);
}

#[test]
fn hostile_input_is_bounded() {
    let many = limits::NODES + 1;
    for input in [
        format!("f{}", "'".repeat(many)),
        format!(r"\sum{}", r"\limits".repeat(many)),
        format!(r"\left({}\right)", r"\middle.".repeat(many)),
        r"\displaystyle ".repeat(many),
        r"\left(".repeat(many),
        r"\binom".repeat(many),
        r"\cfrac".repeat(many),
        r"\sqrt[\textstyle ".repeat(many),
        "~".repeat(many),
        r"\big.".repeat(many),
    ] {
        assert!(matches!(parse(input.as_bytes()), Err(Error::LimitExceeded(Limit::Nodes | Limit::Depth))), "{}", &input[..20]);
    }
    // Pieces of the syntax in every order of four give a tree or an error.
    let pieces = ["'", "^", "_", "x", "{", "}", "[", "]", "&", r"\left(", r"\middle|", r"\right)", r"\limits", r"\sum", r"\textstyle ", r"\big", r"\binom", r"\cfrac", r"\sqrt"];
    for first in pieces {
        for second in pieces {
            for third in pieces {
                for fourth in pieces {
                    let _ = parse([first, second, third, fourth].concat().as_bytes());
                }
            }
        }
    }
}

#[test]
fn constructs_are_drawn_as_they_are_placed_and_sized() {
    let Some(font) = common::read_system_font("Supplemental/STIXTwoMath.otf") else {
        return;
    };
    let fonts = FontStack::new(Arc::new(Face::new(Arc::from(font), 0, &[]).unwrap()));
    let size = |input: &str, display: bool| {
        let style = Style::new(20.0).with_display(display);
        let root = layout(&parse(input.as_bytes()).unwrap(), &fonts, &style).unwrap().rows.remove(0);
        (root.width, root.ascent + root.descent)
    };
    // Limits are as tall in inline style as a command puts them, and beside the operator are lower.
    assert!(size(r"\sum\limits_a^b", false).1 > size(r"\sum_a^b", false).1);
    assert!(size(r"\sum\nolimits_a^b", true).1 < size(r"\sum_a^b", true).1);
    assert!(size(r"\int\limits_a^b", true).1 > size(r"\int_a^b", true).1);
    // Each size is taller than the one before, and nothing beside it changes it.
    for delimiter in ["(", "|", "/", r"\uparrow", r"\{"] {
        let mut last = size(delimiter, false).1;
        for command in ["big", "Big", "bigg", "Bigg"] {
            let alone = size(&format!(r"\{command}{delimiter}"), false).1;
            assert!(alone > last, r"\{command}{delimiter}");
            last = alone;
        }
        let tall = r"\sqrt{\cfrac{\cfrac ab}{\cfrac{\cfrac ab}{\cfrac ab}}}";
        assert_eq!(size(&format!(r"\big{delimiter}{tall}"), true).1, size(tall, true).1);
    }
    // A relation has space beside it, and the other forms have none.
    for delimiter in ["|", "/", r"\|", r"\uparrow"] {
        let width = |suffix: &str| size(&format!(r"a\big{suffix}{delimiter} b"), false).0;
        assert!((width("l") - width("")).abs() < 1e-9 && (width("r") - width("")).abs() < 1e-9, "{delimiter}");
        assert!((width("m") - width("") - 20.0 * 10.0 / 18.0).abs() < 0.02, "{delimiter}");
    }
    assert_eq!(size(r"\textstyle\sum_a^b", true), size(r"\sum_a^b", false));
    assert_eq!(size(r"\displaystyle\sum_a^b", false), size(r"\sum_a^b", true));
}
