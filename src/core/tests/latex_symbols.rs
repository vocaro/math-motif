#![cfg(feature = "latex")]

use math_motif::{
    Error,
    internals::operator::{Form, entry},
    latex::parse,
    limits::{self, Limit},
    mathml::Node,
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

/// The dots of a formula, in reading order.
fn dots(input: &str) -> String {
    fn collect(node: &Node, found: &mut String) {
        if matches!(node.text.as_str(), "…" | "⋯") {
            found.push_str(&node.text);
        }
        node.children.iter().for_each(|child| collect(child, found));
    }
    let mut found = String::new();
    collect(&parse(input.as_bytes()).unwrap_or_else(|error| panic!("{input}: {error:?}")), &mut found);
    found
}

/// Commands and characters for operators, which `\dots` is centered beside.
const OPERATORS: &[&str] = &[
    "+", "-", "*", "=", "<", ">", ":", r"\cdot", r"\times", r"\cup", r"\oplus", r"\wedge", r"\setminus", r"\diamond",
    r"\bigcirc", r"\bmod", r"\dag", r"\le", r"\in", r"\mid", r"\to", r"\iff", r"\mapsto", r"\subset", r"\perp", r"\because",
    r"\smile", r"\blacktriangleleft", r"\backepsilon", r"\ne", r"\neq", r"\notin", r"\cong", r"\models", r"\bowtie",
    r"\uparrow", r"\not=", r"\not\in", r"\stackrel{f}{=}", r"\xrightarrow{f}", r"\xleftarrow[g]{f}", r"\sum", r"\prod",
    r"\bigcup", r"\int", r"\iint", r"\oint", r"\intop",
    // In bold and in braces.
    r"\boldsymbol+", r"\boldsymbol{+}", r"\bm {\times}", "{+}",
];

/// What is beside baseline dots between factors, in a list or alone.
const OTHERS: &[&str] = &[
    "b", "2", ".", "!", "/", "|", r"\}", r"\{", r"\%", r"\rangle", r"\rceil", r"\vert", r"\|", r"\bigr|",
    r"\bigl\{", r"\alpha", r"\infty", r"\forall", r"\neg", r"\nabla", r"\bot", r"\triangle", r"\backslash", r"\colon",
    r"\cdotp", r"\prime", r"\sin", r"\lim", r"\max", r"\operatorname{f}", r"\frac12", r"\sqrt2", r"\hat+", r"\text{+}",
    r"\left\{+\right\}", r"\left<+\right>", r"\left|(1)\right|", r"\frac{(1)}{(2)}",
];

#[test]
fn dots_are_centered_beside_an_operator() {
    for input in [r"a+\dots+b", r"a<\dots<b", r"1+2+\dots+n", r"a \dots  - b", r"x_1=\dots=x_n", r"\int_A\int_B\dots"] {
        assert_eq!(dots(input), "⋯", "{input}");
    }
    for operator in OPERATORS {
        // Whatever is on the other side, or nothing.
        for input in [
            format!(r"\dots {operator} b"),
            format!(r"a\dots {operator} b"),
            format!(r"a {operator}\dots"),
            format!(r"a {operator}\dots {operator} b"),
            format!(r"a {operator}\dots b"),
            format!(r"(a {operator}\dots)"),
            format!(r"a {operator}\dots."),
            format!(r"a {operator}\dots,"),
        ] {
            assert_eq!(dots(&input), "⋯", "{input}");
        }
    }
    for other in OTHERS {
        assert_eq!(dots(&format!(r"a+\dots {other}")), "⋯", "{other}");
    }
}

#[test]
fn dots_are_on_the_baseline_away_from_operators() {
    for input in [
        r"\dots", r"a,\dots,b", r"f(x_1,\dots)", r"\{1,2,\dots\}", r"\{\dots,-1,0,1,\dots\}", r"a_1a_2\dots a_n",
        r"dx_1\dots dx_n", r"a;\dots;b",
    ] {
        assert!(!dots(input).contains('⋯'), "{input}");
    }
    for other in OTHERS {
        for input in [format!(r"a\dots {other}"), format!(r"{other}\dots b"), format!(r"{other}\dots")] {
            assert_eq!(dots(&input), "…", "{input}");
        }
    }
    // The scripts of what is before the dots are not beside them.
    assert_eq!(dots(r"x^+\dots"), "…");
    assert_eq!(dots(r"x_{1+}\dots"), "…");
    assert_eq!(dots(r"\sum_{i=1}^n\dots"), "⋯");
}

#[test]
fn dots_are_centered_between_parenthesized_factors() {
    for input in [
        r"(1-x)(1-x^2)\dots(1-x^n)", r"n(n-1)\dots 1", r"n\dots(1)", r"f(x_1)\dots f(x_n)", r"(1-x)(1-x^2)\dots",
        r"[a][b]\dots[c]", r"(1-x)^2\dots", r"(1-x)_1^2\dots b", r"(1-x)'\dots b", r"\left(1-x\right)\dots b",
        r"\left(1-x\right)^2\dots b", r"\left\{x\right]\dots b", r"\left(x\right\rbrack\dots b", r"\bigl(1-x\bigr)\dots b",
        r"\big(1-x\big{)}\dots b", r"a\dots\left(1-x\right)", r"a\dots\bigl(1-x\bigr)", r"a\dots\Big{(}1-x\Big)",
        r"a\dots\left\lbrack x\right)", r"{(1-x)}\dots b", r"(1-x)\,\dots\,(1-x^n)", r"((1-x)\dots)", r"(1-x)\dots,",
        r"\textcolor{red}{(1-x)}\dots b",
    ] {
        assert_eq!(dots(input), "⋯", "{input}");
    }
    for input in [
        r"f(\dots)", r"(\dots)", r"f(x_1,\dots)", r"(a_1a_2\dots)", r"(\dots a_n)", r"\left(\dots\right)", r"\bigl(\dots\bigr)",
        r"(a,b),\dots,(c,d)", r"(a,b)\dots,(c,d)", r"(a,b),\dots(c,d)", r"\left(x\right.\dots b", r"\left(x\right\}\dots b",
        r"\left]\dots\right(", r"x_{(1)}\dots b", r"\sqrt{(a)}\dots b", r"|a|\dots|b|", r"\{a\}\dots\{b\}",
    ] {
        assert_eq!(dots(input), "…", "{input}");
    }
    for input in [r"\dots\left", r"\dots\big{", r"\dots\big{{", r"\left(a\right"] {
        assert!(matches!(parse(input.as_bytes()), Err(Error::InvalidMarkup(_))), "{input}");
    }
}

#[test]
fn dots_at_the_end_follow_what_is_before_them() {
    for input in [
        r"1+\frac12+\frac14+\dots", r"(1+2+\dots)", r"a=b=\dots", r"\left(1+\dots\right)^2", r"\left(1+\dots\middle|b\right)",
        r"\{1+2+\dots\}", r"{a+\dots}b", r"\frac{a+\dots}{b}", r"x^{1+\dots}", r"\sqrt[1+\dots]{x}", r"1+2+\dots\tag{1}",
        r"\begin{matrix}1+\dots&b\\c\end{matrix}", r"\begin{matrix}1+\dots\\c\end{matrix}",
        r"\begin{aligned}a&=1+\dots\\&=\dots\end{aligned}", r"\text{$1+\dots$}",
    ] {
        assert!(dots(input).contains('⋯') && !dots(input).contains('…'), "{input}");
    }
    for input in [
        r"\left(1,\dots\right)", r"{a,\dots}+b", r"\frac{\dots}{b}+c", r"1+\frac{\dots}{b}", r"x^{\dots}+y", r"1+x^{\dots}",
        r"\left(\dots\right)+b", r"1+\left(\dots\right)", r"\sqrt[\dots]{x}+b", r"\begin{matrix}\dots&+\end{matrix}",
        r"\begin{matrix}\dots\\+\end{matrix}", r"\begin{matrix}+&\dots\end{matrix}+b", r"1+\begin{matrix}\dots\end{matrix}",
        r"1+\text{$\dots$}", r"1,\tag{+}\dots",
        // Dots that are an argument.
        r"x^\dots+y", r"\frac1\dots+y", r"\mathbf\dots+y",
    ] {
        assert_eq!(dots(input), "…", "{input}");
    }
}

#[test]
fn a_comma_beside_dots_can_be_of_a_list_or_of_the_sentence() {
    for input in [
        // The items of a list, whatever is after it.
        r"a,b,\dots\in S", r"1,2,\dots\le n", r"1,\dots+", r"n=\dots,-1,0,1", r"n=\dots,\,-1", r"k\in\dots,1",
    ] {
        assert_eq!(dots(input), "…", "{input}");
    }
    for input in [
        r"a=b=\dots,", r"{a=\dots,}", r"a=\dots,\quad b", r"a=\dots,\text{ where}", r"\begin{matrix}a=\dots,\\b\end{matrix}",
        r"f(1+2+\dots,x)",
    ] {
        assert_eq!(dots(input), "⋯", "{input}");
    }
}

#[test]
fn spaces_and_styles_do_not_change_dots() {
    for space in [r"\,", r"\:", r"\;", r"\!", r"\ ", r"\quad", r"\qquad", "~", r"\displaystyle ", "{}", r"\,\,\,"] {
        for (input, expected) in [
            (format!(r"1+{space}\dots"), "⋯"),
            (format!(r"1+\dots{space}"), "⋯"),
            (format!(r"1,{space}\dots"), "…"),
            (format!(r"1,\dots{space}"), "…"),
        ] {
            assert_eq!(dots(&input), expected, "{input}");
        }
    }
    for input in [
        r"a\dots\,+b", r"1+\dots\quad\text{for }x", r"1+\color{red}\dots", r"1\color{red}+\dots", r"1+\textcolor{red}{\dots}",
        r"1+{\dots}", r"1\textcolor{red}{+}\dots", r"a\overset{f}{=}\dots\overset{f}{=}b", r"a\underset{f}=\dots", r"{1+}\dots",
    ] {
        assert_eq!(dots(input), "⋯", "{input}");
    }
    for input in [r"1+\textcolor{red}{(\dots)}", r"1\overset{+}{b}\dots", r"+\textcolor{red}x\dots"] {
        assert_eq!(dots(input), "…", "{input}");
    }
    // The lookahead is bounded.
    assert_eq!(dots(&format!(r"a\dots{}+b", r"\,".repeat(100))), "…");
}

#[test]
fn other_dots_keep_their_height() {
    for (command, text) in
        [("ldots", "…"), ("dotsc", "…"), ("dotso", "…"), ("cdots", "⋯"), ("dotsb", "⋯"), ("dotsm", "⋯"), ("dotsi", "⋯")]
    {
        for next in ["", "+b", ",b", ")", r"\int"] {
            assert_eq!(dots(&format!(r"a\{command}{next}")), text, "{command} {next}");
        }
    }
}

#[test]
fn dots_before_malformed_and_long_input() {
    for input in [r"\dots\", r"\dots\boldsymbol", r"\dots\boldsymbol{", r"\dots\bm{+", r"{\dots", r"\dots\not"] {
        assert!(matches!(parse(input.as_bytes()), Err(Error::InvalidMarkup(_))), "{input}");
    }
    assert_eq!(parse(br"\dots\unknown"), unsupported(r"\unknown"));
    for repeated in [r"\dots", r"\dots\boldsymbol", r"\dots\boldsymbol{", r"+\dots\,"] {
        assert!(matches!(parse(repeated.repeat(100_000).as_bytes()), Err(Error::LimitExceeded(_))), "{repeated}");
    }
    assert_eq!(dots(&format!(r"\dots{}+b", " ".repeat(1_000_000))), "⋯");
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
        assert_eq!(parse(command.repeat(limits::DEPTH + 1).as_bytes()), Err(Error::LimitExceeded(Limit::Depth)), "{command}");
        assert_eq!(parse(command.repeat(100_000).as_bytes()), Err(Error::LimitExceeded(Limit::Depth)), "{command}");
    }
}

#[test]
fn readings() {
    for (input, reading) in [
        (r"a\not=b", "a is not equal to b"),
        (r"\lvert x\rvert", "vertical bar x vertical bar"),
        (r"a\bmod n", "a mod n"),
        (r"b\pmod n", "b open paren mod n close paren"),
        (r"1+2+\dots+n", "1 plus 2 plus dot dot dot plus n"),
        (r"1+2+\dots", "1 plus 2 plus dot dot dot"),
        (r"1,2,\dots,n", "1 , 2 , dot dot dot , n"),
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
        assert_eq!(parse(input.as_bytes()), Err(Error::LimitExceeded(Limit::Depth)), "{command}");
    }
}

#[test]
fn phantoms_keep_their_dimensions() {
    use math_motif::{
        font::{Face, FontStack},
        layout::{Style, layout},
    };
    use std::sync::Arc;
    let font = include_bytes!("../../../tests/fixtures/fonts/MathMLBidiTest.ttf");
    let fonts = FontStack::new(Arc::new(Face::new(Arc::from(font.as_slice()), 0, &[]).unwrap()));
    let size = |input: &str| {
        let root = layout(&parse(input.as_bytes()).unwrap(), &fonts, &Style::new(20.0)).unwrap().rows.remove(0);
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
