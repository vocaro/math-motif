//! Rows: operator forms from their place, TeX's rule for unary operators, and operator spacing.

use std::collections::HashMap;
use std::marker::PhantomData;

use super::align::{alignment_mark, mark_neighbor, takes_right_edge};
use super::token::{explicit_form, has_own_spacing, is_stretchy_core, operator_flags, operator_text};
use super::{Context, Embellishment, Engine, MathBox, OperatorProperties, Stretch, shown_index};
use crate::error::Error;
use crate::geometry::Point;
use crate::limits;
use crate::mathml::Node;
use crate::operator::{self, Flags, Form};

/// Whether `node` is a row for what is in it: space-like when all of it is, and an embellished operator
/// when its one other child is. A `semantics` or an `maction` is the child it shows.
pub(super) fn is_row(node: &Node) -> bool {
    matches!(node.name.as_str(), "mrow" | "mstyle" | "mphantom" | "mpadded" | "maction" | "semantics")
}

/// What is known of one such row.
#[derive(Clone, Copy)]
struct RowFacts {
    space_like: Option<bool>,
    /// Where its one child that is not space-like is, or the child it shows.
    core: Option<usize>,
}

/// What each row of a formula is, read once. Every row asks what its children are, and for a child
/// that is a row too the answer may be at the bottom of it: read anew each time, rows of spaces in
/// one another cost the cube of their depth.
///
/// The formula is borrowed for `'n`: until then, nothing else has the addresses of its nodes. An
/// element that layout makes itself, a copy of one of the formula's included, is not here: a row is
/// read when it is asked about, and a table has no identity.
#[derive(Default)]
pub(crate) struct Rows<'n> {
    /// By the row's address.
    known: HashMap<usize, RowFacts>,
    /// The formula's tables, and the rows that can be one outside a table, by their addresses.
    tables: HashMap<usize, TableId>,
    root: PhantomData<&'n Node>,
}

/// Which of the formula's own tables one is. A copy of a table has none.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct TableId(usize);

impl<'n> Rows<'n> {
    /// The rows and the tables in `root`.
    pub(crate) fn new(root: &'n Node) -> Rows<'n> {
        let mut rows = Vec::new();
        let mut result = Rows::default();
        let mut pending = vec![root];
        while let Some(node) = pending.pop() {
            if is_row(node) {
                rows.push(node);
            } else if matches!(node.name.as_str(), "mtable" | "mtr" | "mlabeledtr") {
                let id = TableId(result.tables.len());
                result.tables.insert(Self::address(node), id);
            }
            pending.extend(&node.children);
        }
        // Each row is found before those in it, so from the last on, what is in a row is known.
        for &row in rows.iter().rev() {
            let facts = RowFacts { space_like: result.space_like(row), core: result.core_index(row) };
            result.known.insert(Self::address(row), facts);
        }
        result
    }

    fn address(node: &Node) -> usize {
        std::ptr::from_ref(node) as usize
    }

    /// The identity of `node`, when it is a table of the formula's own or a row that can be one.
    pub(crate) fn table_id(&self, node: &Node) -> Option<TableId> {
        self.tables.get(&Self::address(node)).copied()
    }

    /// `None` when `node` is not space-like (MathML Core 3.2.5), else whether it says something: an
    /// `mtext` with text, or what wraps one. Space-like children do not count when an operator takes
    /// its form from its place in a row, but beside an operator text is an operand, as TeX's `\text`
    /// is an ordinary atom. Walked with a list, not recursion.
    pub(crate) fn space_like(&self, node: &Node) -> Option<bool> {
        let says = |node: &Node| node.children.iter().any(|child| child.name == "mglyph") || node.text.chars().any(|c| !c.is_whitespace());
        match node.name.as_str() {
            "mtext" => return Some(says(node)),
            "mglyph" => return Some(true),
            "mspace" | "maligngroup" | "malignmark" => return Some(false),
            _ if is_row(node) => {}
            _ => return None,
        }
        let mut found = false;
        let mut pending: Vec<&Node> = vec![node];
        let mut visited = 0usize;
        while let Some(node) = pending.pop() {
            visited += 1;
            if visited > limits::NODES {
                return None;
            }
            match node.name.as_str() {
                "mtext" => found |= says(node),
                "mglyph" => found = true,
                "mspace" | "maligngroup" | "malignmark" => {}
                _ if is_row(node) => match self.known.get(&Self::address(node)) {
                    Some(facts) => found |= facts.space_like?,
                    None if matches!(node.name.as_str(), "maction" | "semantics") => pending.push(&node.children[shown_index(node)?]),
                    None => pending.extend(node.children.iter().rev()),
                },
                _ => return None,
            }
        }
        Some(found)
    }

    /// The core `mo` of an embellished operator (MathML Core 3.2.4).
    pub(crate) fn embellished_core<'c>(&self, node: &'c Node) -> Option<&'c Node> {
        let mut node = node;
        for _ in 0..limits::DEPTH {
            if node.name == "mo" {
                return Some(node);
            }
            node = node.children.get(self.core_index(node)?)?;
        }
        None
    }

    /// Where the child is that has the core of `node`, if it is an embellished operator: the base of
    /// scripts, a numerator, the child shown, or a row's one child that is not space-like.
    pub(crate) fn core_index(&self, node: &Node) -> Option<usize> {
        match node.name.as_str() {
            "msub" | "msup" | "msubsup" | "munder" | "mover" | "munderover" | "mmultiscripts" | "mfrac" => Some(0),
            _ if !is_row(node) => None,
            name => match self.known.get(&Self::address(node)) {
                Some(facts) => facts.core,
                None if matches!(name, "maction" | "semantics") => shown_index(node),
                None => {
                    let mut flow = (0..node.children.len()).filter(|&index| self.space_like(&node.children[index]).is_none());
                    let only = flow.next()?;
                    if flow.next().is_some() { None } else { Some(only) }
                }
            },
        }
    }
}

