//! The XML reader.

use std::ops::Range;

use roxmltree::{NodeType, ParsingOptions};

use crate::error::Error;
use crate::limits::{self, Limit};
use crate::source::{Recorder, SourceError, SourceMap};

use super::{GLYPH_MARKER, Node};

/// That of `xml:lang`.
const XML_NAMESPACE: &str = "http://www.w3.org/XML/1998/namespace";

/// The namespaces whose attributes are read, beside those without one. MathML 3 (2.1.6) allows
/// attributes of any other namespace on every element, and says that they are ignored.
const ATTRIBUTE_NAMESPACES: [&str; 3] = [
    "http://www.w3.org/1998/Math/MathML",
    XML_NAMESPACE,
    // `xlink:href`, which MathML 2 had for links.
    "http://www.w3.org/1999/xlink",
];

/// Parses a MathML document or fragment from its bytes: UTF-8, UTF-16 with a byte order mark or
/// starting with `<`, or the ASCII-compatible encoding its XML declaration names.
///
/// Elements are read whatever their names: layout refuses those it does not lay out.
///
/// ```
/// let formula = math_motif::mathml::parse(b"<math><mi>x</mi></math>").unwrap();
/// assert_eq!(formula.name, "math");
/// assert_eq!(formula.children[0].text, "x");
/// ```
///
/// # Errors
///
/// - [`Error::InvalidMarkup`] for XML that does not parse, for a document type declaration, and
///   for bytes that are not text in the document's encoding, or whose encoding is not known.
/// - [`Error::LimitExceeded`] for more than [`limits::MARKUP_BYTES`] bytes, for nesting deeper
///   than [`limits::DEPTH`] and for more than [`limits::NODES`] elements.
pub fn parse(bytes: &[u8]) -> Result<Node, Error> {
    parse_with_decoder(bytes, &mut |_, _| None)
}

/// [`parse`], with the host's decoder for the encoding that an XML declaration names. A build with
/// the `encodings` feature has tables of its own, and does not call it.
///
/// ```
/// let latin = b"<?xml version='1.0' encoding='ISO-8859-1'?><math><mi>\xE9</mi></math>";
/// let formula = math_motif::mathml::parse_with_decoder(latin, &mut |name, bytes| {
///     (name == "ISO-8859-1").then(|| bytes.iter().map(|&byte| char::from(byte)).collect())
/// });
/// assert_eq!(formula.unwrap().children[0].text, "é");
/// ```
///
/// # Errors
///
/// As [`parse`]. An encoding that the decoder returns `None` for is not known.
pub fn parse_with_decoder(bytes: &[u8], decoder: Decoder) -> Result<Node, Error> {
    parse_document(&checked(bytes, decoder)?, None).map_err(|fault| fault.error)
}

/// [`parse_with_decoder`], with where in the document each element and character is. A decoder that knows no
/// encoding is `&mut |_, _| None`.
///
/// ```
/// let markup = "<math><mo>&lt;</mo><mi>é</mi></math>";
/// let (formula, map) = math_motif::mathml::parse_with_source(markup.as_bytes(), &mut |_, _| None).unwrap();
/// assert_eq!(formula.children[1].text, "é");
/// assert_eq!(&markup[map.element(2).unwrap()], "<mi>é</mi>");
/// assert_eq!(&markup[map.text(1, 0..1).unwrap()], "&lt;");
/// ```
///
/// # Errors
///
/// As [`parse`], with the place of the fault where the parser knows it.
pub fn parse_with_source(bytes: &[u8], decoder: Decoder) -> Result<(Node, SourceMap), SourceError> {
    parse_in(bytes, decoder, false)
}

/// [`parse_with_source`], with places in UTF-16 units where `utf16` says so.
pub(crate) fn parse_in(bytes: &[u8], decoder: Decoder, utf16: bool) -> Result<(Node, SourceMap), SourceError> {
    let text = checked(bytes, decoder).map_err(|error| SourceError::new(error, None))?;
    let mut recorder = Recorder::default();
    match parse_document(&text, Some(&mut recorder)) {
        Ok(root) => {
            let map = recorder.finish();
            let map = if utf16 { map.in_utf16(&text, &root) } else { map };
            Ok((root, map))
        }
        Err(fault) => Err(if utf16 { fault.in_utf16(&text) } else { fault }),
    }
}

