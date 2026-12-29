//! Readings of equations and their labels, cases, conditions, binomial coefficients, stacks without a line, struck
//! and boxed content, and what is over and under a base.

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
        (&struck("box updiagonalstrike", "<mi>x</mi>"), "boxed crossed out x"),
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
        (&struck("circle", "<mi>x</mi>"), "x"),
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

#[test]
fn a_box_is_said_as_a_strike_is() {
    let boxed = |notation: &str, content: &str| format!("<menclose notation='{notation}'>{content}</menclose>");
    let x = boxed("box", "<mi>x</mi>");
    check(&[
        (&x, "boxed x"),
        (&boxed("roundedbox", "<mi>x</mi>"), "boxed x"),
        (&boxed("box", N_PLUS_1), "boxed n plus 1 end box"),
        (&boxed("box updiagonalstrike", N_PLUS_1), "boxed crossed out n plus 1 end crossout end box"),
        (&format!("<msup>{x}<mn>2</mn></msup>"), "boxed x end box squared"),
        (&format!("<mfrac>{x}<mn>2</mn></mfrac>"), "start fraction boxed x end box over 2 end fraction"),
        (&boxed("box", ""), ""),
        // Lines on some sides are no box.
        (&boxed("left right", "<mi>x</mi>"), "x"),
    ]);
}

/// A table with `attributes` whose rows have these cells.
fn table(attributes: &str, rows: &[&[&str]]) -> String {
    let row = |cells: &&[&str]| format!("<mtr>{}</mtr>", cells.iter().map(|content| format!("<mtd>{content}</mtd>")).collect::<String>());
    format!("<mtable {attributes}>{}</mtable>", rows.iter().map(row).collect::<String>())
}

const A: &str = "<mi>a</mi>";
const IS_B: &str = "<mo>=</mo><mi>b</mi>";
const A_IS_B: &str = "<mi>a</mi><mo>=</mo><mi>b</mi>";
const ALIGNED: &str = "displaystyle='true' columnalign='right left' columnspacing='0em'";

#[test]
fn aligned_equations_are_lines() {
    let two: &[&[&str]] = &[&[A, IS_B], &[A, IS_B]];
    let lines = "line 1: a equals b line 2: a equals b";
    let cell_style = |content: &str| format!("<mstyle scriptlevel='0' displaystyle='true'>{content}</mstyle>");
    let (a, is_b) = (cell_style(A), cell_style(&format!("<mrow/>{IS_B}")));
    check(&[
        (&table(ALIGNED, two), lines),
        // KaTeX has the style in each cell.
        (&table("rowspacing='0.25em' columnalign='right left' columnspacing='0em'", &[&[&a, &is_b], &[&a, &is_b]]), lines),
        (&table(ALIGNED, &[&[A, IS_B]]), "a equals b"),
        (&table("displaystyle='true' columnalign='right left right left' columnspacing='0em 1em 0em'", &[&[A, IS_B, A, IS_B]]), "a equals b , a equals b"),
        // `gathered`: whole equations in one column.
        (&table("displaystyle='true'", &[&[A_IS_B], &[A_IS_B]]), lines),
        (&table("displaystyle='true'", &[&["<mover><mo>=</mo><mi>f</mi></mover>"]]), "equals with f above"),
        // The brace of a system of equations is said.
        (&format!("<mo>{{</mo>{}", table(ALIGNED, two)), &format!("open brace {lines}")),
    ]);
}

