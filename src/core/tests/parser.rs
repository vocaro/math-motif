//! `mathml::parse`: what it reads, what it drops, and what it refuses. Ported from the Swift
//! engine's `ParserTests`.

use math_motif::Error;
use math_motif::limits;
use math_motif::mathml::{Node, parse, parse_with_decoder};

mod common;

fn read(xml: &str) -> Result<Node, Error> {
    parse(xml.as_bytes())
}

fn texts(node: &Node) -> Vec<&str> {
    node.children.iter().map(|child| child.text.as_str()).collect()
}

fn names(node: &Node) -> Vec<&str> {
    node.children.iter().map(|child| child.name.as_str()).collect()
}

#[track_caller]
fn assert_invalid(xml: &str) {
    assert_invalid_bytes(xml.as_bytes(), xml);
}

#[track_caller]
fn assert_invalid_bytes(bytes: &[u8], label: &str) {
    match parse(bytes) {
        Err(Error::InvalidMarkup(_)) => {}
        other => panic!("{label:?}: expected invalid markup, got {other:?}"),
    }
}

fn utf16(text: &str, big_endian: bool, byte_order_mark: bool) -> Vec<u8> {
    let mut units: Vec<u16> = Vec::new();
    if byte_order_mark {
        units.push(0xFEFF);
    }
    units.extend(text.encode_utf16());
    units.iter().flat_map(|unit| if big_endian { unit.to_be_bytes() } else { unit.to_le_bytes() }).collect()
}

#[test]
fn predefined_and_numeric_references() {
    let parsed = read("<math><mo>&lt;</mo><mo>&gt;</mo><mo>&amp;</mo><ms>&quot;&apos;</ms><mi>&#x3B1;</mi><mi>&#945;</mi><mi>&#x1D465;</mi></math>").unwrap();
    assert_eq!(texts(&parsed), ["<", ">", "&", "\"'", "α", "α", "𝑥"]);
}

#[test]
fn named_entities_are_refused_rather_than_dropped() {
    // Only XML's own entities are known. Dropping `&alpha;` would draw a different formula.
    assert_invalid("<math><mi>&alpha;</mi></math>");
    assert_invalid("<math><mi>f</mi><mo>&ApplyFunction;</mo><mi>x</mi></math>");
    assert_invalid("<math><mtext>a&nbsp;b</mtext></math>");
}

#[test]
fn cdata_comments_and_processing_instructions() {
    let parsed = read("<?xml version=\"1.0\"?><!-- lead --><math><mtext>a<![CDATA[ < ]]>b</mtext><!-- c --><mi>x<!-- c -->y</mi><?pi data?><mn>1</mn></math>").unwrap();
    assert_eq!(names(&parsed), ["mtext", "mi", "mn"]);
    assert_eq!(texts(&parsed), ["a < b", "xy", "1"]);
}

#[test]
fn text_outside_tokens_is_dropped() {
    let parsed = read("<math>stray<mrow> text <mi>x</mi> more </mrow><annotation>note</annotation></math>").unwrap();
    assert_eq!(parsed.text, "");
    assert_eq!(texts(&parsed), ["", ""]);
    assert_eq!(parsed.children[0].children, [Node::new("mi").with_text("x")]);
}

#[test]
fn token_text_is_kept_verbatim_for_layout_to_normalize() {
    let parsed = read("<math><mi> x </mi><mtext>a  b\n\tc</mtext></math>").unwrap();
    assert_eq!(texts(&parsed), [" x ", "a  b\n\tc"]);
}

#[test]
fn elements_inside_tokens_join_the_tokens_text() {
    let parsed = read("<math><mi>a<mglyph src=\"g.png\" alt=\"g\"/>b</mi><mtext>x<span><b>y</b></span>z</mtext></math>").unwrap();
    assert_eq!(names(&parsed), ["mi", "mtext"], "a token's element children are not its siblings");
    assert_eq!(names(&parsed.children[0]), ["mglyph"]);
    assert_eq!(parsed.children[0].text, "a\u{FFFC}b");
    assert_eq!(names(&parsed.children[1]), ["span"], "only the token's direct children are kept");
    assert!(parsed.children[1].children[0].children.is_empty());
    assert_eq!(parsed.children[1].text, "xyz");
}