/// Operators after which a binary operator is unary: TeX's Bin, Rel, Open, Punct and Op atoms.
fn is_operator_like(op: &OperatorProperties) -> bool {
    op.binary
        || op.dictionary_spacing.0 >= 5
        || op.flags.contains(Flags::SEPARATOR)
        || op.flags.contains(Flags::LARGEOP)
        || op.flags.contains(Flags::MOVABLELIMITS)
        || (op.flags.contains(Flags::FENCE) && op.form == Form::Prefix)
}

fn starts_with_fence(node: &Node) -> bool {
    let mut node = node;
    for _ in 0..limits::DEPTH {
        match node.name.as_str() {
            "mfenced" => return true,
            "mrow" => match node.children.first() {
                Some(first) => node = first,
                None => return false,
            },
            "mo" => return operator_flags(node, Some(Form::Prefix)).contains(Flags::FENCE),
            _ => return false,
        }
    }
    false
}

/// Gives the bars of absolute values in a row their forms, as in |x| + |y| and 2|x|: where a pair of
/// brackets, or the row outside them, holds an even number of `|`, they open and close by turns. An
/// odd one divides, as in {x | x > 0} and P(A | B), and keeps the form of its place. So does a bar
/// with a form or spacing of its own, which counts for nothing here.
fn pair_bars(rows: &Rows, children: &[Node], forms: &mut [Form]) {
    let mut pair = |bars: &[usize]| {
        if bars.len() % 2 == 0 {
            for (turn, &index) in bars.iter().enumerate() {
                forms[index] = if turn % 2 == 0 { Form::Prefix } else { Form::Postfix };
            }
        }
    };
    // The bars in each bracket still open, the row's own first.
    let mut open: Vec<Vec<usize>> = vec![Vec::new()];
    for (index, child) in children.iter().enumerate() {
        let Some(core) = rows.embellished_core(child) else { continue };
        let text = operator_text(core);
        if text == "|" {
            if explicit_form(core).is_none() && !has_own_spacing(core) {
                open.last_mut().unwrap().push(index);
            }
        } else if operator::entry(&text, Form::Infix).flags.contains(Flags::FENCE) {
            match operator::listed_form(&text, Form::Infix) {
                Some(Form::Prefix) => open.push(Vec::new()),
                // A bracket that closes none ends what came before it, as in "0, 1)".
                Some(Form::Postfix) => {
                    pair(&open.pop().unwrap());
                    if open.is_empty() {
                        open.push(Vec::new());
                    }
                }
                _ => {}
            }
        }
    }
    for bars in &open {
        pair(bars);
    }
}

