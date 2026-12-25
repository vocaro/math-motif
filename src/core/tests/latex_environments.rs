#![cfg(feature = "latex")]

use math_motif::{Error, latex::parse, limits, mathml::Node};

fn formula(input: &str) -> Node {
    parse(input.as_bytes()).unwrap_or_else(|error| panic!("{input}: {error:?}"))
}

/// The tokens of `node` in order, those of a cell in parentheses.
fn outline(node: &Node) -> String {
    let inner: Vec<_> = node.children.iter().map(outline).collect();
    match node.name.as_str() {
        "mtd" => format!("({})", inner.join(" ")),
        "mtr" => inner.concat(),
        "mtable" => inner.join("/"),
        _ if node.is_token() => node.text.clone(),
        _ => inner.join(" "),
    }
}

fn table(node: &Node) -> &Node {
    let mut pending = vec![node];
    while let Some(node) = pending.pop() {
        if node.name == "mtable" {
            return node;
        }
        pending.extend(node.children.iter().rev());
    }
    panic!("no table in {node:?}");
}

fn attribute<'a>(node: &'a Node, name: &str) -> Option<&'a str> {
    node.attributes.get(name).map(String::as_str)
}

fn assert_invalid(inputs: &[&str]) {
    for input in inputs {
        assert!(matches!(parse(input.as_bytes()), Err(Error::InvalidMarkup(_))), "{input}: {:?}", parse(input.as_bytes()));
    }
}

fn assert_unsupported(inputs: &[(&str, &str)]) {
    for (input, name) in inputs {
        assert_eq!(parse(input.as_bytes()), Err(Error::Unsupported(name.to_string())), "{input}");
    }
}

#[test]
fn a_period_between_digits_is_a_decimal_point() {
    let tokens = |input: &str| -> Vec<(String, String)> {
        formula(input).children.iter().map(|node| (node.name.clone(), outline(node))).collect()
    };
    let expect = |input: &str, expected: &[(&str, &str)]| {
        let expected: Vec<_> = expected.iter().map(|(name, text)| (name.to_string(), text.to_string())).collect();
        assert_eq!(tokens(input), expected, "{input}");
    };
    expect("3.14", &[("mn", "3.14")]);
    expect("1.2.3", &[("mn", "1.2.3")]);
    expect("x = 3.", &[("mi", "x"), ("mo", "="), ("mn", "3"), ("mo", ".")]);
    expect("3. 14", &[("mn", "3"), ("mo", "."), ("mn", "14")]);
    expect("3 .14", &[("mn", "3"), ("mo", "."), ("mn", "14")]);
    expect("1..2", &[("mn", "1"), ("mo", "."), ("mo", "."), ("mn", "2")]);
    expect(".5", &[("mo", "."), ("mn", "5")]);
    expect("a.5", &[("mi", "a"), ("mo", "."), ("mn", "5")]);
    // Scripts belong to the whole number, and take one digit without braces.
    expect("1.5^2", &[("msup", "1.5 2")]);
    expect("x_1.5", &[("msub", "x 1"), ("mo", "."), ("mn", "5")]);
    expect("x_{1.5}", &[("msub", "x 1.5")]);
    expect(r"\mathbf1.5", &[("mn", "1"), ("mo", "."), ("mn", "5")]);
    let bold = formula(r"\mathbf{1.5}");
    assert_eq!((bold.children[0].text.as_str(), attribute(&bold.children[0], "mathvariant")), ("1.5", Some("bold")));
    assert_eq!(parse(format!("1{}", ".1".repeat(limits::NODES)).as_bytes()), Err(Error::LimitExceeded));
}

#[test]
fn a_trailing_row_break_starts_no_row() {
    for (input, expected) in [
        (r"\begin{matrix} a \\ b \\ \end{matrix}", "(a)/(b)"),
        (r"\begin{matrix} a \\ b \\[2pt] \end{matrix}", "(a)/(b)"),
        (r"\begin{matrix} a \\ \\ b \end{matrix}", "(a)/()/(b)"),
        (r"\begin{matrix} a \\ & \end{matrix}", "(a)/()()"),
    ] {
        assert_eq!(outline(&formula(input)), expected, "{input}");
    }
}

#[test]
fn row_breaks_take_space() {
    let spacing = |input: &str| {
        let formula = formula(&format!(r"\begin{{matrix}} {input} \end{{matrix}}"));
        (outline(&formula), attribute(table(&formula), "rowspacing").map(str::to_string))
    };
    let plain = |outline: &str| (outline.to_string(), None);
    let spaced = |outline: &str, spacing: &str| (outline.to_string(), Some(spacing.to_string()));
    assert_eq!(spacing(r"a \\[2pt] b"), spaced("(a)/(b)", "1.465ex"));
    assert_eq!(spacing(r"a \\*[ 1.5 ex ] b"), spaced("(a)/(b)", "2.5ex"));
    assert_eq!(spacing(r"a \\ b \\[1em] c \\ d"), spaced("(a)/(b)/(c)/(d)", "1ex 3.323ex 1ex"));
    assert_eq!(spacing(r"a \\[-.5ex] b"), spaced("(a)/(b)", "0.5ex"));
    assert_eq!(spacing(r"a \\[-1in] b"), spaced("(a)/(b)", "0ex"));
    assert_eq!(spacing(r"a \\[0pt] b"), plain("(a)/(b)"));
    assert_eq!(spacing(r"a \\* b"), plain("(a)/(b)"));
    // With a space before it, a bracket or a star is the cell's.
    assert_eq!(spacing(r"a \\ [2pt] b"), plain("(a)/([ 2 p t ] b)"));
    assert_eq!(spacing(r"a \\ * b"), plain("(a)/(* b)"));
    assert_invalid(&[
        r"\begin{matrix} a \\[2pt b \end{matrix}",
        r"\begin{matrix} a \\[] b \end{matrix}",
        r"\begin{matrix} a \\[2] b \end{matrix}",
        r"\begin{matrix} a \\[x,y] b \end{matrix}",
        r"\begin{matrix} a \\[1.2.3pt] b \end{matrix}",
        r"\begin{matrix} a \\[2é] b \end{matrix}",
        r"a \\ b",
        r"\begin{matrix} {a \\ b} \end{matrix}",
    ]);
    assert_unsupported(&[(r"\begin{matrix} a \\[2\jot] b \end{matrix}", r"\jot")]);
    let long = format!(r"\begin{{matrix}} a \\[{}pt] b \end{{matrix}}", "9".repeat(1000));
    assert_eq!(parse(long.as_bytes()), Err(Error::LimitExceeded));
}
