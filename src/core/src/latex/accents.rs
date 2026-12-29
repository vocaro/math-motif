//! Accents, bars, arrows and braces over or under an argument, stacked symbols and labeled arrows.

use super::{Parser, invalid};
use crate::{
    Error, limits,
    mathml::Node,
    operator::{self, Flags, Form},
};

/// What a command sets over or under its argument.
struct Mark {
    text: &'static str,
    under: bool,
    kind: Kind,
}

#[derive(PartialEq)]
enum Kind {
    /// Keeps its size over a wide argument.
    Fixed,
    /// Grows with its argument.
    Wide,
    /// Grows, and takes the scripts that follow as labels above and below.
    Brace,
}

fn mark(name: &str) -> Option<Mark> {
    let (text, under, kind) = match name {
        "hat" => ("^", false, Kind::Fixed),
        "check" => ("ˇ", false, Kind::Fixed),
        "tilde" => ("~", false, Kind::Fixed),
        "acute" => ("´", false, Kind::Fixed),
        "grave" => ("`", false, Kind::Fixed),
        "dot" => ("˙", false, Kind::Fixed),
        "ddot" => ("¨", false, Kind::Fixed),
        "breve" => ("˘", false, Kind::Fixed),
        "bar" => ("¯", false, Kind::Fixed),
        "vec" => ("→", false, Kind::Fixed),
        "mathring" => ("˚", false, Kind::Fixed),
        "widehat" => ("^", false, Kind::Wide),
        "widetilde" => ("~", false, Kind::Wide),
        "overline" => ("¯", false, Kind::Wide),
        "underline" => ("_", true, Kind::Wide),
        "overrightarrow" => ("→", false, Kind::Wide),
        "overleftarrow" => ("←", false, Kind::Wide),
        "overleftrightarrow" => ("↔", false, Kind::Wide),
        "overbrace" => ("⏞", false, Kind::Brace),
        "underbrace" => ("⏟", true, Kind::Brace),
        _ => return None,
    };
    Some(Mark { text, under, kind })
}

