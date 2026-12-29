//! Readings of equation labels, binomial coefficients, stacks without a line, and struck content.

use math_motif::limits::{DEPTH, Limit, NODES};
use math_motif::mathml::{Node, parse};
use math_motif::speech::{Catalog, read};

fn speak(body: &str, locale: &str) -> String {
    read(&parse(format!("<math>{body}</math>").as_bytes()).unwrap(), locale, Catalog::standard()).text
}

fn check(readings: &[(&str, &str)]) {
    for (body, reading) in readings {
        assert_eq!(speak(body, "en"), *reading, "{body}");
    }
}

/// `upper` over `lower` with no line.
fn stack(upper: &str, lower: &str) -> String {
    format!("<mfrac linethickness='0'>{upper}{lower}</mfrac>")
}

fn binomial(upper: &str, lower: &str) -> String {
    format!("<mrow><mo>(</mo>{}<mo>)</mo></mrow>", stack(upper, lower))
}

const N: &str = "<mi>n</mi>";
const K: &str = "<mi>k</mi>";
const N_PLUS_1: &str = "<mrow><mi>n</mi><mo>+</mo><mn>1</mn></mrow>";

#[test]
fn a_stack_in_parentheses_is_a_binomial_coefficient() {
    let simple = binomial(N, K);
    check(&[
        (&simple, "n choose k"),
        (&binomial(N_PLUS_1, K), "binomial n plus 1 over k end binomial"),
        // The markup of MathJax, and an `mfenced`.
        (&format!("<mrow><mrow><mo>(</mo></mrow><mstyle>{}</mstyle><mrow><mo>)</mo></mrow></mrow>", stack(N, K)), "n choose k"),
        (&format!("<mfenced>{}</mfenced>", stack(N, K)), "n choose k"),
        (&format!("<mfenced open='[' close=']'>{}</mfenced>", stack(N, K)), "open bracket n above k close bracket"),
        // Only the parentheses next to it are its own.
        (&format!("<mo>(</mo>{simple}<mo>)</mo>"), "open paren n choose k close paren"),
        (&format!("<mo>(</mo>{}<mo>)</mo><mo>(</mo>{}<mo>)</mo>", stack(N, K), stack(K, N)), "n choose k k choose n"),
        (&format!("<mo>(</mo>{}<mi>x</mi><mo>)</mo>", stack(N, K)), "open paren n above k x close paren"),
        // One in another, in a fraction, in a script, and with a script.
        (&binomial(&simple, "<mi>m</mi>"), "binomial binomial n over k end binomial over m end binomial"),
        (&binomial("<mi>m</mi>", &simple), "binomial m over binomial n over k end binomial end binomial"),
        (&format!("<mfrac><mn>1</mn>{simple}</mfrac>"), "start fraction 1 over n choose k end fraction"),
        (&format!("<msup><mi>x</mi>{simple}</msup>"), "x to the power of n choose k end power"),
        (&format!("<msup>{simple}<mn>2</mn></msup>"), "binomial n over k end binomial squared"),
        (&format!("<msup><mfenced>{}</mfenced><mn>2</mn></msup>", stack(N, K)), "binomial n over k end binomial squared"),
        (&format!("<msup><msub>{simple}<mi>q</mi></msub><mn>2</mn></msup>"), "binomial n over k end binomial sub q squared"),
        (&format!("<msup><mrow><mn>2</mn>{simple}</mrow><mn>2</mn></msup>"), "2 n choose k squared"),
        // Two operands remain operands beside the parentheses that are not said.
        (&format!("{simple}<mo>⊥</mo>{simple}"), "n choose k perpendicular to n choose k"),
        (&format!("{simple}<mo>=</mo>{simple}"), "n choose k equals n choose k"),
        // Nothing to choose: the parentheses are all there is.
        (&binomial("<mrow/>", "<mrow/>"), "open paren close paren"),
    ]);
}