/// What a matrix or a table of data may have in common with equations.
#[test]
fn a_matrix_is_no_equations() {
    let rows: &[&[&str]] = &[&[A, IS_B], &[A, IS_B]];
    let reading = "table with 2 rows row 1: a , equals b row 2: a , equals b";
    for attributes in [
        "",
        "displaystyle='true'",
        "columnalign='right left'",
        "displaystyle='true' columnalign='right left'",
        "displaystyle='true' columnalign='right left' columnspacing='1em'",
        "columnalign='right left' columnspacing='0em'",
        "displaystyle='true' columnalign='right' columnspacing='0em'",
        "displaystyle='true' columnalign='left right' columnspacing='0em'",
        "displaystyle='true' columnalign='right left' columnspacing='0em' rowlines='solid'",
        "displaystyle='true' columnalign='right left' columnspacing='0em' frame='solid'",
    ] {
        assert_eq!(speak(&table(attributes, rows), "en"), reading, "{attributes}");
    }
    check(&[
        (&table("", &[&[A_IS_B], &[A_IS_B]]), "table with 2 rows row 1: a equals b row 2: a equals b"),
        (&table("displaystyle='true'", &[&[A], &[N_PLUS_1]]), "table with 2 rows row 1: a row 2: n plus 1"),
        // The relation is in a table inside.
        (&table("displaystyle='true'", &[&[&table("", &[&[A_IS_B]])]]), "table with 1 row row 1: table with 1 row row 1: a equals b"),
        (&format!("<mstyle displaystyle='true'>{}</mstyle>", table("", &[&[A_IS_B]])), "table with 1 row row 1: a equals b"),
    ]);
}

#[test]
fn a_table_after_an_open_brace_is_cases() {
    const IF: &str = "<mi>x</mi><mo>&gt;</mo><mn>0</mn>";
    let rows: &[&[&str]] = &[&["<mi>x</mi>", IF], &["<mn>0</mn>", "<mtext>otherwise</mtext>"]];
    let cases = table("columnalign='left left'", rows);
    let (brace, close, plus) = ("<mo>{</mo>", "<mo>}</mo>", "<mo>+</mo><mn>1</mn>");
    let reading = "2 cases case 1: x , x is greater than 0 case 2: 0 , otherwise";
    let table_reading = "table with 2 rows row 1: x , x is greater than 0 row 2: 0 , otherwise";
    check(&[
        (&format!("{brace}{cases}"), reading),
        (&format!("<mi>f</mi><mo>=</mo><mrow>{brace}{cases}<mo fence='true'></mo></mrow>"), &format!("f equals {reading}")),
        (&format!("<mfenced open='{{' close=''>{cases}</mfenced>"), reading),
        (&format!("{brace}{}", table("columnalign='left'", &[&["<mi>x</mi>", IF]])), "1 case case 1: x , x is greater than 0"),
        // The end is said where something follows, however the brace is grouped.
        (&format!("{brace}{cases}{plus}"), &format!("{reading} end cases plus 1")),
        (&format!("<mrow>{brace}{cases}</mrow>{plus}"), &format!("{reading} end cases plus 1")),
        (&format!("<mfenced open='{{' close=''>{cases}</mfenced>{plus}"), &format!("{reading} end cases plus 1")),
        (&format!("<msqrt>{brace}{cases}</msqrt>"), &format!("the square root of {reading} end cases end root")),
        // A comma that ends the value is not said twice.
        (&format!("{brace}{}", table("columnalign='left'", &[&["<mi>x</mi><mo>,</mo>", IF]])), "1 case case 1: x , x is greater than 0"),
        // A system of equations is no cases.
        (&format!("{brace}{}", table("columnalign='left'", &[&[A, IS_B], &[A, IS_B]])), "open brace line 1: a equals b line 2: a equals b"),
        (&format!("{brace}{}", table("columnalign='left'", &[&[A_IS_B], &[A_IS_B]])), "open brace line 1: a equals b line 2: a equals b"),
        // A brace that is closed, or none, or a table that is centered, ruled or of other columns.
        (&format!("{brace}{cases}{close}"), &format!("open brace {table_reading} close brace")),
        (&format!("{brace}{cases}<mi>x</mi>{close}"), &format!("open brace {table_reading} x close brace")),
        (&format!("{brace}{cases}{brace}<mi>x</mi>{close}"), &format!("{reading} end cases open brace x close brace")),
        (&format!("<mfenced open='{{' close='}}'>{cases}</mfenced>"), &format!("open brace {table_reading} close brace")),
        (&cases, table_reading),
        (&format!("<mo>(</mo>{cases}"), &format!("open paren {table_reading}")),
        (&format!("{brace}{}", table("", rows)), &format!("open brace {table_reading}")),
        (&format!("{brace}{}", table("columnalign='left' columnlines='solid'", rows)), &format!("open brace {table_reading}")),
        (&format!("{brace}{}", table("columnalign='left'", &[&["<mn>1</mn>"]])), "open brace table with 1 row row 1: 1"),
        (&format!("{brace}{}", table("columnalign='left'", &[&["<mn>1</mn>", "<mn>2</mn>", "<mn>3</mn>"]])), "open brace table with 1 row row 1: 1 , 2 , 3"),
    ]);
}