impl Parser<'_> {
    /// An accent, bar, arrow or brace command and its argument.
    pub(super) fn accent(&mut self, name: &str, depth: usize) -> Result<Node, Error> {
        let mark = mark(name).ok_or_else(|| Error::Unsupported(format!("\\{name}")))?;
        let called = self.called.clone();
        let base = self.part(depth)?;
        let mut operator = Node::new("mo").with_text(mark.text);
        self.placed(&mut operator, called);
        if mark.kind == Kind::Fixed {
            operator = operator.with_attribute("stretchy", "false");
        }
        let (element, attribute) = if mark.under { ("munder", "accentunder") } else { ("mover", "accent") };
        let mut node = Node::new(element).with_children(vec![base, operator]);
        if mark.kind != Kind::Brace {
            return Ok(node.with_attribute(attribute, "true"));
        }
        // The labels go above and below in inline style too, so they are not left to be scripts.
        if self.at_command("limits") {
            self.require("\\limits")?;
        }
        let (mut under, mut over) = (None, None);
        while let Some(c @ ('_' | '^')) = self.peek() {
            self.take();
            let slot = if c == '_' { &mut under } else { &mut over };
            if slot.is_some() {
                return Err(invalid("duplicate script"));
            }
            *slot = Some(self.part(depth)?);
        }
        if under.is_some() || over.is_some() {
            node = stacked(node, under, over);
        }
        Ok(node)
    }

    /// `\overset`, `\stackrel` or `\underset`: what goes over or under, then the base.
    pub(super) fn stack(&mut self, name: &str, depth: usize) -> Result<Node, Error> {
        let script = self.part(depth)?;
        let base = self.part(depth)?;
        Ok(if name == "underset" {
            stacked(base, Some(script), None)
        } else {
            stacked(base, None, Some(script))
        })
    }

    /// An arrow as long as its labels: the upper one, after an optional lower one in brackets.
    pub(super) fn labeled_arrow(&mut self, arrow: &str, depth: usize) -> Result<Node, Error> {
        let called = self.called.clone();
        let mut under = None;
        if self.accept("[") {
            let mut label = Self::group(self.row(depth, true)?);
            self.require("]")?;
            self.settle(&mut label)?;
            under = Some(label);
        }
        let over = self.part(depth)?;
        let mut arrow = Node::new("mo").with_text(arrow).with_attribute("stretchy", "true");
        self.placed(&mut arrow, called);
        // An empty label takes no room.
        let label = |node: &Node| node.name != "mrow" || !node.children.is_empty();
        Ok(stacked(arrow, under.filter(label), Some(over).filter(label)))
    }

    /// An argument that is a base or a label.
    fn part(&mut self, depth: usize) -> Result<Node, Error> {
        let mut node = self.atom(depth)?;
        self.settle(&mut node)?;
        Ok(node)
    }

    /// Keeps `node` as it is alone when it becomes a base or a label. MathML gives an element whose
    /// base is an operator that operator's behavior: an arrow would grow to the width of the other
    /// part, and what is over or under a sum or limit would become its script in inline style.
    fn settle(&mut self, node: &mut Node) -> Result<(), Error> {
        let mut has_limits = false;
        let mut core = &mut *node;
        while core.name != "mo" {
            let index = match core.name.as_str() {
                "munder" | "mover" | "munderover" => {
                    has_limits = true;
                    0
                }
                "msub" | "msup" | "msubsup" | "mmultiscripts" | "mfrac" => 0,
                _ if is_row(core) => match self.only_child(core)? {
                    Some(index) => index,
                    None => return Ok(()),
                },
                _ => return Ok(()),
            };
            self.count()?;
            let Some(child) = core.children.get_mut(index) else { return Ok(()) };
            core = child;
        }
        let stretches = [Form::Infix, Form::Postfix]
            .into_iter()
            .any(|form| operator::entry(&core.text, form).flags.contains(Flags::STRETCHY));
        if stretches && operator::is_horizontal(&core.text) {
            core.attributes.entry("stretchy".into()).or_insert_with(|| "false".into());
        }
        if core.attributes.get("movablelimits").is_some_and(|value| value == "true") {
            if has_limits {
                // Its own limits still move. Beside an empty identifier it is an ordinary row.
                let operator = std::mem::replace(node, Node::new("mrow"));
                node.children = vec![operator, Node::new("mi")];
            } else {
                core.attributes.insert("movablelimits".into(), "false".into());
            }
        }
        Ok(())
    }

    /// The index of a row's one child that is not space.
    fn only_child(&mut self, row: &Node) -> Result<Option<usize>, Error> {
        let mut only = None;
        for (index, child) in row.children.iter().enumerate() {
            if !self.is_space(child)? {
                if only.is_some() {
                    return Ok(None);
                }
                only = Some(index);
            }
        }
        Ok(only)
    }

    fn is_space(&mut self, node: &Node) -> Result<bool, Error> {
        let mut pending = vec![node];
        while let Some(node) = pending.pop() {
            self.count()?;
            match node.name.as_str() {
                "mspace" | "mtext" => {}
                _ if is_row(node) => pending.extend(&node.children),
                _ => return Ok(false),
            }
        }
        Ok(true)
    }

    fn count(&mut self) -> Result<(), Error> {
        self.work += 1;
        if self.work > limits::NODES { Err(Error::LimitExceeded(limits::Limit::Nodes)) } else { Ok(()) }
    }
}

fn is_row(node: &Node) -> bool {
    matches!(node.name.as_str(), "mrow" | "mstyle" | "mphantom" | "mpadded")
}

/// `base` with what is set under and over it.
fn stacked(base: Node, under: Option<Node>, over: Option<Node>) -> Node {
    let name = match (&under, &over) {
        (Some(_), Some(_)) => "munderover",
        (Some(_), None) => "munder",
        (None, Some(_)) => "mover",
        (None, None) => return base,
    };
    Node::new(name).with_children([Some(base), under, over].into_iter().flatten().collect())
}