#[test]
fn typed_markers_are_dropped_and_align_marks_record_their_place() {
    let parsed = read("<math><mi>a\u{FFFC}b<malignmark/>c<mglyph/></mi></math>").unwrap();
    let token = &parsed.children[0];
    assert_eq!(token.text, "abc\u{FFFC}");
    assert_eq!(names(token), ["malignmark", "mglyph"]);
    assert_eq!(token.children[0].token_text_offset, Some(2));
    // An mglyph nested deeper than the token's own children is no marker.
    let nested = read("<math><mi>a<span><mglyph/></span></mi></math>").unwrap();
    assert_eq!(nested.children[0].text, "a");
}

#[test]
fn attributes_keep_their_values_and_lose_namespace_prefixes() {
    let parsed = read("<m:math xmlns:m=\"http://www.w3.org/1998/Math/MathML\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" display=\"block\" alttext=\"a &lt; b\"><m:mi mathvariant=\"bold\" xlink:href=\"#x\" id=\"i1\">x</m:mi></m:math>").unwrap();
    assert_eq!(parsed, Node::new("math").with_attribute("display", "block").with_attribute("alttext", "a < b").with_children(vec![
        Node::new("mi").with_attribute("mathvariant", "bold").with_attribute("href", "#x").with_attribute("id", "i1").with_text("x"),
    ]));
}

#[test]
fn attributes_of_other_namespaces_are_ignored() {
    // Before and after the element's own, whose value they do not replace.
    let parsed = read("<math xmlns:d=\"urn:x\"><mi d:mathcolor=\"red\" mathcolor=\"blue\" d:mathsize=\"40px\" xml:id=\"i\">x</mi><mi mathcolor=\"blue\" d:mathcolor=\"red\">y</mi></math>").unwrap();
    assert_eq!(parsed, Node::new("math").with_children(vec![
        Node::new("mi").with_attribute("mathcolor", "blue").with_attribute("id", "i").with_text("x"),
        Node::new("mi").with_attribute("mathcolor", "blue").with_text("y"),
    ]));
}

#[test]
fn prefixed_default_and_absent_namespaces_read_the_same() {
    let plain = read("<math><mfrac><mi>a</mi><mn>2</mn></mfrac></math>").unwrap();
    let defaulted = read("<math xmlns=\"http://www.w3.org/1998/Math/MathML\"><mfrac><mi>a</mi><mn>2</mn></mfrac></math>").unwrap();
    let prefixed = read("<mml:math xmlns:mml=\"http://www.w3.org/1998/Math/MathML\"><mml:mfrac><mml:mi>a</mml:mi><mml:mn>2</mml:mn></mml:mfrac></mml:math>").unwrap();
    assert_eq!(plain, defaulted);
    assert_eq!(plain, prefixed);
}

#[test]
fn any_root_element_is_returned() {
    assert_eq!(read("<mrow><mi>x</mi></mrow>").unwrap(), Node::new("mrow").with_children(vec![Node::new("mi").with_text("x")]));
    assert_eq!(read("<math/>").unwrap(), Node::new("math"));
}

#[test]
fn encodings() {
    let expected = Node::new("math").with_children(vec![Node::new("mi").with_text("α"), Node::new("mo").with_text("−")]);
    let body = "<math><mi>α</mi><mo>−</mo></math>";
    assert_eq!(read(body).unwrap(), expected);
    assert_eq!(read(&format!("\u{FEFF}{body}")).unwrap(), expected, "UTF-8 with a byte order mark");
    let declared = format!("<?xml version=\"1.0\" encoding=\"UTF-16\"?>{body}");
    for (big_endian, byte_order_mark) in [(false, true), (true, true), (false, false), (true, false)] {
        assert_eq!(parse(&utf16(&declared, big_endian, byte_order_mark)).unwrap(), expected,
                   "UTF-16, big-endian {big_endian}, byte order mark {byte_order_mark}");
    }
    assert_eq!(read(&format!("<?xml version=\"1.0\" encoding=\"utf8\"?>{body}")).unwrap(), expected);
    assert_invalid_bytes(b"\xFF\xFE<\0m\0a", "half a UTF-16 unit");
    assert_invalid_bytes(b"\xFF\xFE<\0\x00\xD8>\0", "an unpaired surrogate");
    // Bytes that are not the encoding, an unknown encoding, and UTF-16 declared in ASCII.
    assert_invalid_bytes(b"<math><mi>\xFF</mi></math>", "malformed UTF-8");
    assert_invalid_bytes(b"<?xml version=\"1.0\" encoding=\"klingon\"?><math/>", "unknown encoding");
    assert_invalid_bytes(declared.as_bytes(), "UTF-16 declared in ASCII");
}

