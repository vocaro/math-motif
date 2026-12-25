//! Readings against the Swift engine's (`tests/fixtures/core/swift-speech.jsonl`; see doc/developer-guide.md#rust-core), and what the fixture cannot show: language selection, a host's
//! vocabulary, and the bounds. Some formulas and readings in the fixture are adapted from MathCAT (MIT)
//! and Speech Rule Engine (Apache-2.0); see doc/licenses/THIRD_PARTY_NOTICES.md.

use std::sync::Arc;

use math_motif::layout::{CarryLocation, LongDivision, StackAlignment, TEXT_LENGTH};
use math_motif::limits::{DEPTH, NODES};
use math_motif::mathml::{Node, parse};
use math_motif::speech::{Accents, Catalog, English, French, ScriptPosition, SpatialWords, Symbols, Vocabulary, read};
use serde_json::Value;

mod common;

fn tree(value: &Value) -> Node {
    let mut node = Node::new(value["name"].as_str().unwrap()).with_text(value["text"].as_str().unwrap_or(""));
    for (name, value) in value["attributes"].as_object().into_iter().flatten() {
        node.attributes.insert(name.clone(), value.as_str().unwrap().to_string());
    }
    node.children = value["children"].as_array().into_iter().flatten().map(tree).collect();
    node
}

fn speak(body: &str, locale: &str) -> String {
    read(&parse(format!("<math>{body}</math>").as_bytes()).unwrap(), locale, Catalog::standard()).text
}

fn token(name: &str, text: impl Into<String>) -> Node {
    Node::new(name).with_text(text)
}

fn english(node: &Node) -> String {
    read(node, "en", Catalog::standard()).text
}

fn nested(levels: usize, name: &str) -> Node {
    (0..levels).fold(token("mi", "x"), |inner, _| Node::new(name).with_children(vec![inner]))
}

#[test]
fn readings_match_swift() {
    let fixture = std::fs::read_to_string(common::repository().join("tests/fixtures/core/swift-speech.jsonl")).unwrap();
    let mut different = Vec::new();
    let mut count = 0;
    for line in fixture.lines() {
        let mut reader = serde_json::Deserializer::from_str(line);
        reader.disable_recursion_limit();
        let case = <Value as serde::Deserialize>::deserialize(&mut reader).unwrap();
        let root = tree(&case["tree"]);
        for (language, theirs) in case["readings"].as_object().unwrap() {
            count += 1;
            let reading = read(&root, language, Catalog::standard());
            assert_eq!(&reading.language, language);
            if reading.text != theirs.as_str().unwrap() {
                different.push(format!("[{language}] {}\n  ours:   {}\n  theirs: {theirs}", case["tree"], reading.text));
            }
        }
    }
    assert!(count > 1_000, "{count} readings");
    assert!(different.is_empty(), "{} differ:\n{}", different.len(), different.join("\n"));
}

#[test]
fn the_message_of_a_tooltip_or_status_line_is_not_read() {
    let action = |kind: &str| speak(&format!("<maction actiontype='{kind}' selection='2'><mi>a</mi><mi>b</mi></maction>"), "en");
    assert_eq!([action("tooltip"), action("statusline"), action("toggle")], ["a", "a", "b"]);
}

/// Content MathML is read as its presentation annotation, and every element of Presentation MathML as
/// itself, whatever annotation it has.
#[test]
fn a_presentation_annotation_stands_for_content_markup() {
    let annotated = |child: &str| speak(&format!("<semantics>{child}<annotation>t</annotation><annotation-xml encoding='MathML-Presentation'><mi>a</mi></annotation-xml></semantics>"), "en");
    assert_eq!(annotated("<ci>y</ci>"), "a");
    let table: Value = serde_json::from_str(include_str!("../../../tests/fixtures/core/mathml3-attributes.json")).unwrap();
    for element in table["elements"].as_array().unwrap() {
        assert_ne!(annotated(&format!("<{}/>", element.as_str().unwrap())), "a", "{element}");
    }
}

/// An equation with a number is no table, and its number follows it.
#[test]
fn the_label_of_a_single_equation_is_read_after_it() {
    let labeled = |rows: &str| speak(&format!("<mtable>{rows}</mtable>"), "en");
    let row = "<mlabeledtr><mtd><mtext>(1)</mtext></mtd><mtd><mi>a</mi><mo>=</mo><mi>b</mi></mtd></mlabeledtr>";
    assert_eq!(labeled(row), format!("{} , (1)", speak("<mi>a</mi><mo>=</mo><mi>b</mi>", "en")));
    let table = labeled(&row.repeat(2));
    assert!(table.contains("2 rows") && table.contains("row 2"), "{table}");
}

