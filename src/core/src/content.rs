//! Content MathML (MathML 3, chapter 4) as the Presentation MathML that is laid out and read for it.
//!
//! [`presentation`] is a function from a tree to a tree, so that layout, line breaking and speech
//! meet nothing but Presentation MathML. A tree without Content MathML to draw is lent back as it is.
//! What each operator is drawn as is in the table of [`operators`], which has the names of both
//! kinds of markup: the empty elements of MathML 3's pragmatic markup, and the symbols of the content
//! dictionaries that Strict Content MathML uses. [`convert`] has the constructions, [`numbers`] has
//! `cn`, and [`build`] has the markup they are made of and the precedence that decides where
//! parentheses go. [`words`] has the words of cases and operators in each language.

mod build;
mod convert;
mod numbers;
mod operators;
mod words;
#[cfg(all(test, feature = "mathml"))]
mod tests;

use std::borrow::Cow;

use crate::defaults::presentation_annotation;
use crate::limits::Limit;
use crate::mathml::Node;
use crate::semantics::is_silent;

/// The elements of Content MathML whose names do not begin with an m, in order.
const CONTENT: [&str; 139] = [
    "abs", "and", "apply", "approx", "arccos", "arccosh", "arccot", "arccoth", "arccsc", "arccsch", "arcsec", "arcsech", "arcsin", "arcsinh",
    "arctan", "arctanh", "arg", "bind", "bvar", "card", "cartesianproduct", "cbytes", "ceiling", "cerror", "ci", "cn", "codomain", "complexes",
    "compose", "condition", "conjugate", "cos", "cosh", "cot", "coth", "cs", "csc", "csch", "csymbol", "curl", "declare", "degree", "determinant",
    "diff", "divergence", "divide", "domain", "domainofapplication", "emptyset", "eq", "equivalent", "eulergamma", "exists", "exp", "exponentiale",
    "factorial", "factorof", "false", "floor", "fn", "forall", "gcd", "geq", "grad", "gt", "ident", "image", "imaginary", "imaginaryi", "implies",
    "in", "infinity", "int", "integers", "intersect", "interval", "inverse", "lambda", "laplacian", "lcm", "leq", "limit", "list", "ln", "log",
    "logbase", "lowlimit", "lt", "naturalnumbers", "neq", "not", "notanumber", "notin", "notprsubset", "notsubset", "or", "otherwise", "outerproduct",
    "partialdiff", "pi", "piece", "piecewise", "plus", "power", "primes", "product", "prsubset", "quotient", "rationals", "real", "reals", "reln",
    "rem", "root", "scalarproduct", "sdev", "sec", "sech", "selector", "sep", "set", "setdiff", "share", "sin", "sinh", "subset", "sum", "tan",
    "tanh", "tendsto", "times", "transpose", "true", "union", "uplimit", "variance", "vector", "vectorproduct", "xor",
];

/// Whether `name` is that of an element of Content MathML. `semantics` and annotations, which are
/// Presentation MathML too, are not counted.
fn is_content(name: &str) -> bool {
    match name.as_bytes() {
        [b'm', ..] => matches!(name, "matrix" | "matrixrow" | "max" | "mean" | "median" | "min" | "minus" | "mode" | "moment" | "momentabout"),
        _ => CONTENT.binary_search(&name).is_ok(),
    }
}

/// The part of `node` that is drawn: the annotation that stands for a `semantics` of Content MathML,
/// or else its children. What is in any other annotation is not.
fn drawn_children(node: &Node) -> &[Node] {
    if is_silent(&node.name) {
        return &[];
    }
    match presentation_annotation(node) {
        Some(index) => &node.children[index].children,
        None => &node.children,
    }
}

fn has_content(root: &Node) -> bool {
    if is_content(&root.name) {
        return true;
    }
    // Every formula takes this walk, most of whose elements are tokens with nothing in them.
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        for child in drawn_children(node) {
            if is_content(&child.name) {
                return true;
            }
            if !child.children.is_empty() {
                pending.push(child);
            }
        }
    }
    false
}

/// A tree with its Content MathML converted, and whether all of it is.
pub(crate) struct Converted<'a> {
    pub root: Cow<'a, Node>,
    /// The bound on untrusted input that the markup is past, by its depth or by what it makes. The tree
    /// is without what is past it.
    pub exceeded: Option<Limit>,
}

/// The language of the words that the conversion writes, as a tag that [`Catalog`](crate::speech::Catalog) would
/// find a vocabulary for. What has no words is English.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Language<'a> {
    /// That of the nearest `xml:lang` or `lang` in the markup, else this one.
    Drawn(Option<&'a str>),
    /// This one, whatever the markup says: a reading is in one language.
    Spoken(&'a str),
}

/// `root` with Presentation MathML in the place of its Content MathML: a copy when there is any.
pub(crate) fn presentation<'a>(root: &'a Node, language: Language) -> Converted<'a> {
    if !has_content(root) {
        return Converted { root: Cow::Borrowed(root), exceeded: None };
    }
    let (root, exceeded) = convert::convert(root, language);
    Converted { root: Cow::Owned(root), exceeded }
}
