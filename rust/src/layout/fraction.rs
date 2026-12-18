//! Fractions and radicals (MathML Core 3.3.2 and 3.3.3), with OpenType MATH constants. Ported
//! from the Swift engine's `Elements.swift`; parts too wide for a line do not wrap yet.

use super::lines::IndentAlign;
use super::{Context, Embellishment, Engine, MathBox};
use crate::display::Item;
use crate::error::Error;
use crate::geometry::{Affine, Point, Rect};
use crate::length::flag;
use crate::mathml::Node;
use crate::text::BaseDirection;

/// An element with other than `count` children is invalid.
pub(crate) fn arity(node: &Node, count: usize) -> Result<(), Error> {
    if node.children.len() == count { Ok(()) } else { Err(Error::InvalidMarkup(node.name.clone())) }
}

/// Where a part `width` wide goes at `offset` within `total`, mirrored in a right-to-left row.
pub(crate) fn schema_x(offset: f64, width: f64, total: f64, context: &Context) -> f64 {
    if context.right_to_left { total - offset - width } else { offset }
}

/// A generated decoration (a surd, a beveled fraction's slash) mirrored: its runs reflected in
/// place, its paths transformed.
pub(crate) fn reflected_decoration(decoration: MathBox) -> MathBox {
    let mut result = MathBox::new(decoration.width, decoration.ascent, decoration.descent);
    let reflection = Affine { a: -1.0, b: 0.0, c: 0.0, d: 1.0, tx: decoration.width, ty: 0.0 };
    result.items = decoration
        .items
        .into_iter()
        .map(|item| match item {
            Item::Glyphs(mut run) => {
                run.reflection_width = Some(decoration.width);
                if run.ink.width != 0.0 || run.ink.height != 0.0 {
                    run.ink = Rect::new(decoration.width - run.ink.max_x(), run.ink.y, run.ink.width, run.ink.height);
                }
                Item::Glyphs(run)
            }
            Item::Path { path, line_width, color, fill } => Item::Path { path: path.transformed(&reflection), line_width, color, fill },
            other => other,
        })
        .collect();
    result
}

