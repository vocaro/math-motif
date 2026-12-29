//! The markup tree: parsed, built by a host, and read back.

use std::ffi::c_void;

use math_motif::mathml::Node;
#[cfg(feature = "mathml")]
use math_motif::mathml::parse_with_decoder;
use math_motif::source::{SourceError, SourceMap};

use crate::common::{MMLRange, MMLStatus, MMLString, MMLText, finish, free, give, internal, own};
use crate::guard;
use crate::units;
#[cfg(any(feature = "latex", feature = "mathml"))]
use crate::common::slice;

/// One MathML element, with its attributes, text and children.
pub struct MMLNode {
    _private: [u8; 0],
}

/// # Safety
/// `node` must be NULL or lent or given by this interface.
pub(crate) unsafe fn node<'a>(node: *const MMLNode) -> Option<&'a Node> {
    unsafe { node.cast::<Node>().as_ref() }
}

/// A host's `decode`, as `mml_node_parse_with_decoder` takes it.
pub(crate) type Decode = Option<unsafe extern "C" fn(*mut c_void, MMLString, *const u8, usize, *mut MMLText) -> bool>;

/// What a host's `decode` makes of a document, as the core takes a decoder's answer.
///
/// # Safety
/// `decode` must be NULL or a function that may be called with `context`.
pub(crate) unsafe fn decoded(decode: Decode, context: *mut c_void, name: &str, bytes: &[u8]) -> Option<String> {
    let mut text = MMLText(String::new());
    unsafe { decode?(context, MMLString::lend(name), bytes.as_ptr(), bytes.len(), &mut text) }.then_some(text.0)
}

/// `mml_node_parse_with_decoder` for Rust that adds to this interface, as `src/bindings/windows/native`
/// does: `decoder` is asked as the core asks one, for the name of an encoding and the document's bytes.
///
/// # Safety
/// As for `mml_node_parse`.
pub unsafe fn parse(
    data: *const u8,
    length: usize,
    decoder: &mut dyn FnMut(&str, &[u8]) -> Option<String>,
    result: *mut *mut MMLNode,
    detail: *mut *mut MMLText,
) -> MMLStatus {
    unsafe {
        finish::<Node>(result.cast(), detail, || {
            #[cfg(feature = "mathml")]
            { parse_with_decoder(slice(data, length), decoder) }
            #[cfg(not(feature = "mathml"))]
            { let _ = (data, length, decoder); Err(math_motif::Error::ParserUnavailable("MathML".into())) }
        })
    }
}

/// Parses a MathML document or fragment: UTF-8, UTF-16, or the encoding its XML declaration names
/// where the library has `MML_FEATURE_ENCODINGS`. On success `*result` is a tree to free with
/// `mml_node_free`; otherwise it is NULL, and `*detail`, unless `detail` is NULL, may be a text to
/// free with `mml_text_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_node_parse(data: *const u8, length: usize, result: *mut *mut MMLNode, detail: *mut *mut MMLText) -> MMLStatus {
    guard!(unsafe { internal(result, detail) }, unsafe { parse(data, length, &mut |_, _| None, result, detail) })
}

/// `mml_node_parse`, for a host that decodes the encodings that are not Unicode's. The library
/// reads the XML declaration, and calls `decode` with `context`, at most once and before it returns,
/// for a document whose declaration names such an encoding. A library with `MML_FEATURE_ENCODINGS`
/// decodes it with tables of its own and never calls `decode`.
///
/// `encoding` is the name in the declaration: 1 to 64 ASCII letters, digits and `-`, `_`, `.` or
/// `:`, not beginning with `utf`. `data` has the `length` bytes of the whole document. `decode` adds
/// their text to `decoded` with `mml_text_append`, in one call or in several that each end with a
/// whole character, and returns true. It returns false for a name that the host does not know, and
/// for bytes that are not text in that encoding. `decoded` is the library's: do not keep or free it.
///
/// The detail of `MML_STATUS_INVALID_MARKUP` is "encoding" for a name that is malformed or not
/// known, for bytes that are not text in the document's encoding, and where `decode` is NULL or
/// returns false. `MML_LIMIT_MARKUP_BYTES` bounds the bytes at `data`, and a longer document is not
/// decoded.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_node_parse_with_decoder(
    data: *const u8,
    length: usize,
    context: *mut c_void,
    decode: Option<unsafe extern "C" fn(context: *mut c_void, encoding: MMLString, data: *const u8, length: usize, decoded: *mut MMLText) -> bool>,
    result: *mut *mut MMLNode,
    detail: *mut *mut MMLText,
) -> MMLStatus {
    guard!(unsafe { internal(result, detail) }, unsafe {
        parse(data, length, &mut |name, bytes| decoded(decode, context, name, bytes), result, detail)
    })
}

