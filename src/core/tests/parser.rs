//! `mathml::parse`: what it reads, what it drops, and what it refuses. The documents that every binding
//! parses too are in `shared-parser.tsv`; here are the bounds and what only this crate has.

use math_motif::Error;
use math_motif::limits::{self, Limit};
use math_motif::mathml::{Node, parse, parse_with_decoder};

mod common;

fn read(xml: &str) -> Result<Node, Error> {
    parse(xml.as_bytes())
}

#[cfg(feature = "encodings")]
#[test]
fn declared_encodings() {
    let latin1: Vec<u8> = "<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?><math><mi>\u{E9}</mi></math>".chars().map(|c| c as u8).collect();
    assert_eq!(parse(&latin1).unwrap(), Node::new("math").with_children(vec![Node::new("mi").with_text("é")]));
    let single_quoted: Vec<u8> = "<?xml version='1.0' encoding = 'windows-1252'?><math><mi>\u{80}</mi></math>".chars().map(|c| c as u8).collect();
    assert_eq!(parse(&single_quoted).unwrap().children[0].text, "€");
}

/// The bytes of a document in `shared-encodings.tsv` or `shared-parser.tsv`, where `%` and two hexadecimal digits are one byte.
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

/// A tree on one line, as `shared-parser.tsv` has it: a name, attributes by name, text, where a mark stands
/// as the text before it, and children.
fn described(node: &Node, parent: &str) -> String {
    let mut line = node.name.clone();
    if !node.attributes.is_empty() {
        let attributes: Vec<String> = node.attributes.iter().map(|(name, value)| format!("{name}=\"{value}\"")).collect();
        line += &format!("[{}]", attributes.join(" "));
    }
    if !node.text.is_empty() {
        line += &format!("\"{}\"", node.text);
    }
    if let Some(offset) = node.token_text_offset {
        line += &format!("@\"{}\"", &parent[..offset]);
    }
    if !node.children.is_empty() {
        let children: Vec<String> = node.children.iter().map(|child| described(child, &node.text)).collect();
        line += &format!("({})", children.join(" "));
    }
    line
}

/// The cases that every binding runs: the same tree, or the same refusal for the same reason.
#[test]
fn shared_documents() {
    let file = common::repository().join("tests/fixtures/formulas/shared-parser.tsv");
    let lines: Vec<String> = std::fs::read_to_string(file).unwrap().lines().map(str::to_string).collect();
    assert_eq!(lines.len(), 59);
    for line in &lines {
        let fields: Vec<&str> = line.split('\t').collect();
        let [id, outcome, document, expected] = fields[..] else { panic!("{line:?} is not a case") };
        let expected = String::from_utf8(unescaped(expected)).unwrap();
        let result = match parse(&unescaped(document)) {
            Ok(root) => ("tree", described(&root, "")),
            Err(Error::InvalidMarkup(reason)) => ("invalid", reason),
            Err(Error::LimitExceeded(_)) => ("limit", "-".to_string()),
            Err(other) => panic!("{id}: {other:?}"),
        };
        assert_eq!(result, (outcome, expected), "{id}");
    }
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
    let file = common::repository().join("tests/fixtures/formulas/shared-encodings.tsv");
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
    assert_eq!(parse_with_decoder(&document, &mut decoder), Err(Error::LimitExceeded(Limit::MarkupBytes)));
    assert_eq!(calls, usize::from(!cfg!(feature = "encodings")), "a document past the bound is not decoded");
}

#[test]
fn input_larger_than_four_mebibytes_is_refused() {
    let (open, close) = ("<math><!--", "--><mi>x</mi></math>");
    let padded = format!("{open}{}{close}", "p".repeat(limits::MARKUP_BYTES - open.len() - close.len()));
    assert_eq!(padded.len(), limits::MARKUP_BYTES);
    assert_eq!(read(&padded).unwrap().children, [Node::new("mi").with_text("x")], "exactly 4 MiB is read");
    assert_eq!(read(&format!("{open}p{}", &padded[open.len()..])), Err(Error::LimitExceeded(Limit::MarkupBytes)));
}

fn nested(levels: usize) -> String {
    // `levels` elements deep: math, then mrows, then the mi.
    format!("<math>{}<mi>x</mi>{}</math>", "<mrow>".repeat(levels - 2), "</mrow>".repeat(levels - 2))
}

