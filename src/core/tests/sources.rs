//! Where in the markup the parsers say each element and character is, and where a fault is.
#![cfg(all(feature = "mathml", feature = "latex"))]

use common::links::elements;
use math_motif::mathml::{Node, parse, parse_with_decoder};
use math_motif::source::{SourceError, SourceMap};
use math_motif::{Error, c_interface, latex, mathml};
use serde_json::Value;

mod common;

fn xml(markup: &[u8]) -> Result<(Node, SourceMap), SourceError> {
    mathml::parse_with_source(markup, &mut |_, _| None)
}

/// What `text` has at a range in UTF-16 units.
fn units(text: &str, range: std::ops::Range<usize>) -> String {
    String::from_utf16(&text.encode_utf16().collect::<Vec<_>>()[range]).unwrap()
}

/// Every element with its markup, and each character of its text with its own.
fn places(markup: &str, root: &Node, map: &SourceMap) -> Vec<(String, String, Vec<String>)> {
    let of = |(index, node): (usize, &&Node)| {
        let characters = node.text.char_indices().map(|(start, character)| markup[map.text(index, start..start + character.len_utf8()).unwrap()].to_string());
        (node.name.clone(), markup[map.element(index).unwrap()].to_string(), characters.collect())
    };
    elements(root).iter().enumerate().map(of).collect()
}

#[track_caller]
fn assert_places(markup: &str, is_latex: bool, expected: &[(&str, &str, &[&str])]) {
    let (root, map) = if is_latex { latex::parse_with_source(markup.as_bytes()) } else { xml(markup.as_bytes()) }.unwrap();
    let found = places(markup, &root, &map);
    let found: Vec<_> = found.iter().map(|(name, source, text)| (name.as_str(), source.as_str(), text.iter().map(String::as_str).collect::<Vec<_>>())).collect();
    let expected: Vec<_> = expected.iter().map(|(name, source, text)| (*name, *source, text.to_vec())).collect();
    assert_eq!(found, expected, "{markup}");
    assert_eq!(map.element(expected.len()), None);
}

#[test]
fn mathml_has_the_places_of_its_elements_and_characters() {
    let markup = "\u{FEFF}<!-- é --><math>\n <mi mathvariant='normal'>é&lt;&#x1D538;</mi><mrow><mn>1 2</mn><none/></mrow></math>";
    let own = &markup[3..];
    let (root, map) = xml(markup.as_bytes()).unwrap();
    // The byte order mark is no part of the text.
    assert_eq!(places(own, &root, &map)[1].2, ["é", "&lt;", "&#x1D538;"]);
    assert_places(own, false, &[
        ("math", &own[own.find("<math").unwrap()..], &[]),
        ("mi", "<mi mathvariant='normal'>é&lt;&#x1D538;</mi>", &["é", "&lt;", "&#x1D538;"]),
        ("mrow", "<mrow><mn>1 2</mn><none/></mrow>", &[]),
        ("mn", "<mn>1 2</mn>", &["1", " ", "2"]),
        ("none", "<none/>", &[]),
    ]);
}

#[test]
fn text_in_parts_of_a_document_is_found_in_each() {
    let markup = "<math><mtext>a<!-- b -->c<![CDATA[<é]]>\r\nd<mglyph alt='x'/>e</mtext></math>";
    let (root, map) = xml(markup.as_bytes()).unwrap();
    let found = &places(markup, &root, &map)[1];
    let token = &elements(&root)[1].text;
    assert_eq!(token, "ac<é\nd\u{FFFC}e");
    assert_eq!(found.2, ["a", "c", "<", "é", "\r\n", "d", "<mglyph alt='x'/>", "e"]);
    // A part of several characters has all between them.
    let place = |from: &str, to: &str| markup.find(from).unwrap()..markup.find(to).unwrap() + to.len();
    assert_eq!(map.text(1, 0..2), Some(place("a<!--", "-->c")));
    assert_eq!(map.text(1, 0..0), Some(13..13));
    assert_eq!(map.text(1, 0..usize::MAX).unwrap().end, markup.find("</mtext>").unwrap());
    assert_eq!(map.text(0, 0..1), None, "it has no text");
    assert_eq!(map.text(9, 0..1), None, "there is none");
}

