//! The attributes `mstyle` and `math` set for what is in them (MathML 3, 2.2.1 and 3.3.4), put on
//! each element that takes them before layout and speech read the tree, so that they read such a
//! default as they read the element's own attribute.
//!
//! An element's own attribute wins, then the nearest `mstyle` or `math`. The attributes that the
//! layout context carries down (`displaystyle`, `scriptlevel`, `mathsize`, `mathcolor`,
//! `mathvariant`, `dir`, `rowalign`, `groupalign`, `decimalpoint`, `scriptsizemultiplier`,
//! `scriptminsize`, the line-breaking and indentation attributes, and their deprecated spellings)
//! are not listed here.
//!
//! [`content`] converts Content MathML before the pass, unless an annotation stands for it. The same
//! pass puts such a presentation annotation in the place of Content MathML
//! ([`presentation_annotation`]), and for layout numbers the elements whose boxes it reports and
//! expands each `mfenced` ([`resolve_marking`]), and puts the declarations of a `style` attribute in
//! the place of the attributes that mean the same ([`style::apply`]), which speech has no use for.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use crate::content::{self, Language};
use crate::limits::{self, Limit};
use crate::mathml::{Node, PRESENTATION};
use crate::semantics::{Fences, is_markup_annotation, is_presentation_encoding, separators, shown_index};
use crate::style;

/// Each attribute passed down, with the elements that take it: what reads an attribute by one of
/// these names on one of these elements gets the default.
///
/// An element missing from a list is one the specification excludes, or one that does not have the
/// attribute (3.3.4): `width`, `height` and `depth` are only `mspace`'s here, `lspace` only `mo`'s,
/// `align` only that of under- and overscripts, and `columnalign` only `mtable`'s. `index`, `src`,
/// `alt`, `actiontype`, `voffset` and `mathbackground` are never passed down, nor is what only
/// `math` has (`display`, `maxwidth`, `overflow`, `altimg`, `alttext` and the like). Nor is
/// `displaystyle` to `mtable`, which is "false" within a table without the attribute (3.5.1.2).
const PASSED_DOWN: &[(&str, &[&str])] = &[
    // Operators.
    ("form", &["mo"]),
    ("fence", &["mo"]),
    ("separator", &["mo"]),
    ("lspace", &["mo"]),
    ("rspace", &["mo"]),
    ("stretchy", &["mo"]),
    ("symmetric", &["mo"]),
    ("minsize", &["mo"]),
    ("maxsize", &["mo"]),
    ("largeop", &["mo"]),
    ("movablelimits", &["mo"]),
    ("accent", &["mo", "mover", "munderover"]),
    ("accentunder", &["munder", "munderover"]),
    // Other tokens and spaces.
    ("lquote", &["ms"]),
    ("rquote", &["ms"]),
    ("width", &["mspace"]),
    ("height", &["mspace"]),
    ("depth", &["mspace"]),
    ("valign", &["mglyph"]),
    // General layout.
    ("linethickness", &["mfrac"]),
    ("numalign", &["mfrac"]),
    ("denomalign", &["mfrac"]),
    ("bevelled", &["mfrac"]),
    ("notation", &["menclose"]),
    ("open", &["mfenced"]),
    ("close", &["mfenced"]),
    ("separators", &["mfenced"]),
    ("selection", &["maction"]),
    // Scripts and limits.
    ("subscriptshift", &["msub", "msubsup", "mmultiscripts"]),
    ("superscriptshift", &["msup", "msubsup", "mmultiscripts"]),
    ("align", &["munder", "mover", "munderover"]),
    // Tables.
    ("columnalign", &["mtable"]),
    ("alignmentscope", &["mtable"]),
    ("columnwidth", &["mtable"]),
    ("rowspacing", &["mtable"]),
    ("columnspacing", &["mtable"]),
    ("rowlines", &["mtable"]),
    ("columnlines", &["mtable"]),
    ("frame", &["mtable"]),
    ("framespacing", &["mtable"]),
    ("equalrows", &["mtable"]),
    ("equalcolumns", &["mtable"]),
    ("side", &["mtable"]),
    ("minlabelspacing", &["mtable"]),
    ("rowspan", &["mtd"]),
    ("columnspan", &["mtd"]),
    ("edge", &["malignmark"]),
    // Elementary math. An `mscarry` takes its `location` and `crossout` from its `mscarries`.
    ("stackalign", &["mstack", "mlongdiv"]),
    ("charalign", &["mstack", "mlongdiv"]),
    ("charspacing", &["mstack", "mlongdiv"]),
    ("longdivstyle", &["mlongdiv"]),
    ("position", &["msgroup", "msrow", "mscarries", "msline"]),
    ("shift", &["msgroup"]),
    ("location", &["mscarries"]),
    ("crossout", &["mscarries"]),
    ("length", &["msline"]),
    ("leftoverhang", &["msline"]),
    ("rightoverhang", &["msline"]),
    ("mslinethickness", &["msline"]),
];

