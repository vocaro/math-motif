//! MathML markup as a tree, read with roxmltree.
//!
//! This ports the Swift engine's `MathMLNode.parse(xml:)`. encoding_rs decodes encodings other than
//! Unicode's, behind the `encodings` feature, and
//! roxmltree reads the XML; this module keeps the engine's rules on top:
//!
//! - Namespaces are resolved and dropped, so a prefixed `<m:math>` reads as `<math>`, and an
//!   attribute keeps only its local name.
//! - Only XML's predefined and numeric character references are known. A document type
//!   declaration is refused, in every encoding, so no entity can expand and nothing external
//!   loads.
//! - Text is kept only in tokens (`mi`, `mn`, `mo`, `mtext`, `ms`), as written: layout normalizes
//!   it. Text inside a token's descendants joins the token's.
//! - A token keeps its element children, without their own children. An `mglyph` child stands at
//!   one U+FFFC in the token's text; a U+FFFC typed in the text is dropped, so only markers have
//!   one. An `malignmark` child records where in the text it stands.
//! - At most 4 MiB, 64 levels and 20,000 elements are read.

use std::collections::BTreeMap;

use roxmltree::{NodeType, ParsingOptions};

use crate::error::Error;
use crate::limits;

/// The character that marks an `mglyph`'s place in its token's text.
pub const GLYPH_MARKER: char = '\u{FFFC}';

/// The elements whose text is drawn.
pub const TOKENS: [&str; 5] = ["mi", "mn", "mo", "mtext", "ms"];

/// One MathML element.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Node {
    /// The local name, such as `mfrac`.
    pub name: String,
    /// Attributes by local name.
    pub attributes: BTreeMap<String, String>,
    pub children: Vec<Node>,
    /// A token's text; empty for other elements.
    pub text: String,
    /// An `malignmark`'s place in its token's text, as a UTF-8 byte offset. `None` places a
    /// mark built by a host after the token's content.
    pub token_text_offset: Option<usize>,
}

impl Node {
    pub fn new(name: impl Into<String>) -> Self {
        Node { name: name.into(), attributes: BTreeMap::new(), children: Vec::new(), text: String::new(), token_text_offset: None }
    }

    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self
    }

    pub fn with_children(mut self, children: Vec<Node>) -> Self {
        self.children = children;
        self
    }

    pub fn with_attribute(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.attributes.insert(name.into(), value.into());
        self
    }

    pub fn is_token(&self) -> bool {
        TOKENS.contains(&self.name.as_str())
    }
}

impl Drop for Node {
    /// Drops descendants without recursing, however deep a host nests them.
    fn drop(&mut self) {
        let mut pending = std::mem::take(&mut self.children);
        while let Some(mut node) = pending.pop() {
            pending.append(&mut node.children);
        }
    }
}

/// Parses a MathML document or fragment from its bytes: UTF-8, UTF-16 with a byte order mark or
/// starting with `<`, or the ASCII-compatible encoding its XML declaration names.
pub fn parse(bytes: &[u8]) -> Result<Node, Error> {
    if bytes.len() > limits::MARKUP_BYTES {
        return Err(Error::LimitExceeded);
    }
    let text = decode(bytes)?;
    let options = ParsingOptions {
        allow_dtd: false,
        // Bounds the tree roxmltree builds, comments and text included, before the elements
        // are counted; 4 MiB holds fewer nodes than this.
        nodes_limit: 4 * 1024 * 1024,
        ..ParsingOptions::default()
    };
    let document = roxmltree::Document::parse_with_options(&text, options).map_err(|error| match error {
        roxmltree::Error::DtdDetected => Error::InvalidMarkup("DOCTYPE".into()),
        roxmltree::Error::NodesLimitReached => Error::LimitExceeded,
        other => Error::InvalidMarkup(other.to_string()),
    })?;
    build(&document)
}

/// The document's text, decoded without replacement: malformed bytes are invalid markup.
fn decode(bytes: &[u8]) -> Result<String, Error> {
    match bytes {
        [0xEF, 0xBB, 0xBF, rest @ ..] => utf8(rest),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, u16::from_be_bytes),
        [0xFF, 0xFE, rest @ ..] => utf16(rest, u16::from_le_bytes),
        // XML 1.0, appendix F: `<` in UTF-16 without a byte order mark.
        [0, b'<', ..] => utf16(bytes, u16::from_be_bytes),
        [b'<', 0, ..] => utf16(bytes, u16::from_le_bytes),
        _ => match declared_encoding(bytes) {
            Some(label) if !label.eq_ignore_ascii_case(b"utf-8") && !label.eq_ignore_ascii_case(b"utf8") => declared(bytes, label),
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

/// The text of a document whose declaration, in ASCII, names an encoding.
#[cfg(feature = "encodings")]
fn declared(bytes: &[u8], label: &[u8]) -> Result<String, Error> {
    encoding_rs::Encoding::for_label(label)
        // A document that says UTF-16 in ASCII is not UTF-16.
        .filter(|encoding| encoding.is_ascii_compatible())
        .and_then(|encoding| encoding.decode_without_bom_handling_and_without_replacement(bytes))
        .map(|text| text.into_owned())
        .ok_or_else(unreadable)
}

/// The host decodes these.
#[cfg(not(feature = "encodings"))]
fn declared(_: &[u8], _: &[u8]) -> Result<String, Error> {
    Err(unreadable())
}

/// The `encoding` of an XML declaration at the start of ASCII-compatible bytes.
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

/// Builds the tree as the Swift engine's streaming builder does, from roxmltree's events.
fn build(document: &roxmltree::Document) -> Result<Node, Error> {
    let mut stack: Vec<Node> = Vec::new();
    let mut root: Option<Node> = None;
    let mut elements = 0usize;
    // Depth of elements inside a token, whose text joins the token's.
    let mut token_depth = 0usize;
    for edge in edges(document.root_element()) {
        match edge {
            Edge::Open(node) if node.is_element() => {
                elements += 1;
                if elements > limits::NODES || stack.len() >= limits::DEPTH {
                    return Err(Error::LimitExceeded);
                }
                if token_depth > 0 {
                    token_depth += 1;
                    continue;
                }
                let mut element = Node::new(node.tag_name().name());
                for attribute in node.attributes() {
                    element.attributes.insert(attribute.name().to_string(), attribute.value().to_string());
                }
                match stack.last_mut().filter(|parent| parent.is_token()) {
                    Some(token) => {
                        if element.name == "malignmark" {
                            element.token_text_offset = Some(token.text.len());
                        }
                        if element.name == "mglyph" {
                            token.text.push(GLYPH_MARKER);
                        }
                        token.children.push(element);
                        token_depth = 1;
                    }
                    None => stack.push(element),
                }
            }
            Edge::Close(node) if node.is_element() => {
                if token_depth > 0 {
                    token_depth -= 1;
                    continue;
                }
                let element = stack.pop().expect("every close follows its open");
                match stack.last_mut() {
                    Some(parent) => parent.children.push(element),
                    None => root = Some(element),
                }
            }
            Edge::Open(node) if node.node_type() == NodeType::Text => {
                if let Some(token) = stack.last_mut().filter(|parent| parent.is_token()) {
                    token.text.extend(node.text().unwrap_or_default().chars().filter(|&c| c != GLYPH_MARKER));
                }
            }
            _ => {}
        }
    }
    root.ok_or_else(|| Error::InvalidMarkup("XML".into()))
}