impl Engine<'_> {
    /// Whether `node` is an embellished operator that stretches along the axis `horizontal` names.
    pub(crate) fn is_stretchy(&self, node: &Node, form: Option<Form>, horizontal: bool) -> bool {
        let Some(core) = self.rows.embellished_core(node) else { return false };
        is_stretchy_core(core, form) && self.is_horizontal(core) == horizontal
    }

    /// An `mrow` or inferred row: operators take their form from their position, and embellished
    /// operators get their spacing. A row whose only in-flow child is an embellished operator is
    /// one itself and passes `embellishment` down to it. An enclosing row then spaces it; with
    /// none (the root, a radicand) it spaces the operator from its neighbors itself.
    pub(crate) fn row(&mut self, children: &[Node], context: &Context, embellishment: Embellishment, depth: usize) -> Result<MathBox, Error> {
        let spaces: Vec<Option<bool>> = children.iter().map(|child| self.rows.space_like(child)).collect();
        let in_flow: Vec<usize> = (0..children.len()).filter(|&index| spaces[index].is_none()).collect();
        let core = match in_flow.as_slice() {
            &[only] if self.rows.embellished_core(&children[only]).is_some() => Some(only),
            _ => None,
        };
        let mut forms = vec![Form::Infix; children.len()];
        let texts: Vec<bool> = spaces.iter().map(|space| *space == Some(true)).collect();
        if in_flow.len() > 1 {
            // Between two texts an operator is infix, though it is the first or last in flow.
            for (index, form) in [(in_flow[0], Form::Prefix), (in_flow[in_flow.len() - 1], Form::Postfix)] {
                if !(index > 0 && index + 1 < children.len() && texts[index - 1] && texts[index + 1]) {
                    forms[index] = form;
                }
            }
        }
        pair_bars(&self.rows, children, &mut forms);
        // Vertical stretchy operators wait until the rest of the row is laid out, to cover it.
        let mut boxes = vec![MathBox::default(); children.len()];
        let mut deferred = Vec::new();
        for (index, child) in children.iter().enumerate() {
            let scripted = embellishment.scripted && in_flow == [index];
            let place = if Some(index) == core { embellishment } else { Embellishment { scripted, ..Embellishment::form(forms[index]) } };
            if self.is_stretchy(child, place.form, false) {
                deferred.push(index);
            } else {
                boxes[index] = self.layout(child, context, place, depth + 1)?;
            }
        }
        if !deferred.is_empty() {
            let others: Vec<usize> = (0..children.len()).filter(|index| !deferred.contains(index)).collect();
            let mut ascents: Vec<f64> = others.iter().map(|&index| boxes[index].ascent).collect();
            let mut descents: Vec<f64> = others.iter().map(|&index| boxes[index].descent).collect();
            // The core covers its neighbors, and with them what the row around this one has the
            // whole row cover.
            if let (Some(core), Some(Stretch::Vertical { ascent, descent })) = (core, embellishment.stretch) {
                if deferred.contains(&core) {
                    ascents.push(ascent);
                    descents.push(descent);
                }
            }
            // With nothing to cover, the size to stretch to is zero (MathML Core 3.3.1.2).
            let stretch = Stretch::Vertical {
                ascent: ascents.into_iter().reduce(f64::max).unwrap_or(0.0),
                descent: descents.into_iter().reduce(f64::max).unwrap_or(0.0),
            };
            for &index in &deferred {
                let form = if Some(index) == core { embellishment.form } else { Some(forms[index]) };
                boxes[index] = self.layout(&children[index], context, Embellishment { form, stretch: Some(stretch), scripted: false }, depth + 1)?;
            }
        }
        let shown = core.and_then(|core| boxes[core].shown.clone().map(|shown| (core, shown)));
        let with_sign = shown.map(|(core, shown)| {
            let mut boxes = boxes.clone();
            boxes[core] = std::sync::Arc::unwrap_or_clone(shown);
            boxes
        });
        let mut result = self.assemble_row(children, context, embellishment, &spaces, core, boxes);
        if let Some(boxes) = with_sign {
            let mut shown = self.assemble_row(children, context, embellishment, &spaces, core, boxes);
            // Whoever draws it draws it whole.
            shown.row = None;
            result.shown = Some(std::sync::Arc::new(shown));
        }
        Ok(result)
    }

    fn assemble_row(&mut self, children: &[Node], context: &Context, embellishment: Embellishment, spaces: &[Option<bool>], core: Option<usize>, boxes: Vec<MathBox>) -> MathBox {
        let spaced_by_parent = embellishment.form.is_some();
        // TeX's rule 5: a binary operator first, last, or after another operator or an opening
        // fence is unary and unspaced, as in "x = −3" or "(−3 + x)". Text counts among the atoms.
        let atoms: Vec<usize> = (0..children.len()).filter(|&index| spaces[index] != Some(false)).collect();
        let mut unary = vec![false; children.len()];
        for (position, &index) in atoms.iter().enumerate() {
            let Some(op) = &boxes[index].op else { continue };
            if !op.binary || op.marked_infix || Some(index) == core {
                continue;
            }
            let follows = position == 0 || boxes[atoms[position - 1]].op.as_ref().is_some_and(is_operator_like);
            if follows || position == atoms.len() - 1 {
                unary[index] = true;
            }
        }
        // The sides of the core operator this row spaces itself: those with text, which is an operand,
        // and where no row around this one spaces it, those with anything beside it, or a space of the
        // operator's own.
        let mut spaces_core = (false, false);
        if let Some(core) = core {
            let own = boxes[core].op.as_ref().map_or((false, false), |op| op.own_spacing);
            let beside = |side: std::ops::Range<usize>, own: bool| {
                spaces[side.clone()].contains(&Some(true)) || !spaced_by_parent && (own || boxes[side].iter().any(|child| child.width > 0.0))
            };
            spaces_core = (beside(0..core, own.0), beside(core + 1..boxes.len(), own.1));
        }
        let mut result = MathBox::default();
        let mut x = 0.0;
        let mut offsets = Vec::with_capacity(boxes.len());
        for (index, child) in boxes.iter().enumerate() {
            let (mut lspace, mut rspace) = child.op.as_ref().map_or((0.0, 0.0), |op| (op.lspace, op.rspace));
            if Some(index) == core {
                if !spaces_core.0 {
                    lspace = 0.0;
                }
                if !spaces_core.1 {
                    rspace = 0.0;
                }
            } else if unary[index] {
                lspace = 0.0;
                rspace = 0.0;
            }
            if children[index].name == "mo"
                && operator_text(&children[index]) == "\u{2061}"
                && !child.op.as_ref().is_some_and(|op| op.own_spacing.1)
                && index > 0
                && index + 1 < children.len()
                && !starts_with_fence(&children[index + 1])
            {
                // A thin space after a function name, as TeX's \sin x, which scripts keep.
                rspace = context.font_size * 3.0 / 18.0;
            }
            x += lspace;
            offsets.push(x);
            x += child.width + rspace;
            if index == 0 {
                result.ascent = child.ascent;
                result.descent = child.descent;
            } else {
                result.ascent = result.ascent.max(child.ascent);
                result.descent = result.descent.max(child.descent);
            }
        }
        result.width = x;
        self.even_dots(children, &boxes, &mut offsets, x, context);
        let placed: Vec<f64> = boxes.iter().zip(&offsets).map(|(child, offset)| if context.right_to_left { x - offset - child.width } else { *offset }).collect();
        for (index, child) in boxes.iter().enumerate() {
            let event = result.alignment.len();
            result.add(child, Point::new(placed[index], 0.0));
            let Some(mark) = alignment_mark(&children[index]).filter(|_| !child.alignment.is_empty()) else { continue };
            // A mark is at the edge of the element beside it, not where the row puts its empty box.
            let right = takes_right_edge(mark);
            result.alignment[event].x = match mark_neighbor(index, right, context.right_to_left, boxes.len()) {
                Some(neighbor) => {
                    let edges = boxes[neighbor].alignment_edges();
                    placed[neighbor] + if right { edges.1 } else { edges.0 }
                }
                None => placed[index],
            };
        }
        if let [only] = boxes.as_slice() {
            result.italic_correction = only.italic_correction;
            result.top_accent_attachment = only.top_accent_attachment;
            // An operator's own space beside it makes the row more than the operator.
            if offsets[0] == 0.0 && result.width == only.width {
                result.only_part_depth = only.only_part_depth + 1;
            }
        }
        if let Some(core) = core {
            result.op = boxes[core].op.clone();
            // Spacing applied here is spent; the rest is for whoever lays this row out.
            if let Some(op) = result.op.as_mut() {
                if spaces_core.0 {
                    (op.lspace, op.full_spacing.0) = (0.0, 0.0);
                }
                if spaces_core.1 {
                    (op.rspace, op.full_spacing.1) = (0.0, 0.0);
                }
            }
        }
        self.order_alignment(&boxes, &mut result);
        if context.track_alignment {
            result.mark_rooms(context.right_to_left);
        }
        let row = self.breakable_row(children, &boxes, &offsets, &unary, &result, context);
        result.row = Some(std::sync::Arc::new(row));
        result
    }
}