/// Before the name of an operator's attribute on an `mfenced`, which has no operators of its own
/// until it is expanded: no XML attribute name has a space.
pub(crate) const FOR_FENCES: &str = " mo ";

/// The attribute that numbers a marked element, one with an `id` or an `href`, in document order.
/// Layout copies elements as it goes, and a copy keeps its number. No XML attribute name has a space.
/// With links every element is marked, and one that stands for several has the number of each, inner
/// first.
pub(crate) const ELEMENT: &str = " element";

/// With links, the elements that an element is a piece of, by the numbers that [`ELEMENT`] has: Content
/// MathML may give the row it becomes to the row around it.
pub(crate) const PIECE: &str = " piece";

/// With links, the element that draws a generated one, such as a fence of an `mfenced`, likewise.
pub(crate) const DRAWER: &str = " drawer";

/// With links, on a token that has the text of its element.
pub(crate) const TEXT: &str = " text";

/// The attribute with an element's place in document order in the tree that a host gave: the root is 0
/// and every element counts. A tree without it is counted as it is read. A host's tree with elements left
/// out has it where the count goes on after them. The conversion of Content MathML has it on each element.
pub(crate) const INDEX: &str = " index";

/// The elements by [`INDEX`] that an element made by the conversion is a piece of.
pub(crate) const WITHIN: &str = " within";

/// What a marked element is known by.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct Marked {
    /// Its `id`, unless it has none or an empty one.
    pub id: Option<String>,
    /// Its `href`, likewise.
    pub href: Option<String>,
    /// Its place in document order, with links.
    pub index: Option<usize>,
    /// How long its text is if it is an operator, which a layout may draw with lines and not with glyphs.
    pub operator: Option<usize>,
}

impl Marked {
    fn of(node: &Node) -> Marked {
        let value = |name: &str| node.attributes.get(name).filter(|value| !value.is_empty()).cloned();
        Marked { id: value("id"), href: value("href"), index: None, operator: None }
    }
}

fn is_marked(node: &Node) -> bool {
    ["id", "href"].iter().any(|name| node.attributes.get(*name).is_some_and(|value| !value.is_empty()))
}

/// What the elements around one set, by place in [`PASSED_DOWN`].
type Scope<'a> = Rc<BTreeMap<usize, &'a str>>;

/// The tree with the defaults in place, and whether all of them are.
pub(crate) struct Resolved<'a> {
    pub root: Cow<'a, Node>,
    /// The bound that the tree is past: one of the conversion of Content MathML, or
    /// [`limits::MARKUP_BYTES`] for the names and values passed down, counted at every element that
    /// takes them. What is past the bound is not in the tree.
    pub exceeded: Option<Limit>,
    /// The marked elements, in document order, when they were asked for: each has its place here as
    /// its [`ELEMENT`].
    pub marked: Vec<Marked>,
}

fn sets_defaults(node: &Node) -> bool {
    matches!(node.name.as_str(), "math" | "mstyle") && node.attributes.keys().any(|name| PASSED_DOWN.iter().any(|(passed, _)| passed == name))
}