/// The text of a document that is not too long. The bound is on its bytes, in whatever encoding.
fn checked(bytes: &[u8], decoder: Decoder) -> Result<String, Error> {
    if bytes.len() > limits::MARKUP_BYTES { return Err(Error::LimitExceeded(Limit::MarkupBytes)); }
    decode(bytes, decoder)
}

/// What decodes a document in an encoding that is not Unicode's, where the build leaves the tables
/// to the host: the name that the XML declaration has, and the bytes of the whole document. The
/// name is 1 to 64 ASCII letters, digits and `-`, `_`, `.` or `:`, and does not begin with `utf`.
/// `None` is for a name that the host does not know, and for bytes that are not text in that
/// encoding.
pub type Decoder<'a> = &'a mut dyn FnMut(&str, &[u8]) -> Option<String>;

/// Refuses a document whose elements, attributes or namespace declarations are past the bounds,
/// before a tree of it is built: the tree takes many times the memory of the text, and time that
/// grows with the square of an element's attributes. A document that is not well-formed is counted
/// as far as it is, and left to the parser to refuse.
fn check_bounds(text: &str) -> Result<(), SourceError> {
    let past = |limit: Limit, rest: &str| Err(SourceError::new(Error::LimitExceeded(limit), Some(text.len() - rest.len())));
    let (mut elements, mut attributes, mut work) = (0, 0, 0usize);
    // The namespace declarations in scope in each open element.
    let mut scopes = vec![0usize];
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        rest = &rest[at..];
        let skipped = [("<!--", "-->"), ("<![CDATA[", "]]>"), ("<?", "?>"), ("</", ">")].into_iter().find(|(open, _)| rest.starts_with(open));
        if let Some((open, close)) = skipped {
            if open == "</" && scopes.len() > 1 { scopes.pop(); }
            let Some(end) = rest[open.len()..].find(close) else { return Ok(()) };
            rest = &rest[open.len() + end + close.len()..];
            continue;
        }
        if rest.starts_with("<!") { return Ok(()); }
        elements += 1;
        let element = rest;
        let (mut own, mut declared, mut prefixed) = (0, 0, 0);
        let mut tag = &rest[1..];
        let closed = loop {
            // Outside quotes, an attribute has the one `=`.
            let Some(at) = tag.find(['=', '>']) else { return Ok(()) };
            if tag.as_bytes()[at] == b'>' {
                rest = &tag[at + 1..];
                break tag[..at].ends_with('/');
            }
            own += 1;
            let name = tag[..at].split_ascii_whitespace().next_back().unwrap_or_default();
            if name == "xmlns" || name.starts_with("xmlns:") {
                declared += 1;
            } else if name.contains(':') {
                prefixed += 1;
            }
            let value = tag[at + 1..].trim_ascii_start();
            let Some(quote) = value.chars().next().filter(|quote| ['"', '\''].contains(quote)) else { return Ok(()) };
            let Some(end) = value[1..].find(quote) else { return Ok(()) };
            tag = &value[end + 2..];
            if own > limits::ELEMENT_ATTRIBUTES { return past(Limit::ElementAttributes, &rest[..]); }
        };
        attributes += own;
        let scope = scopes.last().unwrap() + declared;
        work += scope * (1 + declared + prefixed);
        for (count, bound, limit) in [
            (elements, limits::NODES, Limit::Nodes),
            (attributes, limits::ATTRIBUTES, Limit::Attributes),
            (work, limits::NAMESPACE_WORK, Limit::NamespaceWork),
        ] {
            if count > bound { return past(limit, element); }
        }
        if !closed { scopes.push(scope); }
    }
    Ok(())
}

fn parse_document(text: &str, recorder: Option<&mut Recorder>) -> Result<Node, SourceError> {
    check_bounds(text)?;
    let options = ParsingOptions {
        allow_dtd: false,
        nodes_limit: limits::MARKUP_NODES as u32,
        ..ParsingOptions::default()
    };
    let document = roxmltree::Document::parse_with_options(text, options).map_err(|error| {
        let offset = fault(text, &error);
        let error = match error {
            roxmltree::Error::DtdDetected => Error::InvalidMarkup("DOCTYPE".into()),
            roxmltree::Error::NodesLimitReached => Error::LimitExceeded(Limit::MarkupNodes),
            other => Error::InvalidMarkup(other.to_string()),
        };
        SourceError::new(error, offset)
    })?;
    build(&document, recorder)
}