#[test]
fn a_stack_without_parentheses_is_one_part_above_another() {
    check(&[
        (&stack(N, K), "n above k"),
        (&stack(N_PLUS_1, K), "start stack n plus 1 above k end stack"),
        (&format!("<mo>[</mo>{}<mo>]</mo>", stack(N, K)), "open bracket n above k close bracket"),
        (&format!("<mo>(</mo>{}<mo>]</mo>", stack(N, K)), "open paren n above k close bracket"),
        (&format!("<msup>{}<mn>2</mn></msup>", stack(N, K)), "start stack n above k end stack squared"),
        (&stack("<mrow/>", "<mrow/>"), ""),
        // Every way to say no line, and lengths that draw one.
        ("<mfrac linethickness='0px'><mi>n</mi><mi>k</mi></mfrac>", "n above k"),
        ("<mfrac linethickness=' 0.0em '><mi>n</mi><mi>k</mi></mfrac>", "n above k"),
        ("<mfrac linethickness='0%'><mi>n</mi><mi>k</mi></mfrac>", "n above k"),
        ("<mfrac linethickness='-1px'><mi>n</mi><mi>k</mi></mfrac>", "n above k"),
        ("<mstyle linethickness='0'><mfrac><mi>n</mi><mi>k</mi></mfrac></mstyle>", "n above k"),
        ("<mfrac linethickness='thin'><mi>n</mi><mi>k</mi></mfrac>", "n over k"),
        ("<mfrac linethickness='2px'><mi>n</mi><mi>k</mi></mfrac>", "n over k"),
        ("<mfrac linethickness='none'><mi>n</mi><mi>k</mi></mfrac>", "n over k"),
        ("<mfrac linethickness='0' bevelled='true'><mi>n</mi><mi>k</mi></mfrac>", "n over k"),
        // A fraction in parentheses is one still.
        ("<mo>(</mo><mfrac><mi>n</mi><mi>k</mi></mfrac><mo>)</mo>", "open paren n over k close paren"),
    ]);
}

#[test]
fn struck_content_is_crossed_out() {
    let struck = |notation: &str, content: &str| format!("<menclose notation='{notation}'>{content}</menclose>");
    let x = struck("updiagonalstrike", "<mi>x</mi>");
    check(&[
        (&x, "crossed out x"),
        (&struck("downdiagonalstrike", "<mi>x</mi>"), "crossed out x"),
        (&struck("verticalstrike", "<mi>x</mi>"), "crossed out x"),
        (&struck("horizontalstrike", "<mi>x</mi>"), "crossed out x"),
        (&struck("updiagonalstrike downdiagonalstrike", "<mi>x</mi>"), "crossed out x"),
        (&struck("box updiagonalstrike", "<mi>x</mi>"), "crossed out x"),
        (&struck("updiagonalstrike", "<mi>x</mi><mo>+</mo><mn>1</mn>"), "crossed out x plus 1 end crossout"),
        (&struck("updiagonalstrike", N_PLUS_1), "crossed out n plus 1 end crossout"),
        (&struck("updiagonalstrike", &x), "crossed out crossed out x end crossout"),
        (&format!("<mi>a</mi><mo>+</mo>{x}<mo>+</mo><mi>b</mi>"), "a plus crossed out x plus b"),
        (&format!("<mfrac><mrow>{x}<mi>y</mi></mrow>{x}</mfrac>"), "start fraction crossed out x y over crossed out x end fraction"),
        (&format!("<mfrac>{x}<mn>2</mn></mfrac>"), "start fraction crossed out x end crossout over 2 end fraction"),
        // The power is not struck out here, and is there.
        (&format!("<msup>{x}<mn>2</mn></msup>"), "crossed out x end crossout squared"),
        (&struck("updiagonalstrike", "<msup><mi>x</mi><mn>2</mn></msup>"), "crossed out x squared end crossout"),
        // Without a strike, and with nothing in it.
        (&struck("box", "<mi>x</mi>"), "x"),
        (&struck("updiagonalarrow", "<mi>x</mi>"), "x"),
        ("<menclose><mi>x</mi></menclose>", "x"),
        (&struck("updiagonalstrike", ""), ""),
    ]);
}