/// The annotation that is drawn and read for a `semantics` whose child is no Presentation MathML: its
/// first `annotation-xml` that says it is, and holds some (MathML 3, 5.1.3).
pub(crate) fn presentation_annotation(node: &Node) -> Option<usize> {
    if node.name != "semantics" || PRESENTATION.contains(&node.children[shown_index(node)?].name.as_str()) {
        return None;
    }
    node.children.iter().position(|child| {
        is_markup_annotation(&child.name) && !child.children.is_empty() && child.attributes.get("encoding").is_some_and(|encoding| is_presentation_encoding(encoding))
    })
}

/// `root` with the defaults of its `math` and `mstyle` elements on the elements that take them, and
/// each [`presentation_annotation`] as the `mrow` that its `semantics` shows: a copy when there are
/// any, made without recursion, however deep a host nests its nodes. The words that the conversion of Content
/// MathML writes are in `language`.
pub(crate) fn resolve<'a>(root: &'a Node, language: &str) -> Resolved<'a> {
    resolved(root, false, false, Language::Spoken(language))
}

/// As [`resolve`], with each `style` read, each marked element numbered and the children of each `mfenced` those of the
/// row it abbreviates: a copy when there are any. Layout then finds what is in an `mfenced` in the
/// formula itself each time it lays it out, and can keep what it learns of it. With `links`, every
/// element is marked, and the tree is always a copy. `locale` is the language of a formula that does not say its own.
pub(crate) fn resolve_marking<'a>(root: &'a Node, links: bool, locale: Option<&str>) -> Resolved<'a> {
    resolved(root, true, links, Language::Drawn(locale))
}

fn resolved<'a>(root: &'a Node, marking: bool, links: bool, language: Language) -> Resolved<'a> {
    let owned = |converted: Node, exceeded: Option<Limit>, marking: Marking| {
        let Resolved { root, exceeded: passed, marked } = with_defaults(&converted, marking);
        Resolved { root: Cow::Owned(root.into_owned()), exceeded: exceeded.or(passed), marked }
    };
    let converted = content::presentation(root, language);
    match converted.root {
        Cow::Borrowed(root) => with_defaults(root, if links { Marking::All(None) } else if marking { Marking::Named } else { Marking::None }),
        Cow::Owned(root) if !links => owned(root, converted.exceeded, if marking { Marking::Named } else { Marking::None }),
        Cow::Owned(_) => {
            // What the conversion makes of each element is told by the element's number.
            let (numbered, elements) = numbered(root);
            let converted = content::presentation(&numbered, language);
            owned(converted.root.into_owned(), converted.exceeded, Marking::All(Some(&elements)))
        }
    }
}

/// Which elements a copy marks.
#[derive(Clone, Copy)]
enum Marking<'a> {
    None,
    /// Those with an `id` or an `href`.
    Named,
    /// All, with the elements of the formula by [`INDEX`] where the tree is what the conversion of
    /// Content MathML made of them.
    All(Option<&'a HashMap<usize, &'a Node>>),
}

/// Counts elements in document order.
#[derive(Default)]
pub(crate) struct Counter {
    next: usize,
}

impl Counter {
    /// The place of `node`, the next element.
    pub(crate) fn index(&mut self, node: &Node) -> usize {
        let index = node.attributes.get(INDEX).and_then(|index| index.parse().ok()).unwrap_or(self.next);
        self.next = index + 1;
        index
    }
}

/// A copy of the tree with the [`INDEX`] of every element, and the elements by it.
fn numbered(root: &Node) -> (Node, HashMap<usize, &Node>) {
    let mut counter = Counter::default();
    let mut elements = HashMap::new();
    let mut copy = |node| {
        let index = counter.index(node);
        elements.insert(index, node);
        let mut result = bare_copy(node);
        result.attributes.insert(INDEX.to_string(), index.to_string());
        result
    };
    let mut open = vec![(copy(root), root.children.iter())];
    let result = loop {
        let (_, children) = open.last_mut().expect("the root is open until it returns");
        if let Some(child) = children.next() {
            open.push((copy(child), child.children.iter()));
        } else {
            let (done, _) = open.pop().expect("an element is open");
            match open.last_mut() {
                Some((parent, _)) => parent.children.push(done),
                None => break done,
            }
        }
    };
    (result, elements)
}

