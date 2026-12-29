//! Scripts and limits (MathML Core 3.4): `msub`, `msup`, `msubsup`, `mmultiscripts`, `munder`,
//! `mover` and `munderover`, with OpenType MATH constants and corner kerning. A line may
//! break inside a base that is a row: sub- and superscripts are held to the base, and an under-
//! or overscript is built again around each part.

use super::clearance::foreground;
use super::fraction::{arity, schema_x};
use super::lines::{BreakableRow, FlushSide, FragmentKind, RowChild, UnderOverParts, words_row};
use super::token::operator_flags;
use super::{Context, Embellishment, Engine, MathBox, Stretch};
use crate::display::Item;
use crate::error::Error;
use crate::font::MathKernCorner;
use crate::geometry::Point;
use crate::mathml::Node;
use crate::operator::{Flags, Form};
use crate::semantics::boolean;

/// A subscript and a superscript, either of which may be `none`.
type Pair = (Option<MathBox>, Option<MathBox>);

impl Engine<'_> {
    pub(crate) fn scripts(&mut self, node: &Node, context: &Context, embellishment: Embellishment, depth: usize) -> Result<MathBox, Error> {
        match node.name.as_str() {
            "msub" | "msup" => arity(node, 2)?,
            "msubsup" => arity(node, 3)?,
            _ if node.children.is_empty() => return Err(Error::InvalidMarkup(node.name.clone())),
            _ => {}
        }
        let place = Embellishment { scripted: true, ..embellishment.within() };
        let base = self.layout(&node.children[0], context, place, depth + 1)?;
        let (post, pre) = if node.name == "mmultiscripts" {
            self.multiscript_pairs(node, context, depth)?
        } else {
            let sub = if node.name == "msup" { None } else { self.script(&node.children[1], context, true, depth)? };
            let sup = match node.name.as_str() {
                "msub" => None,
                "msup" => self.script(&node.children[1], context, false, depth)?,
                _ => self.script(&node.children[2], context, false, depth)?,
            };
            (vec![(sub, sup)], Vec::new())
        };
        let minimums = ["subscriptshift", "superscriptshift"].map(|name| node.attributes.get(name));
        Ok(self.attach_scripts(base, &post, &pre, minimums, context))
    }

    /// A script one level smaller, cramped below the base; `none` is no script. An operator
    /// that is a script is postfix (MathML Core 3.2.4.1).
    fn script(&mut self, child: &Node, context: &Context, lower: bool, depth: usize) -> Result<Option<MathBox>, Error> {
        if child.name == "none" {
            self.count_nodes(1)?;
            return Ok(None);
        }
        let inner = self.script_context(context, 1, if lower { Some(true) } else { None });
        Ok(Some(self.layout(child, &inner, Embellishment::form(Form::Postfix), depth + 1)?))
    }

    fn multiscript_pairs(&mut self, node: &Node, context: &Context, depth: usize) -> Result<(Vec<Pair>, Vec<Pair>), Error> {
        let (mut post, mut pre) = (Vec::new(), Vec::new());
        let mut is_pre = false;
        let mut pending: Vec<&Node> = Vec::new();
        for child in &node.children[1..] {
            if child.name == "mprescripts" {
                // The marker and any incomplete pair it discards are visited, though none gets a box.
                self.count_nodes(1 + pending.len())?;
                is_pre = true;
                pending.clear();
                continue;
            }
            pending.push(child);
            if pending.len() == 2 {
                let pair = (self.script(pending[0], context, true, depth)?, self.script(pending[1], context, false, depth)?);
                if is_pre { pre.push(pair) } else { post.push(pair) }
                pending.clear();
            }
        }
        if !pending.is_empty() {
            return Err(Error::InvalidMarkup(node.name.clone()));
        }
        Ok((post, pre))
    }

    /// Places sub- and superscript pairs after (and before) a base. Shifts follow MathML Core
    /// 3.4.3, TeX's rule 18 in OpenType terms. A base's width includes its italic correction
    /// except on large operators. Subscripts tuck in by that correction; single glyphs also use
    /// the font's corner kerning. `minimums` are `subscriptshift` and `superscriptshift` (MathML 3
    /// 3.4.1.2, 3.4.2.2).
    pub(crate) fn attach_scripts(&mut self, base: MathBox, post: &[Pair], pre: &[Pair], minimums: [Option<&String>; 2], context: &Context) -> MathBox {
        let shown = base.shown.clone().map(|shown| self.attach_scripts(std::sync::Arc::unwrap_or_clone(shown), post, pre, minimums, context));
        let pairs: Vec<&Pair> = post.iter().chain(pre).collect();
        let value = |engine: &Self, f: fn(&crate::font::MathConstants) -> f64| engine.constant(f, context);
        let mut sub_shift = 0.0f64;
        let mut super_shift = 0.0f64;
        let subscripts: Vec<&MathBox> = pairs.iter().filter_map(|pair| pair.0.as_ref()).collect();
        let superscripts: Vec<&MathBox> = pairs.iter().filter_map(|pair| pair.1.as_ref()).collect();
        if !subscripts.is_empty() {
            let top_max = value(self, |c| c.subscript_top_max);
            sub_shift = value(self, |c| c.subscript_shift_down)
                .max(base.descent + value(self, |c| c.subscript_baseline_drop_min))
                .max(subscripts.iter().map(|sub| sub.ascent - top_max).fold(f64::MIN, f64::max));
        }
        if !superscripts.is_empty() {
            let bottom_min = value(self, |c| c.superscript_bottom_min);
            let up = if context.cramped { value(self, |c| c.superscript_shift_up_cramped) } else { value(self, |c| c.superscript_shift_up) };
            super_shift = up
                .max(base.ascent - value(self, |c| c.superscript_baseline_drop_max))
                .max(superscripts.iter().map(|sup| sup.descent + bottom_min).fold(f64::MIN, f64::max));
        }
        let minimum_gap = value(self, |c| c.sub_superscript_gap_min);
        let bottom_max = value(self, |c| c.superscript_bottom_max_with_subscript);
        for pair in &pairs {
            let (Some(sub), Some(sup)) = pair else { continue };
            let gap = (super_shift - sup.descent) - (sub.ascent - sub_shift);
            if gap >= minimum_gap {
                continue;
            }
            sub_shift += minimum_gap - gap;
            let lift = bottom_max - (super_shift - sup.descent);
            if lift > 0.0 {
                super_shift += lift;
                sub_shift -= lift;
            }
        }
        // Each attribute is the least its own shift may be, applied to the finished automatic shift,
        // to which percentages and unitless numbers refer. Raising either only widens the gap
        // between the scripts, so the other stays put.
        let at_least = |shift: f64, minimum: Option<&String>| self.length(minimum, context, Some(shift)).map_or(shift, |length| shift.max(length));
        sub_shift = at_least(sub_shift, minimums[0]);
        super_shift = at_least(super_shift, minimums[1]);
        let space = value(self, |c| c.space_after_script);
        // What is drawn, in order: the pre-scripts, the base, then the post-scripts.
        let mut placements: Vec<(&MathBox, Point)> = Vec::new();
        let (mut ascent, mut descent) = (base.ascent, base.descent);
        let shifts = (sub_shift, super_shift);
        let width_of = |part: Option<&MathBox>| part.map_or(0.0, |part| part.width);
        let mut x = 0.0f64;
        for (index, (sub, sup)) in pre.iter().enumerate() {
            let (sub, sup) = (sub.as_ref(), sup.as_ref());
            let adjacent = index == pre.len() - 1;
            let before = !context.right_to_left;
            let sub_kern = if adjacent { sub.map_or(0.0, |sub| self.script_gap(&base, sub, -sub_shift, false, before, space, context)) } else { 0.0 };
            let sup_kern = if adjacent { sup.map_or(0.0, |sup| self.script_gap(&base, sup, super_shift, true, before, space, context)) } else { 0.0 };
            let width = 0f64.max(width_of(sub) + sub_kern).max(width_of(sup) + sup_kern);
            place_pair(&mut placements, (&mut ascent, &mut descent), shifts, (sub, sup), (x + width - width_of(sub) - sub_kern, x + width - width_of(sup) - sup_kern));
            x += width + space;
        }
        placements.push((&base, Point::new(x, 0.0)));
        x += base.width;
        for (index, (sub, sup)) in post.iter().enumerate() {
            let (sub, sup) = (sub.as_ref(), sup.as_ref());
            let before = context.right_to_left;
            // Italic correction is how far the glyph leans out on its physical right, or where it is
            // negative on its left: a subscript tucks in only on that side.
            let tuck = if index > 0 { 0.0 } else if before { (-base.italic_correction).max(0.0) } else { base.italic_correction.max(0.0) };
            let sub_kern = if index == 0 { sub.map_or(0.0, |sub| self.script_gap(&base, sub, -sub_shift, false, before, -tuck, context)) } else { 0.0 };
            let sup_kern = if index == 0 { sup.map_or(0.0, |sup| self.script_gap(&base, sup, super_shift, true, before, 0.0, context)) } else { 0.0 };
            let sub_x = x - tuck + sub_kern;
            let sup_x = x + sup_kern;
            place_pair(&mut placements, (&mut ascent, &mut descent), shifts, (sub, sup), (sub_x, sup_x));
            x = x.max(sub_x + width_of(sub)).max(sup_x + width_of(sup)) + space;
        }
        let mut result = MathBox::new(x, ascent, descent);
        for &(part, point) in &placements {
            result.add(part, Point::new(schema_x(point.x, part.width, x, context), point.y));
        }
        // A base that is a row may break across lines, as in a long bracketed sum squared. Its
        // scripts are then kept apart too, each raised or lowered as here and held to its
        // neighbor, so the exponent stays on the closing bracket wherever that lands. A letter alone
        // in a row has nowhere to break.
        if base.row.is_some() && base.op.is_none() && self.single_glyph(&base).is_none() {
            let parts = placements
                .iter()
                .enumerate()
                .map(|(index, &(part, point))| {
                    let mut part = part.clone().shifted(point.y);
                    part.op = None;
                    RowChild { attached: index > 0, ..RowChild::new(part, point.x) }
                })
                .collect();
            result.row = Some(std::sync::Arc::new(BreakableRow::new(parts, result.items.len(), result.width, context)));
        }
        result.op = base.op.clone();
        result.shown = shown.map(std::sync::Arc::new);
        result
    }

    /// The glyph a box is, when it is one glyph of the math font at the origin, and whether it is reflected.
    /// A background under it (MathML 3, 3.1.10) does not make it anything else, and neither does a row it is
    /// alone in, which is the glyph itself (MathML 3, 3.3.1).
    fn single_glyph(&self, part: &MathBox) -> Option<(u16, f64, crate::geometry::Rect, bool)> {
        let mut lists = part.clearance_items().to_vec();
        for _ in 0..part.only_part_depth {
            let groups = lists.into_iter().flat_map(foreground).map(|item| match item {
                Item::Group { items, at, .. } if *at == Point::default() => Some(items.as_slice()),
                _ => None,
            });
            lists = groups.collect::<Option<_>>()?;
        }
        let mut drawn = lists.into_iter().flat_map(foreground);
        let (Some(Item::Glyphs(run)), None) = (drawn.next(), drawn.next()) else { return None };
        if run.glyphs.len() != 1 || run.positions.first() != Some(&Point::new(0.0, 0.0)) {
            return None;
        }
        if run.ink.width == 0.0 && run.ink.height == 0.0 {
            return None;
        }
        // The font's corners are those of the glyph as it is, not slanted.
        if run.glyph_transform.as_deref().is_some_and(|transform| transform.c != 0.0) {
            return None;
        }
        if !std::sync::Arc::ptr_eq(&self.fonts.faces[run.font], &self.fonts.primary) {
            return None;
        }
        Some((run.glyphs[0], run.size, run.ink, run.reflection_width.is_some()))
    }

    /// The space between a base and the script beside it: the font's corner kerning, and, left of the
    /// base, what keeps the two apart. Ink past a box's left edge is not in its width, as the italic
    /// correction on the right is, and the font kerns only one glyph with one glyph. `space` is what there is besides.
    fn script_gap(&self, base: &MathBox, script: &MathBox, shift: f64, upper: bool, before: bool, space: f64, context: &Context) -> f64 {
        let kern = self.script_kern(base, script, shift, upper, before);
        if !before {
            return kern;
        }
        let clearance = self.constant(|c| c.fraction_rule_thickness, context) / 2.0;
        kern + self.shortfall((script, Point::new(-script.width - kern - space, shift)), (base, Point::default()), clearance, context.font_size)
    }

    /// The MATH table's corner kerning between a base glyph and a script glyph: the opposite
    /// corners, sampled at the script's touching ink edge and at the base's ink edge.
    fn script_kern(&self, base: &MathBox, script: &MathBox, shift: f64, upper: bool, before: bool) -> f64 {
        let Some(table) = self.fonts.table.as_ref() else { return 0.0 };
        let (Some((base_glyph, base_size, base_ink, base_reflected)), Some((script_glyph, script_size, script_ink, script_reflected))) = (self.single_glyph(base), self.single_glyph(script)) else {
            return 0.0;
        };
        if base_size <= 0.0 || script_size <= 0.0 {
            return 0.0;
        }
        use MathKernCorner::*;
        // A reflected glyph has on its left the corners the font gives for its right.
        let base_corner = match (upper, before != base_reflected) {
            (true, true) => TopLeft,
            (true, false) => TopRight,
            (false, true) => BottomLeft,
            (false, false) => BottomRight,
        };
        let script_corner = match (upper, before != script_reflected) {
            (true, true) => BottomRight,
            (true, false) => BottomLeft,
            (false, true) => TopRight,
            (false, false) => TopLeft,
        };
        let script_edge = if upper { script_ink.y } else { script_ink.max_y() };
        let base_edge = if upper { base_ink.max_y() } else { base_ink.y };
        let units = self.fonts.units_per_em;
        let sum = |height: f64| {
            self.points(table.kern(base_glyph, base_corner, height * units / base_size, Some(base_size)), base_size)
                + self.points(table.kern(script_glyph, script_corner, (height - shift) * units / script_size, Some(script_size)), script_size)
        };
        sum(shift + script_edge).min(sum(base_edge))
    }

    /// `munder`, `mover` and `munderover`: limits on large operators in display style (scripts
    /// in text style when `movablelimits`), accents, and stretchy arrows and braces sized to the
    /// widest child (MathML Core 3.4.4). `align` sets them flush left or right (MathML 3 3.4.4.2);
    /// scripts laid out as `movablelimits` ignore it.
    pub(crate) fn under_over(&mut self, node: &Node, context: &Context, embellishment: Embellishment, depth: usize) -> Result<MathBox, Error> {
        arity(node, if node.name == "munderover" { 3 } else { 2 })?;
        let embellishment = embellishment.within();
        let children = &node.children;
        let base_node = &children[0];
        let under_node = if node.name == "mover" { None } else { Some(&children[1]) };
        let over_node = match node.name.as_str() {
            "munder" => None,
            "mover" => Some(&children[1]),
            _ => Some(&children[2]),
        };
        let core_flags = self.rows.embellished_core(base_node).map_or(Flags::NONE, |core| operator_flags(core, embellishment.form));
        let is_accent = |script: Option<&Node>, attribute: &str| {
            let Some(script) = script else { return false };
            boolean(node, attribute)
                .unwrap_or_else(|| self.rows.embellished_core(script).is_some_and(|core| operator_flags(core, Some(Form::Postfix)).contains(Flags::ACCENT)))
        };
        let accent = is_accent(over_node, "accent");
        let accent_under = is_accent(under_node, "accentunder");
        if core_flags.contains(Flags::MOVABLELIMITS) && !context.display {
            let base = self.layout(base_node, context, embellishment, depth + 1)?;
            let postfix = Embellishment::form(Form::Postfix);
            let sub = match under_node {
                Some(under) => Some(self.layout(under, &self.script_context(context, 1, Some(true)), postfix, depth + 1)?),
                None => None,
            };
            let sup = match over_node {
                Some(over) => Some(self.layout(over, &self.script_context(context, 1, None), postfix, depth + 1)?),
                None => None,
            };
            return Ok(self.attach_scripts(base, &[(sub, sup)], &[], [None, None], context));
        }
        let mut base_context = context.clone();
        if accent {
            base_context.cramped = true;
        }
        let over_context = self.script_context(context, if accent { 0 } else { 1 }, None);
        let under_context = self.script_context(context, if accent_under { 0 } else { 1 }, Some(true));
        let nodes = [Some(base_node), under_node, over_node];
        let contexts = [base_context, under_context, over_context];
        // The base has the form its place gives it, and the scripts are postfix.
        let forms = [embellishment.form, Some(Form::Postfix), Some(Form::Postfix)];
        let stretchy: [bool; 3] = std::array::from_fn(|index| nodes[index].is_some_and(|node| self.is_stretchy(node, forms[index], true)));
        let mut boxes: [Option<MathBox>; 3] = [None, None, None];
        for index in 0..3 {
            if stretchy[index] {
                continue;
            }
            if let Some(child) = nodes[index] {
                // An accent that does not stretch is the smallest there is.
                let smallest = [false, accent_under, accent][index].then_some(Stretch::Over { width: 0.0 });
                let place = if index == 0 { embellishment } else { Embellishment { stretch: smallest, ..Embellishment::form(Form::Postfix) } };
                boxes[index] = Some(self.layout(child, &contexts[index], place, depth + 1)?);
            }
        }
        let widest = boxes.iter().flatten().map(|part| part.width).reduce(f64::max);
        for index in 0..3 {
            if !stretchy[index] {
                continue;
            }
            let Some(child) = nodes[index] else { continue };
            let mut stretch = Embellishment { form: forms[index], ..Embellishment::NONE };
            stretch.stretch = match widest {
                Some(width) if index == 0 => Some(Stretch::Horizontal { width }),
                Some(width) => Some(Stretch::Over { width }),
                None if index == 0 => embellishment.stretch,
                None => None,
            };
            if index == 0 {
                if let Some(Stretch::Horizontal { width: inherited }) = embellishment.stretch {
                    stretch.stretch = Some(Stretch::Horizontal { width: widest.unwrap_or(0.0).max(inherited) });
                }
            }
            boxes[index] = Some(self.layout(child, &contexts[index], stretch, depth + 1)?);
        }
        if base_node.name == "mtext" {
            if let Some(base) = boxes[0].as_mut().filter(|base| base.row.is_none()) {
                if let Some(words) = base.words.clone() {
                    base.row = words_row(base, &words, &contexts[0]).map(std::sync::Arc::new);
                }
            }
        }
        let flush = FlushSide::of(node);
        let mut shown = None;
        if let Some(base) = boxes[0].as_ref().and_then(|base| base.shown.clone()) {
            let mut boxes = boxes.clone();
            boxes[0] = Some(std::sync::Arc::unwrap_or_clone(base));
            let widest = (0..3).filter(|&index| !stretchy[index]).filter_map(|index| boxes[index].as_ref()).map(|part| part.width).reduce(f64::max);
            for index in 1..3 {
                // Laying out again what may itself hold such operators would double the work at each level.
                let (true, Some(width), Some(child)) = (stretchy[index], widest, nodes[index].filter(|node| node.name == "mo")) else { continue };
                let stretch = Embellishment { stretch: Some(Stretch::Over { width }), ..Embellishment::form(Form::Postfix) };
                boxes[index] = Some(self.layout(child, &contexts[index], stretch, depth + 1)?);
            }
            shown = Some(std::sync::Arc::new(self.assemble_under_over(boxes, context, core_flags, stretchy, accent, accent_under, flush)));
        }
        let parts = UnderOverParts { nodes: nodes.map(|node| node.cloned()), contexts, boxes, stretchy, context: context.clone(), core_flags, accent, accent_under, flush };
        Ok(self.annotated(parts, shown))
    }

    /// `content` with the bar over it that `mover` draws with `¯`, or under it that `munder` draws
    /// with `_`: `menclose`'s `top` or `bottom` alone. The enclosure is no embellished operator, so
    /// neither is the result, whatever is under the bar.
    pub(crate) fn barred(&mut self, content: &[Node], over: bool, context: &Context, depth: usize) -> Result<MathBox, Error> {
        let mut base_context = context.clone();
        base_context.cramped |= over;
        let bar_context = self.script_context(context, 0, (!over).then_some(true));
        let base = self.row(content, &base_context, Embellishment::NONE, depth)?;
        let bar = Node::new("mo").with_text(if over { "¯" } else { "_" });
        let place = Embellishment { stretch: Some(Stretch::Over { width: base.width }), ..Embellishment::form(Form::Postfix) };
        // The bar is no element of the formula, so it is no deeper than the enclosure.
        let drawn = Some(self.layout(&bar, &bar_context, place, depth)?);
        let (base, bar) = (Some(base), Some(bar));
        let mut result = self.annotated(UnderOverParts {
            nodes: if over { [None, None, bar] } else { [None, bar, None] },
            contexts: [base_context, bar_context.clone(), bar_context],
            boxes: if over { [base, None, drawn] } else { [base, drawn, None] },
            stretchy: [false, !over, over],
            context: context.clone(),
            core_flags: Flags::NONE,
            accent: over,
            accent_under: !over,
            flush: None,
        }, None);
        result.op = None;
        Ok(result)
    }

    /// A base with what goes under and over it. `shown` is the same around the sign that a line break shows of
    /// an invisible base.
    fn annotated(&mut self, parts: UnderOverParts, shown: Option<std::sync::Arc<MathBox>>) -> MathBox {
        let mut result = self.assemble_under_over(parts.boxes.clone(), &parts.context, parts.core_flags, parts.stretchy, parts.accent, parts.accent_under, parts.flush);
        result.shown = shown;
        // A row base may break across rows: each part carries the annotations, those that stretch
        // stretched to that part.
        if let Some(base) = parts.boxes[0].clone() {
            let context = parts.context.clone();
            let leading = FlushSide::leading(parts.flush, result.width, base.width, &context);
            self.retain_fragments(&mut result, &base, leading, &context, FragmentKind::UnderOver(Box::new(parts)));
        }
        result
    }

    pub(crate) fn assemble_under_over(&mut self, boxes: [Option<MathBox>; 3], context: &Context, core_flags: Flags, stretchy: [bool; 3], accent: bool, accent_under: bool, flush: Option<FlushSide>) -> MathBox {
        let [base, under, over] = boxes;
        let base = base.unwrap_or_default();
        let value = |engine: &Self, f: fn(&crate::font::MathConstants) -> f64| engine.constant(f, context);
        let limits = core_flags.contains(Flags::LARGEOP);
        let stretch_stack = !limits && stretchy[0];
        // An accent is as far from the base's ink as the font makes it to be: a bar or a dot needs more
        // room than the point of a hat. What the font does not make as an accent is a rule's thickness away.
        // A base lower than a letter counts as one, so a bar over a minus does not make an equals sign.
        let rule = value(self, |c| c.fraction_rule_thickness);
        let accent_gap = |script: &MathBox| script.op.as_ref().and_then(|op| op.accent_gap).unwrap_or(rule);
        let (mut ascent, mut descent) = (base.ascent, base.descent);
        let (mut over_y, mut under_y) = (0.0f64, 0.0f64);
        if let Some(over) = &over {
            over_y = if limits {
                base.ascent + value(self, |c| c.upper_limit_baseline_rise_min).max(value(self, |c| c.upper_limit_gap_min) + over.descent)
            } else if stretch_stack {
                value(self, |c| c.stretch_stack_top_shift_up).max(base.ascent + value(self, |c| c.stretch_stack_gap_above_min) + over.descent)
            } else if accent {
                base.ascent.max(value(self, |c| c.accent_base_height)) + accent_gap(over) + over.descent
            } else {
                let gap = if stretchy[2] { value(self, |c| c.stretch_stack_gap_below_min) } else { value(self, |c| c.overbar_vertical_gap) };
                base.ascent + gap + over.descent
            };
            let extra = if accent || limits || stretch_stack { 0.0 } else { value(self, |c| c.overbar_extra_ascender) };
            ascent = ascent.max(over_y + over.ascent + extra);
            descent = descent.max(over.descent - over_y);
        }
        if let Some(under) = &under {
            under_y = if limits {
                -(base.descent + value(self, |c| c.lower_limit_baseline_drop_min).max(value(self, |c| c.lower_limit_gap_min) + under.ascent))
            } else if stretch_stack {
                -value(self, |c| c.stretch_stack_bottom_shift_down).max(base.descent + value(self, |c| c.stretch_stack_gap_below_min) + under.ascent)
            } else if accent_under {
                -(base.descent.max(0.0) + accent_gap(under) + under.ascent)
            } else {
                let gap = if stretchy[1] { value(self, |c| c.stretch_stack_gap_above_min) } else { value(self, |c| c.underbar_vertical_gap) };
                -(base.descent + gap + under.ascent)
            };
            let extra = if accent_under || limits || stretch_stack { 0.0 } else { value(self, |c| c.underbar_extra_descender) };
            descent = descent.max(under.descent - under_y + extra);
            ascent = ascent.max(under.ascent + under_y);
        }
        // Center everything; limits of a slanted integral lean with it, and an accent sits on
        // the base glyph's accent attachment point. `align` instead lines up the edges of the
        // boxes, so those two offsets, which refine centering, do not apply.
        let width = [Some(&base), under.as_ref(), over.as_ref()].into_iter().flatten().map(|part| part.width).fold(0.0, f64::max);
        let italic = if limits && flush.is_none() { base.italic_correction } else { 0.0 };
        let place = |part: &MathBox| match flush {
            Some(FlushSide::Left) => 0.0,
            Some(FlushSide::Right) => width - part.width,
            None => (width - part.width) / 2.0,
        };
        let base_x = place(&base);
        let mut over_x = over.as_ref().map_or(0.0, |over| place(over) + italic / 2.0);
        let under_x = under.as_ref().map_or(0.0, |under| place(under) - italic / 2.0);
        if accent && flush.is_none() {
            // One stretched to the whole base is centered on it instead.
            if let Some(over) = over.as_ref().filter(|over| !(stretchy[2] && (over.width - base.width).abs() < 1e-6)) {
                over_x = base_x + base.top_accent_attachment.unwrap_or(base.width / 2.0) - over.top_accent_attachment.unwrap_or(over.width / 2.0);
            }
        }
        let min_x = base_x.min(if over.is_none() { base_x } else { over_x }).min(if under.is_none() { base_x } else { under_x });
        let mut result = MathBox::default();
        result.add(&base, Point::new(base_x - min_x, 0.0));
        if let Some(under) = &under {
            result.add(under, Point::new(under_x - min_x, under_y));
        }
        if let Some(over) = &over {
            result.add(over, Point::new(over_x - min_x, over_y));
        }
        result.width = (base_x + base.width)
            .max(over.as_ref().map_or(0.0, |over| over_x + over.width))
            .max(under.as_ref().map_or(0.0, |under| under_x + under.width))
            - min_x;
        result.ascent = ascent;
        result.descent = descent;
        result.op = base.op.clone();
        if under.is_none() && !limits {
            result.italic_correction = base.italic_correction;
        }
        result.top_accent_attachment = base.top_accent_attachment.map(|attachment| base_x - min_x + attachment);
        result
    }
}

/// Places a subscript and a superscript at their shifts, growing the extents to cover them.
fn place_pair<'a>(placements: &mut Vec<(&'a MathBox, Point)>, extents: (&mut f64, &mut f64), shifts: (f64, f64), pair: (Option<&'a MathBox>, Option<&'a MathBox>), x: (f64, f64)) {
    let (ascent, descent) = extents;
    let (sub_shift, super_shift) = shifts;
    if let Some(sub) = pair.0 {
        placements.push((sub, Point::new(x.0, -sub_shift)));
        *descent = descent.max(sub_shift + sub.descent);
        *ascent = ascent.max(sub.ascent - sub_shift);
    }
    if let Some(sup) = pair.1 {
        placements.push((sup, Point::new(x.1, super_shift)));
        *ascent = ascent.max(super_shift + sup.ascent);
        *descent = descent.max(sup.descent - super_shift);
    }
}