/// Parses UTF-8 LaTeX math. Returns `MML_STATUS_PARSER_UNAVAILABLE` when this parser is absent from
/// the build.
/// Ownership and errors are as for `mml_node_parse`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_node_parse_latex(data: *const u8, length: usize, result: *mut *mut MMLNode, detail: *mut *mut MMLText) -> MMLStatus {
    guard!(unsafe { internal(result, detail) }, unsafe {
        finish::<Node>(result.cast(), detail, || {
            #[cfg(feature = "latex")]
            { math_motif::latex::parse(slice(data, length)) }
            #[cfg(not(feature = "latex"))]
            { let _ = (data, length); Err(math_motif::Error::ParserUnavailable("LaTeX".into())) }
        })
    })
}

/// Where in the markup the elements of a parsed tree and the characters of their text are.
pub struct MMLSource(SourceMap);

/// What `mml_node_parse_with_source` hands out, for a panic: nothing.
///
/// # Safety
/// Each argument must be NULL or writable.
pub unsafe fn internal_with_source(result: *mut *mut MMLNode, source: *mut *mut MMLSource, offset: *mut i64, detail: *mut *mut MMLText) -> MMLStatus {
    unsafe {
        give(source, None);
        place(offset, None);
        internal(result, detail)
    }
}

/// Writes a place, or -1 for none, unless `offset` is NULL.
///
/// # Safety
/// `offset` must be NULL or writable.
unsafe fn place(offset: *mut i64, value: Option<usize>) {
    if let Some(offset) = unsafe { offset.as_mut() } {
        *offset = value.and_then(|value| i64::try_from(value).ok()).unwrap_or(-1);
    }
}

/// Hands out what `work` parses, with its source.
///
/// # Safety
/// As for `mml_node_parse_with_source`.
unsafe fn parsed(result: *mut *mut MMLNode, source: *mut *mut MMLSource, offset: *mut i64, detail: *mut *mut MMLText, work: impl FnOnce() -> Result<(Node, SourceMap), SourceError>) -> MMLStatus {
    let (mut map, mut fault) = (None, None);
    let status = unsafe {
        finish::<Node>(result.cast(), detail, || match work() {
            Ok((root, known)) => {
                map = Some(MMLSource(known));
                Ok(root)
            }
            Err(SourceError { error, offset, .. }) => {
                fault = offset;
                Err(error)
            }
        })
    };
    unsafe {
        give(source, map);
        place(offset, fault);
    }
    status
}

/// [`parse`], as `mml_node_parse_with_source`.
///
/// # Safety
/// As for `mml_node_parse_with_source`.
#[allow(clippy::too_many_arguments)]
pub unsafe fn parse_with_source(
    data: *const u8,
    length: usize,
    decoder: &mut dyn FnMut(&str, &[u8]) -> Option<String>,
    is_utf16: bool,
    result: *mut *mut MMLNode,
    source: *mut *mut MMLSource,
    offset: *mut i64,
    detail: *mut *mut MMLText,
) -> MMLStatus {
    unsafe {
        parsed(result, source, offset, detail, || {
            #[cfg(feature = "mathml")]
            { math_motif::c_interface::parse_mathml(slice(data, length), decoder, is_utf16) }
            #[cfg(not(feature = "mathml"))]
            { let _ = (data, length, decoder, is_utf16); Err(math_motif::c_interface::without_parser("MathML")) }
        })
    }
}

