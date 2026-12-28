#![cfg(feature = "latex")]

use math_motif::{
    Error,
    font::{Face, FontStack},
    latex::parse,
    display::Row,
    layout::{Style, layout},
    limits::{self, Limit},
    mathml::Node,
    speech::{Catalog, read},
};
use std::sync::Arc;

mod common;

fn only(input: &str) -> Node {
    let mut root = parse(input.as_bytes()).unwrap_or_else(|error| panic!("{input}: {error:?}"));
    assert_eq!(root.children.len(), 1, "{input}");
    root.children.pop().unwrap()
}

/// The text of the one `mtext` that `input` makes.
fn text(input: &str) -> String {
    let node = only(input);
    assert_eq!(node.name, "mtext", "{input}");
    node.text.clone()
}

fn spoken(input: &str) -> String {
    read(&parse(input.as_bytes()).unwrap(), "en", Catalog::standard()).text
}

fn drawn(input: &str, display: bool) -> Option<Row> {
    let font = common::read_system_font("Supplemental/STIXTwoMath.otf")?;
    let fonts = FontStack::new(Arc::new(Face::new(Arc::from(font), 0, &[]).unwrap()));
    let style = Style::new(20.0).with_display(display);
    Some(layout(&parse(input.as_bytes()).unwrap(), &fonts, &style).unwrap().rows.remove(0))
}

#[test]
fn text_keeps_its_characters() {
    for (input, expected) in [
        (r"\text{ if }", " if "),
        ("\\text \n { a \t\n b }", " a b "),
        (r"\text{a\ \ \ b}", "a \u{A0} b"),
        (r"\text{a\ b}", "a b"),
        (r"\text{a{ } b}", "a \u{A0}b"),
        (r"\text{a~b}", "a\u{A0}b"),
        (r"\text{}", ""),
        (r"\text{ }", " "),
        (r"\text{a{b{c}}d}", "abcd"),
        (r"\text{\{\}\$\&\#\%\_\textbackslash x}", r"{}$&#%_\x"),
        (r"\text{x < y > 1 + [2] @ é}", "x < y > 1 + [2] @ é"),
        (r"\text{``a'' `b' Newton's 1--2 c---d}", "“a” ‘b’ Newton’s 1–2 c—d"),
        (r"\texttt{--x}", "--x"),
        (r"\text{если 或者 אם لو}", "если 或者 אם لو"),
        (r"\mbox{a\text{}}", "a"),
    ] {
        assert_eq!(text(input), expected, "{input}");
    }
    // Without braces the argument is one character.
    let unbraced = parse(br"\text ab").unwrap();
    assert_eq!((unbraced.children[0].name.as_str(), unbraced.children[0].text.as_str()), ("mtext", "a"));
    assert_eq!(unbraced.children[1].name, "mi");
}

#[test]
fn text_fonts_add_up() {
    let variant = |input: &str| only(input).attributes.get("mathvariant").cloned();
    assert_eq!(variant(r"\textrm{a}"), None);
    assert_eq!(variant(r"\textbf{\textit{a}}").as_deref(), Some("bold-italic"));
    assert_eq!(variant(r"\textsf{\textbf{a}}").as_deref(), Some("bold-sans-serif"));
    assert_eq!(variant(r"\textit{\textsf{a}}").as_deref(), Some("sans-serif-italic"));
    assert_eq!(variant(r"\textsf{\textit{\textbf{a}}}").as_deref(), Some("sans-serif-bold-italic"));
    assert_eq!(variant(r"\textsf{\textrm{\textbf{a}}}").as_deref(), Some("bold"));
    assert!(matches!(parse(br"\texttt{\textbf{a}}"), Err(Error::Unsupported(_))));
    // An alphabet command around text does not reach it, nor the math in it.
    assert_eq!(variant(r"\mathbf{\text{a}}"), None);
    let math = |input: &str| only(input).children[0].clone();
    assert_eq!(math(r"\mathbf{\text{$x$}}").attributes["mathvariant"], "italic");
    assert_eq!(math(r"\mathbf{\text{$1$}}").attributes["mathvariant"], "normal");
    assert_eq!(math(r"\boldsymbol{\text{$x$}}").attributes["mathvariant"], "bold-italic");
    assert!(math(r"\text{$x$}").attributes.is_empty());
    // Letters around text in `\mathrm` do not join across it, and those in its math are apart.
    let row = only(r"\mathrm{ab\text{cd}ef}");
    assert_eq!(row.children.iter().map(|node| node.text.as_str()).collect::<Vec<_>>(), ["ab", "cd", "ef"]);
    assert_eq!(only(r"\mathrm{\text{$xy$}}").children.len(), 2);
}

#[test]
fn math_and_spaces_in_text() {
    let row = only(r"\text{if $x > \text{the $n$th}$ then\quad stop}");
    let names: Vec<_> = row.children.iter().map(|node| node.name.as_str()).collect();
    assert_eq!(names, ["mtext", "mstyle", "mtext", "mspace", "mtext"]);
    assert_eq!(row.children[0].text, "if ");
    assert_eq!(row.children[2].text, " then");
    assert_eq!(row.children[4].text, "stop");
    assert_eq!(row.children[1].attributes["displaystyle"], "false");
    assert_eq!(row.children[1].children[2].children.len(), 3);
    assert_eq!(only(r"\text{$$}").name, "mtext");
}

