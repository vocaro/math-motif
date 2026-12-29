//! A host's tree, handed over one element at a time and within bounds.

use std::collections::HashSet;

use math_motif::c_interface::INDEX;
use math_motif::limits::Limit;
use math_motif::mathml::Node;
use math_motif::semantics::{is_annotation, is_content_encoding, is_markup_annotation, is_presentation_encoding, is_silent};

use crate::common::{MMLString, free, name, own};
use crate::guard;
use crate::limits::{MML_LIMIT_TREE_BYTES, MML_LIMIT_TREE_DEPTH, MML_LIMIT_TREE_NODES};
use crate::node::MMLNode;
use crate::units;

/// A tree that a host hands over from a tree of its own, one element at a time. It takes what the
/// library draws and reads and nothing else, and no more than the bounds on untrusted input allow,
/// however large the host's tree is: there, one list of children may be under many parents, which
/// takes memory once, and here each element is apart.
///
/// Walk the host's tree in document order, without recursing if it may be deeper than the thread
/// has stack for:
///
/// - `mml_tree_open` for an element. Where it returns false the tree has all that it needs of the
///   element, and the walk goes on with the element's next sibling.
/// - Where it returns true, `mml_tree_set_attribute` for each attribute, `mml_tree_set_text` and, for
///   an `malignmark` in a token, `mml_tree_set_token_text_offset`, all before the first child.
/// - Before each child, `mml_tree_wants_child`. Where it returns false, pass over the children
///   that are left.
/// - `mml_tree_close`, once for each `mml_tree_open` that returned true.
///
/// `mml_tree_node` then lends the tree, for `mml_layout_new` and `mml_node_read`. Lay it out only if
/// `mml_tree_exceeded` is empty. Ask the host for the image of each `mml_tree_source`, for `MMLStyle.images`.
///
/// Of `none`, `mprescripts` and an annotation the tree keeps the name alone, and of a `semantics`
/// the children up to the one that stands for it and the annotation of Presentation MathML that
/// may be drawn in that one's place. Where that one is a `ci`, it also keeps the first annotation of
/// Content MathML before that, which may name the operator that the `ci` stands for.
#[derive(Default)]
pub struct MMLTree {
    /// The elements that are open, the root first.
    open: Vec<Open>,
    /// The root, once it is closed.
    root: Option<Node>,
    /// The `src` of each `mglyph`, once, in document order.
    sources: Vec<String>,
    known: HashSet<String>,
    /// How many elements the tree has taken.
    count: usize,
    /// How many bytes of text and attributes it has taken.
    bytes: usize,
    /// How many children were offered after the one that stands for their `semantics`. One list of
    /// annotations may be under many parents, so the search through them for one of Presentation
    /// MathML is bounded too.
    passed: usize,
    /// How many bytes of text and attributes the tree was given for an annotation and did not keep.
    /// Past the bound on what it keeps, it looks at no annotation, and each is as one that is not
    /// of Presentation MathML.
    dropped: usize,
    /// Whether the elements keep their places in the host's tree.
    keeps_places: bool,
    /// How many elements of the host's tree came before the next: those offered, and those that the host
    /// passed over.
    seen: usize,
    /// How many the host passed over.
    unseen: usize,
    /// The place that the core counts for the next element by itself, which it does from the last it has.
    counted: Option<usize>,
}

/// What the tree keeps of an element.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Keeping {
    /// All of it.
    Whole,
    /// An annotation that may hold markup: all of it if it turns out to be of Presentation MathML,
    /// and else its name alone.
    Annotation,
    /// Such an annotation after the child that stands for its `semantics`: all of it if it turns
    /// out to be of Presentation MathML or to name an operator, and else nothing.
    Candidate,
    /// Its name alone.
    Name,
    Nothing,
}

/// An element that is open.
struct Open {
    node: Node,
    keeping: Keeping,
    /// The bytes of its attributes and text that are not counted, while it is not known whether
    /// the tree keeps them.
    held: usize,
    /// Whether it has taken a child that is no annotation: the one that stands for a `semantics`.
    has_shown: bool,
    /// Whether that child is a `ci`, and the tree has yet to take an annotation of Content MathML,
    /// which may name the operator that the `ci` stands for.
    may_be_operator: bool,
    /// Whether the last child it has taken is an annotation.
    ends_in_annotation: bool,
    /// The index of its text, once a child was placed in it by UTF-16 units.
    units: Option<Vec<(usize, usize)>>,
}