#[cfg(all(test, feature = "mathml"))]
mod tests {
    use super::*;
    use crate::mathml::parse;

    /// What is kept of the rows is what reading them anew finds, at every element.
    #[test]
    fn rows_are_known_as_they_are_read() {
        let bodies = [
            "<mrow><mtext/><mrow><mspace/><mtext>if</mtext></mrow></mrow>",
            "<mrow><mspace/><mstyle><mtext> </mtext><mphantom><mo>(</mo></mphantom></mstyle></mrow>",
            "<mrow><mrow><mo>+</mo></mrow><mpadded><mo>-</mo></mpadded></mrow><mrow/>",
            "<mrow><msub><mrow><mspace/><mo>=</mo></mrow><mi>x</mi></msub></mrow><mfrac><mo>/</mo><mi>x</mi></mfrac>",
            "<maction selection=\"2\"><mtext>a</mtext><mrow><mo>+</mo></mrow></maction><maction/>",
            "<semantics><annotation>x</annotation><mrow><mtext>a</mtext></mrow></semantics><semantics><annotation/></semantics>",
            "<mrow><maligngroup/><malignmark/><mglyph alt=\"a\"/></mrow><mrow><mi>x</mi><mrow><mo>+</mo></mrow></mrow>",
        ];
        for body in bodies {
            let root = parse(format!("<math>{body}</math>").as_bytes()).unwrap();
            let (known, none) = (Rows::new(&root), Rows::default());
            let mut pending = vec![&root];
            while let Some(node) = pending.pop() {
                assert_eq!(known.space_like(node), none.space_like(node), "{body}");
                assert_eq!(known.core_index(node), none.core_index(node), "{body}");
                let core = |rows: &Rows| rows.embellished_core(node).map(std::ptr::from_ref);
                assert_eq!(core(&known), core(&none), "{body}");
                pending.extend(&node.children);
            }
        }
    }

    /// Each table of the formula has an identity of its own, and a copy of one has none, wherever the
    /// copy is.
    #[test]
    fn only_the_tables_of_the_formula_have_an_identity() {
        let root = parse(b"<math><mtable><mtr><mtd><mtable/></mtd></mtr><mlabeledtr/></mtable><mtr/><mi>x</mi></math>").unwrap();
        let copy = root.clone();
        let rows = Rows::new(&root);
        let tables = |root: &Node| {
            let (mut own, mut count) = (std::collections::HashSet::new(), 0);
            let mut pending = vec![root];
            while let Some(node) = pending.pop() {
                count += usize::from(matches!(node.name.as_str(), "mtable" | "mtr" | "mlabeledtr"));
                own.extend(rows.table_id(node));
                pending.extend(&node.children);
            }
            (own.len(), count)
        };
        assert_eq!(tables(&root), (5, 5));
        assert_eq!(tables(&copy), (0, 5));
    }
}