#[test]
fn a_label_is_read_after_its_equation() {
    const EQUATION: &str = "<mtd><mi>a</mi><mo>=</mo><mi>b</mi></mtd>";
    let labeled = |label: &str| format!("<mlabeledtr><mtd>{label}</mtd>{EQUATION}</mlabeledtr>");
    let one = labeled("<mtext>(1)</mtext>");
    let table = |rows: &str| format!("<mtable>{rows}</mtable>");
    let plain = format!("<mtr>{EQUATION}</mtr>");
    check(&[
        (&table(&one), "a equals b , label 1"),
        (&table(&one.repeat(2)), "line 1: a equals b , label 1 line 2: a equals b , label 1"),
        (&table(&format!("{one}{plain}")), "line 1: a equals b , label 1 line 2: a equals b"),
        (&table(&format!("{plain}{one}")), "line 1: a equals b line 2: a equals b , label 1"),
        (&one, "a equals b , label 1"),
        // Without a label it is a table.
        (&table(&plain), "table with 1 row row 1: a equals b"),
        // The columns of an alignment are one equation, and two equations are two.
        (
            &table("<mlabeledtr><mtd><mtext>(1)</mtext></mtd><mtd><mi>a</mi></mtd><mtd><mrow/><mo>=</mo><mi>b</mi></mtd></mlabeledtr>"),
            "a equals b , label 1",
        ),
        // The empty `mi` of LaTeX converters makes a minus one between two operands. Without it, it is a sign.
        (
            &table("<mlabeledtr><mtd><mtext>(1)</mtext></mtd><mtd><mi>a</mi></mtd><mtd><mi/><mo>-</mo><mi>b</mi></mtd></mlabeledtr>"),
            "a minus b , label 1",
        ),
        (
            &table("<mlabeledtr><mtd><mtext>(1)</mtext></mtd><mtd><mi>a</mi></mtd><mtd><mo>-</mo><mi>b</mi></mtd></mlabeledtr>"),
            "a , minus b , label 1",
        ),
        (
            &table("<mlabeledtr><mtd><mtext>(1)</mtext></mtd><mtd><mi>a</mi></mtd><mtd><mo>=</mo><mi>b</mi></mtd><mtd><mi>c</mi></mtd><mtd><mo>=</mo><mi>d</mi></mtd></mlabeledtr>"),
            "a equals b , c equals d , label 1",
        ),
        (&table("<mlabeledtr><mtd><mtext>(1)</mtext></mtd><mtd/><mtd><mo>-</mo><mi>b</mi></mtd></mlabeledtr>"), "minus b , label 1"),
        (&table("<mlabeledtr><mtd><mtext>(1)</mtext></mtd><mtd/></mlabeledtr>"), "label 1"),
        // Each way to write a label. Only parentheses around the whole of it are left out.
        (&table(&labeled("<mi>A</mi>")), "a equals b , label A"),
        (&table(&labeled("<mo>(</mo><mn>2</mn><mo>)</mo>")), "a equals b , label 2"),
        (&table(&labeled("<mrow><mtext>(</mtext><mtext>3</mtext><mtext>)</mtext></mrow>")), "a equals b , label 3"),
        (&table(&labeled("<mtext>(1) and (2)</mtext>")), "a equals b , label (1) and (2)"),
        (&table(&labeled("<mo>(</mo><mn>1</mn><mo>)</mo><mo>(</mo><mn>2</mn><mo>)</mo>")), "a equals b , label open paren 1 close paren open paren 2 close paren"),
        (&table(&labeled("<mtext>()</mtext>")), "a equals b"),
        (&table(&labeled("")), "a equals b"),
    ]);
}

#[test]
fn every_language_has_words_for_them() {
    let simple = binomial(N, K);
    let compound = binomial(N_PLUS_1, K);
    let (above, above_compound) = (stack(N, K), stack(N_PLUS_1, "<mi>a</mi>"));
    let struck = "<menclose notation='updiagonalstrike'><mi>x</mi></menclose>";
    let struck_compound = format!("<menclose notation='updiagonalstrike'>{N_PLUS_1}</menclose>");
    let row = "<mlabeledtr><mtd><mtext>(1)</mtext></mtd><mtd><mi>x</mi></mtd></mlabeledtr>";
    let lines = format!("<mtable>{row}<mtr><mtd><mi>y</mi></mtd></mtr></mtable>");
    for (language, readings) in [
        (
            "en",
            [
                "n choose k",
                "binomial n plus 1 over k end binomial",
                "n above k",
                "start stack n plus 1 above a end stack",
                "crossed out x",
                "crossed out n plus 1 end crossout",
                "line 1: x , label 1 line 2: y",
            ],
        ),
        (
            "fr",
            [
                "k parmi n",
                "binôme k parmi n plus 1 fin du binôme",
                "n au-dessus de k",
                "début d'empilement n plus 1 au-dessus d'a fin d'empilement",
                "biffé x",
                "biffé n plus 1 fin biffé",
                "ligne 1 : x , étiquette 1 ligne 2 : y",
            ],
        ),
        (
            "de",
            [
                "n über k",
                "Binomial n plus 1 über k Ende Binomial",
                "n oberhalb von k",
                "Anfang Stapel n plus 1 oberhalb von a Ende Stapel",
                "durchgestrichen x",
                "durchgestrichen n plus 1 Ende durchgestrichen",
                "Zeile 1: x , Bezeichner 1 Zeile 2: y",
            ],
        ),
        (
            "es",
            [
                "binomial n en k",
                "binomial n más 1 en k fin de binomial",
                "n encima de k",
                "inicio de pila n más 1 encima de a fin de pila",
                "tachado x",
                "tachado n más 1 fin de tachado",
                "línea 1: x , etiqueta 1 línea 2: y",
            ],
        ),
        (
            "it",
            [
                "n su k",
                "binomiale n più 1 su k fine binomiale",
                "n sopra k",
                "inizio pila n più 1 sopra a fine pila",
                "cancellato x",
                "cancellato n più 1 fine cancellato",
                "riga 1: x , etichetta 1 riga 2: y",
            ],
        ),
    ] {
        for (body, reading) in [&simple, &compound, &above, &above_compound, struck, &struck_compound, &lines].into_iter().zip(readings) {
            assert_eq!(speak(body, language), reading, "{language}: {body}");
        }
    }
    assert_eq!(speak(&compound, "en-GB"), speak(&compound, "en"));
}

