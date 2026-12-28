#![cfg(feature = "latex")]

use math_motif::{Error, latex::parse, limits::{self, Limit}, mathml::Node};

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
    assert_eq!(parse(format!("1{}", ".1".repeat(limits::NODES)).as_bytes()), Err(Error::LimitExceeded(Limit::Nodes)));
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
    assert_eq!(parse(long.as_bytes()), Err(Error::LimitExceeded(Limit::Extent)));
}

#[test]
fn matrices_have_their_fences() {
    for (name, fences) in [("matrix", None), ("pmatrix", Some("()")), ("bmatrix", Some("[]")), ("Bmatrix", Some("{}")), ("vmatrix", Some("||")), ("Vmatrix", Some("‖‖"))] {
        let formula = formula(&format!(r"\begin{{{name}}}a&b\\c&d\end{{{name}}}"));
        let cells = "(a)(b)/(c)(d)";
        let expected = match fences {
            Some(fences) => {
                let mut fences = fences.chars();
                format!("{} {cells} {}", fences.next().unwrap(), fences.next().unwrap())
            }
            None => cells.into(),
        };
        assert_eq!(outline(&formula), expected, "{name}");
        assert!(table(&formula).attributes.is_empty(), "{name}");
    }
    let small = formula(r"\begin{smallmatrix}a&b\\c&d\end{smallmatrix}");
    assert_eq!(attribute(table(&small), "scriptlevel"), Some("1"));
}

#[test]
fn cases_have_an_opening_brace_and_text_style() {
    let formula = formula(r"|x| = \begin{cases} x & x \ge 0 \\ -x & x < 0 \end{cases}");
    assert_eq!(outline(&formula), "| x | = { (x)(x ≥ 0)/(− x)(x < 0)");
    let table = table(&formula);
    assert_eq!((attribute(table, "columnalign"), attribute(table, "displaystyle")), (Some("left"), None));
}

#[test]
fn equations_align_in_display_style() {
    let aligned = formula(r"\begin{aligned} a &= b & c &= d \\ e & & f \end{aligned}");
    let node = table(&aligned);
    assert_eq!(attribute(node, "displaystyle"), Some("true"));
    assert_eq!(attribute(node, "columnalign"), Some("right left right left"));
    assert_eq!(attribute(node, "columnspacing"), Some("0em 1em 0em"));
    assert_eq!(attribute(node, "rowspacing"), Some("1.7ex"));
    let same = |one: &str, other: &str, body: &str| {
        assert_eq!(formula(&format!(r"\begin{{{one}}}{body}\end{{{one}}}")), formula(&format!(r"\begin{{{other}}}{body}\end{{{other}}}")), "{other}");
    };
    same("aligned", "align*", r"a&=b\\&=c");
    same("aligned", "split", r"a&=b\\&=c");
    same("gathered", "gather*", r"a=b\\c");
    let position = |input: &str| attribute(table(&formula(input)), "align").map(str::to_string);
    assert_eq!(position(r"\begin{aligned}[t]a\end{aligned}").as_deref(), Some("baseline 1"));
    assert_eq!(position(r"\begin{gathered}[b]a\end{gathered}").as_deref(), Some("baseline -1"));
    assert_eq!(position(r"\begin{array}[c]{l}a\end{array}"), None);
    // With a space before it, a bracket is the first cell's.
    assert_eq!(outline(&formula(r"\begin{aligned} [t] &= a\end{aligned}")), "([ t ])(= a)");
}

#[test]
fn an_operator_after_an_alignment_is_not_a_sign() {
    let forms = |cell: &str| -> Vec<Option<String>> {
        let formula = formula(&format!(r"\begin{{aligned}} -a & {cell} \end{{aligned}}"));
        let cells = &table(&formula).children[0].children;
        assert_eq!(attribute(&cells[0].children[0], "form"), None);
        let mut pending = vec![&cells[1]];
        let mut found = Vec::new();
        while let Some(node) = pending.pop() {
            if node.name == "mo" {
                found.push(attribute(node, "form").map(str::to_string));
            }
            pending.extend(node.children.iter().rev());
        }
        found
    };
    let infix = || Some("infix".to_string());
    assert_eq!(forms("+ b - c"), [infix(), None]);
    assert_eq!(forms(r"\quad - b"), [infix()]);
    assert_eq!(forms(r"\times b"), [infix()]);
    assert_eq!(forms("+_x b"), [infix()]);
    // A relation has its space in every form, and a bracket or a sum none to keep.
    assert_eq!(forms("= -b"), [None, None]);
    assert_eq!(forms("(-b)"), [None, None, None]);
    assert_eq!(forms(r"\sum b"), [None]);
    assert_eq!(forms("{-b}"), [None]);
    let alone = formula(r"\begin{aligned} a &= \\ &\quad b \end{aligned}");
    assert_eq!(attribute(&table(&alone).children[0].children[1].children[0], "lspace"), Some("0.278em"));
}

#[test]
fn arrays_have_columns_and_lines() {
    let array = |input: &str| formula(input).children[0].clone();
    let plain = array(r"\begin{array}{ccc}a&b\\c\end{array}");
    assert!(plain.attributes.is_empty());
    let augmented = array(r"\begin{array} {l r | c} 1&2&3 \\ \hline 4&5&6 \\ 7 \end{array}");
    assert_eq!(attribute(&augmented, "columnalign"), Some("left right center"));
    assert_eq!(attribute(&augmented, "columnlines"), Some("none solid"));
    assert_eq!(attribute(&augmented, "rowlines"), Some("solid none"));
    assert_eq!(attribute(&augmented, "frame"), None);
    let boxed = array(r"\begin{array}{|c|c|}\hline a \\ \hline\end{array}");
    assert_eq!(outline(&boxed), "(a)()");
    assert_eq!((attribute(&boxed, "frame"), attribute(&boxed, "rowlines")), (Some("solid"), None));
}