#[test]
fn operator_names() {
    for (input, expected) in [
        (r"\operatorname{rank}", "rank"),
        (r"\operatorname{ arg max }", "argmax"),
        (r"\operatorname{arg\,max}", "arg max"),
        (r"\operatorname{log2}", "log2"),
        (r"\operatorname{non-{lin}}", "non-lin"),
        (r"\operatorname{\Gamma x}", "Γx"),
        (r"\operatorname{ранг}", "ранг"),
        (r"\operatorname{}", ""),
    ] {
        let node = only(input);
        assert_eq!((node.name.as_str(), node.text.as_str()), ("mi", expected), "{input}");
        assert!(node.attributes.is_empty(), "{input}");
    }
    let letter = only(r"\operatorname d");
    assert_eq!(letter.attributes["mathvariant"], "normal");
    assert_eq!(only(r"\operatorname * {E}").name, "mo");
    // Alphabet commands treat a name as they treat `\sin` and `\max`.
    assert_eq!(only(r"\mathbf{\operatorname{rank}}").attributes, only(r"\mathbf{\sin}").attributes);
    assert_eq!(only(r"\mathbf{\operatorname*{sup}}").text, "sup");
}

#[test]
fn operator_names_are_drawn_and_read_as_the_built_in_ones() {
    for (name, built_in) in [
        (r"\operatorname{sin}", r"\sin"),
        (r"\operatorname*{max}", r"\max"),
        (r"\operatorname*{lim\,sup}", r"\limsup"),
    ] {
        for around in ["a@x", "a+@_{x}^{y} f(x)", "@_{x\\in S}\\frac{1}{x}", "(@_x x)", "=@ x"] {
            let [custom, listed] = [name, built_in].map(|command| around.replace('@', &format!("{command} ")));
            assert_eq!(spoken(&custom), spoken(&listed), "{custom}");
            for display in [true, false] {
                let (Some(custom_box), Some(listed_box)) = (drawn(&custom, display), drawn(&listed, display)) else { return };
                assert!((custom_box.width - listed_box.width).abs() < 0.02, "{custom} {display}: {} {}", custom_box.width, listed_box.width);
                assert_eq!((custom_box.ascent, custom_box.descent), (listed_box.ascent, listed_box.descent), "{custom} {display}");
            }
        }
    }
    // Names that the operator dictionary does not have.
    let input = r"\operatorname*{argmax}_{x} f(x)";
    let (Some(display), Some(inline)) = (drawn(input, true), drawn(input, false)) else { return };
    assert!(display.descent > inline.descent && display.width < inline.width);
}

#[test]
fn text_is_read_as_written() {
    for (input, expected) in [
        (r"x \text{ if } y", "x if y"),
        (r"\text{speed} = \text{rate}", "speed equals rate"),
        (r"\text{a \textbf{b} $c$}", "a b c"),
        (r"\operatorname{rank} A", "rank A"),
    ] {
        assert_eq!(spoken(input), expected, "{input}");
    }
}

#[test]
fn malformed_unsupported_and_bounded_text() {
    for input in [
        r"\text", r"\text{a", r"\text{a{b}", r"\text}", r"{\text}", r"\text{a^b}", r"\text{a_b}", r"\text{a&b}", r"\text{a#b}",
        r"\text{a%b}", r"\text{$x}", r"\text{$x", r"\text{$x}$}", r"\text$x$", r"\text{$x&y$}", r"\text{$\left($}", r"\text{x\", "$x$", "x$", "{x$}",
        "\\text{\u{1}}", "\\text{\u{FFFC}}", r"\operatorname", r"\operatorname*", r"\operatorname{a", r"\operatorname}", r"\operatorname{a&b}",
        r"\operatorname{a$b$}", r"\operatorname{a+b}", r"\sqrt[$]{x}",
    ] {
        assert!(matches!(parse(input.as_bytes()), Err(Error::InvalidMarkup(_))), "{input}: {:?}", parse(input.as_bytes()));
    }
    for (input, name) in [
        (r"\text{\alpha}", r"\alpha"),
        (r"\text{a\\b}", r"\\"),
        (r"\text{\'e}", r"\'"),
        (r"\text{\unknown}", r"\unknown"),
        (r"\operatorname{\frac12}", r"\frac"),
        (r"\operatorname{\sum}", r"\sum"),
        (r"\operatorname{a_b}", "_"),
        (r"\textsc{a}", r"\textsc"),
    ] {
        match parse(input.as_bytes()) {
            Err(Error::Unsupported(message)) => assert!(message.starts_with(name), "{input}: {message}"),
            other => panic!("{input}: {other:?}"),
        }
    }
    let count = limits::NODES + 1;
    for input in [
        format!(r"\text{{{}}}", "a".repeat(count)),
        format!(r"\text{{{}}}", "{}".repeat(count)),
        format!(r"\operatorname{{{}}}", "a".repeat(count)),
        format!(r"\operatorname{{{}", "{".repeat(count)),
        format!(r"\text{}", "{".repeat(count)),
        r"\text".repeat(count),
        r"\text{\textbf".repeat(count),
        r"\text{$".repeat(count),
        r"\text{$\mathbf{".repeat(count),
    ] {
        assert!(matches!(parse(input.as_bytes()), Err(Error::LimitExceeded(Limit::Nodes | Limit::Depth))), "{}", &input[..20]);
    }
    let blank = format!(r"\text{{a{}b}}", " ".repeat(1 << 20));
    assert_eq!(text(&blank), "a b");
}