/// `mml_node_parse_with_decoder`, which also tells where in the document each element and character is.
/// On success `*source`, unless `source` is NULL, is an object to free with `mml_source_free`; otherwise it
/// is NULL, and `*offset`, unless `offset` is NULL, is the place that is at fault, or -1 where none is
/// known.
///
/// Places are in the text of the document without a byte order mark: in bytes of UTF-8, or in UTF-16 units
/// where `is_utf16` is true. A document in another encoding has the places that it would have in that one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_node_parse_with_source(
    data: *const u8,
    length: usize,
    context: *mut c_void,
    decode: Option<unsafe extern "C" fn(context: *mut c_void, encoding: MMLString, data: *const u8, length: usize, decoded: *mut MMLText) -> bool>,
    is_utf16: bool,
    result: *mut *mut MMLNode,
    source: *mut *mut MMLSource,
    offset: *mut i64,
    detail: *mut *mut MMLText,
) -> MMLStatus {
    guard!(unsafe { internal_with_source(result, source, offset, detail) }, unsafe {
        parse_with_source(data, length, &mut |name, bytes| decoded(decode, context, name, bytes), is_utf16, result, source, offset, detail)
    })
}

/// `mml_node_parse_latex`, which also tells where in the expression each element and character is, as
/// `mml_node_parse_with_source` does.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_node_parse_latex_with_source(
    data: *const u8,
    length: usize,
    is_utf16: bool,
    result: *mut *mut MMLNode,
    source: *mut *mut MMLSource,
    offset: *mut i64,
    detail: *mut *mut MMLText,
) -> MMLStatus {
    guard!(unsafe { internal_with_source(result, source, offset, detail) }, unsafe {
        parsed(result, source, offset, detail, || {
            #[cfg(feature = "latex")]
            { math_motif::c_interface::parse_latex(slice(data, length), is_utf16) }
            #[cfg(not(feature = "latex"))]
            { let _ = (data, length, is_utf16); Err(math_motif::c_interface::without_parser("LaTeX")) }
        })
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_source_free(source: *mut MMLSource) {
    guard!((), unsafe { free(source) })
}

/// Writes the range that `work` finds, or an empty one. Whether there is one.
///
/// # Safety
/// `source` must be NULL or from this interface, and `range` NULL or writable.
unsafe fn found(source: *const MMLSource, range: *mut MMLRange, work: impl FnOnce(&SourceMap) -> Option<std::ops::Range<usize>>) -> bool {
    let found = unsafe { source.as_ref() }.and_then(|source| work(&source.0));
    if let Some(range) = unsafe { range.as_mut() } {
        *range = found.clone().map_or(MMLRange::EMPTY, MMLRange::from);
    }
    found.is_some()
}

/// Puts in `*range` the markup of the element at `element` in document order, where the root is 0 and
/// every element of the tree counts. For LaTeX that is what the element was made from. False, and an empty
/// range, without such an element.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_source_element(source: *const MMLSource, element: usize, range: *mut MMLRange) -> bool {
    guard!(unsafe { found(std::ptr::null(), range, |_| None) }, unsafe { found(source, range, |map| map.element(element)) })
}

/// Puts in `*range` the markup of the part of an element's text from `start` to `end`, which are in the
/// unit that the source was made with. A character that an entity, a character reference or a LaTeX command
/// stands for has all of it. False, and an empty range, without such an element or for one without text.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_source_text(source: *const MMLSource, element: usize, start: usize, end: usize, range: *mut MMLRange) -> bool {
    guard!(unsafe { found(std::ptr::null(), range, |_| None) }, unsafe { found(source, range, |map| map.text(element, start..end)) })
}

/// An element without attributes, text or children, such as `mfrac`. Free it with `mml_node_free`,
/// or give it to `mml_node_add_child`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_node_new(name: MMLString) -> *mut MMLNode {
    guard!(std::ptr::null_mut(), own(Some(Node::new(unsafe { name.text() }))).cast())
}

/// Frees an element and its descendants. Never free a child: it belongs to its parent.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_node_free(node: *mut MMLNode) {
    guard!((), unsafe { free(node.cast::<Node>()) })
}

/// Sets the attribute with this local name.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_node_set_attribute(node: *mut MMLNode, name: MMLString, value: MMLString) {
    guard!((), {
        if let Some(node) = unsafe { node.cast::<Node>().as_mut() } {
            node.attributes.insert(unsafe { name.text() }.into_owned(), unsafe { value.text() }.into_owned());
        }
    })
}