#[test]
fn depth_limit_is_exactly_sixty_four_levels() {
    assert!(read(&nested(limits::DEPTH)).is_ok());
    assert_eq!(read(&nested(limits::DEPTH + 1)), Err(Error::LimitExceeded(Limit::Depth)));
    // Far deeper markup is refused the same way, without exhausting the stack.
    assert_eq!(read(&nested(limits::NODES)), Err(Error::LimitExceeded(Limit::Depth)));
    assert_eq!(read(&nested(200_000)), Err(Error::LimitExceeded(Limit::Nodes)));
}

#[test]
fn node_limit_is_exactly_twenty_thousand_elements() {
    let wide = |elements: usize| format!("<math>{}</math>", "<mi>x</mi>".repeat(elements - 1));
    assert_eq!(read(&wide(limits::NODES)).unwrap().children.len(), limits::NODES - 1);
    assert_eq!(read(&wide(limits::NODES + 1)), Err(Error::LimitExceeded(Limit::Nodes)));
    // Elements inside tokens count too.
    assert_eq!(read(&format!("<math><mi>{}</mi></math>", "<mglyph/>".repeat(limits::NODES))), Err(Error::LimitExceeded(Limit::Nodes)));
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

#[test]
fn comments_and_text_count_toward_the_nodes_of_a_document() {
    let commented = |comments: usize| format!("<math>{}<mi>x</mi></math>", "<!---->".repeat(comments));
    assert!(read(&commented(limits::MARKUP_NODES / 2)).is_ok());
    assert_eq!(read(&commented(limits::MARKUP_NODES)), Err(Error::LimitExceeded(Limit::MarkupNodes)));
    // A formula of as many elements as it may have, with text and a comment between them all.
    let full = format!("<math>{}</math>", "\n<mi>x</mi><!-- -->".repeat(limits::NODES - 1));
    assert_eq!(read(&full).unwrap().children.len(), limits::NODES - 1);
}

#[test]
fn attributes_are_bounded_for_an_element_and_a_document() {
    let attributes = |count: usize| (0..count).map(|index| format!(" a{index} = '>=<'")).collect::<String>().replace('<', "&lt;");
    let element = |count: usize| format!("<mi{}>x</mi>", attributes(count));
    let formula = read(&element(limits::ELEMENT_ATTRIBUTES)).unwrap();
    assert_eq!((formula.attributes.len(), formula.attributes["a7"].as_str()), (limits::ELEMENT_ATTRIBUTES, ">=<"));
    assert_eq!(read(&element(limits::ELEMENT_ATTRIBUTES + 1)), Err(Error::LimitExceeded(Limit::ElementAttributes)));
    let document = |elements: usize| format!("<math>{}</math>", element(200).repeat(elements));
    assert!(read(&document(limits::ATTRIBUTES / 200)).is_ok());
    assert_eq!(read(&document(limits::ATTRIBUTES / 200 + 1)), Err(Error::LimitExceeded(Limit::Attributes)));
}

#[test]
fn namespace_declarations_are_bounded() {
    let declared = |count: usize| (0..count).map(|index| format!(" xmlns:n{index}=\"u\"")).collect::<String>();
    // As a word processor writes them: many on the root, and one on every element.
    let usual = format!("<math{}>{}</math>", declared(40), "<mi xmlns=\"http://www.w3.org/1998/Math/MathML\">x</mi>".repeat(limits::NODES - 1));
    assert!(read(&usual).is_ok());
    let nested = format!("<math{0}><mrow{0}>{1}</mrow></math>", declared(250), "<mi xmlns=\"u\">x</mi>".repeat(10_000));
    assert_eq!(read(&nested), Err(Error::LimitExceeded(Limit::NamespaceWork)));
}

/// What looks like markup in a comment, a CDATA section, a processing instruction or a value is not
/// counted, and a malformed document is malformed whatever it holds.
#[test]
fn only_markup_counts_toward_the_bounds() {
    let tags = "<mi a='b'>".repeat(limits::NODES + 1);
    assert_eq!(read(&format!("<math><!--{tags}--><?p {tags}?><mi>x</mi></math>")).unwrap().children, [Node::new("mi").with_text("x")]);
    assert_eq!(read(&format!("<mtext><![CDATA[{tags}]]></mtext>")).unwrap().text, tags);
    for malformed in ["<math", "<math a", "<math a=", "<math a='", "<math a='b", "<math a=b>", "<math><!--", "<math><![CDATA[", "<math><?p", "</math>", "<math></math", "<", "<>", "<math a='é"] {
        assert!(matches!(read(malformed), Err(Error::InvalidMarkup(_))), "{malformed}");
    }
}