#[test]
fn locales_select_the_variant_then_the_language_then_english() {
    let node = token("mi", "x");
    let selected = |locale: &str| read(&node, locale, Catalog::standard()).language;
    for (locale, language) in [
        ("en-GB", "en-GB"), ("en_GB", "en-GB"), ("EN-gb", "en-GB"), ("eng-GB", "en-GB"), ("en-GB-u-nu-latn", "en-GB"),
        ("en_GB@calendar=gregorian", "en-GB"), ("en-AU", "en"), ("en-Latn-GB", "en"), ("en-GB-oxendict", "en"), ("fr-CA", "fr"),
        ("fra", "fr"), ("de_DE", "de"), ("deu-AT", "de"), ("de-DE-1996", "de"), ("es-419", "es"), ("spa", "es"), ("it-x-private", "it"),
        ("ja-JP", "en"), ("", "en"), ("C", "en"), ("fr--CA", "en"), ("fr-CA-", "en"), ("fr-1996-1996", "en"), ("français", "en"),
    ] {
        assert_eq!(selected(locale), language, "{locale:?}");
    }
    assert_eq!(Catalog::standard().languages().collect::<Vec<_>>(), ["en", "fr", "de", "es", "it", "en-GB"]);
}

/// A vocabulary that marks every phrase and borrows no word, in `qaa`, a private-use language.
struct Marked {
    language: &'static str,
    symbols: Symbols,
    spatial: SpatialWords,
}

impl Marked {
    fn new(language: &'static str) -> Self {
        let mut symbols = English::General.symbols().clone();
        symbols.plus = "PLUS".into();
        symbols.minus = "MINUS".into();
        let mut spatial = English::General.spatial().clone();
        spatial.column = "COLUMN".into();
        Marked { language, symbols, spatial }
    }
}

impl Vocabulary for Marked {
    fn language(&self) -> &str { self.language }
    fn symbols(&self) -> &Symbols { &self.symbols }
    fn accents(&self) -> &Accents { French.accents() }
    fn spatial(&self) -> &SpatialWords { &self.spatial }
    fn ordinal(&self, index: &str) -> Option<&str> { (index == "4").then_some("FOURTH") }
    fn phrase(&self, parts: &[&str]) -> String { parts.iter().filter(|part| !part.is_empty()).copied().collect::<Vec<_>>().join("|") }
    fn ordinal_root(&self, radicand: &str, ordinal: &str) -> String { format!("ordinal[{ordinal};{radicand}]") }
    fn fraction(&self, numerator: &str, denominator: &str, simple: bool) -> String { format!("fraction[{numerator};{denominator};{simple}]") }
    fn squared(&self, base: &str) -> String { format!("squared[{base}]") }
    fn cubed(&self, base: &str) -> String { format!("cubed[{base}]") }
    fn primed(&self, base: &str, count: usize) -> String { format!("primed[{base};{count}]") }
    fn power(&self, base: &str, exponent: &str, simple: bool) -> String { format!("power[{base};{exponent};{simple}]") }
    fn subscripted(&self, base: &str, script: &str) -> String { format!("sub[{base};{script}]") }
    fn square_root(&self, radicand: &str, closed: bool) -> String { format!("sqrt[{radicand};{closed}]") }
    fn cube_root(&self, radicand: &str) -> String { format!("cbrt[{radicand}]") }
    fn root(&self, radicand: &str, index: &str) -> String { format!("root[{radicand};{index}]") }
    fn under(&self, base: &str, script: &str) -> String { format!("under[{base};{script}]") }
    fn over(&self, base: &str, script: &str) -> String { format!("over[{base};{script}]") }
    fn limits(&self, base: &str, lower: &str, upper: &str) -> String { format!("limits[{base};{lower};{upper}]") }
    fn script(&self, script: &str, position: ScriptPosition, simple: bool) -> String { format!("script[{script};{position:?};{simple}]") }
    fn table(&self, rows: usize) -> String { format!("table[{rows}]") }
    fn row(&self, number: usize) -> String { format!("row[{number}]") }
    fn stack(&self, rows: usize) -> String { format!("stack[{rows}]") }
    fn end_stack(&self) -> &str { "END" }
    fn line(&self) -> &str { "LINE" }
    fn carries(&self, carries: &str) -> String { format!("carries[{carries}]") }
    fn blank(&self) -> &str { "BLANK" }
    fn crossed_out(&self, carry: &str) -> String { format!("crossed[{carry}]") }
    fn long_division(&self, rows: usize) -> String { format!("division[{rows}]") }
    fn divisor(&self, divisor: &str) -> String { format!("divisor[{divisor}]") }
    fn dividend(&self, dividend: &str) -> String { format!("dividend[{dividend}]") }
    fn result(&self, result: &str) -> String { format!("result[{result}]") }
    fn end_long_division(&self) -> &str { "END" }
}