impl Open {
    /// The place in its text that is `offset` units from the start, in bytes: clamped to the text,
    /// and inside a character, before it.
    fn place(&mut self, offset: i64, is_utf16: bool) -> usize {
        let text = &self.node.text;
        let offset = usize::try_from(offset.max(0)).unwrap_or(usize::MAX);
        if is_utf16 {
            return units::bytes_at(text, self.units.get_or_insert_with(|| units::index(text)), offset);
        }
        let mut end = offset.min(text.len());
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        end
    }
}

impl MMLTree {
    /// The bound that the tree is past, if any: that on elements where it is past both.
    fn exceeded(&self) -> Option<Limit> {
        if self.count > MML_LIMIT_TREE_NODES || self.unseen > MML_LIMIT_TREE_NODES {
            Some(Limit::Nodes)
        } else {
            (self.bytes > MML_LIMIT_TREE_BYTES).then_some(Limit::MarkupBytes)
        }
    }

    /// Whether the tree still looks at what an annotation holds.
    fn looks_at_annotations(&self) -> bool {
        self.dropped <= MML_LIMIT_TREE_BYTES
    }

    /// Decides what the tree keeps of the element that is open, where that waits for whether it has a
    /// child: an annotation is drawn and read only if it has an encoding of Presentation MathML and
    /// holds some.
    fn settle(&mut self, has_child: bool) {
        let Some(index) = self.open.len().checked_sub(1) else { return };
        let element = &self.open[index];
        let is_candidate = element.keeping == Keeping::Candidate;
        if !is_candidate && element.keeping != Keeping::Annotation {
            return;
        }
        let has_encoding = |test: fn(&str) -> bool| has_child && element.node.attributes.get("encoding").is_some_and(|encoding| test(encoding));
        if is_candidate && self.open[index - 1].may_be_operator && has_encoding(is_content_encoding) {
            self.open[index - 1].may_be_operator = false;
            let element = &mut self.open[index];
            element.keeping = Keeping::Whole;
            self.bytes += std::mem::take(&mut element.held);
            self.count += 1;
            return;
        }
        let is_presentation = has_encoding(is_presentation_encoding);
        let element = &mut self.open[index];
        if is_presentation {
            element.keeping = Keeping::Whole;
            self.bytes += std::mem::take(&mut element.held);
            if is_candidate {
                self.count += 1;
                self.open[index - 1].ends_in_annotation = true;
            }
            return;
        }
        element.keeping = if is_candidate { Keeping::Nothing } else { Keeping::Name };
        self.dropped += std::mem::take(&mut element.held);
        element.node.attributes.retain(|name, _| name == INDEX);
        element.node.text.clear();
        element.units = None;
        element.node.token_text_offset = None;
    }

    /// Whether the element that is open takes a child, which the host has for it.
    fn wants_child(&mut self) -> bool {
        self.settle(true);
        let Some(element) = self.open.last() else { return false };
        if self.exceeded().is_some() || self.open.len() >= MML_LIMIT_TREE_DEPTH || element.keeping != Keeping::Whole {
            return false;
        }
        // After the child that stands for it, a `semantics` takes the first annotation of Presentation
        // MathML, and before it one that may name an operator, and nothing else.
        !(element.node.name == "semantics" && element.has_shown) || !element.ends_in_annotation && self.passed <= MML_LIMIT_TREE_NODES && self.looks_at_annotations()
    }

    /// Puts an element that is closed where it belongs.
    fn attach(&mut self, node: Node) {
        match self.open.last_mut() {
            Some(parent) => parent.node.children.push(node),
            None => self.root = Some(node),
        }
    }

    /// The element named `name`, with its place in the host's tree where elements before it are not in this.
    fn element(&mut self, name: &str, index: usize) -> Node {
        let mut node = Node::new(name);
        if self.keeps_places && self.counted != Some(index) && index > 0 {
            node.attributes.insert(INDEX.to_string(), index.to_string());
        }
        self.counted = Some(index + 1);
        node
    }

