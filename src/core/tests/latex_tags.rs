#![cfg(feature = "latex")]

use math_motif::{Error, latex::parse, mathml::Node};

fn formula(input: &str) -> Node {
    parse(input.as_bytes()).unwrap_or_else(|error| panic!("{input}: {error:?}"))
}

/// The texts of the tokens in `node`, without the space between them.
fn text(node: &Node) -> String {
    node.text.clone() + &node.children.iter().map(text).collect::<String>()
}

/// The table that `input` makes, with the label of each row and the rest of the row.
fn rows(input: &str) -> (Node, Vec<(Option<String>, String)>) {
    let root = formula(input);
    assert_eq!(root.children.len(), 1, "{input}");
    let table = root.children[0].clone();
    assert_eq!(table.name, "mtable", "{input}");
    let rows = table.children.iter().map(|row| {
        let labels = usize::from(row.name == "mlabeledtr");
        assert!(row.children.iter().all(|cell| cell.name == "mtd"), "{input}");
        (row.children[..labels].first().map(text), row.children[labels..].iter().map(text).collect())
    }).collect();
    (table, rows)
}

fn labeled(label: &str, equation: &str) -> (Option<String>, String) {
    (Some(label.into()), equation.into())
}

#[test]
fn a_tag_labels_the_whole_formula() {
    for (input, label, equation) in [
        (r"a=b\tag{1}", "(1)", "a=b"),
        (r"a=b \tag {1}", "(1)", "a=b"),
        (r"a=b\tag*{1}", "1", "a=b"),
        (r"a=b\tag 12", "(1)", "a=b2"),
        (r"\tag{1}a=b", "(1)", "a=b"),
        (r"{a\tag{1}}=b", "(1)", "a=b"),
        (r"\displaystyle a=b\tag{1}", "(1)", "a=b"),
        (r"\color{red}a=b\tag{1}", "(1)", "a=b"),
        (r"a=b\tag{Eq. 2--3}", "(Eq. 2–3)", "a=b"),
        (r"a=b\tag{$x$}", "(x)", "a=b"),
        (r"a=b\tag{\textbf{1}a}", "(1a)", "a=b"),
        (r"a=b\tag{}", "()", "a=b"),
        (r"a=b\tag*{}", "", "a=b"),
        (r"\begin{aligned}a&=b\\c&=d\end{aligned}\tag{1}", "(1)", "a=bc=d"),
    ] {
        let (table, rows) = rows(input);
        assert_eq!(rows, [labeled(label, equation)], "{input}");
        for (name, value) in [("displaystyle", "true"), ("align", "baseline 1"), ("width", "100%")] {
            assert_eq!(table.attributes[name], value, "{input}: {name}");
        }
    }
    let label = |input: &str| rows(input).0.children[0].children[0].children[0].clone();
    assert_eq!(label(r"a\tag{1}"), Node::new("mtext").with_text("(1)"));
    let bold = label(r"a\tag{\textbf{1}}");
    let runs: Vec<_> = bold.children.iter().map(|run| (run.text.as_str(), run.attributes.contains_key("mathvariant"))).collect();
    assert_eq!(runs, [("(", false), ("1", true), (")", false)]);
}

#[test]
fn each_line_of_an_alignment_can_have_a_tag() {
    let (table, lines) = rows(r"\begin{align*}a&=b\tag{1}\\c&=d\\\tag*{A}e&=+f\end{align*}");
    assert_eq!(lines, [labeled("(1)", "a=b"), (None, "c=d".into()), labeled("A", "e=+f")]);
    assert_eq!(table.attributes["width"], "100%");
    // The tag does not displace the cells, whose spacing depends on their column.
    let untagged = formula(r"\begin{align*}a&=b\\c&=d\\e&=+f\end{align*}");
    for (tagged, plain) in table.children.iter().zip(&untagged.children[0].children) {
        assert_eq!(tagged.children[usize::from(tagged.name == "mlabeledtr")..], plain.children[..]);
    }
    assert!(!untagged.children[0].attributes.contains_key("width"));
    let (_, lines) = rows(r"\begin{gather*}a\\b\tag{2}\\\end{gather*}");
    assert_eq!(lines, [(None, "a".into()), labeled("(2)", "b")]);
}

#[test]
fn a_tag_that_has_no_equation_of_its_own_is_invalid() {
    for input in [
        r"a\tag{1}\tag{2}",
        r"\begin{align*}a\tag{1}&=b\tag{2}\end{align*}",
        r"\begin{aligned}a\tag{1}\end{aligned}",
        r"\begin{pmatrix}a\tag{1}\end{pmatrix}",
        r"\begin{pmatrix}\begin{align*}a\tag{1}\end{align*}\end{pmatrix}",
        r"\begin{align*}\begin{split}a\tag{1}\end{split}\end{align*}",
        r"\sum_{\substack{a\tag{1}}}",
        r"\text{$a\tag{1}$}",
        r"a\tag{$b\tag{1}$}",
        r"x^\tag{1}",
        r"\sqrt\tag{1}",
        r"a\tag",
        r"a\tag{1",
    ] {
        assert!(matches!(parse(input.as_bytes()), Err(Error::InvalidMarkup(_))), "{input}: {:?}", parse(input.as_bytes()));
    }
    // After an environment that takes no tags, its formula still does.
    assert_eq!(rows(r"\begin{pmatrix}a\end{pmatrix}+\sum_{\substack{b}}\text{$c$}\tag{1}").1[0].0.as_deref(), Some("(1)"));
    assert_eq!(parse(br"a\tagged"), Err(Error::Unsupported(r"\tagged".into())));
}