#[test]
fn a_column_under_an_operator_is_conditions() {
    let two = table("", &[&[A_IS_B], &["<mi>i</mi><mo>&lt;</mo><mi>n</mi>"]]);
    let conditions = "conditions a equals b , i is less than n end conditions";
    let sum = "<mo>∑</mo>";
    check(&[
        (&format!("<munder>{sum}{two}</munder><mi>x</mi>"), &format!("the sum under {conditions} x")),
        (&format!("<munder>{sum}<mrow>{two}</mrow></munder>"), &format!("the sum under {conditions}")),
        (&format!("<msub>{sum}{two}</msub>"), &format!("the sum sub {conditions}")),
        (&format!("<munderover>{sum}{two}<mi>m</mi></munderover>"), &format!("the sum from {conditions} to m")),
        (&format!("<msubsup>{sum}{two}<mi>m</mi></msubsup>"), &format!("the sum from {conditions} to m")),
        (&format!("<munder><mi>max</mi>{two}</munder>"), &format!("max under {conditions}")),
        (&format!("<munder>{sum}{}</munder>", table("", &[&[A_IS_B]])), "the sum under a equals b"),
        // A vector, a table of two columns, and one over an operator.
        (&format!("<msub><mi>x</mi>{}</msub>", table("", &[&[A], &[A]])), "x sub table with 2 rows row 1: a row 2: a"),
        (&format!("<munder>{sum}{}</munder>", table("", &[&[A, A]])), "the sum under table with 1 row row 1: a , a"),
        (&format!("<mover>{sum}{}</mover>", table("", &[&[A], &[A]])), "the sum with table with 2 rows row 1: a row 2: a above"),
    ]);
}

#[test]
fn what_is_over_and_under_a_base_is_told_apart() {
    let over = |base: &str, script: &str| format!("<mover>{base}{script}</mover>");
    let (equals, arrow, f, g) = ("<mo>=</mo>", "<mo>→</mo>", "<mi>f</mi>", "<mi>g</mi>");
    let brace = over(N_PLUS_1, "<mo>⏞</mo>");
    check(&[
        (&over(equals, "<mo>!</mo>"), "equals with exclamation mark above"),
        (&format!("<munder>{equals}<mo>!</mo></munder>"), "equals with exclamation mark below"),
        (&format!("<msub>{f}<mo>!</mo></msub>"), "f sub exclamation mark"),
        ("<mi>n</mi><mo>!</mo>", "n factorial"),
        (&over(equals, "<mrow><mi>n</mi><mo>!</mo></mrow>"), "equals with n factorial above"),
        (&over(arrow, f), "goes to with f above"),
        (&format!("<munder>{arrow}{f}</munder>"), "goes to with f below"),
        (&format!("<munderover>{arrow}{g}{f}</munderover>"), "goes to with g below with f above"),
        (&over(N_PLUS_1, f), "quantity n plus 1 end quantity with f above"),
        (&format!("<munderover>{N_PLUS_1}{g}{f}</munderover>"), "quantity n plus 1 end quantity with g below with f above"),
        (&brace, "quantity n plus 1 end quantity top brace"),
        (&over(&brace, "<mi>k</mi>"), "quantity n plus 1 end quantity top brace with k above"),
        (&over(&over("<mi>x</mi>", "<mo>⏞</mo>"), "<mi>k</mi>"), "x top brace with k above"),
        // Accents are as they were, but for a mark that is under its base.
        (&over(N_PLUS_1, "<mo>¯</mo>"), "n plus 1 bar"),
        ("<munder><mi>x</mi><mo>~</mo></munder>", "x with tilde below"),
        // Limits are as they were, but for one over an operator with none under it.
        ("<munder><mo>∑</mo><mi>i</mi></munder>", "the sum under i"),
        ("<munder><mi>lim</mi><mi>i</mi></munder>", "lim under i"),
        ("<munderover><mo>∑</mo><mi>i</mi><mi>n</mi></munderover>", "the sum from i to n"),
        ("<mover><mo>∑</mo><mi>n</mi></mover>", "the sum with n above"),
    ]);
}

