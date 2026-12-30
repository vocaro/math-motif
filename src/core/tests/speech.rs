//! Readings of the formulas in `tests/fixtures/golden/speech.jsonl` (see
//! doc/developer-guide.md#golden-files), and what a golden file cannot show: language selection, a host's
//! vocabulary, and the bounds. Some formulas and readings in the file are adapted from MathCAT (MIT)
//! and Speech Rule Engine (Apache-2.0); see doc/licenses/THIRD_PARTY_NOTICES.md.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use math_motif::semantics::{CarryLocation, LongDivision, StackAlignment};
use math_motif::limits::{DEPTH, Limit, NODES, TEXT_LENGTH};
use math_motif::mathml::{Node, parse};
use math_motif::speech::{Accent, Accents, Catalog, English, FlatVocabulary, French, FurtherAccents, FurtherSymbols, Phrase, ScriptPosition, SpatialWords, Symbols, Vocabulary, Word, read};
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

const GOLDEN: &str = "speech.jsonl";

/// The golden file's cases: a tree, and its reading in each language.
fn cases() -> Vec<Value> {
    let case = |line: &str| {
        let mut reader = serde_json::Deserializer::from_str(line);
        reader.disable_recursion_limit();
        <Value as serde::Deserialize>::deserialize(&mut reader).unwrap()
    };
    common::golden::read(GOLDEN).lines().map(case).collect()
}

#[test]
fn readings_match_the_golden_file() {
    use common::golden;
    let mut differences = Vec::new();
    let mut cases = cases();
    for case in &mut cases {
        let root = tree(&case["tree"]);
        let mut readings = serde_json::Map::new();
        for language in Catalog::standard().languages() {
            let reading = read(&root, language, Catalog::standard());
            assert_eq!(reading.language, language);
            readings.insert(language.to_string(), reading.text.into());
        }
        golden::compare(&case["tree"].to_string(), &Value::Object(readings.clone()), &case["readings"], 0.0, &mut differences);
        case["readings"] = Value::Object(readings);
    }
    assert!(cases.len() > 700, "{} cases", cases.len());
    if golden::updating() {
        golden::write(GOLDEN, &cases.iter().map(|case| format!("{case}\n")).collect::<String>());
    } else {
        golden::review(GOLDEN, &differences);
    }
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
    let table: Value = serde_json::from_str(include_str!("../../../tests/fixtures/formulas/mathml3-attributes.json")).unwrap();
    for element in table["elements"].as_array().unwrap() {
        assert_ne!(annotated(&format!("<{}/>", element.as_str().unwrap())), "a", "{element}");
    }
}

/// Content MathML is read as the Presentation MathML that is drawn for it.
#[test]
fn content_markup_is_read_as_it_is_drawn() {
    for (content, presentation) in [
        ("<apply><divide/><cn>1</cn><ci>x</ci></apply>", "<mfrac><mn>1</mn><mi>x</mi></mfrac>"),
        ("<apply><power/><ci>x</ci><cn>2</cn></apply>", "<msup><mi>x</mi><mn>2</mn></msup>"),
        ("<apply><eq/><ci>a</ci><apply><root/><ci>b</ci></apply></apply>", "<mi>a</mi><mo>=</mo><msqrt><mi>b</mi></msqrt>"),
    ] {
        for locale in ["en", "fr"] {
            assert_eq!(speak(content, locale), speak(presentation, locale), "{content}");
        }
    }
}