#[cfg(feature = "latex")]
#[test]
fn latex_that_makes_them_reads_the_same() {
    for (input, reading) in [
        (r"\binom{n}{k}", "n choose k"),
        (r"\dbinom{n}{k}+\tbinom{n+1}{k}", "n choose k plus binomial n plus 1 over k end binomial"),
        (r"\binom{n}{k}^2", "binomial n over k end binomial squared"),
        (r"x_{\binom{n}{k}}", "x sub n choose k"),
        (r"\cancel{x}+\bcancel{y}+\xcancel{z}", "crossed out x plus crossed out y plus crossed out z"),
        (r"\frac{\cancel{x}y}{\cancel{x}}", "start fraction crossed out x y over crossed out x end fraction"),
        (r"\boxed{x}", "x"),
        (r"\boxed{\cancel{x}}", "crossed out x"),
        (r"a=b\tag{1}", "a equals b , label 1"),
        (r"a=b\tag*{A}", "a equals b , label A"),
        (r"a=b\tag{\textbf{1}a}", "a equals b , label 1 a"),
        (r"a=b\tag{}", "a equals b"),
        (r"\begin{align*}a&=b\tag{1}\\c&=d\\&-e\tag{2}\end{align*}", "line 1: a equals b , label 1 line 2: c equals d line 3: minus e , label 2"),
        (r"\begin{align*}a&-b\tag{1}\end{align*}", "a minus b , label 1"),
        (r"\begin{align*}a&=b\\c&=d\end{align*}", "table with 2 rows row 1: a , equals b row 2: c , equals d"),
    ] {
        let tree = math_motif::latex::parse(input.as_bytes()).unwrap();
        assert_eq!(read(&tree, "en", Catalog::standard()).text, reading, "{input}");
    }
}

/// Long and deep formulas are read to the bounds and no further, at once.
#[test]
fn long_and_deep_formulas_are_read_to_the_bounds() {
    let mi = |text: &str| Node::new("mi").with_text(text);
    let stack = |upper: Node| Node::new("mfrac").with_attribute("linethickness", "0").with_children(vec![upper, mi("k")]);
    let binomial = |upper: Node| Node::new("mrow").with_children(vec![Node::new("mo").with_text("("), stack(upper), Node::new("mo").with_text(")")]);
    let struck = |content: Node| Node::new("menclose").with_attribute("notation", "updiagonalstrike").with_children(vec![content]);
    let row = |content: Node| Node::new("mlabeledtr").with_children(vec![mi("1"), Node::new("mtd").with_children(vec![content])]);
    let table = |content: Node| Node::new("mtable").with_children(vec![row(content)]);
    let wraps: [(&dyn Fn(Node) -> Node, usize, &str); 4] = [(&binomial, 2, "end binomial"), (&stack, 1, "end stack"), (&struck, 1, "end crossout"), (&table, 3, "label 1")];
    let read = |node: &Node| read(node, "en", Catalog::standard());
    for (wrap, levels, end) in wraps {
        let nested = |count: usize| (0..count).fold(mi("n"), |inner, _| wrap(inner));
        let count = (DEPTH - 1) / levels;
        let whole = read(&nested(count));
        assert_eq!(whole.exceeded_limit, None, "{end}");
        // The innermost has single tokens in it.
        assert!(whole.text.matches(end).count() >= count - 1, "{end}");
        assert_eq!(read(&nested(5_000)).exceeded_limit, Some(Limit::Depth), "{end}");
        let long = read(&Node::new("math").with_children(vec![wrap(mi("n")); 5 * NODES]));
        assert_eq!(long.exceeded_limit, Some(Limit::Nodes), "{end}");
        assert!(long.text.split(' ').count() <= 7 * NODES, "{end}");
    }
    let lines = read(&Node::new("mtable").with_children(vec![row(mi("n")); 5 * NODES]));
    assert_eq!(lines.exceeded_limit, Some(Limit::Nodes));
    assert!(lines.text.split(' ').count() <= 7 * NODES);
    // Labels of many parentheses, in one token and in many.
    let many = "(".repeat(10_000) + "1" + &")".repeat(10_000);
    let labeled = |label: Node| Node::new("mlabeledtr").with_children(vec![label, mi("n")]);
    assert_eq!(read(&labeled(Node::new("mtext").with_text(many.clone()))).text, format!("n , label {}", &many[1..many.len() - 1]));
    let tokens = many.chars().map(|character| Node::new("mtext").with_text(character)).collect();
    assert_eq!(read(&labeled(Node::new("mtd").with_children(tokens))).exceeded_limit, if many.len() > NODES { Some(Limit::Nodes) } else { None });
}