/// Sets the text of a token (`mi`, `mn`, `mo`, `mtext` or `ms`). U+FFFC marks where each `mglyph`
/// child stands in it; children without one follow the text.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_node_set_text(node: *mut MMLNode, text: MMLString) {
    guard!((), {
        if let Some(node) = unsafe { node.cast::<Node>().as_mut() } {
            node.text = unsafe { text.text() }.into_owned();
        }
    })
}

/// Places an `malignmark` in the text of the token it is a child of, in bytes of UTF-8 from its
/// start. A negative offset, as without this call, places it after the text.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_node_set_token_text_offset(node: *mut MMLNode, offset: i64) {
    guard!((), {
        if let Some(node) = unsafe { node.cast::<Node>().as_mut() } {
            node.token_text_offset = usize::try_from(offset).ok();
        }
    })
}

/// Adds `child`, a tree that the caller owns, after the children `parent` has, and takes it: do not use
/// or free it afterward. Without a parent, `child` is freed. A node is not added to itself, and stays
/// the caller's.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_node_add_child(parent: *mut MMLNode, child: *mut MMLNode) {
    guard!((), {
        if child.is_null() || child == parent {
            return;
        }
        let child = *unsafe { Box::from_raw(child.cast::<Node>()) };
        if let Some(parent) = unsafe { parent.cast::<Node>().as_mut() } {
            parent.children.push(child);
        }
    })
}

/// The element's local name.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_node_name(node: *const MMLNode) -> MMLString {
    guard!(MMLString::EMPTY, unsafe { self::node(node) }.map_or(MMLString::EMPTY, |node| MMLString::lend(&node.name)))
}

/// The text of a token, with U+FFFC where each `mglyph` stands, or of a content element that holds text.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_node_text(node: *const MMLNode) -> MMLString {
    guard!(MMLString::EMPTY, unsafe { self::node(node) }.map_or(MMLString::EMPTY, |node| MMLString::lend(&node.text)))
}

/// Where an `malignmark` stands in its token's text, or a child of a content element such as `cn` in
/// its, in bytes of UTF-8, or -1.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_node_token_text_offset(node: *const MMLNode) -> i64 {
    guard!(-1, unsafe { self::node(node) }.and_then(|node| node.token_text_offset).map_or(-1, |offset| offset as i64))
}

/// Where the children of `token` stand in its text, in UTF-16 units: for each of its first `count`
/// children, in their order, the place of an `malignmark` or -1 for a child without one. `offsets`
/// has room for `count` numbers. Returns how many were written: `count`, or the number of children
/// where that is less.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_node_child_token_text_offsets_utf16(token: *const MMLNode, offsets: *mut i64, count: usize) -> usize {
    guard!(0, {
        let Some(token) = (unsafe { self::node(token) }) else { return 0 };
        if offsets.is_null() {
            return 0;
        }
        let count = count.min(token.children.len());
        let offsets = unsafe { std::slice::from_raw_parts_mut(offsets, count) };
        let mut known = None;
        for (place, child) in offsets.iter_mut().zip(&token.children) {
            *place = child.token_text_offset.map_or(-1, |offset| {
                units::units_before(&token.text, known.get_or_insert_with(|| units::index(&token.text)), offset) as i64
            });
        }
        count
    })
}

/// Calls `visit` with each attribute's local name and value, in the order of their names.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_node_each_attribute(
    node: *const MMLNode,
    context: *mut c_void,
    visit: Option<unsafe extern "C" fn(context: *mut c_void, name: MMLString, value: MMLString)>,
) {
    guard!((), {
        if let (Some(node), Some(visit)) = (unsafe { self::node(node) }, visit) {
            for (name, value) in &node.attributes {
                unsafe { visit(context, MMLString::lend(name), MMLString::lend(value)) };
            }
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_node_child_count(node: *const MMLNode) -> usize {
    guard!(0, unsafe { self::node(node) }.map_or(0, |node| node.children.len()))
}

/// The child at `index`, NULL past the last. It belongs to `node`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_node_child(node: *const MMLNode, index: usize) -> *const MMLNode {
    guard!(std::ptr::null(), unsafe { self::node(node) }.and_then(|node| node.children.get(index)).map_or(std::ptr::null(), |child| std::ptr::from_ref(child).cast()))
}