#[test]
fn every_language_has_words_for_cases_boxes_and_what_is_over_a_base() {
    let boxed = format!("<menclose notation='box'>{N_PLUS_1}</menclose>");
    let cases = format!("<mrow><mo>{{</mo>{}</mrow><mi>y</mi>", table("columnalign='left'", &[&["<mi>x</mi>", N], &["<mi>x</mi>", K]]));
    let conditions = format!("<munder><mi>max</mi>{}</munder>", table("", &[&[N], &[K]]));
    let over = format!("<munderover>{N_PLUS_1}{K}<mo>!</mo></munderover>");
    for (language, readings) in [
        (
            "en",
            [
                "boxed n plus 1 end box",
                "2 cases case 1: x , n case 2: x , k end cases y",
                "max under conditions n , k end conditions",
                "quantity n plus 1 end quantity with k below with exclamation mark above",
            ],
        ),
        (
            "fr",
            [
                "encadré n plus 1 fin encadré",
                "2 cas cas 1 : x , n cas 2 : x , k fin des cas y",
                "max avec en dessous conditions n , k fin des conditions",
                "quantité n plus 1 fin de quantité avec k en dessous avec point d'exclamation au-dessus",
            ],
        ),
        (
            "de",
            [
                "eingerahmt n plus 1 Ende eingerahmt",
                "2 Fälle Fall 1: x , n Fall 2: x , k Ende der Fälle y",
                "max darunter Bedingungen n , k Ende der Bedingungen",
                "Größe n plus 1 Ende Größe mit k darunter mit Ausrufezeichen darüber",
            ],
        ),
        (
            "es",
            [
                "recuadrado n más 1 fin de recuadrado",
                "2 casos caso 1: x , n caso 2: x , k fin de los casos y",
                "max y debajo condiciones n , k fin de las condiciones",
                "cantidad n más 1 fin de cantidad con k debajo con signo de exclamación encima",
            ],
        ),
        (
            "it",
            [
                "riquadrato n più 1 fine riquadrato",
                "2 casi caso 1: x , n caso 2: x , k fine dei casi y",
                "max con sotto condizioni n , k fine delle condizioni",
                "quantità n più 1 fine quantità con k sotto con punto esclamativo sopra",
            ],
        ),
    ] {
        for (body, reading) in [&boxed, &cases, &conditions, &over].into_iter().zip(readings) {
            assert_eq!(speak(body, language), reading, "{language}: {body}");
        }
    }
    assert_eq!(speak(&cases, "en-GB"), speak(&cases, "en"));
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
        (r"\boxed{x}", "boxed x"),
        (r"\boxed{\cancel{x}}", "boxed crossed out x end box"),
        (r"a=b\tag{1}", "a equals b , label 1"),
        (r"a=b\tag*{A}", "a equals b , label A"),
        (r"a=b\tag{\textbf{1}a}", "a equals b , label 1 a"),
        (r"a=b\tag{}", "a equals b"),
        (r"\begin{align*}a&=b\tag{1}\\c&=d\\&-e\tag{2}\end{align*}", "line 1: a equals b , label 1 line 2: c equals d line 3: minus e , label 2"),
        (r"\begin{align*}a&-b\tag{1}\end{align*}", "a minus b , label 1"),
        (r"\begin{align*}a&=b\\c&=d\end{align*}", "line 1: a equals b line 2: c equals d"),
        (r"\begin{aligned}a&=b\\c&=d\end{aligned}", "line 1: a equals b line 2: c equals d"),
        (r"\begin{split}a&=b\\&=d\end{split}", "line 1: a equals b line 2: equals d"),
        (r"\begin{gathered}a=b\\c=d\end{gathered}", "line 1: a equals b line 2: c equals d"),
        (r"\begin{gather*}a=b\\c=d\end{gather*}", "line 1: a equals b line 2: c equals d"),
        (r"\left\{\begin{aligned}a&=b\\c&=d\end{aligned}\right.", "open brace line 1: a equals b line 2: c equals d"),
        (r"\begin{pmatrix}a&b\\c&d\end{pmatrix}", "open paren table with 2 rows row 1: a , b row 2: c , d close paren"),
        (r"\begin{Bmatrix}a&b\end{Bmatrix}", "open brace table with 1 row row 1: a , b close brace"),
        (r"\begin{array}{rl}a&=b\end{array}", "table with 1 row row 1: a , equals b"),
        (r"y=\begin{cases}x&x>0\\-x&x<0\end{cases}", "y equals 2 cases case 1: x , x is greater than 0 case 2: minus x , x is less than 0"),
        (r"\left\{\begin{array}{ll}x&x>0\\0&\text{otherwise}\end{array}\right.", "2 cases case 1: x , x is greater than 0 case 2: 0 , otherwise"),
        (r"\sum_{\substack{i<n\\j<n}}a", "the sum under conditions i is less than n , j is less than n end conditions a"),
        (r"\overset{!}{=}", "equals with exclamation mark above"),
        (r"\overset{f}{\to}", "goes to with f above"),
        (r"\xrightarrow[g]{f}", "goes to with g below with f above"),
        (r"\overbrace{a+b}^{n}", "quantity a plus b end quantity top brace with n above"),
        (r"\underbrace{a+b}_{n}", "quantity a plus b end quantity bottom brace with n below"),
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
    // Cases, equations and conditions, of many rows and in one another.
    let mo = |text: &str| Node::new("mo").with_text(text);
    let table = |cells: Vec<Node>, rows: usize| {
        let cells = cells.into_iter().map(|content| Node::new("mtd").with_children(vec![content])).collect();
        Node::new("mtable").with_children(vec![Node::new("mtr").with_children(cells); rows])
    };
    let cases = |value: Node, rows: usize| Node::new("mrow").with_children(vec![mo("{"), table(vec![value, mi("n")], rows).with_attribute("columnalign", "left")]);
    let equations = |value: Node, rows: usize| {
        table(vec![Node::new("mrow").with_children(vec![value, mo("="), mi("n")])], rows).with_attribute("displaystyle", "true")
    };
    let conditions = |value: Node, rows: usize| Node::new("munder").with_children(vec![mo("∑"), table(vec![value], rows)]);
    let makes: [(&dyn Fn(Node, usize) -> Node, &str); 3] = [(&cases, "case "), (&equations, "line "), (&conditions, " ,")];
    for (make, word) in makes {
        let long = read(&make(mi("x"), 5 * NODES));
        assert_eq!(long.exceeded_limit, Some(Limit::Nodes), "{word}");
        assert!(long.text.matches(word).count() > NODES / 8 && long.text.split(' ').count() <= 7 * NODES, "{word}");
        let deep = read(&(0..5_000).fold(mi("x"), |inner, _| make(inner, 1)));
        assert_eq!(deep.exceeded_limit, Some(Limit::Depth), "{word}");
    }
    // Many braces that nothing closes, a table after each.
    let braces = cases(mi("x"), 1).children.iter().cycle().take(2 * NODES).cloned().collect();
    assert_eq!(read(&Node::new("mrow").with_children(braces)).exceeded_limit, Some(Limit::Nodes));
    // Labels of many parentheses, in one token and in many.
    let many = "(".repeat(10_000) + "1" + &")".repeat(10_000);
    let labeled = |label: Node| Node::new("mlabeledtr").with_children(vec![label, mi("n")]);
    assert_eq!(read(&labeled(Node::new("mtext").with_text(many.clone()))).text, format!("n , label {}", &many[1..many.len() - 1]));
    let tokens = many.chars().map(|character| Node::new("mtext").with_text(character)).collect();
    assert_eq!(read(&labeled(Node::new("mtd").with_children(tokens))).exceeded_limit, if many.len() > NODES { Some(Limit::Nodes) } else { None });
}