#[test]
fn latex_has_the_places_that_elements_are_made_from() {
    assert_places(r"\frac{é 𝔸}{\alpha}", true, &[
        ("math", r"\frac{é 𝔸}{\alpha}", &[]),
        ("mfrac", r"\frac{é 𝔸}{\alpha}", &[]),
        ("mrow", "{é 𝔸}", &[]),
        ("mi", "é", &["é"]),
        ("mi", "𝔸", &["𝔸"]),
        ("mi", r"\alpha", &[r"\alpha"]),
    ]);
    // A group of one thing is that thing.
    assert_places("{{x}}^{12}", true, &[
        ("math", "{{x}}^{12}", &[]),
        ("msup", "{{x}}^{12}", &[]),
        ("mi", "x", &["x"]),
        ("mn", "12", &["1", "2"]),
    ]);
    assert_places(r"\text{a\&é}", true, &[("math", r"\text{a\&é}", &[]), ("mtext", r"\text{a\&é}", &["a", r"\&", "é"])]);
}

/// Expressions of every kind that the parser reads.
const EXPRESSIONS: [&str; 28] = [
    r"\left( \frac{a}{b} \middle| c \right]^2",
    r"\begin{pmatrix} a & b \\ c & é \end{pmatrix}",
    r"\begin{cases} x & \text{if } y \\ 0 & \text{otherwise} \end{cases}",
    r"\begin{aligned} a &= b \\ &= c \end{aligned}",
    r"\begin{align} a &= b \tag{1} \\ c &= d \tag*{é} \end{align}",
    r"\begin{array}{c|c} 1 & 2 \\ \hline 3 & 4 \end{array}",
    r"x \tag{12}",
    r"\sqrt[3]{x+1}",
    r"\hat{x}+\widehat{abc}+\vec{é}+\overline{ab}",
    r"\overbrace{a+b}^{n}+\underbrace{c}_{m}",
    r"\binom{n}{k}+\dbinom{n}{k}",
    r"a \pmod{n}+b \bmod c",
    r"\sum_{i=0}^{n} i^2+\int_0^1 f\,dx",
    r"f'(x)+f''^2+g'_1",
    r"1 234.5+12,3",
    r"\operatorname{lcm}(a,b)+\sin x+\lim_{x\to 0} y",
    r"a \xrightarrow[b]{c} d",
    r"\not= \not\in \neq",
    r"\mathbf{ab1}+\mathbb{R}+\mathrm{d}x",
    r"\color{red}{x}+\textcolor{blue}{y}",
    r"\cancel{x}+\boxed{y}+\phantom{z}",
    r"\text{a $x^2$ b}",
    r"\stackrel{a}{=}+\overset{b}{c}+\underset{d}{e}",
    r"{}^{1}_{2}X+{}",
    r"\big( \Big[ \bigg\{",
    r"a\quad b\;c\!d~e",
    r"\substack{a \\ b}",
    r"% a comment
    x",
];

/// Every place is in the markup, an element is in the one around it, and what is one character of the
/// markup is that character of the tree.
#[track_caller]
fn assert_sound(markup: &str, root: &Node, map: &SourceMap) {
    let mut pending = vec![(root, 0..markup.len())];
    let mut index = 0;
    while let Some((node, around)) = pending.pop() {
        let place = map.element(index).unwrap();
        assert!(around.start <= place.start && place.start <= place.end && place.end <= around.end, "{markup}: {} {index} is at {place:?} in {around:?}", node.name);
        assert!(markup.get(place.clone()).is_some(), "{markup}: {} {index} {place:?}", node.name);
        for (start, character) in node.text.char_indices() {
            let own = map.text(index, start..start + character.len_utf8()).unwrap();
            assert!(place.start <= own.start && own.end <= place.end && markup.get(own.clone()).is_some(), "{markup}: {character:?} is at {own:?} in {place:?}");
        }
        index += 1;
        pending.extend(node.children.iter().rev().map(|child| (child, place.clone())));
    }
    assert_eq!(map.element(index), None);
}