/// The text of each element that has some, by the element's place in document order.
pub(crate) fn texts(root: &Node) -> HashMap<usize, &str> {
    let mut counter = Counter::default();
    let mut found = HashMap::new();
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        let index = counter.index(node);
        if !node.text.is_empty() {
            found.insert(index, node.text.as_str());
        }
        pending.extend(node.children.iter().rev());
    }
    found
}

/// `node` without its children.
fn bare_copy(node: &Node) -> Node {
    let mut result = Node::new(node.name.clone()).with_text(node.text.clone());
    result.attributes = node.attributes.clone();
    result.token_text_offset = node.token_text_offset;
    result
}

/// The numbers that the attribute `name` of `node` lists.
pub(crate) fn numbers<'a>(node: &'a Node, name: &str) -> impl Iterator<Item = usize> + use<'a> {
    node.attributes.get(name).into_iter().flat_map(|numbers| numbers.split(' ').filter_map(|number| number.parse().ok()))
}

/// Marks each element of a formula, with links.
struct Linker<'a> {
    elements: Option<&'a HashMap<usize, &'a Node>>,
    counter: Counter,
    /// Where `marked` has the elements that others are pieces of.
    pieces: HashMap<usize, usize>,
}

impl Linker<'_> {
    /// Marks `result`, a copy of `node`, which is in an element that `drawer` is the number of. Returns the
    /// number of the one that draws what is generated in it.
    fn mark(&mut self, node: &Node, result: &mut Node, marked: &mut Vec<Marked>, mut drawer: Option<usize>) -> Option<usize> {
        let indices: Vec<usize> = match self.elements {
            None => vec![self.counter.index(node)],
            Some(_) => numbers(node, INDEX).collect(),
        };
        let own = Marked::of(node);
        let first = marked.len();
        for &index in &indices {
            // An element that stands for several has the `id` and the `href` of one of them.
            let original = self.elements.map_or(Some(node), |elements| elements.get(&index).copied());
            let has = |name: &str, value: &Option<String>| value.clone().filter(|value| original.is_some_and(|original| original.attributes.get(name) == Some(value)));
            marked.push(Marked { id: has("id", &own.id), href: has("href", &own.href), index: Some(index), operator: None });
        }
        let list = |numbers: Vec<usize>| numbers.iter().map(usize::to_string).collect::<Vec<_>>().join(" ");
        result.attributes.remove(INDEX);
        if !indices.is_empty() {
            result.attributes.insert(ELEMENT.to_string(), list((first..marked.len()).collect()));
            let original = self.elements.map_or(Some(node), |elements| elements.get(&indices[0]).copied());
            if node.is_token() && original.is_some_and(|original| original.text == node.text) {
                result.attributes.insert(TEXT.to_string(), String::new());
                marked[first].operator = Some(node.text.len()).filter(|&length| node.name == "mo" && length > 0);
            }
        }
        if result.attributes.remove(WITHIN).is_some() {
            let mut places = Vec::new();
            for index in numbers(node, WITHIN) {
                let place = *self.pieces.entry(index).or_insert_with(|| {
                    // Its `id` and `href` would have kept its row.
                    marked.push(Marked { index: Some(index), ..Marked::default() });
                    marked.len() - 1
                });
                places.push(place);
            }
            drawer = places.first().copied();
            result.attributes.insert(PIECE.to_string(), list(places));
        }
        if !indices.is_empty() {
            return Some(first);
        }
        if let Some(drawer) = drawer {
            result.attributes.insert(DRAWER.to_string(), drawer.to_string());
        }
        drawer
    }
}