#[test]
fn substack_sets_lines_in_script_size() {
    let sum = formula(r"\sum_{\substack{0<i<m \\ {j} \\}} x");
    assert_eq!(sum.children[0].name, "munder");
    let lines = &sum.children[0].children[1];
    assert_eq!((lines.name.as_str(), outline(lines).as_str()), ("mtable", "(0 < i < m)/(j)"));
    assert_eq!(attribute(lines, "scriptlevel"), Some("1"));
    assert_eq!(outline(&formula(r"\substack ab")), "(a) b");
    // Its row breaks are its own.
    assert_eq!(outline(&formula(r"\begin{matrix}\substack{a\\b}\\c\end{matrix}")), "((a)/(b))/(c)");
}

#[test]
fn malformed_and_unsupported_environments() {
    assert_invalid(&[
        r"\begin{cases}a",
        r"\begin{cases}a\\",
        r"\begin{cases",
        r"\begin cases",
        r"\begin{vmatrix}a\end{Vmatrix}",
        r"\begin{align*}a\end{align}",
        r"\begin{aligned}a\end{aligned",
        r"\begin{matrix}\begin{cases}a\end{matrix}\end{cases}",
        r"\begin{matrix}a \\ }\end{matrix}",
        r"\begin{cases}a&b&c\end{cases}",
        r"\begin{split}a&b&c\end{split}",
        r"\begin{gathered}a&b\end{gathered}",
        r"\begin{array}{c}a&b\end{array}",
        r"\begin{array}{}a\end{array}",
        r"\begin{array}{c",
        r"\begin{array}a\end{array}",
        r"\begin{array}[x]{c}a\end{array}",
        r"\begin{aligned}[a]b\end{aligned}",
        r"\substack{a&b}",
        r"\substack{a\\b",
        r"\substack{a\end{matrix}}",
        r"\substack",
        r"\end{matrix}",
    ]);
    assert_unsupported(&[
        (r"\begin{align}a\end{align}", "align"),
        (r"\begin{array}{c||c}a&b\end{array}", "array column ||"),
        (r"\begin{array}{@{}c}a\end{array}", "array column @"),
        (r"\begin{array}{|c}a\end{array}", "array with lines on some sides"),
        (r"\begin{array}{c}a\\\hline\end{array}", "array with lines on some sides"),
        (r"\begin{array}{c}a\\\hline\hline b\end{array}", r"\hline\hline"),
        (r"\begin{matrix}\hline a\end{matrix}", r"\hline at an edge"),
        (r"\begin{matrix}a \hline b\end{matrix}", r"\hline"),
        (r"\begin{matrix}a\\\cline{1-2}b\end{matrix}", r"\cline"),
    ]);
}

#[test]
fn hostile_environments_are_bounded() {
    for (open, close) in [(r"\begin{matrix}", r"\end{matrix}"), (r"\begin{cases}", r"\end{cases}"), (r"\begin{array}{c}", r"\end{array}"), (r"\substack{", "}"), ("{", "}")] {
        for (count, input) in [(limits::DEPTH, format!("{}x{}", open.repeat(limits::DEPTH), close.repeat(limits::DEPTH))), (100_000, open.repeat(100_000))] {
            let run = move || parse(input.as_bytes());
            let result = std::thread::Builder::new().stack_size(512 << 10).spawn(run).unwrap().join().unwrap();
            assert_eq!(result, Err(Error::LimitExceeded(Limit::Depth)), "{count} of {open}");
        }
    }
    for body in ["&", r"\\", r"\\[1pt]"] {
        let input = format!(r"\begin{{aligned}}{}\end{{aligned}}", body.repeat(limits::NODES + 1));
        assert_eq!(parse(input.as_bytes()), Err(Error::LimitExceeded(Limit::Nodes)), "{body}");
    }
    let columns = format!(r"\begin{{array}}{{{}}}a\end{{array}}", "c|".repeat(limits::NODES));
    assert_eq!(parse(columns.as_bytes()), Err(Error::LimitExceeded(Limit::Nodes)));
}

/// As deep as the bound allows, on threads with little stack of their own: every level has room.
#[test]
fn the_deepest_nests_are_read_on_small_threads() {
    for (open, close) in [(r"\left(", r"\right)"), (r"\frac{", "}{1}"), (r"\sqrt{", "}"), ("{", "}"), (r"\begin{matrix}", r"\end{matrix}"), (r"\left(\begin{matrix}\frac{", r"}{1}\end{matrix}\right)")] {
        let nest = |levels: usize| format!("{}x{}", open.repeat(levels), close.repeat(levels));
        let deepest = (1..=limits::DEPTH).rev().find(|&levels| parse(nest(levels).as_bytes()).is_ok()).unwrap();
        assert!(deepest >= 8, "{deepest} of {open}");
        for kilobytes in [240, 256, 288, 384, 512, 768] {
            let input = nest(deepest);
            let run = move || parse(input.as_bytes()).map(|_| ());
            let result = std::thread::Builder::new().stack_size(kilobytes << 10).spawn(run).unwrap().join().unwrap();
            assert_eq!(result, Ok(()), "{deepest} of {open} in {kilobytes} KB");
        }
    }
}