impl Engine<'_> {
    pub(crate) fn fraction(&mut self, node: &Node, context: &Context, embellishment: Embellishment, depth: usize) -> Result<MathBox, Error> {
        arity(node, 2)?;
        let inner = self.script_context(context, if context.display { 0 } else { 1 }, None);
        let numerator = self.layout(&node.children[0], &inner, embellishment, depth + 1)?;
        let mut cramped = inner.clone();
        cramped.cramped = true;
        let denominator = self.layout(&node.children[1], &cramped, Embellishment::NONE, depth + 1)?;
        Ok(self.assemble_fraction(node, context, numerator, denominator))
    }

    fn assemble_fraction(&mut self, node: &Node, context: &Context, numerator: MathBox, denominator: MathBox) -> MathBox {
        let standard = self.constant(|c| c.fraction_rule_thickness, context);
        let thickness = match node.attributes.get("linethickness").map(|value| value.trim().to_lowercase()) {
            None => standard,
            Some(value) => match value.as_str() {
                "thin" => standard / 2.0,
                "medium" => standard,
                "thick" => standard * 2.0,
                _ => self.length(Some(&value), context, Some(standard)).unwrap_or(standard).max(0.0).min(context.font_size),
            },
        };
        if flag(node.attributes.get("bevelled").map(String::as_str)) == Some(true) {
            return self.beveled(numerator, denominator, context);
        }
        // A little room each side, like TeX's null delimiters, so adjacent bars stay apart.
        let pad = context.font_size * 0.08;
        // A fraction too wide for the line stacks each part in rows.
        let numerator = self.wrapped(&numerator, 2.0 * pad, IndentAlign::Center).unwrap_or(numerator);
        let denominator = self.wrapped(&denominator, 2.0 * pad, IndentAlign::Center).unwrap_or(denominator);
        let display = context.display;
        let axis = self.constant(|c| c.axis_height, context);
        let (mut numerator_shift, mut denominator_shift);
        if thickness > 0.0 {
            let (numerator_gap, denominator_gap, up, down) = if display {
                (
                    self.constant(|c| c.fraction_num_display_style_gap_min, context),
                    self.constant(|c| c.fraction_denom_display_style_gap_min, context),
                    self.constant(|c| c.fraction_numerator_display_style_shift_up, context),
                    self.constant(|c| c.fraction_denominator_display_style_shift_down, context),
                )
            } else {
                (
                    self.constant(|c| c.fraction_numerator_gap_min, context),
                    self.constant(|c| c.fraction_denominator_gap_min, context),
                    self.constant(|c| c.fraction_numerator_shift_up, context),
                    self.constant(|c| c.fraction_denominator_shift_down, context),
                )
            };
            numerator_shift = up.max(axis + thickness / 2.0 + numerator_gap + numerator.descent);
            denominator_shift = down.max(denominator.ascent + denominator_gap - axis + thickness / 2.0);
        } else {
            let minimum;
            if display {
                numerator_shift = self.constant(|c| c.stack_top_display_style_shift_up, context);
                denominator_shift = self.constant(|c| c.stack_bottom_display_style_shift_down, context);
                minimum = self.constant(|c| c.stack_display_style_gap_min, context);
            } else {
                numerator_shift = self.constant(|c| c.stack_top_shift_up, context);
                denominator_shift = self.constant(|c| c.stack_bottom_shift_down, context);
                minimum = self.constant(|c| c.stack_gap_min, context);
            }
            let gap = (numerator_shift - numerator.descent) - (denominator.ascent - denominator_shift);
            if gap < minimum {
                numerator_shift += (minimum - gap) / 2.0;
                denominator_shift += (minimum - gap) / 2.0;
            }
        }
        let width = numerator.width.max(denominator.width);
        let offset = |part: &MathBox, attribute: &str| match node.attributes.get(attribute).map(|value| value.trim().to_lowercase()).as_deref() {
            Some("left") => 0.0,
            Some("right") => width - part.width,
            _ => (width - part.width) / 2.0,
        };
        let mut result = MathBox::new(width + 2.0 * pad, 0.0, 0.0);
        if thickness > 0.0 {
            result.items.push(Item::Rect(Rect::new(pad, axis - thickness / 2.0, width, thickness), context.color));
        }
        result.add(&numerator, Point::new(pad + offset(&numerator, "numalign"), numerator_shift));
        result.add(&denominator, Point::new(pad + offset(&denominator, "denomalign"), -denominator_shift));
        result.ascent = (numerator_shift + numerator.ascent).max(if thickness > 0.0 { axis + thickness / 2.0 } else { 0.0 });
        result.descent = (denominator_shift + denominator.descent).max(if thickness > 0.0 { thickness / 2.0 - axis } else { 0.0 });
        result.op = numerator.op.clone();
        result
    }

    /// `bevelled="true"`: numerator raised, denominator lowered, either side of a slash.
    fn beveled(&mut self, numerator: MathBox, denominator: MathBox, context: &Context) -> MathBox {
        let axis = self.constant(|c| c.axis_height, context);
        let horizontal_gap = self.constant(|c| c.skewed_fraction_horizontal_gap, context);
        let vertical_gap = self.constant(|c| c.skewed_fraction_vertical_gap, context);
        let numerator_shift = axis + vertical_gap / 2.0 + numerator.descent.max(0.0);
        let denominator_shift = denominator.ascent.max(0.0) - axis + vertical_gap / 2.0;
        let mut sign_context = context.clone();
        sign_context.direction = BaseDirection::LeftToRight;
        let (mut slash, glyph) = self.text_box("/", &sign_context);
        let height = numerator_shift + numerator.ascent + denominator_shift + denominator.descent;
        if let Some(stretched) = glyph.and_then(|glyph| self.stretched_glyph(glyph, true, height, context)) {
            slash = stretched;
        }
        if context.right_to_left {
            slash = reflected_decoration(slash);
        }
        let center = (numerator_shift + numerator.ascent - denominator_shift - denominator.descent) / 2.0;
        let dy = center - (slash.ascent - slash.descent) / 2.0;
        let slash = slash.shifted(dy);
        let slash_x = numerator.width + horizontal_gap / 2.0 - slash.width / 2.0;
        let denominator_x = (numerator.width + horizontal_gap).max(slash_x + slash.width);
        let mut result = MathBox::new(denominator_x + denominator.width, 0.0, 0.0);
        let total = result.width;
        result.add(&numerator, Point::new(schema_x(0.0, numerator.width, total, context), numerator_shift));
        result.add(&slash, Point::new(schema_x(slash_x, slash.width, total, context), 0.0));
        result.add(&denominator, Point::new(schema_x(denominator_x, denominator.width, total, context), -denominator_shift));
        result.ascent = (numerator_shift + numerator.ascent).max(slash.ascent);
        result.descent = (denominator_shift + denominator.descent).max(slash.descent);
        result
    }

    pub(crate) fn square_root(&mut self, node: &Node, context: &Context, depth: usize) -> Result<MathBox, Error> {
        let mut cramped = context.clone();
        cramped.cramped = true;
        let base = self.row(&node.children, &cramped, Embellishment::NONE, depth)?;
        Ok(self.radical(base, None, context))
    }

    pub(crate) fn root(&mut self, node: &Node, context: &Context, depth: usize) -> Result<MathBox, Error> {
        arity(node, 2)?;
        let mut cramped = context.clone();
        cramped.cramped = true;
        let base = self.layout(&node.children[0], &cramped, Embellishment::NONE, depth + 1)?;
        let index_context = self.script_context(context, 2, None);
        let index = self.layout(&node.children[1], &index_context, Embellishment::NONE, depth + 1)?;
        Ok(self.radical(base, Some(index), context))
    }

    /// The radical sign stretched to cover the base and the gap above it, with the overbar
    /// joining its top (MathML Core 3.3.3).
    pub(crate) fn radical(&mut self, base: MathBox, index: Option<MathBox>, context: &Context) -> MathBox {
        self.radical_wrapping(base, index, context, true)
    }

    fn radical_wrapping(&mut self, base: MathBox, index: Option<MathBox>, context: &Context, wraps: bool) -> MathBox {
        let thickness = self.constant(|c| c.radical_rule_thickness, context);
        let gap = if context.display {
            self.constant(|c| c.radical_display_style_vertical_gap, context)
        } else {
            self.constant(|c| c.radical_vertical_gap, context)
        };
        let target = base.ascent + base.descent + gap + thickness;
        // The surd is a structural decoration, apart from the radicand's text direction: shaped
        // left to right, then reflected for a right-to-left row.
        let mut sign_context = context.clone();
        sign_context.direction = BaseDirection::LeftToRight;
        let (natural, glyph) = self.text_box("√", &sign_context);
        let mut sign = match glyph {
            Some(glyph) if self.table.is_some() => {
                self.stretched_glyph(glyph, true, target, context).unwrap_or_else(|| self.glyph_box(glyph, context))
            }
            _ => self.drawn_delimiter('√', target, context).unwrap_or(natural),
        };
        if context.right_to_left {
            sign = reflected_decoration(sign);
        }
        // Extra height in the sign is shared between the gap and the depth below the base.
        let clearance = gap + (sign.height() - target).max(0.0) / 2.0;
        let top = base.ascent + clearance + thickness;
        let sign_shift = top - sign.ascent;
        let mut x = 0.0;
        let mut index_point = None;
        let mut ascent = top + self.constant(|c| c.radical_extra_ascender, context);
        let mut descent = base.descent.max(sign.descent - sign_shift);
        if let Some(index) = &index {
            let before = self.constant(|c| c.radical_kern_before_degree, context);
            let after = self.constant(|c| c.radical_kern_after_degree, context);
            let raise = self.constants.radical_degree_bottom_raise_percent / 100.0;
            let index_shift = sign_shift - sign.descent + raise * sign.height() + index.descent;
            x = (before + index.width + after).max(0.0);
            index_point = Some(Point::new((x - after - index.width).max(0.0), index_shift));
            ascent = ascent.max(index_shift + index.ascent);
            descent = descent.max(index.descent - index_shift);
        }
        let mut result = MathBox::new(x + sign.width + base.width, 0.0, 0.0);
        let total = result.width;
        if let (Some(index), Some(point)) = (&index, index_point) {
            result.add(index, Point::new(schema_x(point.x, index.width, total, context), point.y));
        }
        result.add(&sign, Point::new(schema_x(x, sign.width, total, context), sign_shift));
        x += sign.width;
        let base_x = schema_x(x, base.width, total, context);
        result.items.push(Item::Rect(Rect::new(base_x, top - thickness, base.width, thickness), context.color));
        result.add(&base, Point::new(base_x, 0.0));
        result.ascent = ascent;
        result.descent = descent;
        // A radicand too wide for the line stacks in rows under the one bar, beside the sign as wide
        // as it was: taller, it may be wider.
        if wraps {
            if let Some(stacked) = self.wrapped(&base, x, if context.right_to_left { IndentAlign::Right } else { IndentAlign::Left }) {
                return self.radical_wrapping(stacked, index, context, false);
            }
        }
        result
    }
}