fn with_defaults<'a>(root: &'a Node, marking: Marking) -> Resolved<'a> {
    let mut linker = if let Marking::All(elements) = marking { Some(Linker { elements, counter: Counter::default(), pieces: HashMap::new() }) } else { None };
    let (marking, links) = (!matches!(marking, Marking::None), linker.is_some());
    let mut pending = vec![root];
    loop {
        match pending.pop() {
            None => return Resolved { root: Cow::Borrowed(root), exceeded: None, marked: Vec::new() },
            Some(node) if links || sets_defaults(node) || presentation_annotation(node).is_some() || marking && (is_marked(node) || style::is_styled(node) || node.name == "mfenced") => break,
            Some(node) => pending.extend(&node.children),
        }
    }
    let mut budget = limits::MARKUP_BYTES;
    let mut exceeded = None;
    let mut marked = Vec::new();
    let mut copy = |node: &Node, scope: &Scope, drawer: Option<usize>| {
        let mut result = bare_copy(node);
        if marking {
            style::apply(&mut result);
        }
        // Elements are copied in document order.
        let mut inner = None;
        if let Some(linker) = &mut linker {
            inner = linker.mark(node, &mut result, &mut marked, drawer);
        } else if marking && is_marked(node) {
            result.attributes.insert(ELEMENT.to_string(), marked.len().to_string());
            marked.push(Marked::of(node));
        }
        for (&place, &value) in scope.iter() {
            let (name, elements) = PASSED_DOWN[place];
            let name = if elements.contains(&node.name.as_str()) {
                // Only an image is raised by `valign`; one on a font's glyph would hide it.
                if node.name == "mglyph" && !node.attributes.contains_key("src") {
                    continue;
                }
                name.to_string()
            } else if node.name == "mfenced" && elements.contains(&"mo") {
                format!("{FOR_FENCES}{name}")
            } else {
                continue;
            };
            if result.attributes.contains_key(&name) {
                continue;
            }
            match budget.checked_sub(name.len() + value.len()) {
                Some(left) => {
                    budget = left;
                    result.attributes.insert(name, value.to_string());
                }
                None => exceeded = Some(Limit::MarkupBytes),
            }
        }
        (result, inner)
    };
    // The scope within `node`, which is its parent's own unless it sets something.
    fn within<'a>(node: &'a Node, outer: &Scope<'a>) -> Scope<'a> {
        let mut scope = outer.clone();
        if sets_defaults(node) {
            let own = Rc::make_mut(&mut scope);
            for (place, (name, _)) in PASSED_DOWN.iter().enumerate() {
                if let Some(value) = node.attributes.get(*name) {
                    own.insert(place, value);
                }
            }
        }
        scope
    }
    let outer = Scope::default();
    // Each element whose children are being copied: its copy, with the drawer of what is generated in it, those
    // left, and its scope.
    let mut open = vec![(copy(root, &outer, None), root.children.iter(), within(root, &outer))];
    let result = loop {
        let ((_, drawer), children, scope) = open.last_mut().expect("the root is open until it returns");
        if let Some(child) = children.next() {
            let entry = (copy(child, scope, *drawer), child.children.iter(), within(child, scope));
            open.push(entry);
        } else {
            let ((mut done, _), ..) = open.pop().expect("an element is open");
            if let Some(index) = presentation_annotation(&done) {
                let mut shown = done.children.swap_remove(index);
                shown.name = "mrow".to_string();
                done.children = vec![shown];
            }
            if marking && done.name == "mfenced" {
                let children = std::mem::take(&mut done.children);
                done.children = fenced(&done, children, links);
            }
            match open.last_mut() {
                Some(((parent, _), ..)) => parent.children.push(done),
                None => break done,
            }
        }
    };
    Resolved { root: Cow::Owned(result), exceeded, marked }
}