    /// Whether the element named `name` is now open: the root, or the next child of the one that was.
    fn open(&mut self, name: &str) -> bool {
        let index = self.seen;
        self.seen = self.seen.saturating_add(1);
        let mut keeping = if !is_silent(name) {
            Keeping::Whole
        } else if is_markup_annotation(name) && self.looks_at_annotations() {
            Keeping::Annotation
        } else {
            Keeping::Name
        };
        if self.open.is_empty() {
            if self.root.is_some() {
                return false;
            }
        } else {
            if !self.wants_child() {
                return false;
            }
            let parent = self.open.last_mut().expect("an element is open");
            if parent.node.name == "semantics" && parent.has_shown {
                self.passed += 1;
                if keeping != Keeping::Annotation {
                    return false;
                }
                keeping = Keeping::Candidate;
            } else {
                parent.has_shown |= !is_annotation(name);
                parent.may_be_operator = name == "ci" && parent.node.name == "semantics";
                parent.ends_in_annotation = is_annotation(name);
            }
        }
        if keeping != Keeping::Candidate {
            self.count += 1;
        }
        if keeping == Keeping::Name {
            let node = self.element(name, index);
            self.attach(node);
            return false;
        }
        let node = self.element(name, index);
        self.open.push(Open { node, keeping, held: 0, has_shown: false, may_be_operator: false, ends_in_annotation: false, units: None });
        true
    }

    /// The element that is open, if the tree keeps its attributes and text, of which it then has
    /// `bytes` more.
    fn kept(&mut self, bytes: usize) -> Option<&mut Node> {
        let element = self.open.last_mut()?;
        match element.keeping {
            Keeping::Whole => self.bytes += bytes,
            Keeping::Annotation | Keeping::Candidate => element.held += bytes,
            Keeping::Name | Keeping::Nothing => return None,
        }
        Some(&mut element.node)
    }

    fn set_attribute(&mut self, name: &str, value: &str) {
        let Some(node) = self.kept(name.len() + value.len()) else { return };
        let is_source = node.name == "mglyph" && name == "src" && !value.is_empty();
        node.attributes.insert(name.to_string(), value.to_string());
        if is_source && !self.known.contains(value) {
            self.known.insert(value.to_string());
            self.sources.push(value.to_string());
        }
    }

    fn set_text(&mut self, text: &str) {
        if let Some(node) = self.kept(text.len()) {
            node.text = text.to_string();
        }
        if let Some(element) = self.open.last_mut() {
            element.units = None;
        }
    }

    fn set_token_text_offset(&mut self, offset: i64, is_utf16: bool) {
        let place = self.open.iter_mut().rev().nth(1).map_or(0, |token| token.place(offset, is_utf16));
        if let Some(node) = self.kept(0) {
            node.token_text_offset = Some(place);
        }
    }

    fn close(&mut self) {
        self.settle(false);
        match self.open.pop() {
            Some(element) if element.keeping != Keeping::Nothing => self.attach(element.node),
            // The place of the next element does not follow from that of the last.
            _ => self.counted = None,
        }
    }
}

/// A tree to hand a host's tree over to. Free it with `mml_tree_free`.
#[unsafe(no_mangle)]
pub extern "C" fn mml_tree_new() -> *mut MMLTree {
    guard!(std::ptr::null_mut(), own(Some(MMLTree::default())))
}

/// Frees a tree, with the node and the strings that it lent.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_tree_free(tree: *mut MMLTree) {
    guard!((), unsafe { free(tree) })
}

/// Offers the next element in document order: the root first, then a child of the element that is
/// open. Returns whether the element is now open, to be given what it has and then closed with
/// `mml_tree_close`. False means that the tree has all that it needs of the element, which may be
/// its name alone or nothing. A tree has one root.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_tree_open(tree: *mut MMLTree, name: MMLString) -> bool {
    guard!(false, unsafe { tree.as_mut() }.is_some_and(|tree| tree.open(&unsafe { name.text() })))
}

/// Sets the attribute with this local name of the element that is open.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_tree_set_attribute(tree: *mut MMLTree, name: MMLString, value: MMLString) {
    guard!((), {
        if let Some(tree) = unsafe { tree.as_mut() } {
            tree.set_attribute(&unsafe { name.text() }, &unsafe { value.text() });
        }
    })
}

/// Sets the text of the element that is open, a token, as `mml_node_set_text` does.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_tree_set_text(tree: *mut MMLTree, text: MMLString) {
    guard!((), {
        if let Some(tree) = unsafe { tree.as_mut() } {
            tree.set_text(&unsafe { text.text() });
        }
    })
}

