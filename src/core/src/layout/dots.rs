//! Three dots between two factors, as in dx₁…dxₙ: as far from the ink on one side as on the other. The
//! boxes beside them do not see to that: a subscript has a space after it, a 1 stands clear of its own
//! edge, and a T or an f leans over the first dot.

use super::clearance::foreground_ink;
use super::row::is_row;
use super::token::operator_text;
use super::{Context, Engine, MathBox};
use crate::geometry::{Point, Rect};
use crate::limits;
use crate::mathml::Node;

/// The most that dots move, in ems. Farther, and they are crowded under a letter that leans over them,
/// as in a…V.
const REACH: f64 = 0.05;

impl Engine<'_> {
    /// Moves the dots in a row to where they are even, given the offset of each child along the row, which
    /// is `width` wide. Nothing else in the row moves.
    pub(crate) fn even_dots(&self, children: &[Node], boxes: &[MathBox], offsets: &mut [f64], width: f64, context: &Context) {
        // The ink after some dots is often that before the next.
        let mut last: Option<(usize, Option<Rect>)> = None;
        let mut ink = |index: usize| match last {
            Some((known, ink)) if known == index => ink,
            _ => last.insert((index, foreground_ink(boxes[index].clearance_items()))).1,
        };
        for index in 1..children.len().saturating_sub(1) {
            if !self.is_dots(&children[index], &boxes[index]) {
                continue;
            }
            let (before, after) = ((0..index).rev(), index + 1..children.len());
            let (Some(before), Some(after)) = (self.factor(children, boxes, before, true), self.factor(children, boxes, after, false)) else { continue };
            let (Some(ink_before), Some(ink_after)) = (ink(before), ink(after)) else { continue };
            let place = |index: usize| {
                let offset = offsets[index];
                (&boxes[index], Point::new(if context.right_to_left { width - offset - boxes[index].width } else { offset }, 0.0))
            };
            let beside = |index: usize, ink: Rect| (place(index).0, place(index).1, ink);
            let (mut left, mut right) = (beside(before, ink_before), beside(after, ink_after));
            if context.right_to_left {
                std::mem::swap(&mut left, &mut right);
            }
            let shift = self.evening(left, place(index), right, REACH * context.font_size, context.font_size);
            offsets[index] += if context.right_to_left { -shift } else { shift };
        }
    }

    /// Whether `node` is three dots, alone in any rows, without a space of their own.
    fn is_dots(&self, node: &Node, part: &MathBox) -> bool {
        let mut node = node;
        for _ in 0..limits::DEPTH {
            if !is_row(node) {
                break;
            }
            let Some(child) = self.rows.core_index(node).and_then(|core| node.children.get(core)) else { return false };
            node = child;
        }
        // Most text has no dots, and is not normalized to find that out.
        matches!(node.name.as_str(), "mo" | "mi")
            && node.text.contains(['\u{2026}', '\u{22EF}'])
            && matches!(operator_text(node).as_str(), "\u{2026}" | "\u{22EF}")
            && part.op.as_ref().is_none_or(|op| op.own_spacing == (false, false))
    }

    /// The first of the children at `indices` that takes space or draws anything, if it is a factor.
    fn factor(&self, children: &[Node], boxes: &[MathBox], mut indices: impl Iterator<Item = usize>, ends: bool) -> Option<usize> {
        // An alignment mark takes the edge of what is beside it, which is then to stay.
        let is_nothing = |part: &MathBox| part.width == 0.0 && part.items.is_empty() && part.alignment.is_empty();
        let index = indices.find(|&index| !is_nothing(&boxes[index]))?;
        self.is_factor(&children[index], ends).then_some(index)
    }

    /// Whether what `node` ends with, or starts with, is an operand and no operator, delimiter or space.
    fn is_factor(&self, node: &Node, ends: bool) -> bool {
        let mut node = node;
        for _ in 0..limits::DEPTH {
            if matches!(node.name.as_str(), "mspace" | "mtext" | "mfenced") || self.rows.embellished_core(node).is_some() {
                return false;
            }
            if !is_row(node) && node.name != "math" {
                return true;
            }
            let shown = match node.name.as_str() {
                "maction" | "semantics" => super::shown_index(node).and_then(|shown| node.children.get(shown)),
                _ if ends => node.children.last(),
                _ => node.children.first(),
            };
            let Some(child) = shown else { return false };
            node = child;
        }
        false
    }
}