#[cfg(feature = "encodings")]
#[test]
fn declared_encodings() {
    let latin1: Vec<u8> = "<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?><math><mi>\u{E9}</mi></math>".chars().map(|c| c as u8).collect();
    assert_eq!(parse(&latin1).unwrap(), Node::new("math").with_children(vec![Node::new("mi").with_text("é")]));
    let single_quoted: Vec<u8> = "<?xml version='1.0' encoding = 'windows-1252'?><math><mi>\u{80}</mi></math>".chars().map(|c| c as u8).collect();
    assert_eq!(parse(&single_quoted).unwrap().children[0].text, "€");
}

/// The bytes of a document in `shared-encodings.tsv`, where `%` and two hexadecimal digits are one byte.
fn unescaped(document: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut rest = document.as_bytes();
    while let [first, tail @ ..] = rest {
        match (first, tail) {
            (b'%', [high, low, tail @ ..]) => {
                bytes.push(u8::from_str_radix(std::str::from_utf8(&[*high, *low]).unwrap(), 16).unwrap());
                rest = tail;
            }
            _ => {
                bytes.push(*first);
                rest = tail;
            }
        }
    }
    bytes
}

/// A host's decoder, with the two encodings that the shared cases read and one that is not ASCII's.
fn host(name: &str, bytes: &[u8]) -> Option<String> {
    let windows = |byte: u8| if byte == 0x80 { '€' } else { char::from(byte) };
    match name.to_ascii_lowercase().as_str() {
        "iso-8859-1" => Some(bytes.iter().map(|&byte| char::from(byte)).collect()),
        "windows-1252" => Some(bytes.iter().map(|&byte| windows(byte)).collect()),
        "ibm037" => Some(bytes.iter().map(|&byte| char::from(byte ^ 0x40)).collect()),
        _ => None,
    }
}

/// The cases that every binding runs: the same answer whoever decodes, the core's tables or a host.
#[test]
fn shared_encoding_declarations() {
    let file = common::repository().join("tests/fixtures/ExternalFixtures/layout/shared-encodings.tsv");
    let lines: Vec<String> = std::fs::read_to_string(file).unwrap().lines().map(str::to_string).collect();
    assert_eq!(lines.len(), 27);
    for line in &lines {
        let fields: Vec<&str> = line.split('\t').collect();
        let [id, outcome, document, text] = fields[..] else { panic!("{line:?} is not a case") };
        let mut asked = Vec::new();
        let result = parse_with_decoder(&unescaped(document), &mut |name, bytes| {
            asked.push(name.to_string());
            host(name, bytes)
        });
        assert_eq!(asked.is_empty(), cfg!(feature = "encodings") || !matches!(id, "latin-1" | "single-quotes" | "lowercase-name" | "unknown-name" | "ebcdic-in-ascii" | "shift-jis-malformed"), "{id}: {asked:?}");
        match outcome {
            "text" => assert_eq!(result.unwrap_or_else(|error| panic!("{id}: {error:?}")).children[0].text, text, "{id}"),
            "encoding" => assert_eq!(result, Err(Error::InvalidMarkup("encoding".into())), "{id}"),
            _ => panic!("{id} has the outcome {outcome:?}"),
        }
    }
}

/// The bound is on the document's bytes, whatever they come to as text.
#[test]
fn a_declared_encoding_is_bounded_by_its_bytes() {
    let (open, close) = ("<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?><math><!--", "--><mi>x</mi></math>");
    let mut document = open.as_bytes().to_vec();
    document.resize(limits::MARKUP_BYTES - close.len(), 0xE9);
    document.extend(close.as_bytes());
    let mut calls = 0;
    let mut decoder = |name: &str, bytes: &[u8]| {
        calls += 1;
        host(name, bytes)
    };
    assert_eq!(parse_with_decoder(&document, &mut decoder).unwrap().children, [Node::new("mi").with_text("x")], "4 MiB that is longer as UTF-8");
    document.insert(open.len(), 0xE9);
    assert_eq!(parse_with_decoder(&document, &mut decoder), Err(Error::LimitExceeded));
    assert_eq!(calls, usize::from(!cfg!(feature = "encodings")), "a document past the bound is not decoded");
}

#[test]
fn malformed_documents_are_invalid_markup() {
    for document in [
        "", " ", "not xml", "<math>", "<math><mi>x</math>", "<math><mi>x</mn></math>", "</math>",
        "<math><mi>x</mi></math><math/>", "<math><mi>x</mi></math>trailing", "<math><mi a=\"1\" a=\"2\">x</mi></math>",
        "<math><mi a=1>x</mi></math>", "<math><mi>&#0;</mi></math>", "<math><mi>&#x110000;</mi></math>",
        "<math><mi>a & b</mi></math>", "<math><mi>a < b</mi></math>",
    ] {
        assert_invalid(document);
    }
}