/// Where in `text` the XML parser found `error`.
fn fault(text: &str, error: &roxmltree::Error) -> Option<usize> {
    match error {
        roxmltree::Error::DtdDetected => return doctype(text),
        // What is missing is missing at the end.
        roxmltree::Error::NoRootNode | roxmltree::Error::UnclosedRootNode | roxmltree::Error::UnexpectedEndOfStream => return Some(text.len()),
        roxmltree::Error::NodesLimitReached | roxmltree::Error::AttributesLimitReached | roxmltree::Error::NamespacesLimitReached => return None,
        _ => {}
    }
    let place = error.pos();
    let (row, column) = (place.row.checked_sub(1)? as usize, place.col.checked_sub(1)? as usize);
    let line = text.split_inclusive('\n').nth(row).unwrap_or_default();
    let start = if row == 0 { 0 } else { text.match_indices('\n').nth(row - 1).map_or(text.len(), |(at, _)| at + 1) };
    Some(start + line.char_indices().nth(column).map_or(line.len(), |(at, _)| at))
}

/// Where the document type declaration is, which only comments, processing instructions and white space can
/// be before.
fn doctype(text: &str) -> Option<usize> {
    let mut rest = text;
    loop {
        rest = rest.trim_ascii_start();
        let (open, close) = [("<!--", "-->"), ("<?", "?>")].into_iter().find(|(open, _)| rest.starts_with(open)).unwrap_or_default();
        if open.is_empty() {
            return rest.starts_with("<!DOCTYPE").then(|| text.len() - rest.len());
        }
        rest = rest[open.len()..].split_once(close)?.1;
    }
}

/// The document's text, decoded without replacement: malformed bytes are invalid markup.
fn decode(bytes: &[u8], decoder: Decoder) -> Result<String, Error> {
    match bytes {
        [0xEF, 0xBB, 0xBF, rest @ ..] => utf8(rest),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, u16::from_be_bytes),
        [0xFF, 0xFE, rest @ ..] => utf16(rest, u16::from_le_bytes),
        // XML 1.0, appendix F: `<` in UTF-16 without a byte order mark.
        [0, b'<', ..] => utf16(bytes, u16::from_be_bytes),
        [b'<', 0, ..] => utf16(bytes, u16::from_le_bytes),
        _ => match declared_encoding(bytes) {
            Some(label) if !label.eq_ignore_ascii_case(b"utf-8") && !label.eq_ignore_ascii_case(b"utf8") => declared(bytes, label, decoder),
            _ => utf8(bytes),
        },
    }
}

fn unreadable() -> Error {
    Error::InvalidMarkup("encoding".into())
}

fn utf8(bytes: &[u8]) -> Result<String, Error> {
    std::str::from_utf8(bytes).map(str::to_string).map_err(|_| unreadable())
}