/// The words of a `piecewise` are in the language of the reading, whatever language the formula is drawn in.
#[test]
fn the_words_of_a_piecewise_are_in_the_language_of_the_reading() {
    for (locale, condition, otherwise) in [
        ("en", "if", "otherwise"),
        ("en-GB", "if", "otherwise"),
        ("fr-CA", "si", "sinon"),
        ("de", "falls", "sonst"),
        ("es", "si", "en caso contrario"),
        ("it", "se", "altrimenti"),
        ("ja", "if", "otherwise"),
    ] {
        let expected = format!(
            "<mrow><mo form='prefix' fence='true'>{{</mo><mtable columnalign='left'><mtr><mtd><mn>0</mn></mtd><mtd><mrow><mtext>{condition}&#xA0;</mtext>\
             <mi>x</mi></mrow></mtd></mtr><mtr><mtd><mn>1</mn></mtd><mtd><mtext>{otherwise}</mtext></mtd></mtr></mtable></mrow>"
        );
        for language in ["", "xml:lang='de'", "xml:lang='es'"] {
            let reading = speak(&format!("<piecewise {language}><piece><cn>0</cn><ci>x</ci></piece><otherwise><cn>1</cn></otherwise></piecewise>"), locale);
            assert_eq!(reading, speak(&expected, locale));
            let reading = reading.replace('\u{A0}', " ");
            for word in [condition, otherwise] {
                assert_eq!(format!(" {reading} ").matches(&format!(" {word} ")).count(), 1, "{word} in {reading:?}");
            }
            if locale == "en" {
                assert_eq!(reading.split_whitespace().collect::<Vec<_>>().join(" "), "2 cases case 1: 0 , if x case 2: 1 , otherwise");
            }
        }
    }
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

/// The character that stands for an `mglyph` in a token's text is no part of an `alt`: it is left
/// out of the reading wherever the `mglyph` is.
#[test]
fn the_alt_of_a_glyph_is_read_without_the_character_that_marks_a_glyph() {
    let glyph = Node::new("mglyph").with_attribute("alt", " left\u{FFFC} \u{FFFC}arrow ");
    assert_eq!(english(&Node::new("math").with_children(vec![glyph.clone()])), "left arrow");
    assert_eq!(english(&glyph), "left arrow");
    let token = Node::new("mtext").with_text("\u{FFFC}").with_children(vec![glyph]);
    assert_eq!(english(&Node::new("math").with_children(vec![token])), "left arrow");
}

/// Every element that nests, to the bound on depth, on a stack of 64 KB: the reading goes on
/// elsewhere and is whole.
#[test]
fn deep_trees_are_read_on_small_stacks() {
    for name in ["mrow", "menclose", "msqrt", "mfrac", "msup", "mover", "munderover", "mmultiscripts", "mtable", "mfenced", "mstack", "msgroup", "mscarries", "mscarry", "mlongdiv", "mstyle", "semantics"] {
        let wrap = |levels: usize| {
            (0..levels).fold(token("mi", "x"), |inner, _| {
                let children = if name == "mtable" { vec![Node::new("mtr").with_children(vec![inner])] } else { vec![inner] };
                Node::new(name).with_attribute("notation", "updiagonalstrike").with_attribute("linethickness", "0").with_children(children)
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

/// The built-in vocabulary of each language.
fn built_in() -> Vec<&'static dyn Vocabulary> {
    Catalog::standard().languages().map(|language| Catalog::standard().exact(language).unwrap()).collect()
}

/// `words` in flat form, with a function in place of its own to compose its phrases.
fn flat(words: &dyn Vocabulary, compose: impl Fn(Phrase, &[&str], i64, bool) -> String + Send + Sync + 'static) -> FlatVocabulary {
    let ordinals = words.ordinals().into_iter().map(|(index, ordinal)| (index.to_string(), ordinal.to_string())).collect();
    FlatVocabulary::new(words.language(), |word| words.word(word).to_string().into(), |accent| words.is_before(accent), ordinals, compose)
}

/// A vocabulary whose every word is the name of its `Word` has each word where the name says, so a
/// word's number is that of one place and of no other.
#[test]
fn each_word_has_a_number_and_a_place() {
    assert_eq!(Word::ALL.len(), 167);
    assert!(Word::ALL.iter().enumerate().all(|(number, &word)| word as usize == number));
    let named = FlatVocabulary::new("qaa", |word| format!("{word:?}").into(), |accent| accent == Word::AccentVector, Vec::new(), |_, _, _, _| String::new());
    let camel = |name: &str| name.split('_').map(|part| part[..1].to_uppercase() + &part[1..]).collect::<String>();
    for (name, word) in Symbols::NAMES.iter().zip(named.symbols().all()) {
        assert_eq!(*word, camel(name));
    }
    for (name, accent) in Accents::NAMES.iter().zip(named.accents().all()) {
        let word = format!("Accent{}", camel(name)).into();
        assert_eq!(*accent, if *name == "vector" { Accent::Before(word) } else { Accent::After(word) });
    }
    let spatial = named.spatial();
    assert_eq!(spatial.digits, ["Digit0", "Digit1", "Digit2", "Digit3", "Digit4", "Digit5", "Digit6", "Digit7", "Digit8", "Digit9"]);
    assert_eq!([&spatial.point, &spatial.comma, &spatial.space, &spatial.colon, &spatial.semicolon], ["Point", "Comma", "Space", "Colon", "Semicolon"]);
    assert_eq!([&spatial.column, &spatial.alignment, &spatial.full_width, &spatial.carries_or_borrows], ["Column", "Alignment", "FullWidth", "CarriesOrBorrows"]);
    assert_eq!(spatial.alignments, ["AlignmentLeft", "AlignmentCenter", "AlignmentRight", "AlignmentDecimalPoint"]);
    let locations = ["LocationWest", "LocationNorthWest", "LocationNorth", "LocationNorthEast", "LocationEast", "LocationSouthEast", "LocationSouth", "LocationSouthWest"];
    assert_eq!(spatial.locations, locations);
    assert_eq!(spatial.strikes, ["StrikeUpwardDiagonal", "StrikeDownwardDiagonal", "StrikeVertical", "StrikeHorizontal"]);
    let frames = [
        "FrameLeftTop",
        "FrameStackedRightRight",
        "FrameMediumStackedRightRight",
        "FrameShortStackedRightRight",
        "FrameRightTop",
        "FrameLeftSlashRight",
        "FrameLeftParenRight",
        "FrameColonRightEqualsRight",
        "FrameStackedLeftLeft",
        "FrameStackedLeftLineTop",
    ];
    assert_eq!(spatial.frames, frames);
    assert_eq!([named.end_stack(), named.line(), named.blank(), named.end_long_division()], ["EndStack", "Line", "Blank", "EndLongDivision"]);
    for (name, word) in FurtherSymbols::NAMES.iter().zip(named.further_symbols().all()) {
        assert_eq!(*word, camel(name));
    }
    for (name, accent) in FurtherAccents::NAMES.iter().zip(named.further_accents().all()) {
        assert_eq!(*accent, Accent::After(format!("Accent{}", camel(name)).into()));
    }
    // The numbers run through those places in that order, and each word comes back by its number.
    let mut places: Vec<&str> = named.symbols().all().map(|word| &**word).collect();
    places.extend(named.accents().all().map(|accent| {
        let (Accent::After(word) | Accent::Before(word)) = accent;
        &**word
    }));
    let lists = spatial.digits.iter().chain([&spatial.point, &spatial.comma, &spatial.space, &spatial.colon, &spatial.semicolon, &spatial.column, &spatial.alignment, &spatial.full_width]);
    let lists = lists.chain([&spatial.carries_or_borrows]).chain(&spatial.alignments).chain(&spatial.locations).chain(&spatial.strikes).chain(&spatial.frames);
    places.extend(lists.map(|word| &**word));
    places.extend([named.end_stack(), named.line(), named.blank(), named.end_long_division()]);
    // The words that a vocabulary may leave out are the last, so those before them keep their numbers.
    assert_eq!(places.len(), 116);
    places.extend(named.further_symbols().all().map(|word| &**word));
    places.extend(named.further_accents().all().map(|accent| {
        let (Accent::After(word) | Accent::Before(word)) = accent;
        &**word
    }));
    let accents: Vec<_> = Word::ALL.iter().copied().filter(|word| format!("{word:?}").starts_with("Accent")).collect();
    assert_eq!(accents, Word::ACCENTS);
    assert_eq!(places, Word::ALL.iter().map(|word| format!("{word:?}")).collect::<Vec<_>>());
    for &word in Word::ALL {
        assert_eq!((named.word(word), named.is_before(word)), (format!("{word:?}").as_str(), word == Word::AccentVector));
    }
    // A vocabulary that is written out has the same words by the same numbers.
    let marked = Marked::new("qaa");
    assert_eq!([Word::Plus, Word::Column, Word::EndStack, Word::AccentVector, Word::AccentHat].map(|word| marked.word(word)), ["PLUS", "COLUMN", "END", "vecteur", "accent circonflexe"]);
    assert_eq!([Word::AccentVector, Word::AccentHat, Word::Plus].map(|word| marked.is_before(word)), [true, false, false]);
}

/// What `Phrase` says each phrase is given is what its function is called with.
#[test]
fn a_vocabulary_composes_each_phrase_from_its_parts_number_and_flag() {
    use Phrase::*;
    let words = English::General;
    let said: [(Phrase, &[&str], i64, bool, &str); 53] = [
        (Join, &["a", "", "b"], 0, false, "a b"),
        (Accent, &["hat", "x"], 0, false, "x hat"),
        (Accent, &["vecteur", "x"], 0, true, "vecteur x"),
        (Column, &[], -2, false, "column minus 2:"),
        (Alignment, &["not said"], 2, false, "alignment right"),
        (OrdinalRoot, &["x", "fourth"], 0, false, "the fourth root of x end root"),
        (Fraction, &["a", "b"], 0, true, "a over b"),
        (Fraction, &["a", "b"], 0, false, "start fraction a over b end fraction"),
        (Squared, &["x"], 0, false, "x squared"),
        (Cubed, &["x"], 0, false, "x cubed"),
        (Primed, &["f"], 3, false, "f prime prime prime"),
        (Power, &["x", "n"], 0, true, "x to the power of n"),
        (Power, &["x", "n"], 0, false, "x to the power of n end power"),
        (Subscripted, &["x", "1"], 0, false, "x sub 1"),
        (SquareRoot, &["x"], 0, false, "the square root of x"),
        (SquareRoot, &["x"], 0, true, "the square root of x end root"),
        (CubeRoot, &["x"], 0, false, "the cube root of x end root"),
        (Root, &["x", "k"], 0, false, "the root with index k of x end root"),
        (Under, &["x", "y"], 0, false, "x under y"),
        (Over, &["x", "y"], 0, false, "x over y"),
        (Limits, &["the sum", "i", "n"], 0, false, "the sum from i to n"),
        (Script, &["k"], 0, true, "right subscript k"),
        (Script, &["k"], 3, false, "left superscript k end superscript"),
        (Table, &[], 2, false, "table with 2 rows"),
        (Row, &[], 1, false, "row 1:"),
        (Stack, &[], 1, false, "stack with 1 row"),
        (Carries, &["one"], 0, false, "carries or borrows: one"),
        (CrossedOut, &["one"], 0, false, "one with the column's digit crossed out"),
        (LongDivision, &[], 0, false, "long division"),
        (LongDivision, &[], 2, false, "long division with 2 working rows"),
        (Divisor, &["3"], 0, false, "divisor: 3"),
        (Dividend, &["1306"], 0, false, "dividend: 1306"),
        (Result, &["435"], 0, false, "result: 435"),
        (EquationLine, &[], 2, false, "line 2:"),
        (Label, &["1"], 0, false, "label 1"),
        (Binomial, &["n", "k"], 0, true, "n choose k"),
        (Binomial, &["n", "k"], 0, false, "binomial n over k end binomial"),
        (Above, &["n", "k"], 0, true, "n above k"),
        (Above, &["n", "k"], 0, false, "start stack n above k end stack"),
        (Struck, &["x"], 0, true, "crossed out x"),
        (Struck, &["x"], 0, false, "crossed out x end crossout"),
        (Boxed, &["x"], 0, true, "boxed x"),
        (Boxed, &["x"], 0, false, "boxed x end box"),
        (Cases, &["x"], 1, true, "1 case x"),
        (Cases, &["x"], 2, false, "2 cases x end cases"),
        (CaseLine, &[], 2, false, "case 2:"),
        (Conditions, &["x"], 0, false, "conditions x end conditions"),
        (Quantity, &["x"], 0, false, "quantity x end quantity"),
        (WithAbove, &["x", "y"], 0, false, "x with y above"),
        (WithBelow, &["x", "y"], 0, false, "x with y below"),
        (WithBelow, &["", "y"], 0, false, "with y below"),
        (Cases, &["x"], -1, true, "0 cases x"),
        (Join, &[], 0, false, ""),
    ];
    for (phrase, parts, number, flag, expected) in said {
        assert_eq!(words.compose(phrase, parts, number, flag), expected, "{phrase:?}");
        // No other number of parts is the phrase's.
        for count in (0..=4).filter(|&count| count != parts.len() && phrase != Join) {
            assert_eq!(words.compose(phrase, &["a", "b", "c", "d"][..count], number, flag), "", "{phrase:?} of {count}");
        }
    }
    assert!(Phrase::ALL.iter().all(|phrase| said.iter().any(|case| case.0 == *phrase)));
    assert!(Phrase::ALL.iter().enumerate().all(|(number, &phrase)| phrase as usize == number));

    // An alignment and a corner are numbered in the order of their words and values, and no other number is one.
    for (number, alignment) in [StackAlignment::Left, StackAlignment::Center, StackAlignment::Right, StackAlignment::DecimalPoint].into_iter().enumerate() {
        assert_eq!(words.compose(Alignment, &[""], number as i64, false), words.alignment(alignment));
    }
    for (number, position) in [ScriptPosition::RightSubscript, ScriptPosition::RightSuperscript, ScriptPosition::LeftSubscript, ScriptPosition::LeftSuperscript].into_iter().enumerate() {
        assert_eq!(words.compose(Script, &["k"], number as i64, false), words.script("k", position, false));
    }
    let most = 4 * TEXT_LENGTH as i64;
    for (phrase, parts, number) in [(Alignment, &["left"], -1), (Alignment, &["left"], 4), (Script, &["k"], -1), (Script, &["k"], 4), (Primed, &["f"], 0), (Primed, &["f"], -1), (Primed, &["f"], most + 1), (Primed, &["f"], i64::MAX)] {
        assert_eq!(words.compose(phrase, parts, number, false), "", "{phrase:?} {number}");
    }
    assert_eq!(words.compose(Primed, &["f"], most, false).len(), "f".len() + " prime".len() * most as usize);
    // Fewer than none is none.
    assert_eq!([Table, Row, Stack, LongDivision].map(|phrase| words.compose(phrase, &[], i64::MIN, false)), ["table with 0 rows", "row 0:", "stack with 0 rows", "long division"]);

    // A vocabulary that is written out composes from flat form by its own functions.
    let marked = Marked::new("qaa");
    assert_eq!([marked.compose(Fraction, &["a", "b"], 0, true), marked.compose(Join, &["a", "", "b"], 0, false)], ["fraction[a;b;true]", "a|b"]);
}

/// A vocabulary in flat form asks its one function for each phrase, with the parts, the number and the
/// flag that `Phrase` says the phrase has.
#[test]
fn a_flat_vocabulary_asks_its_function_for_each_phrase() {
    let words = flat(&English::General, |phrase, parts, number, flag| format!("{phrase:?}({};{number};{flag})", parts.join("|")));
    let asked = [
        (words.phrase(&["a", "", "b"]), "Join(a||b;0;false)"),
        (words.accent(&Accent::After("hat".into()), "x"), "Accent(hat|x;0;false)"),
        (words.accent(&Accent::Before("vecteur".into()), "x"), "Accent(vecteur|x;0;true)"),
        (words.column(-2), "Column(;-2;false)"),
        (words.alignment(StackAlignment::Right), "Alignment(right;2;false)"),
        (words.ordinal_root("x", "fourth"), "OrdinalRoot(x|fourth;0;false)"),
        (words.fraction("a", "b", true), "Fraction(a|b;0;true)"),
        (words.squared("x"), "Squared(x;0;false)"),
        (words.cubed("x"), "Cubed(x;0;false)"),
        (words.primed("f", 3), "Primed(f;3;false)"),
        (words.power("x", "n", true), "Power(x|n;0;true)"),
        (words.subscripted("x", "1"), "Subscripted(x|1;0;false)"),
        (words.square_root("x", true), "SquareRoot(x;0;true)"),
        (words.cube_root("x"), "CubeRoot(x;0;false)"),
        (words.root("x", "k"), "Root(x|k;0;false)"),
        (words.under("x", "y"), "Under(x|y;0;false)"),
        (words.over("x", "y"), "Over(x|y;0;false)"),
        (words.limits("s", "i", "n"), "Limits(s|i|n;0;false)"),
        (words.script("k", ScriptPosition::LeftSuperscript, true), "Script(k;3;true)"),
        (words.table(2), "Table(;2;false)"),
        (words.row(1), "Row(;1;false)"),
        (words.stack(3), "Stack(;3;false)"),
        (words.carries("one"), "Carries(one;0;false)"),
        (words.crossed_out("one"), "CrossedOut(one;0;false)"),
        (words.long_division(2), "LongDivision(;2;false)"),
        (words.divisor("3"), "Divisor(3;0;false)"),
        (words.dividend("1306"), "Dividend(1306;0;false)"),
        (words.result("435"), "Result(435;0;false)"),
        (words.equation_line(2), "EquationLine(;2;false)"),
        (words.label("1"), "Label(1;0;false)"),
        (words.binomial("n", "k", true), "Binomial(n|k;0;true)"),
        (words.above("n", "k", true), "Above(n|k;0;true)"),
        (words.struck("x", true), "Struck(x;0;true)"),
        (words.boxed("x", true), "Boxed(x;0;true)"),
        (words.cases("x", 2, true), "Cases(x;2;true)"),
        (words.case_line(2), "CaseLine(;2;false)"),
        (words.conditions("x"), "Conditions(x;0;false)"),
        (words.quantity("x"), "Quantity(x;0;false)"),
        (words.with_above("x", "y"), "WithAbove(x|y;0;false)"),
        (words.with_below("x", "y"), "WithBelow(x|y;0;false)"),
    ];
    for (said, expected) in &asked {
        assert_eq!(said, expected);
    }
    assert!(Phrase::ALL.iter().all(|phrase| asked.iter().any(|(_, expected)| expected.starts_with(&format!("{phrase:?}(")))));
    for (number, alignment) in [StackAlignment::Left, StackAlignment::Center, StackAlignment::Right, StackAlignment::DecimalPoint].into_iter().enumerate() {
        assert_eq!(words.alignment(alignment), format!("Alignment({};{number};false)", words.spatial().alignments[number]));
    }
    for (number, position) in [ScriptPosition::RightSubscript, ScriptPosition::RightSuperscript, ScriptPosition::LeftSubscript, ScriptPosition::LeftSuperscript].into_iter().enumerate() {
        assert_eq!(words.script("k", position, false), format!("Script(k;{number};false)"));
    }
    // Asked in flat form, it hands the question on as it is.
    assert_eq!(words.compose(Phrase::Primed, &["a", "b"], -7, true), "Primed(a|b;-7;true)");
    assert_eq!((words.ordinal("4"), words.ordinal("2"), words.ordinals().len()), (Some("fourth"), None, 9));
}

/// Each built-in vocabulary handed on in flat form, and read from that: its words by their numbers, its
/// ordinals and its phrases are all that a reading takes.
#[test]
fn a_vocabulary_in_flat_form_reads_as_itself() {
    let trees: Vec<Node> = cases().iter().map(|case| tree(&case["tree"])).collect();
    for words in built_in() {
        let asked: Arc<Vec<AtomicUsize>> = Arc::new(Phrase::ALL.iter().map(|_| AtomicUsize::new(0)).collect());
        let counted = asked.clone();
        let flat = flat(words, move |phrase, parts, number, flag| {
            counted[phrase as usize].fetch_add(1, Ordering::Relaxed);
            words.compose(phrase, parts, number, flag)
        });
        let language = words.language();
        let catalog = Catalog::new([Arc::new(flat) as Arc<dyn Vocabulary>]);
        assert_eq!(catalog.languages().count(), Catalog::standard().languages().count(), "the flat one is in the place of the built-in one");
        for tree in &trees {
            assert_eq!(read(tree, language, &catalog), read(tree, language, Catalog::standard()), "{language}: {tree:?}");
        }
        for (phrase, count) in Phrase::ALL.iter().zip(asked.iter()) {
            // `Over` is for a vocabulary without `WithAbove`.
            assert_eq!(count.load(Ordering::Relaxed) > 0, *phrase != Phrase::Over, "{language}: whether a reading asked for {phrase:?}");
        }
    }
}

/// A root whose index has an empty ordinal would be read without its index. An index without any is said.
#[test]
fn a_vocabulary_with_an_empty_ordinal_is_left_out() {
    let words = Catalog::standard().exact("en").unwrap();
    let root = parse(b"<math><mroot><mi>x</mi><mn>5</mn></mroot></math>").unwrap();
    for (ordinals, reading, language) in [
        (vec![("4", "fourth"), ("5", "")], "the fifth root of x end root", "en"),
        (vec![("4", "fourth")], "the root with index 5 of x end root", "en-AU"),
        (vec![], "the root with index 5 of x end root", "en-AU"),
    ] {
        let ordinals = ordinals.into_iter().map(|(index, name)| (index.to_string(), name.to_string())).collect();
        let compose = |phrase, parts: &[&str], number, flag| Catalog::standard().exact("en").unwrap().compose(phrase, parts, number, flag);
        let flat = FlatVocabulary::new("en-AU", |word| words.word(word).to_string().into(), |accent| words.is_before(accent), ordinals, compose);
        let read = read(&root, "en-AU", &Catalog::new([Arc::new(flat) as Arc<dyn Vocabulary>]));
        assert_eq!((read.text.as_str(), read.language.as_str()), (reading, language));
    }
}

/// What a built-in vocabulary lists as its ordinals is what it has, and all that it has.
#[test]
fn a_vocabulary_lists_the_ordinals_it_has() {
    for words in built_in() {
        let listed = words.ordinals();
        let indexes = (0..200).map(|index| index.to_string()).chain(('a'..='z').map(String::from));
        let known: Vec<String> = indexes.filter(|index| words.ordinal(index).is_some()).collect();
        assert_eq!(listed.iter().map(|(index, _)| *index).collect::<Vec<_>>(), known, "{}", words.language());
        assert!(!listed.is_empty() && listed.iter().all(|&(index, ordinal)| !ordinal.is_empty() && words.ordinal(index) == Some(ordinal)));
    }
    assert_eq!(English::General.ordinals().first(), Some(&("1", "first")));
    assert!(French.ordinals().contains(&("n", "n-ième")) && !Catalog::standard().exact("es").unwrap().ordinals().iter().any(|(index, _)| *index == "n"));
    // A vocabulary that lists none has those it is asked for all the same.
    let marked = Marked::new("qaa");
    assert!(marked.ordinals().is_empty() && marked.ordinal("4") == Some("FOURTH"));
}

/// A reading says that it leaves something out, and for which bound: the first that was met.
#[test]
fn a_reading_says_what_bound_it_is_past() {
    let x = || token("mi", "x");
    let nested = |name: &str, levels: usize| (1..levels).fold(x(), |inner, _| Node::new(name).with_children(vec![inner]));
    let row = |count: usize| Node::new("math").with_children(vec![x(); count - 1]);
    let exceeded = |node: &Node| read(node, "en", Catalog::standard()).exceeded_limit;
    for (whole, past, limit) in [
        (nested("mrow", DEPTH), nested("mrow", DEPTH + 1), Limit::Depth),
        (row(NODES), row(NODES + 1), Limit::Nodes),
        (token("mtext", "a".repeat(TEXT_LENGTH)), token("mtext", "a".repeat(TEXT_LENGTH + 1)), Limit::TextLength),
        // A glyph is a level below its token.
        (
            (2..DEPTH).fold(token("mi", "").with_children(vec![Node::new("mglyph").with_attribute("alt", "g")]), |inner, _| Node::new("mrow").with_children(vec![inner])),
            (1..DEPTH).fold(token("mi", "").with_children(vec![Node::new("mglyph").with_attribute("alt", "g")]), |inner, _| Node::new("mrow").with_children(vec![inner])),
            Limit::Depth,
        ),
    ] {
        assert_eq!((exceeded(&whole), exceeded(&past)), (None, Some(limit)));
    }
    // Every element that reads its own children, with more of them than are read, and deeper than is read.
    for name in ["mrow", "msqrt", "mtable", "mfenced", "mmultiscripts", "mstack", "mlongdiv", "mn"] {
        let many = Node::new(name).with_children(vec![if name == "mn" { Node::new("mglyph") } else { x() }; NODES + 1]);
        assert_eq!(exceeded(&many), Some(Limit::Nodes), "{name}");
    }
    for inner in ["msrow", "msgroup", "mscarries", "mstyle", "mscarry"] {
        let deep = Node::new("mstack").with_children(vec![nested(inner, 2 * DEPTH)]);
        assert_eq!(exceeded(&deep), Some(Limit::Depth), "{inner}");
        let many = Node::new("mstack").with_children(vec![Node::new(inner).with_children(vec![token("mn", "1"); NODES])]);
        assert_eq!(exceeded(&many), Some(Limit::Nodes), "{inner}");
    }
    // Defaults that were not all passed down.
    let tokens = vec![Node::new("ms").with_text("x"); 100];
    let styled = Node::new("mstyle").with_attribute("lquote", "a".repeat(100_000)).with_children(tokens);
    assert_eq!(exceeded(&Node::new("math").with_children(vec![styled])), Some(Limit::MarkupBytes));
    // What is not read is not left out.
    let hidden = Node::new("mphantom").with_children(vec![nested("mrow", 2 * DEPTH)]);
    assert_eq!(exceeded(&Node::new("math").with_children(vec![x(), hidden])), None);
}

/// `Marked` has none of the further words, as a vocabulary written before there were any. It is in a catalog
/// all the same, and says what it has no name for as it is written.
#[test]
fn a_vocabulary_need_not_have_the_further_words() {
    let marked = Marked::new("qaa");
    assert!(marked.further_symbols().all().all(|word| word.is_empty()));
    assert!([Word::Parallel, Word::DiagonalEllipsis, Word::AccentAcute].iter().all(|&word| marked.word(word).is_empty() && !marked.is_before(word)));
    let flat = flat(&Marked::new("qab"), |phrase, parts, number, flag| Marked::new("qab").compose(phrase, parts, number, flag));
    let catalog = Catalog::new([Arc::new(marked) as Arc<dyn Vocabulary>, Arc::new(flat)]);
    for (body, reading) in [
        ("<mi>A</mi><mo>⊕</mo><mi>B</mi><mo>≅</mo><mi>ℓ</mi>", "A|⊕|B|≅|ℓ"),
        ("<mi>a</mi><mo>∥</mo><mi>b</mi>", "a|∥|b"),
        ("<mi>a</mi><mo>⊥</mo><mi>b</mi>", "a|⊥|b"),
        ("<mo>∥</mo><mi>b</mi><mo>∥</mo>", "double vertical bar|b|double vertical bar"),
        ("<mover accent='true'><mi>x</mi><mo>´</mo></mover>", "over[x;´]"),
        ("<mover accent='true'><mi>x</mi><mo>←</mo></mover>", "over[x;left arrow]"),
        ("<munder accentunder='true'><mi>x</mi><mo>´</mo></munder>", "under[x;´]"),
        ("<mi>p</mi><mo>⟹</mo><mi>q</mi>", "p|implies|q"),
        ("<msubsup><mi>f</mi><mn>1</mn><mo>′</mo></msubsup>", "sub[primed[f;1];1]"),
    ] {
        for language in ["qaa", "qab"] {
            let reading_of = read(&parse(format!("<math>{body}</math>").as_bytes()).unwrap(), language, &catalog);
            assert_eq!((reading_of.text.as_str(), reading_of.language.as_str()), (reading, language), "{body}");
        }
    }
}

/// `Marked` has none of the phrases that a vocabulary may leave out, and `qab` says nothing where it is asked for
/// one. Both read what they are for in the phrases that they have.
#[test]
fn a_vocabulary_need_not_have_the_last_phrases() {
    let silent = flat(&Marked::new("qab"), |phrase, parts, number, flag| match phrase {
        phrase if phrase as usize >= Phrase::EquationLine as usize => String::new(),
        _ => Marked::new("qab").compose(phrase, parts, number, flag),
    });
    let catalog = Catalog::new([Arc::new(Marked::new("qaa")) as Arc<dyn Vocabulary>, Arc::new(silent)]);
    let row = "<mlabeledtr><mtd><mtext>(1)</mtext></mtd><mtd><mi>x</mi></mtd></mlabeledtr>";
    let stack = "<mfrac linethickness='0'><mi>n</mi><mi>k</mi></mfrac>";
    for (body, reading) in [
        (format!("<mtable>{row}</mtable>"), "x|,|1"),
        (format!("<mtable>{}</mtable>", row.repeat(2)), "row[1]|x|,|1|row[2]|x|,|1"),
        (format!("<mo>(</mo>{stack}<mo>)</mo>"), "open paren|fraction[n;k;true]|close paren"),
        (format!("<mfenced>{stack}</mfenced>"), "open paren|fraction[n;k;true]|close paren"),
        (stack.to_string(), "fraction[n;k;true]"),
        ("<menclose notation='updiagonalstrike'><mi>x</mi></menclose>".to_string(), "x"),
        ("<menclose notation='box'><mi>x</mi></menclose>".to_string(), "x"),
        ("<mo>{</mo><mtable columnalign='left'><mtr><mtd><mi>x</mi></mtd><mtd><mi>y</mi></mtd></mtr></mtable>".to_string(), "open brace|table[1]|row[1]|x|,|y"),
        ("<munder><mo>∑</mo><mtable><mtr><mtd><mi>x</mi></mtd></mtr><mtr><mtd><mi>y</mi></mtd></mtr></mtable></munder>".to_string(), "under[the sum;x|,|y]"),
        ("<munderover><mrow><mi>x</mi><mi>y</mi></mrow><mi>k</mi><mo>!</mo></munderover>".to_string(), "over[under[x|y;k];!]"),
    ] {
        for language in ["qaa", "qab"] {
            let reading_of = read(&parse(format!("<math>{body}</math>").as_bytes()).unwrap(), language, &catalog);
            assert_eq!((reading_of.text.as_str(), reading_of.language.as_str()), (reading, language), "{body}");
        }
    }
}

/// A vocabulary may name some of the further words and not the others.
#[test]
fn a_vocabulary_may_have_some_of_the_further_words() {
    let some = |word: Word| if word == Word::DirectSum || word == Word::AccentGrave || (word as usize) < 116 { format!("{word:?}").into() } else { "".into() };
    let words = FlatVocabulary::new("qaa", some, |accent| accent == Word::AccentGrave, Vec::new(), |phrase, parts, number, flag| English::General.compose(phrase, parts, number, flag));
    let catalog = Catalog::new([Arc::new(words) as Arc<dyn Vocabulary>]);
    let body = "<math><mo>⨁</mo><mo>⊕</mo><mover><mi>x</mi><mo>`</mo></mover><mover><mi>x</mi><mo>´</mo></mover></math>";
    assert_eq!(read(&parse(body.as_bytes()).unwrap(), "qaa", &catalog).text, "DirectSum ⊕ AccentGrave x x with ´ above");
}

/// No built-in vocabulary leaves a word out.
#[test]
fn the_built_in_vocabularies_have_every_word() {
    for words in built_in() {
        for &word in Word::ALL {
            assert!(!words.word(word).is_empty(), "{} {word:?}", words.language());
        }
    }
}

/// A prime is said with its base, before a subscript, and is never a power.
#[test]
fn a_prime_is_read_with_its_base() {
    for (body, reading) in [
        ("<msup><mi>f</mi><mo>′</mo></msup>", "f prime"),
        ("<msubsup><mi>f</mi><mn>1</mn><mo>′</mo></msubsup>", "f prime sub 1"),
        ("<msubsup><mi>f</mi><mn>1</mn><mo>″</mo></msubsup>", "f prime prime sub 1"),
        ("<msubsup><mi>f</mi><mn>1</mn><mo>‴</mo></msubsup>", "f prime prime prime sub 1"),
        ("<msubsup><mi>f</mi><mn>1</mn><mrow><mo>′</mo><mo>′</mo></mrow></msubsup>", "f prime prime sub 1"),
        ("<msup><msub><mi>f</mi><mn>1</mn></msub><mo>′</mo></msup>", "f prime sub 1"),
        ("<msub><msup><mi>f</mi><mo>′</mo></msup><mn>1</mn></msub>", "f prime sub 1"),
        ("<msub><mi>f</mi><msup><mn>1</mn><mo>′</mo></msup></msub>", "f sub 1 prime"),
        ("<msup><mi>f</mi><mrow><mo>′</mo><mn>2</mn></mrow></msup>", "f prime squared"),
        ("<msup><mi>f</mi><mrow><mo>′</mo><mi>n</mi><mo>+</mo><mn>1</mn></mrow></msup>", "f prime to the power of n plus 1 end power"),
        ("<msubsup><mi>f</mi><mn>1</mn><mrow><mo>′</mo><mn>2</mn></mrow></msubsup>", "f prime sub 1 to the power of 2"),
        ("<msup><msub><mi>f</mi><mn>1</mn></msub><mn>2</mn></msup>", "f sub 1 squared"),
        ("<msubsup><mo>∑</mo><mi>i</mi><mo>′</mo></msubsup>", "the sum prime sub i"),
        ("<msubsup><mo>∑</mo><mi>i</mi><mrow><mo>′</mo><mi>n</mi></mrow></msubsup>", "the sum prime from i to n"),
        ("<munderover><mo>∑</mo><mi>i</mi><mo>′</mo></munderover>", "the sum prime under i"),
        ("<munderover><mo>∑</mo><mi>i</mi><mrow><mo>′</mo><mi>n</mi></mrow></munderover>", "the sum prime from i to n"),
        ("<mover><mo>∑</mo><mo>′</mo></mover>", "the sum prime"),
        // Not led by a prime: a power like any other.
        ("<msup><mi>f</mi><mrow><mi>n</mi><mo>′</mo></mrow></msup>", "f to the power of n prime end power"),
    ] {
        assert_eq!(speak(body, "en"), reading, "{body}");
    }
}

/// What a character is called where it says different things in different places.
#[test]
fn a_character_is_read_by_its_place() {
    for (body, reading) in [
        ("<mi>a</mi><mo>∥</mo><mi>b</mi>", "a parallel to b"),
        ("<msub><mi>v</mi><mo>∥</mo></msub>", "v sub parallel to"),
        ("<mo>∥</mo><mi>v</mi><mo>∥</mo>", "double vertical bar v double vertical bar"),
        ("<mn>2</mn><mo>∥</mo><mi>v</mi><mo>∥</mo>", "2 double vertical bar v double vertical bar"),
        ("<mn>2</mn><mo fence='true'>∥</mo><mi>v</mi>", "2 double vertical bar v"),
        ("<mfenced open='∥' close='∥'><mi>v</mi></mfenced>", "double vertical bar v double vertical bar"),
        ("<mi>a</mi><mo>⊥</mo><mi>b</mi>", "a perpendicular to b"),
        ("<mi>a</mi><mo>⟂</mo><mi>b</mi>", "a perpendicular to b"),
        ("<mo>(</mo><mi>a</mi><mo>)</mo><mo>⊥</mo><mo>(</mo><mi>b</mi><mo>)</mo>", "open paren a close paren perpendicular to open paren b close paren"),
        ("<msup><mi>V</mi><mo>⊥</mo></msup>", "V to the power of perpendicular to"),
        ("<mi>x</mi><mo>=</mo><mo>⊥</mo>", "x equals bottom"),
        ("<mo>⊥</mo><mo>≤</mo><mi>x</mi>", "bottom is less than or equal to x"),
        ("<mi>P</mi><mo>⊢</mo><mspace width='1em'/><mo>⊥</mo>", "P proves bottom"),
        ("<mi>a</mi><mo>⊥</mo><mspace width='1em'/><mi>b</mi>", "a perpendicular to b"),
        ("<mi>f</mi><mo>∘</mo><mi>g</mi>", "f composed with g"),
        ("<msup><mn>90</mn><mo>∘</mo></msup>", "90 degrees"),
        ("<msup><mn>90</mn><mrow><mo>°</mo></mrow></msup>", "90 degrees"),
        ("<msup><mi>K</mi><mo>∘</mo></msup>", "K to the power of ∘"),
        ("<munder><mrow><mi>A</mi><mi>B</mi></mrow><mo>←</mo></munder>", "quantity A B end quantity with left arrow below"),
        ("<mover accent='false'><mi>x</mi><mo>´</mo></mover>", "x with ´ above"),
    ] {
        assert_eq!(speak(body, "en"), reading, "{body}");
    }
}

#[test]
fn content_names_follow_the_reading_even_when_the_drawing_has_another_language() {
    for (locale, truth, median, gcd, lcm) in [
        ("en", "true", "median", "greatest common divisor", "least common multiple"),
        ("fr-CA", "vrai", "médiane", "plus grand commun diviseur", "plus petit commun multiple"),
        ("de", "wahr", "Median", "größter gemeinsamer Teiler", "kleinstes gemeinsames Vielfaches"),
        ("es-MX", "verdadero", "mediana", "máximo común divisor", "mínimo común múltiplo"),
        ("it", "vero", "mediana", "massimo comune divisore", "minimo comune multiplo"),
    ] {
        for (markup, word) in [("<true/>", truth), ("<median/>", median), ("<gcd/>", gcd), ("<lcm/>", lcm)] {
            let reading = speak(&format!("<mrow xml:lang='de'>{markup}</mrow>"), locale);
            assert_eq!(reading, speak(&format!("<mi>{word}</mi>"), locale), "{locale} {markup}");
        }
    }
}
