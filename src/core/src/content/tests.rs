//! What each construction of Content MathML becomes, in a line of text: see `written`.

use std::borrow::Cow;

use super::{Language, presentation};
use crate::limits::{self, Limit};
use crate::mathml::{Node, parse};

/// `node` in a line: {a/b} is a fraction, a_{b}^{c} has scripts, a_[b]^[c] has limits, [a, b; c] is a table,
/// and "·" is an invisible multiplication sign.
fn written(node: &Node) -> String {
    let all = |separator: &str| node.children.iter().map(written).collect::<Vec<_>>().join(separator);
    let child = |index: usize| node.children.get(index).map_or(String::new(), written);
    match node.name.as_str() {
        "mi" | "mn" | "mo" | "mtext" => match node.text.as_str() {
            "\u{2061}" => String::new(),
            "\u{2062}" => "·".into(),
            text => text.replace('\u{A0}', " "),
        },
        "ms" => format!("\"{}\"", node.text.replace('\u{A0}', " ")),
        "math" | "mrow" | "mtd" => all(""),
        "mfrac" => format!("{{{}/{}}}", child(0), child(1)),
        "msub" => format!("{}_{{{}}}", child(0), child(1)),
        "msup" => format!("{}^{{{}}}", child(0), child(1)),
        "msubsup" => format!("{}_{{{}}}^{{{}}}", child(0), child(1), child(2)),
        "munder" => format!("{}_[{}]", child(0), child(1)),
        "mover" if node.attributes.contains_key("accent") => format!("over({}, {})", child(0), child(1)),
        "mover" => format!("{}^[{}]", child(0), child(1)),
        "munderover" => format!("{}_[{}]^[{}]", child(0), child(1), child(2)),
        "msqrt" => format!("√{{{}}}", all("")),
        "mroot" => format!("√[{}]{{{}}}", child(1), child(0)),
        "mtable" => format!("[{}]", all("; ")),
        "mtr" => all(", "),
        "mspace" => " ".into(),
        name => format!("<{name}>{}</{name}>", all("")),
    }
}

/// The markup of `text`, in which a letter or a number alone stands for its `ci` or `cn`, and `(plus a b)` for
/// `<apply><plus/>…`. What begins with `<` is markup itself.
fn markup(text: &str) -> String {
    let mut result = String::new();
    let mut rest = text.trim_start();
    let mut head = false;
    while let Some(first) = rest.chars().next() {
        let length = match first {
            '(' => {
                result += "<apply>";
                head = true;
                rest = rest[1..].trim_start();
                continue;
            }
            ')' => {
                result += "</apply>";
                1
            }
            '<' => {
                let end = rest.find('>').unwrap() + 1;
                result += &rest[..end];
                end
            }
            _ => {
                let end = rest.find([' ', '(', ')', '<', '\n']).unwrap_or(rest.len());
                let word = &rest[..end];
                result += &match word {
                    _ if head && word.chars().nth(1).is_some() => format!("<{word}/>"),
                    _ if word.trim_start_matches('-').starts_with(|c: char| c.is_ascii_digit()) => format!("<cn>{word}</cn>"),
                    _ => format!("<ci>{word}</ci>"),
                };
                end
            }
        };
        head = false;
        rest = rest[length..].trim_start();
    }
    result
}

fn converted(content: &str) -> Node {
    let root = parse(format!("<math>{content}</math>").as_bytes()).unwrap_or_else(|error| panic!("{error:?}: {content}"));
    let result = presentation(&root, Language::Drawn(None));
    assert_eq!(result.exceeded, None, "{content}");
    result.root.into_owned()
}