fn utf16(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> Result<String, Error> {
    let (pairs, []) = bytes.as_chunks::<2>() else { return Err(unreadable()) };
    char::decode_utf16(pairs.iter().map(|pair| unit(*pair))).collect::<Result<_, _>>().map_err(|_| unreadable())
}

/// The text of a document whose declaration, in ASCII, names an encoding other than UTF-8. The
/// rules on the name and on the text are the same whoever has the tables.
fn declared(bytes: &[u8], label: &[u8], decoder: Decoder) -> Result<String, Error> {
    // A name is letters, digits and a few signs, so a host can look it up as it is.
    let is_name = !label.is_empty() && label.len() <= 64 && label.iter().all(|byte| byte.is_ascii_alphanumeric() || b"-_.:".contains(byte));
    // A document that says UTF-16 in ASCII is not UTF-16, and UTF-8 has no other name here.
    let is_unicode = label.len() >= 3 && label[..3].eq_ignore_ascii_case(b"utf");
    let name = std::str::from_utf8(label).ok().filter(|_| is_name && !is_unicode).ok_or_else(unreadable)?;
    // The declaration was read as ASCII, so in this encoding it must say the same.
    tables(bytes, name, decoder).filter(|text| text.starts_with("<?xml")).ok_or_else(unreadable)
}

/// `bytes` in the ASCII-compatible encoding with this name, by the tables of encoding_rs.
#[cfg(feature = "encodings")]
fn tables(bytes: &[u8], name: &str, _: Decoder) -> Option<String> {
    encoding_rs::Encoding::for_label(name.as_bytes())
        .filter(|encoding| encoding.is_ascii_compatible())
        .and_then(|encoding| encoding.decode_without_bom_handling_and_without_replacement(bytes))
        .map(|text| text.into_owned())
}

/// The host has the tables.
#[cfg(not(feature = "encodings"))]
fn tables(bytes: &[u8], name: &str, decoder: Decoder) -> Option<String> {
    decoder(name, bytes)
}

/// The `encoding` of an XML declaration at the start of ASCII-compatible bytes. Every binding reads
/// a declaration through this, so each gives the same answer for one that is malformed.
fn declared_encoding(bytes: &[u8]) -> Option<&[u8]> {
    let declaration = bytes.strip_prefix(b"<?xml")?;
    let end = declaration.windows(2).position(|pair| pair == b"?>")?;
    let declaration = &declaration[..end];
    let at = declaration.windows(8).position(|word| word == b"encoding")?;
    let rest = &declaration[at + 8..];
    let rest = rest.trim_ascii_start().strip_prefix(b"=")?.trim_ascii_start();
    let quote = *rest.first().filter(|&&quote| quote == b'"' || quote == b'\'')?;
    let value = &rest[1..];
    Some(&value[..value.iter().position(|&byte| byte == quote)?])
}

/// Builds MathML from a stream of element starts, ends, and decoded text, within the bounds.
#[derive(Default)]
struct TreeBuilder<'a> {
    stack: Vec<Node>,
    /// Where each element of the stack is in the document, by the index that the recorder gave it.
    recorded: Vec<usize>,
    recorder: Option<&'a mut Recorder>,
    root: Option<Node>,
    elements: usize,
    // Depth of elements inside a token, whose text joins the token's.
    token_depth: usize,
}

impl TreeBuilder<'_> {
    fn open(&mut self, name: &str, attributes: impl IntoIterator<Item = (String, String)>, markup: Range<usize>) -> Result<(), Error> {
        self.elements += 1;
        if self.elements > limits::NODES || self.stack.len() >= limits::DEPTH {
            return Err(Error::LimitExceeded(if self.elements > limits::NODES { Limit::Nodes } else { Limit::Depth }));
        }
        if self.token_depth > 0 {
            self.token_depth += 1;
            return Ok(());
        }
        let mut element = Node::new(name);
        element.attributes.extend(attributes);
        let index = self.recorder.as_deref_mut().map(|recorder| recorder.element(markup.clone()));
        match self.stack.last_mut().filter(|parent| parent.is_token()) {
            Some(token) => {
                if element.name == "malignmark" {
                    element.token_text_offset = Some(token.text.len());
                }
                if element.name == "mglyph" {
                    let start = token.text.len();
                    token.text.push(GLYPH_MARKER);
                    if let (Some(recorder), Some(&of)) = (self.recorder.as_deref_mut(), self.recorded.last()) {
                        recorder.text(of, start..token.text.len(), markup, false);
                    }
                }
                token.children.push(element);
                self.token_depth = 1;
            }
            None => {
                // A `sep` parts the text of its `cn`, and markup in a `ci` may have text around it.
                element.token_text_offset = self.stack.last().filter(|parent| parent.holds_text()).map(|parent| parent.text.len());
                self.stack.push(element);
                self.recorded.extend(index);
            }
        }
        Ok(())
    }

    fn close(&mut self) -> Result<(), Error> {
        if self.token_depth > 0 {
            self.token_depth -= 1;
            return Ok(());
        }
        self.recorded.pop();
        let element = self.stack.pop().ok_or_else(|| Error::InvalidMarkup("XML".into()))?;
        match self.stack.last_mut() {
            Some(parent) => parent.children.push(element),
            None if self.root.is_some() => return Err(Error::InvalidMarkup("XML".into())),
            None => self.root = Some(element),
        }
        Ok(())
    }

    /// Adds `text`, which starts at `start` in `document`.
    fn text(&mut self, text: &str, document: &str, start: usize) {
        let Some(token) = self.stack.last_mut().filter(|parent| parent.is_token() || parent.holds_text()) else { return };
        let before = token.text.len();
        token.text.extend(text.chars().filter(|&c| c != GLYPH_MARKER));
        let (Some(recorder), Some(&index)) = (self.recorder.as_deref_mut(), self.recorded.last()) else { return };
        let written = characters(document, start);
        if written.len() != text.chars().count() {
            // Not read as the parser did: all of the text is from all of the markup.
            let end = written.last().map_or(start, |(range, _)| range.end);
            recorder.text(index, before..token.text.len(), start..end, false);
            return;
        }
        let mut place = before;
        for (c, (markup, is_verbatim)) in text.chars().zip(written).filter(|(c, _)| *c != GLYPH_MARKER) {
            recorder.text(index, place..place + c.len_utf8(), markup, is_verbatim);
            place += c.len_utf8();
        }
    }

    fn finish(self) -> Result<Node, Error> {
        if !self.stack.is_empty() { return Err(Error::InvalidMarkup("XML".into())); }
        self.root.ok_or_else(|| Error::InvalidMarkup("XML".into()))
    }
}