/// The row that `node`, an `mfenced`, abbreviates (MathML 3, 3.3.8), with `children` as its own. With `links`,
/// what is made for it is drawn by the `mfenced`.
fn fenced(node: &Node, children: Vec<Node>, links: bool) -> Vec<Node> {
    let Fences { open, close, separators: between } = Fences::of(node);
    let separators = separators(between);
    let drawer = numbers(node, ELEMENT).next().map(|number| number.to_string()).or_else(|| node.attributes.get(DRAWER).cloned()).filter(|_| links);
    let generated = |mut generated: Node| {
        if let Some(drawer) = &drawer {
            generated.attributes.insert(DRAWER.to_string(), drawer.clone());
        }
        generated
    };
    // The defaults an enclosing `mstyle` sets for operators, under the generated ones' own.
    let operator = |mut operator: Node| {
        for (name, value) in &node.attributes {
            if let Some(name) = name.strip_prefix(FOR_FENCES) {
                operator.attributes.entry(name.to_string()).or_insert_with(|| value.clone());
            }
        }
        generated(operator)
    };
    let mut inner = Vec::new();
    for (index, child) in children.into_iter().enumerate() {
        if index > 0 && !separators.is_empty() {
            let separator = separators[(index - 1).min(separators.len() - 1)];
            inner.push(operator(Node::new("mo").with_attribute("separator", "true").with_text(separator.to_string())));
        }
        inner.push(child);
    }
    let mut row = Vec::new();
    if !open.is_empty() {
        row.push(operator(Node::new("mo").with_attribute("fence", "true").with_attribute("form", "prefix").with_text(open)));
    }
    if inner.len() == 1 {
        row.extend(inner);
    } else {
        row.push(generated(Node::new("mrow").with_children(inner)));
    }
    if !close.is_empty() {
        row.push(operator(Node::new("mo").with_attribute("fence", "true").with_attribute("form", "postfix").with_text(close)));
    }
    row
}

#[cfg(all(test, feature = "mathml"))]
mod tests {
    use super::*;
    use crate::mathml::parse;

    #[test]
    fn a_formula_with_no_marked_element_is_read_and_not_copied() {
        for markup in ["<math><mi>x</mi><mo>+</mo><mn>1</mn></math>", "<math><mi id=''>x</mi><mo href=''>+</mo></math>"] {
            let root = parse(markup.as_bytes()).unwrap();
            let resolved = resolve_marking(&root, false, None);
            assert!(matches!(resolved.root, Cow::Borrowed(_)) && resolved.marked.is_empty(), "{markup}");
        }
    }

    /// Layout has the row an `mfenced` abbreviates, in one another too; speech reads the element as it is.
    #[test]
    fn layout_has_each_mfenced_as_its_row() {
        let root = parse(b"<math><mfenced open='['><mi>x</mi><mfenced separators=''><mi>y</mi><mi>z</mi></mfenced></mfenced></math>").unwrap();
        let written = |root: &Node| {
            let (mut text, mut pending) = (String::new(), vec![root]);
            while let Some(node) = pending.pop() {
                text.push_str(&node.text);
                pending.extend(node.children.iter().rev());
            }
            text
        };
        assert_eq!(written(&resolve_marking(&root, false, None).root), "[x,(yz))");
        assert_eq!(written(&resolve(&root, "en").root), "xyz");
    }

    #[test]
    fn marked_elements_are_numbered_in_document_order() {
        let root = parse(b"<math id='m'><mfrac href='#f'><mi id='x' href='#x'>x</mi><mn>2</mn></mfrac><mo id='plus'>+</mo></math>").unwrap();
        let resolved = resolve_marking(&root, false, None);
        let marked = |id: Option<&str>, href: Option<&str>| Marked { id: id.map(str::to_string), href: href.map(str::to_string), index: None, operator: None };
        assert_eq!(resolved.marked, [marked(Some("m"), None), marked(None, Some("#f")), marked(Some("x"), Some("#x")), marked(Some("plus"), None)]);
        let mut numbers = Vec::new();
        let mut pending = vec![&*resolved.root];
        while let Some(node) = pending.pop() {
            numbers.push((node.name.clone(), node.attributes.get(ELEMENT).cloned()));
            pending.extend(node.children.iter().rev());
        }
        let number = |name: &str, number: Option<&str>| (name.to_string(), number.map(str::to_string));
        assert_eq!(numbers, [number("math", Some("0")), number("mfrac", Some("1")), number("mi", Some("2")), number("mn", None), number("mo", Some("3"))]);
        // Without marking, the same formula is left as it is.
        assert!(matches!(resolve(&root, "en").root, Cow::Borrowed(_)));
    }
}