#[test]
fn the_fixtures_have_sound_places_and_the_same_trees() {
    let read = |name: &str| std::fs::read_to_string(common::repository().join("tests/fixtures").join(name)).unwrap();
    let (mut expressions, mut documents) = (0, 0);
    let mut check_latex = |markup: &str| {
        let found = latex::parse_with_source(markup.as_bytes());
        assert_eq!(found.as_ref().map(|found| &found.0).map_err(|fault| &fault.error), latex::parse(markup.as_bytes()).as_ref(), "{markup}");
        match found {
            Ok((root, map)) => {
                assert_sound(markup, &root, &map);
                expressions += 1;
            }
            Err(fault) => assert!(fault.offset.is_none_or(|offset| markup.is_char_boundary(offset)), "{markup}: {fault:?}"),
        }
    };
    let formats: Value = serde_json::from_str(&read("formulas/input-formats.json")).unwrap();
    for case in formats.as_array().unwrap() {
        check_latex(case["latex"].as_str().unwrap());
    }
    for markup in EXPRESSIONS {
        check_latex(markup);
    }
    let mut check_xml = |markup: &str| {
        let found = xml(markup.as_bytes());
        assert_eq!(found.as_ref().map(|found| &found.0).map_err(|fault| &fault.error), parse(markup.as_bytes()).as_ref(), "{markup}");
        if let Ok((root, map)) = found {
            assert_sound(markup, &root, &map);
            documents += 1;
        }
    };
    for case in formats.as_array().unwrap() {
        check_xml(case["mathml"].as_str().unwrap());
    }
    let golden: Value = serde_json::from_str(&common::golden::read("layout.json")).unwrap();
    for case in golden["cases"].as_array().unwrap() {
        check_xml(case["markup"].as_str().unwrap());
    }
    assert!(expressions > 30 + EXPRESSIONS.len() / 2 && documents > 500, "{expressions} {documents}");
}

#[test]
fn a_document_in_another_encoding_has_the_places_of_its_text() {
    let text = "<?xml version='1.0' encoding='UTF-16'?><math><mi>é</mi><mi>𝔸x</mi></math>";
    let mut wide = vec![0xFF, 0xFE];
    wide.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    let (root, map) = xml(&wide).unwrap();
    let found = places(text, &root, &map);
    assert_eq!((found[1].1.as_str(), &found[2].2), ("<mi>é</mi>", &vec!["𝔸".to_string(), "x".to_string()]));
    // One that the core has a table for or the host decodes.
    let latin = b"<?xml version='1.0' encoding='ISO-8859-1'?><math><mi>\xE9</mi><mi>x</mi></math>";
    let mut decoder = |_: &str, bytes: &[u8]| Some(bytes.iter().map(|&byte| byte as char).collect::<String>());
    let (root, map) = mathml::parse_with_source(latin, &mut decoder).unwrap();
    assert_eq!(root, parse_with_decoder(latin, &mut decoder).unwrap());
    let text: String = latin.iter().map(|&byte| byte as char).collect();
    assert_eq!(places(&text, &root, &map)[2].1, "<mi>x</mi>");
}

#[test]
fn places_are_in_the_unit_that_a_binding_asks_for() {
    let markup = "<math><mi>𝔸&#x1D538;é</mi><mn>1</mn></math>";
    let (_, map) = c_interface::parse_mathml(markup.as_bytes(), &mut |_, _| None, true).unwrap();
    assert_eq!(units(markup, map.element(2).unwrap()), "<mn>1</mn>");
    let of = |range| units(markup, map.text(1, range).unwrap());
    assert_eq!([of(0..2), of(2..4), of(4..5)], ["𝔸", "&#x1D538;", "é"]);
    let latex = r"é𝔸+\ne x";
    let (_, map) = c_interface::parse_latex(latex.as_bytes(), true).unwrap();
    assert_eq!(units(latex, map.element(4).unwrap()), r"\ne");
    assert_eq!(units(latex, map.text(4, 0..1).unwrap()), r"\ne");
}

#[test]
fn a_fault_is_where_the_markup_is_wrong() {
    let fault = |markup: &str| latex::parse_with_source(markup.as_bytes()).unwrap_err();
    assert_eq!(fault(r"é+\nothing{x}").offset, Some(3));
    assert_eq!(fault(r"é+\nothing{x}").error, latex::parse(r"é+\nothing{x}".as_bytes()).unwrap_err());
    assert_eq!(fault("x}").offset, Some(1));
    assert_eq!(fault(r"\frac{a}").offset, Some(8), "at the end, where the rest is missing");
    let markup = "<math>é<mi>x</mo></math>";
    let found = xml(markup.as_bytes()).unwrap_err();
    assert!(matches!(found.error, Error::InvalidMarkup(_)));
    assert!((markup.find("</mo>").unwrap()..=markup.find("</math>").unwrap()).contains(&found.offset.unwrap()), "{found:?}");
    assert_eq!(found.to_string(), found.error.to_string());
    // An encoding that is not known has no text to have a place in.
    assert_eq!(xml(b"<?xml version='1.0' encoding='none-such'?><math/>").unwrap_err().offset, None);
}