#[test]
fn document_type_declarations_are_refused() {
    let internal = r#"<!DOCTYPE math [<!ENTITY a "aaaa">]><math><mi>&a;</mi></math>"#;
    let external = r#"<!DOCTYPE math PUBLIC "-//W3C//DTD MathML 3.0//EN" "http://www.w3.org/Math/DTD/mathml3/mathml3.dtd"><math><mi>x</mi></math>"#;
    for document in [internal.to_string(), external.to_string(), format!("<?xml version=\"1.0\"?>\n{internal}"), format!("\u{FEFF}{internal}"), "<!DOCTYPE math><math/>".to_string()] {
        assert_invalid(&document);
    }
}

#[test]
fn declaration_like_text_is_inert() {
    let document = "<!-- <!DOCTYPE fake> --><?pi <!DOCTYPE fake> ?><math><mtext><![CDATA[<!DOCTYPE fake>]]></mtext></math>";
    assert_eq!(read(document).unwrap().children[0].text, "<!DOCTYPE fake>");
    for malformed in ["<math><m:mi>x</m:mi></math>", "<math><mi>\u{1}</mi></math>"] {
        assert_invalid(malformed);
    }
}

/// The refusal holds in every encoding, not only where the bytes of `<!DOCTYPE` are ASCII.
#[test]
fn document_type_declarations_are_refused_in_utf16() {
    let document = r#"<?xml version="1.0" encoding="UTF-16"?><!DOCTYPE math [<!ENTITY a "block">]><math display="&a;"><mi>&a;</mi></math>"#;
    for (big_endian, byte_order_mark) in [(false, true), (true, true), (false, false), (true, false)] {
        assert_invalid_bytes(&utf16(document, big_endian, byte_order_mark), "UTF-16 DOCTYPE");
    }
}

#[test]
fn input_larger_than_four_mebibytes_is_refused() {
    let (open, close) = ("<math><!--", "--><mi>x</mi></math>");
    let padded = format!("{open}{}{close}", "p".repeat(limits::MARKUP_BYTES - open.len() - close.len()));
    assert_eq!(padded.len(), limits::MARKUP_BYTES);
    assert_eq!(read(&padded).unwrap().children, [Node::new("mi").with_text("x")], "exactly 4 MiB is read");
    assert_eq!(read(&format!("{open}p{}", &padded[open.len()..])), Err(Error::LimitExceeded));
}

fn nested(levels: usize) -> String {
    // `levels` elements deep: math, then mrows, then the mi.
    format!("<math>{}<mi>x</mi>{}</math>", "<mrow>".repeat(levels - 2), "</mrow>".repeat(levels - 2))
}

#[test]
fn depth_limit_is_exactly_sixty_four_levels() {
    assert!(read(&nested(limits::DEPTH)).is_ok());
    assert_eq!(read(&nested(limits::DEPTH + 1)), Err(Error::LimitExceeded));
    // Far deeper markup is refused the same way, without exhausting the stack.
    assert_eq!(read(&nested(200_000)), Err(Error::LimitExceeded));
}

#[test]
fn node_limit_is_exactly_twenty_thousand_elements() {
    let wide = |elements: usize| format!("<math>{}</math>", "<mi>x</mi>".repeat(elements - 1));
    assert_eq!(read(&wide(limits::NODES)).unwrap().children.len(), limits::NODES - 1);
    assert_eq!(read(&wide(limits::NODES + 1)), Err(Error::LimitExceeded));
    // Elements inside tokens count too.
    assert_eq!(read(&format!("<math><mi>{}</mi></math>", "<mglyph/>".repeat(limits::NODES))), Err(Error::LimitExceeded));
    // So do elements nested deep inside a token, which do not count toward depth.
    let deep_in_token = format!("<math><mi>{}x{}</mi></math>", "<b>".repeat(100), "</b>".repeat(100));
    assert_eq!(read(&deep_in_token).unwrap().children[0].text, "x");
}

#[test]
fn a_deep_host_built_tree_drops_without_overflow() {
    let mut node = Node::new("mi").with_text("x");
    for _ in 0..1_000_000 {
        node = Node::new("mrow").with_children(vec![node]);
    }
    drop(node);
}