#[test]
fn a_host_adds_vocabularies_to_a_catalog() {
    let mut nameless = Marked::new("qab");
    nameless.symbols.or = "".into();
    let mut placeless = Marked::new("qac");
    placeless.spatial.frames[9] = "".into();
    let mut later = Marked::new("QAA");
    later.symbols.plus = "wrong".into();
    let vocabularies = [Marked::new("qaa"), Marked::new("QAA_latn_zz"), later, Marked::new("bad--tag"), nameless, placeless];
    let catalog = Catalog::new(vocabularies.map(|words| Arc::new(words) as Arc<dyn Vocabulary>));
    assert_eq!(catalog.languages().collect::<Vec<_>>(), ["qaa", "qaa-Latn-ZZ", "en", "fr", "de", "es", "it", "en-GB"]);
    let speak = |body: &str, locale: &str| {
        let reading = read(&parse(format!("<math>{body}</math>").as_bytes()).unwrap(), locale, &catalog);
        (reading.text, reading.language)
    };
    for (locale, language) in [("qaa-Latn-ZZ", "qaa-Latn-ZZ"), ("qaa-ZZ", "qaa"), ("qab", "en"), ("qac", "en"), ("bad", "en")] {
        assert_eq!(speak("<mi>x</mi>", locale).1, language, "{locale}");
    }
    for (body, reading) in [
        ("<msup><mi>x</mi><mn>2</mn></msup><mo>+</mo><mtext>plus</mtext>", "squared[x]|PLUS|plus"),
        ("<msqrt><mfrac><mi>x</mi><mrow><mi>a</mi><mo>-</mo><mi>b</mi></mrow></mfrac></msqrt>", "sqrt[fraction[x;a|MINUS|b;false];true]"),
        ("<msup><mi>x</mi><mo>′″</mo></msup>", "primed[x;3]"),
        ("<mroot><mi>x</mi><mn>4</mn></mroot><mroot><mi>x</mi><mn>6</mn></mroot>", "ordinal[FOURTH;x]|root[x;6]"),
        ("<mover><mi>x</mi><mo>→</mo></mover><munder><mi>x</mi><mo>˙</mo></munder>", "vecteur x|x under[;point]"),
        ("<mmultiscripts><mi>C</mi><mi>k</mi><none/><mprescripts/><none/><mrow><mi>n</mi><mi>m</mi></mrow></mmultiscripts>", "C|script[k;RightSubscript;true]|script[n|m;LeftSuperscript;false]"),
        ("<mstack><mscarries crossout='verticalstrike'><mn>1</mn></mscarries><mn>2</mn><msline length='1'/></mstack>",
         "stack[1]|alignment|decimal point|carries[COLUMN|MINUS|1:|above|crossed[one]|vertical strike]|row[1]|COLUMN|MINUS|1:|two|LINE|COLUMN|MINUS|1:|COLUMN|MINUS|1:|END"),
    ] {
        assert_eq!(speak(body, "qaa").0, reading, "{body}");
    }
    // Nothing is registered beyond the catalog.
    assert_eq!(read(&token("mo", "+"), "qaa", Catalog::standard()).text, "plus");
}

#[test]
fn canonical_equivalents_read_alike() {
    for (composed, decomposed) in [("≠", "=\u{338}"), ("∉", "∈\u{338}"), ("·", "\u{387}")] {
        let reading = speak(&format!("<mo>{composed}</mo>"), "en");
        assert_ne!(reading, composed);
        assert_eq!(speak(&format!("<mo>{decomposed}</mo>"), "en"), reading);
    }
    assert_eq!(speak("<msqrt><mi>e\u{301}</mi></msqrt>", "fr"), "racine carrée d'e\u{301}");
    assert_eq!(speak("<msqrt><mi>onzie\u{300}me</mi></msqrt>", "fr"), "racine carrée de onzie\u{300}me");
}

/// A stack names the digits of any script, as Swift's `Character.wholeNumberValue` finds them.
#[test]
fn stacks_spell_digits_of_every_script() {
    let digits = |text: &str| {
        let reading = speak(&format!("<mstack stackalign='left'><mn>{text}</mn></mstack>"), "en");
        reading.split("row 1: ").nth(1).unwrap().strip_suffix(" end stack").unwrap().to_string()
    };
    assert_eq!(digits("٣९𝟘"), "column 0: three column 1: nine column 2: zero");
    assert_eq!(digits("²④三"), "column 0: two column 1: four column 2: three");
    assert_eq!(digits("½十7\u{20E3}"), "column 0: ½ column 1: 十 column 2: 7\u{20E3}");
}