/// The markup of each character of the text at `start` in `document`, which goes on up to a tag, a comment or
/// a processing instruction, and whether it is written as itself.
fn characters(document: &str, start: usize) -> Vec<(Range<usize>, bool)> {
    const OPEN: &str = "<![CDATA[";
    const CLOSE: &str = "]]>";
    let mut result = Vec::new();
    let mut place = start;
    let mut is_cdata = false;
    while let Some(c) = document[place..].chars().next() {
        let rest = &document[place..];
        if is_cdata && rest.starts_with(CLOSE) {
            (is_cdata, place) = (false, place + CLOSE.len());
            continue;
        }
        if !is_cdata && c == '<' {
            if !rest.starts_with(OPEN) { break; }
            (is_cdata, place) = (true, place + OPEN.len());
            continue;
        }
        let length = match c {
            '&' if !is_cdata => rest.find(';').map_or(1, |end| end + 1),
            '\r' if rest[1..].starts_with('\n') => 2,
            _ => c.len_utf8(),
        };
        result.push((place..place + length, !matches!(c, '&' if !is_cdata) && c != '\r'));
        place += length;
    }
    result
}

enum Edge<'a, 'input> {
    Open(roxmltree::Node<'a, 'input>),
    Close(roxmltree::Node<'a, 'input>),
}

/// Each node's opening and closing in document order, without recursion.
fn edges<'a, 'input>(root: roxmltree::Node<'a, 'input>) -> impl Iterator<Item = Edge<'a, 'input>> {
    let mut next = Some(Edge::Open(root));
    std::iter::from_fn(move || {
        let edge = next.take()?;
        next = match &edge {
            Edge::Open(node) => Some(node.first_child().map_or(Edge::Close(*node), Edge::Open)),
            Edge::Close(node) if *node == root => None,
            Edge::Close(node) => match node.next_sibling() {
                Some(sibling) => Some(Edge::Open(sibling)),
                None => node.parent().map(Edge::Close),
            },
        };
        Some(edge)
    })
}

fn build(document: &roxmltree::Document, recorder: Option<&mut Recorder>) -> Result<Node, SourceError> {
    let mut builder = TreeBuilder { recorder, ..TreeBuilder::default() };
    let at = |place: usize| move |error| SourceError::new(error, Some(place));
    for edge in edges(document.root_element()) {
        match edge {
            Edge::Open(node) if node.is_element() => {
                // Of the two attributes for a language, HTML has `xml:lang` count, in whichever order they are.
                let has_xml_lang = node.has_attribute((XML_NAMESPACE, "lang"));
                let attributes = node
                    .attributes()
                    .filter(|attribute| attribute.namespace().is_none_or(|namespace| ATTRIBUTE_NAMESPACES.contains(&namespace)))
                    .filter(|attribute| !has_xml_lang || attribute.name() != "lang" || attribute.namespace() == Some(XML_NAMESPACE))
                    .map(|attribute| (attribute.name().to_string(), attribute.value().to_string()));
                builder.open(node.tag_name().name(), attributes, node.range()).map_err(at(node.range().start))?;
            }
            Edge::Close(node) if node.is_element() => builder.close().map_err(at(node.range().end))?,
            Edge::Open(node) if node.node_type() == NodeType::Text => builder.text(node.text().unwrap_or_default(), document.input_text(), node.range().start),
            _ => {}
        }
    }
    builder.finish().map_err(at(document.input_text().len()))
}