/// Places the element that is open, an `malignmark`, in the text of the token it is a child of, in
/// bytes of UTF-8 from its start. The place is kept within the text, so a negative offset is its
/// start, and one inside a character is before that character. Without this call the mark stands
/// after the text.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_tree_set_token_text_offset(tree: *mut MMLTree, offset: i64) {
    guard!((), {
        if let Some(tree) = unsafe { tree.as_mut() } {
            tree.set_token_text_offset(offset, false);
        }
    })
}

/// As `mml_tree_set_token_text_offset`, for an offset in UTF-16 units. One inside a surrogate pair is
/// before that pair.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_tree_set_token_text_offset_utf16(tree: *mut MMLTree, offset: i64) {
    guard!((), {
        if let Some(tree) = unsafe { tree.as_mut() } {
            tree.set_token_text_offset(offset, true);
        }
    })
}

/// Whether the element that is open takes another child. Ask before each child that the host has
/// for it, and after its attributes: false means that the tree has no use for the children that are
/// left, or is past its bounds.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_tree_wants_child(tree: *mut MMLTree) -> bool {
    guard!(false, unsafe { tree.as_mut() }.is_some_and(MMLTree::wants_child))
}

/// Closes the element that is open. The one it is a child of is open again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_tree_close(tree: *mut MMLTree) {
    guard!((), {
        if let Some(tree) = unsafe { tree.as_mut() } {
            tree.close();
        }
    })
}

/// Has the elements keep their places in document order in the host's tree, which `MMLElement.index` and
/// `MMLLink.element` then are. Only a layout with links needs it. Call it before the root is offered, and
/// `mml_tree_pass_over` for what is not offered.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_tree_keep_places(tree: *mut MMLTree) {
    guard!((), {
        if let Some(tree) = unsafe { tree.as_mut() } {
            tree.keeps_places = true;
        }
    })
}

/// Says that the host's tree has `count` elements more here that it does not offer. Call it with the number of an element's descendants after `mml_tree_open`
/// returned false for it, and with that of the children that are left, and all in them, after
/// `mml_tree_wants_child` did. A tree of which more than `MML_LIMIT_TREE_NODES` elements are passed over is
/// past the bound on elements, and false then says that the rest need not be counted. It does nothing for a
/// tree without `mml_tree_keep_places`, and returns false.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_tree_pass_over(tree: *mut MMLTree, count: usize) -> bool {
    guard!(false, {
        unsafe { tree.as_mut() }.filter(|tree| tree.keeps_places).is_some_and(|tree| {
            tree.seen = tree.seen.saturating_add(count);
            tree.unseen = tree.unseen.saturating_add(count);
            tree.unseen <= MML_LIMIT_TREE_NODES
        })
    })
}

/// The tree, once its root is closed, and NULL before. It belongs to `tree`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_tree_node(tree: *const MMLTree) -> *const MMLNode {
    guard!(std::ptr::null(), unsafe { tree.as_ref() }.and_then(|tree| tree.root.as_ref()).map_or(std::ptr::null(), |root| std::ptr::from_ref(root).cast()))
}

/// The bound that kept the tree from having all of the host's tree that the library draws or reads,
/// by its name in `MML_STATUS_LIMIT_EXCEEDED`: "nodes" once it has taken more than
/// `MML_LIMIT_TREE_NODES` elements, and "markup-bytes" once it has taken more than
/// `MML_LIMIT_TREE_BYTES` bytes of text and attributes, after which it takes no more. Empty for a
/// tree that has it all, and for NULL. Report any other as `MML_STATUS_LIMIT_EXCEEDED` instead of
/// laying the tree out. A reading of the tree leaves out what is missing. The name is static.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_tree_exceeded(tree: *const MMLTree) -> MMLString {
    guard!(MMLString::EMPTY, name(unsafe { tree.as_ref() }.and_then(MMLTree::exceeded)))
}

/// How many different `src` the `mglyph`s of the tree have.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_tree_source_count(tree: *const MMLTree) -> usize {
    guard!(0, unsafe { tree.as_ref() }.map_or(0, |tree| tree.sources.len()))
}

/// The `src` at `index`, in document order, empty past the last. It belongs to `tree`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mml_tree_source(tree: *const MMLTree, index: usize) -> MMLString {
    guard!(MMLString::EMPTY, unsafe { tree.as_ref() }.and_then(|tree| tree.sources.get(index)).map_or(MMLString::EMPTY, |source| MMLString::lend(source)))
}