#[test]
fn readings_stop_at_the_bounds() {
    let (x, last, past) = (token("mi", "x"), token("mi", "last"), token("mi", "past"));
    for name in ["none", "mprescripts"] {
        // math, mmultiscripts, its base, the silent children, then the last node allowed.
        let mut children = vec![x.clone()];
        children.resize(NODES - 3, Node::new(name));
        let scripts = Node::new("mmultiscripts").with_children(children);
        assert_eq!(english(&Node::new("math").with_children(vec![scripts, last.clone(), past.clone()])), "x last", "{name}");
    }
    for (extra, reading) in [(0, "x right subscript x"), (1, "x")] {
        let scripts = Node::new("mmultiscripts").with_children(vec![x.clone(), nested(DEPTH - 3 + extra, "mrow"), Node::new("none")]);
        assert_eq!(english(&Node::new("math").with_children(vec![scripts])), reading);
    }
    // 𝑥 is two UTF-16 units, and the base took one.
    for (text, fits) in [("a".repeat(TEXT_LENGTH - 1), true), ("𝑥".repeat(TEXT_LENGTH / 2 - 1), true), ("a".repeat(TEXT_LENGTH), false)] {
        let scripts = Node::new("mmultiscripts").with_children(vec![x.clone(), token("mi", text.clone()), past.clone()]);
        assert_eq!(english(&scripts), if fits { format!("x right subscript {text}") } else { "x".to_string() });
    }
    let stack = |children: Vec<Node>| english(&Node::new("mstack").with_children(children));
    assert!(!stack(vec![nested(10_000, "msgroup")]).contains('x'));
    assert!(!stack(vec![token("mn", "9".repeat(TEXT_LENGTH + 1)), token("mn", "1")]).contains("one"));
    assert!(stack(vec![token("mn", "1"); 3 * NODES]).len() < 100 * NODES);
    for name in ["mtable", "mmultiscripts", "mfenced", "mrow", "msqrt", "mtr", "mstack", "mscarries", "mlongdiv"] {
        let many = Node::new(name).with_children(vec![x.clone(); 5 * NODES]);
        assert!(english(&many).split(' ').count() <= 7 * NODES, "{name}");
        assert!(english(&Node::new("mtable").with_children(vec![many])).split(' ').count() <= 7 * NODES, "{name}");
    }
    let glyph = Node::new("mglyph").with_attribute("alt", "a".repeat(1_000));
    let fence = Node::new("mfenced").with_attribute("open", "a".repeat(1_000)).with_attribute("separators", "a".repeat(1_000));
    for many in [Node::new("mi").with_children(vec![glyph.clone(); 5_000]), Node::new("math").with_children(vec![glyph; 5_000]), Node::new("math").with_children(vec![fence; 5_000])] {
        assert!(english(&many).len() <= TEXT_LENGTH + 2_000);
    }
}

/// Every element that nests, to the bound on depth, on a stack of 64 KB: the reading goes on
/// elsewhere and is whole.
#[test]
fn deep_trees_are_read_on_small_stacks() {
    for name in ["mrow", "msqrt", "mfrac", "msup", "mover", "munderover", "mmultiscripts", "mtable", "mfenced", "mstack", "msgroup", "mscarries", "mscarry", "mlongdiv", "mstyle", "semantics"] {
        let wrap = |levels: usize| {
            (0..levels).fold(token("mi", "x"), |inner, _| {
                let children = if name == "mtable" { vec![Node::new("mtr").with_children(vec![inner])] } else { vec![inner] };
                Node::new(name).with_children(children)
            })
        };
        let (deep, deeper) = (wrap(DEPTH / 2 - 1), wrap(5_000));
        let expected = english(&deep);
        assert!(expected.contains('x'), "{name}: {expected}");
        let small = std::thread::Builder::new().stack_size(64 << 10).spawn(move || (english(&deep), english(&deeper), english(&Node::new("msqrt").with_children(vec![deeper])))).unwrap();
        assert_eq!(small.join().unwrap().0, expected, "{name}");
    }
}

#[test]
fn each_place_in_elementary_math_has_its_own_word() {
    use {CarryLocation::*, LongDivision::*};
    let words = English::General;
    let spatial = words.spatial();
    for (index, alignment) in [StackAlignment::Left, StackAlignment::Center, StackAlignment::Right, StackAlignment::DecimalPoint].into_iter().enumerate() {
        assert_eq!(words.alignment(alignment), format!("{} {}", spatial.alignment, spatial.alignments[index]));
    }
    for (index, location) in [W, NW, N, NE, E, SE, S, SW].into_iter().enumerate() {
        assert_eq!(spatial.location(location), spatial.locations[index]);
    }
    let frames = [
        LeftTop,
        StackedRightRight,
        MediumStackedRightRight,
        ShortStackedRightRight,
        RightTop,
        LeftSlashRight,
        LeftParenRight,
        ColonRightEqualsRight,
        StackedLeftLeft,
        StackedLeftLineTop,
    ];
    for (index, frame) in frames.into_iter().enumerate() {
        assert_eq!(spatial.frame(frame), spatial.frames[index]);
    }
}