fn check(cases: &[(&str, &str)]) {
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|(content, expected)| {
            let found = written(&converted(&markup(content)));
            (found != *expected).then(|| format!("{content}\n    found    {found}\n    expected {expected}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{} of {}\n{}", wrong.len(), cases.len(), wrong.join("\n"));
}

/// Cases whose content is markup as it stands.
fn check_markup(cases: &[(&str, &str)]) {
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|(content, expected)| {
            let found = written(&converted(content));
            (found != *expected).then(|| format!("{content}\n    found    {found}\n    expected {expected}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{} of {}\n{}", wrong.len(), cases.len(), wrong.join("\n"));
}

const APPLIED: &str = "http://www.openmath.org/cd/";

#[test]
fn identifiers_and_numbers() {
    check_markup(&[
        ("<ci>x</ci>", "x"),
        ("<ci type='vector'><msub><mi>v</mi><mn>1</mn></msub></ci>", "v_{1}"),
        ("<ci>a<mo>+</mo>b</ci>", "a+b"),
        ("<ci/>", ""),
        ("<csymbol>J</csymbol>", "J"),
        ("<csymbol cd='mine'>K</csymbol>", "K"),
        ("<csymbol definitionURL='http://example.org/x'><msub><mi>J</mi><mn>0</mn></msub></csymbol>", "J_{0}"),
        ("<cn>12.5</cn>", "12.5"),
        ("<cn>-3</cn>", "−3"),
        ("<cn type='integer' base='16'>FF</cn>", "FF_{16}"),
        ("<cn base='16'>FF</cn>", "FF_{16}"),
        ("<cn type='integer' base='10'>12</cn>", "12"),
        ("<cn type='rational'>1<sep/>2</cn>", "{1/2}"),
        ("<cn type='rational'>-1<sep/>2</cn>", "−{1/2}"),
        ("<cn type='e-notation'>2.5<sep/>-7</cn>", "2.5×10^{−7}"),
        ("<cn type='complex-cartesian'>3<sep/>4</cn>", "3+4·i"),
        ("<cn type='complex-cartesian'>3<sep/>-4</cn>", "3−4·i"),
        ("<cn type='complex-cartesian'><cn>3</cn><sep/><cn>-4</cn></cn>", "3−4·i"),
        ("<cn type='complex-polar'>2<sep/>3.1</cn>", "2·e^{i·3.1}"),
        ("<cn type='complex-polar'>2<sep/><mfrac><mi>π</mi><mn>2</mn></mfrac></cn>", "2·e^{i·{π/2}}"),
        ("<cn type='double'>1.5E-4</cn>", "1.5×10^{−4}"),
        ("<cn type='double'>-INF</cn>", "−∞"),
        ("<cn type='hexdouble'>7F800000</cn>", "0x7F800000"),
        ("<cn type='constant'>&#x3C0;</cn>", "π"),
        ("<cn>&#x3C0;</cn>", "π"),
        ("<cn type='real'>1<sep/>2<sep/>3</cn>", "1,2,3"),
        ("<cs>a b</cs>", "\"a b\""),
        ("<cbytes>AQID</cbytes>", ""),
        ("<cerror><csymbol cd='aritherror'>DivisionByZero</csymbol><apply><divide/><ci>x</ci><cn>0</cn></apply></cerror>", "<merror>DivisionByZero: {x/0}</merror>"),
        ("<cerror/>", "<merror></merror>"),
    ]);
}

#[test]
fn arithmetic() {
    check(&[
        ("(plus a b c)", "a+b+c"),
        ("(minus a)", "−a"),
        ("(minus a b)", "a−b"),
        ("(times a b)", "a·b"),
        ("(times 2 3)", "2×3"),
        ("(times 2 x)", "2·x"),
        ("(times x 2)", "x×2"),
        ("(times mass x)", "mass×x"),
        ("(divide a b)", "{a/b}"),
        ("(power x 2)", "x^{2}"),
        ("(root x)", "√{x}"),
        ("(root <degree>2</degree> x)", "√{x}"),
        ("(root <degree>3</degree> x)", "√[3]{x}"),
        ("(abs x)", "|x|"),
        ("(floor x)", "⌊x⌋"),
        ("(ceiling x)", "⌈x⌉"),
        ("(quotient a b)", "⌊a/b⌋"),
        ("(rem a b)", "amodb"),
        ("(factorial n)", "n!"),
        ("(gcd a b)", "gcd(a,b)"),
        ("(lcm a b)", "lcm(a,b)"),
        ("(max a b)", "max{a,b}"),
        ("(min <bvar>x</bvar><condition>(gt x 0)</condition>(power x 2))", "min{x^{2}|x>0}"),
        ("(conjugate z)", "over(z, ¯)"),
        ("(arg z)", "arg(z)"),
        ("(real z)", "ℜ(z)"),
        ("(imaginary z)", "ℑ(z)"),
    ]);
}

#[test]
fn a_function_stands_apart_from_what_is_before_it() {
    let sign = |content: &str| converted(&markup(content)).children[0].children[1].clone();
    let is_apart = |node: Node| node.name == "mspace" || node.attributes.contains_key("rspace");
    for content in ["(times x (cos y))", "(times 2 (sin (times 2 x)))", "(times x (log y))", "(diff <bvar>x</bvar>(sin x))"] {
        assert!(is_apart(sign(content)), "{content}");
    }
    for content in ["(times x y)", "(times 2 (f x))", "(times 2 (plus x y))", "(diff <bvar>x</bvar>(plus x y))"] {
        assert!(!is_apart(sign(content)), "{content}");
    }
}

#[test]
fn parentheses_are_where_the_meaning_needs_them() {
    check(&[
        ("(plus a (minus b c))", "a+b−c"),
        ("(minus a (plus b c))", "a−(b+c)"),
        ("(minus a (minus b c))", "a−(b−c)"),
        ("(minus (minus a b) c)", "a−b−c"),
        ("(plus a (minus b))", "a−b"),
        ("(plus a -3)", "a−3"),
        ("(minus a -3)", "a−(−3)"),
        ("(minus (minus a))", "−(−a)"),
        ("(minus (plus a b))", "−(a+b)"),
        ("(minus (times a b))", "−a·b"),
        ("(times (plus a b) c)", "(a+b)·c"),
        ("(times a (plus b c))", "a·(b+c)"),
        ("(times -2 x)", "−2·x"),
        ("(times x -2)", "x·(−2)"),
        ("(times a (times b c))", "a·b·c"),
        ("(times a (rem b c))", "a·(bmodc)"),
        ("(times (times a b) c)", "a·b·c"),
        ("(times (divide a b) c)", "{a/b}·c"),
        ("(divide (plus a b) (minus c d))", "{a+b/c−d}"),
        ("(power (plus a b) 2)", "(a+b)^{2}"),
        ("(power (power a b) c)", "(a^{b})^{c}"),
        ("(power a (power b c))", "a^{b^{c}}"),
        ("(power (divide a b) 2)", "({a/b})^{2}"),
        ("(power -1 n)", "(−1)^{n}"),
        ("(power (minus x) 2)", "(−x)^{2}"),
        ("(minus (power x 2))", "−x^{2}"),
        ("(power (abs x) 2)", "|x|^{2}"),
        ("(power (f x) 2)", "f(x)^{2}"),
        ("(power (sin x) 2)", "(sinx)^{2}"),
        ("(sin (power x 2))", "sinx^{2}"),
        ("(sin (times 2 x))", "sin(2·x)"),
        ("(sin (plus x y))", "sin(x+y)"),
        ("(sin (cos x))", "sin(cosx)"),
        ("(times (sin x) (cos y))", "sinx·cosy"),
        ("(times (sin x) y)", "(sinx)·y"),
        ("(times 2 (sin x))", "2·sinx"),
        ("(factorial (plus n 1))", "(n+1)!"),
        ("(factorial (factorial n))", "(n!)!"),
        ("(eq (plus a b) (times c d))", "a+b=c·d"),
        ("(eq a b c)", "a=b=c"),
        ("(eq a (eq b c))", "a=(b=c)"),
        ("(and p (or q r))", "p∧(q∨r)"),
        ("(or p (and q r))", "p∨q∧r"),
        ("(and p (and q r))", "p∧q∧r"),
        ("(not p)", "¬p"),
        ("(not (and p q))", "¬(p∧q)"),
        ("(and (not p) q)", "¬p∧q"),
        ("(implies p (implies q r))", "p⇒(q⇒r)"),
        ("(implies (and p q) r)", "p∧q⇒r"),
        ("(union A (intersect B C))", "A∪(B∩C)"),
        ("(in x (union A B))", "x∈A∪B"),
        ("(times a (sum <bvar>i</bvar> (selector x i)))", "a·∑_[i]x_{i}"),
        ("(times (sum <bvar>i</bvar> (selector x i)) a)", "(∑_[i]x_{i})·a"),
        ("(sum <bvar>i</bvar> (plus i 1))", "∑_[i](i+1)"),
        ("(plus (sum <bvar>i</bvar> i) 1)", "∑_[i]i+1"),
        ("(f (plus a b) c)", "f(a+b,c)"),
        ("(<apply><plus/>f g</apply> x)", "(f+g)(x)"),
        ("(<apply><inverse/>f</apply> x)", "f^{−1}(x)"),
        ("(<apply><compose/>f g</apply> x)", "(f∘g)(x)"),
    ]);
}

#[test]
fn relations_logic_and_sets() {
    check(&[
        ("(eq a b)", "a=b"),
        ("(neq a b)", "a≠b"),
        ("(gt a b)", "a>b"),
        ("(lt a b)", "a<b"),
        ("(geq a b)", "a≥b"),
        ("(leq a b)", "a≤b"),
        ("(equivalent a b)", "a≡b"),
        ("(approx a b)", "a≈b"),
        ("(factorof a b)", "a|b"),
        ("(and p q)", "p∧q"),
        ("(or p q)", "p∨q"),
        ("(xor p q)", "pxorq"),
        ("(implies p q)", "p⇒q"),
        ("(forall <bvar>x</bvar> (geq (power x 2) 0))", "∀x.x^{2}≥0"),
        ("(forall <bvar>x</bvar><bvar>y</bvar> (eq x y))", "∀x,y.x=y"),
        ("(forall <bvar>x</bvar><condition>(gt x 0)</condition> (gt (f x) 0))", "∀x>0.f(x)>0"),
        ("(exists <bvar>x</bvar><domainofapplication><integers/></domainofapplication> (eq (f x) 0))", "∃x∈ℤ.f(x)=0"),
        ("(and p (forall <bvar>x</bvar> q))", "p∧∀x.q"),
        ("(and (forall <bvar>x</bvar> q) p)", "(∀x.q)∧p"),
        ("<set>a b c</set>", "{a,b,c}"),
        ("<set/>", "{}"),
        ("<set><bvar>x</bvar><condition>(lt x 5)</condition></set>", "{x|x<5}"),
        ("<set><bvar>x</bvar><condition>(lt x 5)</condition>(power x 2)</set>", "{x^{2}|x<5}"),
        ("<list>a b c</list>", "(a,b,c)"),
        ("(union A B)", "A∪B"),
        ("(union <bvar>L</bvar><domainofapplication>M</domainofapplication>L)", "⋃_[L∈M]L"),
        ("(intersect <bvar>i</bvar><lowlimit>1</lowlimit><uplimit>n</uplimit>(selector S i))", "⋂_[i=1]^[n]S_{i}"),
        ("(in a A)", "a∈A"),
        ("(notin a A)", "a∉A"),
        ("(subset A B)", "A⊆B"),
        ("(prsubset A B)", "A⊂B"),
        ("(notsubset A B)", "A⊈B"),
        ("(notprsubset A B)", "A⊄B"),
        ("(setdiff A B)", "A∖B"),
        ("(card A)", "|A|"),
        ("(cartesianproduct A B)", "A×B"),
    ]);
}

#[test]
fn functions_calculus_and_series() {
    check(&[
        ("(f)", "f()"),
        ("(inverse f)", "f^{−1}"),
        ("(ident x)", "id(x)"),
        ("(domain f)", "domain(f)"),
        ("(codomain f)", "codomain(f)"),
        ("(image f)", "image(f)"),
        ("<interval>a b</interval>", "[a,b]"),
        ("<interval closure='open'>a b</interval>", "(a,b)"),
        ("<interval closure='open-closed'>a b</interval>", "(a,b]"),
        ("<interval closure='closed-open'>a b</interval>", "[a,b)"),
        ("<lambda><bvar>x</bvar>(sin x)</lambda>", "x↦sinx"),
        ("<lambda><bvar>x</bvar><bvar>y</bvar>(plus x y)</lambda>", "(x,y)↦x+y"),
        ("(<lambda><bvar>x</bvar>(plus x 1)</lambda> 2)", "(x↦x+1)(2)"),
        ("<lambda><domainofapplication><integers/></domainofapplication>f</lambda>", "f|_{ℤ}"),
        ("<piecewise><piece>(minus x)(lt x 0)</piece><piece>0(eq x 0)</piece><otherwise>x</otherwise></piecewise>", "{[−x, if x<0; 0, if x=0; x, otherwise]"),
        ("(eq y <piecewise><otherwise>x</otherwise></piecewise>)", "y={[x, otherwise]"),
        ("(int <bvar>x</bvar><lowlimit>0</lowlimit><uplimit>a</uplimit>(f x))", "∫_{0}^{a}f(x) dx"),
        ("(int <bvar>x</bvar><interval>a b</interval>(cos x))", "∫_{a}^{b}cosx dx"),
        ("(int <bvar>x</bvar><condition>(in x D)</condition>(f x))", "∫_{x∈D}f(x) dx"),
        ("(int <domainofapplication>C</domainofapplication>f)", "∫_{C}f"),
        ("(int <bvar>x</bvar>(plus x 1))", "∫(x+1) dx"),
        ("(int f)", "∫f"),
        ("(diff f)", "f^{′}"),
        ("(diff <bvar>x</bvar>(f x))", "{df(x)/dx}"),
        ("(diff <bvar>x</bvar>(sin x))", "{d/dx} sinx"),
        ("(diff <bvar>x</bvar>(plus x 1))", "{d/dx}(x+1)"),
        ("(diff <bvar>x<degree>2</degree></bvar>(f x))", "{d^{2}f(x)/dx^{2}}"),
        ("(diff <bvar>x<degree>n</degree></bvar>(f x))", "{d^{n}f(x)/dx^{n}}"),
        ("(partialdiff <bvar>x</bvar><bvar>y</bvar>(f x y))", "{∂^{2}f(x,y)/∂x∂y}"),
        ("(partialdiff <bvar>x<degree>m</degree></bvar><bvar>y<degree>n</degree></bvar>(f x y))", "{∂^{m+n}f(x,y)/∂x^{m}∂y^{n}}"),
        ("(partialdiff <bvar>x<degree>m</degree></bvar><bvar>y</bvar><degree>k</degree>(f x y))", "{∂^{k}f(x,y)/∂x^{m}∂y}"),
        ("(partialdiff <list>1 1 3</list> f)", "D_{1,1,3}f"),
        ("(divergence E)", "∇⋅E"),
        ("(grad f)", "∇f"),
        ("(curl a)", "∇×a"),
        ("(laplacian f)", "∇^{2}f"),
        ("(sum <bvar>x</bvar><lowlimit>a</lowlimit><uplimit>b</uplimit>(f x))", "∑_[x=a]^[b]f(x)"),
        ("(sum <bvar>x</bvar><condition>(in x B)</condition>(f x))", "∑_[x∈B]f(x)"),
        ("(sum <domainofapplication>B</domainofapplication>f)", "∑_[B]f"),
        ("(product <bvar>x</bvar><lowlimit>a</lowlimit><uplimit>b</uplimit>(f x))", "∏_[x=a]^[b]f(x)"),
        ("(limit <bvar>x</bvar><lowlimit>0</lowlimit>(sin x))", "lim_[x→0]sinx"),
        ("(limit <bvar>x</bvar><condition>(<tendsto type='above'/> x a)</condition>(sin x))", "lim_[x→a^{+}]sinx"),
        ("(tendsto x a)", "x→a"),
        ("(exp x)", "e^{x}"),
        ("(ln a)", "lna"),
        ("(log x)", "logx"),
        ("(log <logbase>3</logbase> x)", "log_{3}x"),
    ]);
    for name in ["sin", "cos", "tan", "sec", "csc", "cot", "sinh", "cosh", "tanh", "sech", "csch", "coth"] {
        check(&[(&format!("({name} x)"), &format!("{name}x")), (&format!("(arc{name} x)"), &format!("arc{name}x"))]);
    }
}

#[test]
fn statistics_linear_algebra_and_constants() {
    check(&[
        ("(mean X)", "⟨X⟩"),
        ("(mean a b)", "⟨a,b⟩"),
        ("(sdev X)", "σ(X)"),
        ("(variance X)", "σ^{2}(X)"),
        ("(median X)", "median(X)"),
        ("(mode X)", "mode(X)"),
        ("(moment <degree>3</degree><momentabout>p</momentabout> X)", "⟨X^{3}⟩_{p}"),
        ("<vector>1 2</vector>", "([1; 2])"),
        ("<matrix><matrixrow>0 1</matrixrow><matrixrow>1 0</matrixrow></matrix>", "([0, 1; 1, 0])"),
        ("<matrix><bvar>i</bvar><bvar>j</bvar><condition>(lt i 5)</condition>(power i j)</matrix>", "[m_{i,j}|m_{i,j}=i^{j};i<5]"),
        ("(determinant A)", "detA"),
        ("(determinant <matrix><matrixrow>a b</matrixrow><matrixrow>c d</matrixrow></matrix>)", "|[a, b; c, d]|"),
        ("(transpose A)", "A^{T}"),
        ("(selector A 1 2)", "A_{1,2}"),
        ("(vectorproduct u v)", "u×v"),
        ("(scalarproduct u v)", "u⋅v"),
        ("(outerproduct u v)", "u⊗v"),
        ("<integers/>", "ℤ"),
        ("<reals/>", "ℝ"),
        ("<rationals/>", "ℚ"),
        ("<naturalnumbers/>", "ℕ"),
        ("<complexes/>", "ℂ"),
        ("<primes/>", "ℙ"),
        ("<exponentiale/>", "e"),
        ("<imaginaryi/>", "i"),
        ("<notanumber/>", "NaN"),
        ("<true/>", "true"),
        ("<false/>", "false"),
        ("<emptyset/>", "∅"),
        ("<pi/>", "π"),
        ("<eulergamma/>", "γ"),
        ("<infinity/>", "∞"),
    ]);
}

/// Strict Content MathML, whose operators are symbols, is drawn as the empty elements are.
#[test]
fn strict_markup_is_drawn_as_the_pragmatic_markup() {
    let s = |cd: &str, name: &str| format!("<csymbol cd='{cd}'>{name}</csymbol>");
    let bound = |body: &str| format!("<bind>{}<bvar><ci>x</ci></bvar>{body}</bind>", s("fns1", "lambda"));
    let cases = [
        (format!("<apply>{}<ci>a</ci><ci>b</ci></apply>", s("arith1", "plus")), "a+b"),
        (format!("<apply><csymbol definitionURL='{APPLIED}arith1#plus'/><ci>a</ci><ci>b</ci></apply>"), "a+b"),
        (format!("<apply>{}<ci>a</ci></apply>", s("arith1", "unary_minus")), "−a"),
        (format!("<apply>{}<ci>x</ci><ci>y</ci><ci>S</ci></apply>", s("set1", "in")), "x,y∈S"),
        ("<apply><semantics><ci>tendsto</ci><annotation-xml encoding='MathML-Content'><tendsto type='above'/></annotation-xml></semantics><ci>x</ci><ci>a</ci></apply>".into(), "x→a^{+}"),
        ("<apply><semantics><ci>f</ci><annotation-xml encoding='MathML-Content'><ci>g</ci></annotation-xml></semantics><ci>x</ci></apply>".into(), "f(x)"),
        (format!("<apply>{}<ci>a</ci><cn>3</cn></apply>", s("arith1", "root")), "√[3]{a}"),
        (format!("<apply>{}<cn>2</cn><ci>a</ci></apply>", s("transc1", "log")), "log_{2}a"),
        (format!("<apply>{}<cn>1</cn><ci>v</ci></apply>", s("linalg1", "vector_selector")), "v_{1}"),
        (format!("<apply>{}<cn>1</cn><cn>2</cn></apply>", s("nums1", "rational")), "{1/2}"),
        (format!("<apply>{}<cn>16</cn><cs>FF</cs></apply>", s("nums1", "based_integer")), "FF_{16}"),
        (format!("<apply>{}<apply>{}<ci>a</ci><ci>b</ci></apply>{}</apply>", s("calculus1", "defint"), s("interval1", "interval"), bound("<ci>x</ci>")), "∫_{a}^{b}x dx"),
        (format!("<apply>{}<apply>{}<cn>1</cn><ci>n</ci></apply>{}</apply>", s("arith1", "sum"), s("interval1", "integer_interval"), bound("<ci>x</ci>")), "∑_[x=1]^[n]x"),
        (format!("<apply><apply>{}{}</apply><ci>x</ci></apply>", s("calculus1", "diff"), bound("<apply><ci>f</ci><ci>x</ci></apply>")), "{df(x)/dx}"),
        (format!("<apply>{}<cn>2</cn>{}</apply>", s("calculus1", "nthdiff"), bound("<apply><ci>f</ci><ci>x</ci></apply>")), "{d^{2}f(x)/dx^{2}}"),
        (format!("<apply>{}<cn>0</cn>{}{}</apply>", s("limit1", "limit"), s("limit1", "above"), bound("<apply><ci>f</ci><ci>x</ci></apply>")), "lim_[x→0^{+}]f(x)"),
        (format!("<bind>{}<bvar><ci>x</ci></bvar><ci>p</ci></bind>", s("quant1", "forall")), "∀x.p"),
        (format!("<apply>{}<ci>A</ci>{}</apply>", s("set1", "suchthat"), bound("<apply><gt/><ci>x</ci><cn>0</cn></apply>")), "{x∈A|x>0}"),
        (format!("<apply>{}{}<ci>A</ci></apply>", s("set1", "map"), bound("<apply><ci>f</ci><ci>x</ci></apply>")), "{f(x)|x∈A}"),
        (format!("<apply>{}<ci>a</ci></apply>", s("minmax1", "max")), "max(a)"),
        (format!("<apply>{}<apply>{}<ci>a</ci><ci>b</ci></apply></apply>", s("minmax1", "max"), s("set1", "set")), "max{a,b}"),
        (format!("<apply>{}<lt/><list><ci>a</ci><ci>b</ci><ci>c</ci></list></apply>", s("fns2", "predicate_on_list")), "a<b<c"),
        (format!("<apply>{}<apply>{}<reals/>{}</apply>{}</apply>", s("arith1", "sum"), s("set1", "suchthat"), bound("<apply><gt/><ci>x</ci><cn>0</cn></apply>"), bound("<ci>x</ci>")), "∑_[x∈ℝ,x>0]x"),
        (format!("<apply>{}<list><cn>2</cn></list><apply><plus/><cn>2</cn><cn>0</cn></apply>{}</apply>", s("calculus1", "partialdiffdegree"), bound("<apply><ci>f</ci><ci>x</ci></apply>")), "{∂^{2}f(x)/∂x^{2}}"),
        (format!("<bind><ci>B</ci><bvar><ci>x</ci></bvar><ci>s</ci></bind>"), "Bx.s"),
        (s("setname1", "Z"), "ℤ"),
    ];
    check_markup(&cases.iter().map(|(content, expected)| (content.as_str(), *expected)).collect::<Vec<_>>());
}

/// An operator that has not what it takes is a function of what it has, and nothing written is lost.
#[test]
fn bad_children_are_drawn_all_the_same() {
    check(&[
        ("<apply/>", ""),
        ("<bind/>", ""),
        ("<plus/>", "+"),
        ("<apply><plus/></apply>", "+"),
        ("(plus a)", "+(a)"),
        ("(divide a)", "÷(a)"),
        ("(divide a b c)", "÷(a,b,c)"),
        ("(power x)", "power(x)"),
        ("(factorial a b)", "factorial(a,b)"),
        ("(sin)", "sin"),
        ("(sin a b)", "sin(a,b)"),
        ("(sum)", "∑"),
        ("(int)", "∫"),
        ("(diff)", "d"),
        ("(diff a b)", "d(a,b)"),
        ("(limit)", "lim"),
        ("(forall)", "∀"),
        ("(forall a)", "∀a"),
        ("(log)", "log"),
        ("(moment)", "moment"),
        ("(determinant)", "det"),
        ("<lambda/>", ""),
        ("<interval>a</interval>", "[a]"),
        ("<matrix>a b</matrix>", "([a; b])"),
        ("<matrix/>", "([])"),
        ("<vector/>", "([])"),
        ("<piecewise/>", "{[]"),
        ("<piecewise>a<piece>b</piece></piecewise>", "{[a; b]"),
        ("<degree>n</degree>", "n"),
        ("<bvar>x</bvar>", "x"),
        ("<condition/>", ""),
        ("(plus a <degree>n</degree>)", "a+n"),
        ("(plus <bvar>x</bvar><lowlimit>1</lowlimit>)", "∑_[x=1]"),
        ("<sep/>", ""),
        ("(<pi/> x)", "π(x)"),
        ("(<cn>2</cn> x)", "2(x)"),
    ]);
}

#[test]
fn presentation_and_content_mix() {
    check_markup(&[
        ("<mfrac><apply><plus/><ci>a</ci><ci>b</ci></apply><mn>2</mn></mfrac>", "{a+b/2}"),
        ("<apply><times/><mrow><mi>a</mi><mo>+</mo><mi>b</mi></mrow><ci>c</ci></apply>", "(a+b)·c"),
        ("<apply><times/><mrow><mo>(</mo><mi>a</mi><mo>)</mo></mrow><ci>c</ci></apply>", "(a)·c"),
        ("<apply><times/><mrow><mo>(</mo><mi>a</mi><mo>)</mo><mo>+</mo><mo>(</mo><mi>b</mi><mo>)</mo></mrow><ci>c</ci></apply>", "((a)+(b))·c"),
        ("<apply><times/><ci><mrow><mi>a</mi><mo>+</mo><mi>b</mi></mrow></ci><ci>c</ci></apply>", "a+b·c"),
        ("<apply><power/><msup><mi>a</mi><mn>2</mn></msup><cn>3</cn></apply>", "(a^{2})^{3}"),
        ("<semantics><ci>x</ci><annotation encoding='TeX'>x</annotation></semantics>", "x"),
        ("<ci>a</ci><semantics><ci>x</ci><annotation-xml encoding='MathML-Presentation'><mi>y</mi></annotation-xml></semantics>", "ay"),
        ("<ci>a</ci><semantics><mi>x</mi><annotation-xml encoding='MathML-Content'><ci>y</ci></annotation-xml></semantics>", "ax"),
        ("<apply><semantics><plus/><annotation>x</annotation></semantics><ci>a</ci><ci>b</ci></apply>", "a+b"),
        ("<apply><fn><ci>f</ci></fn><ci>a</ci></apply>", "f(a)"),
        ("<reln><eq/><ci>a</ci><ci>b</ci></reln>", "a=b"),
        ("<declare><ci>f</ci></declare><ci>a</ci>", "a"),
    ]);
    // An unknown element stays, for layout to name.
    let tree = converted("<apply><plus/><foo/><ci>a</ci></apply>");
    assert_eq!(written(&tree), "<foo></foo>+a");
}

#[test]
fn ids_links_and_colors_go_to_what_is_drawn() {
    fn find<'a>(node: &'a Node, id: &str) -> Vec<&'a Node> {
        let own = (node.attributes.get("id").map(String::as_str) == Some(id)).then_some(node);
        own.into_iter().chain(node.children.iter().flat_map(|child| find(child, id))).collect()
    }
    let tree = converted(
        "<apply id='sum' href='#there' mathcolor='red'><plus id='sign'/><ci id='a' mathbackground='blue'>a</ci><apply id='product'><times/><ci>b</ci><ci>c</ci></apply></apply>",
    );
    for (id, expected) in [("sum", "a+b·c"), ("sign", "+"), ("a", "a"), ("product", "b·c")] {
        let found = find(&tree, id);
        assert_eq!(found.iter().map(|node| written(node)).collect::<Vec<_>>(), [expected], "{id}");
    }
    assert_eq!(find(&tree, "sum")[0].attributes["href"], "#there");
    assert_eq!(find(&tree, "sum")[0].attributes["mathcolor"], "red");
    assert_eq!(find(&tree, "a")[0].attributes["mathbackground"], "blue");
    // A sign that is repeated has its id once, and its color each time.
    let tree = converted("<apply><plus id='sign' mathcolor='red'/><ci>a</ci><ci>b</ci><ci>c</ci></apply>");
    assert_eq!(find(&tree, "sign").len(), 1);
    let sum = &tree.children[0].children;
    assert!([1, 3].iter().all(|&index| sum[index].text == "+" && sum[index].attributes["mathcolor"] == "red"));
    // Parentheses are not a part of what is in them.
    let tree = converted("<apply><times/><apply id='sum'><plus/><ci>a</ci><ci>b</ci></apply><ci>c</ci></apply>");
    assert_eq!(written(find(&tree, "sum")[0]), "a+b");
    // A name's own markup may have an id too.
    let tree = converted("<ci id='outer'><mi id='inner'>x</mi></ci>");
    assert_eq!((written(find(&tree, "outer")[0]), written(find(&tree, "inner")[0])), ("x".into(), "x".into()));
}

#[test]
fn what_is_shared_is_drawn_where_it_is_shared() {
    check_markup(&[
        ("<apply><plus/><apply id='t'><times/><ci>a</ci><ci>b</ci></apply><share href='#t'/></apply>", "a·b+a·b"),
        ("<apply><minus/><ci>x</ci><share src='#t'/></apply><apply id='t'><minus/><ci>a</ci><ci>b</ci></apply>", "x−(a−b)a−b"),
        // One that is not here, and one that is around the `share`.
        ("<apply><plus/><ci>a</ci><share href='other.xml#t'/></apply>", "a+other.xml#t"),
        ("<apply id='t'><plus/><ci>a</ci><share href='#t'/></apply>", "a+#t"),
        ("<apply><plus/><apply id='s'><f/><share href='#t'/></apply><apply id='t'><ci>g</ci><share href='#s'/></apply></apply>", "<f></f>(g(#s))+g(<f></f>(#t))"),
        ("<share/>", ""),
    ]);
    let tree = converted("<apply><plus/><ci id='t'>a</ci><share id='s' href='#t'/></apply>");
    let mut ids = Vec::new();
    let mut pending = vec![&tree];
    while let Some(node) = pending.pop() {
        ids.extend(node.attributes.get("id").cloned());
        assert!(!node.attributes.contains_key("href"));
        pending.extend(&node.children);
    }
    ids.sort();
    assert_eq!(ids, ["s", "t"]);
}

fn count(root: &Node) -> usize {
    let (mut count, mut pending) = (0, vec![root]);
    while let Some(node) = pending.pop() {
        count += 1;
        pending.extend(&node.children);
    }
    count
}

#[test]
fn untrusted_markup_is_bounded() {
    // Each level draws the one before it twice.
    let doubled: String = (1..40).map(|n| format!("<apply id='n{n}'><plus/><share href='#n{0}'/><share href='#n{0}'/></apply>", n - 1)).collect();
    let root = parse(format!("<math><ci id='n0'>x</ci>{doubled}</math>").as_bytes()).unwrap();
    let result = presentation(&root, Language::Drawn(None));
    assert_eq!(result.exceeded, Some(Limit::Nodes));
    assert!(count(&result.root) < 40 * limits::NODES, "{}", count(&result.root));
    // As much text again and again.
    let long = "x".repeat(limits::TEXT_LENGTH);
    let root = parse(format!("<math><ci id='t'>{long}</ci>{}</math>", "<share href='#t'/>".repeat(1000)).as_bytes()).unwrap();
    assert_eq!(presentation(&root, Language::Drawn(None)).exceeded, Some(Limit::MarkupBytes));
    // Many names in many sets.
    let many = |name: &str, count: usize| (0..count).map(|_| Node::new(name).with_children(vec![Node::new("ci").with_text("x")])).collect::<Vec<_>>();
    let product = [vec![Node::new("sum")], many("bvar", 4_000), many("domainofapplication", 4_000)].concat();
    assert_eq!(presentation(&Node::new("apply").with_children(product), Language::Drawn(None)).exceeded, Some(Limit::Nodes));
    // Deep markup, and as wide as is allowed.
    let nested = |levels: usize| (0..levels).fold(Node::new("ci").with_text("x"), |inner, _| Node::new("apply").with_children(vec![Node::new("minus"), inner]));
    assert_eq!(presentation(&nested(limits::DEPTH / 2), Language::Drawn(None)).exceeded, None);
    assert_eq!(presentation(&nested(100_000), Language::Drawn(None)).exceeded, Some(Limit::Depth));
    let wide = Node::new("apply").with_children(std::iter::once(Node::new("plus")).chain((2..limits::NODES).map(|_| Node::new("ci").with_text("x"))).collect());
    assert_eq!(presentation(&wide, Language::Drawn(None)).exceeded, None);
}

/// Any operator with any children, in any place, becomes a tree and nothing worse.
#[test]
fn every_element_takes_anything() {
    let names: Vec<&str> = super::CONTENT.iter().copied().chain(["matrix", "matrixrow", "max", "mean", "min", "minus", "moment", "momentabout"]).collect();
    let part = |name: &str| Node::new(name).with_text("x").with_children(vec![Node::new("ci").with_text("y"), Node::new("degree")]);
    // Each pair of names with one of the 20 pairs of a last child and what holds them all, in turn.
    let thirds = ["ci", "bvar", "lambda", "interval", "condition"];
    for (row, first) in names.iter().enumerate() {
        for (column, second) in names.iter().enumerate() {
            let turn = row + column;
            let (third, outer) = (thirds[turn % 5], ["apply", "bind", "cn", first][turn % 4]);
            presentation(&Node::new(outer).with_children(vec![Node::new(*first), part(second), part(third)]), Language::Drawn(None));
        }
    }
}

#[test]
fn a_tree_without_content_is_lent_back() {
    for body in [
        "<mi>x</mi><mo>+</mo><mfrac><mn>1</mn><mn>2</mn></mfrac>",
        "<semantics><mi>x</mi><annotation-xml encoding='MathML-Content'><ci>x</ci></annotation-xml></semantics>",
        "<semantics><ci>x</ci><annotation-xml encoding='MathML-Presentation'><mi>x</mi></annotation-xml></semantics>",
        "<foo/>",
    ] {
        let root = parse(format!("<math>{body}</math>").as_bytes()).unwrap();
        assert!(matches!(presentation(&root, Language::Drawn(None)).root, Cow::Borrowed(_)), "{body}");
    }
}

/// What says the language of a case: the elements around it where it is written, through wrappers and in a `share`.
#[test]
fn the_nearest_language_counts_for_each_case() {
    let case = "<otherwise>1</otherwise>";
    for (content, locale, expected) in [
        (format!("<piecewise>{case}</piecewise>"), None, "{[1, otherwise]"),
        (format!("<piecewise>{case}</piecewise>"), Some("fr_CA"), "{[1, sinon]"),
        (format!("<piecewise><semantics xml:lang='it'>{case}</semantics>{case}</piecewise>"), Some("fr"), "{[1, altrimenti; 1, sinon]"),
        (format!("<apply xml:lang='de'><plus/><ci>x</ci><piecewise>{case}</piecewise></apply>"), None, "x+{[1, sonst]"),
        (format!("<apply><eq/><piecewise id='p' xml:lang='es'>{case}</piecewise><share href='#p' xml:lang='de'/></apply>"), None, "({[1, en caso contrario])={[1, en caso contrario]"),
        ("<mrow xml:lang='fr'><otherwise xml:lang='it'>1</otherwise><otherwise>1</otherwise></mrow>".into(), None, "1altrimenti1sinon"),
        (format!("<set><condition xml:lang='fr'><piecewise>{case}</piecewise></condition></set>"), None, "{{[1, sinon]}"),
    ] {
        let markup = markup(&content);
        let root = parse(format!("<math>{markup}</math>").as_bytes()).unwrap();
        assert_eq!(written(&presentation(&root, Language::Drawn(locale)).root), expected, "{content}");
        // A reading is in one language.
        assert!(!written(&presentation(&root, Language::Spoken("en")).root).contains("sinon"), "{content}");
    }
}

/// The operator's own tag wins even in an application. Identifiers, unknown symbols and signs keep their spelling.
#[test]
fn content_names_use_the_language_of_the_operator() {
    for (body, expected) in [
        ("<true/><false/><apply><median/><ci>X</ci></apply>", "vraifauxmédiane(X)"),
        ("<apply lang='es'><mode lang='de'/><ci>median</ci></apply><true lang='de'/>", "Modalwert(median)wahr"),
        ("<apply xml:lang='de'><domain/><ci>f</ci></apply><codomain xml:lang='it'/><image lang='es'/>", "Definitionsbereich(f)codominioimagen"),
        ("<apply><csymbol cd='fns1' xml:lang='de'>range</csymbol><ci>f</ci></apply>", "Zielmenge(f)"),
        ("<apply><semantics lang='de'><csymbol cd='s_data1'>mode</csymbol></semantics><ci>X</ci></apply>", "Modalwert(X)"),
        ("<apply><gcd xml:lang='es'/><bvar><ci>n</ci></bvar><ci>n</ci></apply>", "mcd{n|n}"),
        ("<mrow lang='es'><true id='x'/><share href='#x' lang='it'/><false lang=''/></mrow>", "verdaderoverdaderofaux"),
        ("<mi>true</mi><ci>mode</ci><csymbol cd='other'>domain</csymbol><sin/><log/><notanumber/>", "truemodedomainsinlogNaN"),
    ] {
        let root = parse(format!("<math>{body}</math>").as_bytes()).unwrap();
        assert_eq!(written(&presentation(&root, Language::Drawn(Some("fr-CA"))).root), expected, "{body}");
    }
}
