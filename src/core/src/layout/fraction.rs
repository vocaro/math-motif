//! Fractions and radicals (MathML Core 3.3.2 and 3.3.3), with OpenType MATH constants. A
//! numerator, denominator or radicand too wide for the line wraps inside it ([`super::wrap`]).

use super::clearance::foreground;
use super::lines::IndentAlign;
use super::{Context, Embellishment, Engine, MathBox};
use crate::display::{Frame, Item};
use crate::error::Error;
use crate::geometry::{Affine, Path, PathElement, Point, Rect};
use crate::mathml::Node;
use crate::semantics::{boolean, keyword};
use crate::text::BaseDirection;

/// An element with other than `count` children is invalid.
pub(crate) fn arity(node: &Node, count: usize) -> Result<(), Error> {
    if node.children.len() == count { Ok(()) } else { Err(Error::InvalidMarkup(node.name.clone())) }
}

/// Where a part `width` wide goes at `offset` within `total`, mirrored in a right-to-left row.
pub(crate) fn schema_x(offset: f64, width: f64, total: f64, context: &Context) -> f64 {
    if context.right_to_left { total - offset - width } else { offset }
}

/// `part` mirrored: a generated decoration (a surd, a beveled fraction's slash), or a symbol that is
/// mirrored in right-to-left text. What leans right leans left, by a negative italic correction.
pub(crate) fn reflected(part: MathBox) -> MathBox {
    let mut result = MathBox::new(part.width, part.ascent, part.descent);
    result.italic_correction = -part.italic_correction;
    result.top_accent_attachment = part.top_accent_attachment.map(|x| part.width - x);
    result.items = reflected_items(&part.items, part.width).into();
    let reflect = |frame: &Frame| Frame { rect: Rect::new(part.width - frame.rect.max_x(), frame.rect.y, frame.rect.width, frame.rect.height), ..*frame };
    result.frames = part.frames.iter().map(reflect).collect();
    result
}

/// `items` mirrored between zero and `width`: runs reflected in place, paths transformed.
fn reflected_items(items: &[Item], width: f64) -> Vec<Item> {
    let reflection = Affine { a: -1.0, b: 0.0, c: 0.0, d: 1.0, tx: width, ty: 0.0 };
    let reflected = |item: &Item| match item.clone() {
        Item::Glyphs(mut run) => {
            run.reflection_width = Some(width);
            if run.ink.width != 0.0 || run.ink.height != 0.0 {
                run.ink = Rect::new(width - run.ink.max_x(), run.ink.y, run.ink.width, run.ink.height);
            }
            run.place_origins(|rect| Rect::new(width - rect.max_x(), rect.y, rect.width, rect.height));
            Item::Glyphs(run)
        }
        Item::Path { path, line_width, color, fill } => Item::Path { path: path.transformed(&reflection), line_width, color, fill },
        Item::Group { items, at, frames } => {
            let width = width - at.x;
            let frames = frames.into_iter().map(|frame| Frame { rect: Rect::new(width - frame.rect.max_x(), frame.rect.y, frame.rect.width, frame.rect.height), ..frame }).collect();
            Item::Group { items: reflected_items(&items, width).into(), at: Point::new(0.0, at.y), frames }
        }
        other => other,
    };
    items.iter().map(reflected).collect()
}

/// Where a root's index fits: from the end of the tail of an unreflected sign to its upstroke.
struct Notch {
    /// The right end of the top of the tail.
    peak: Point,
    /// The lines of the sign's outline, its curves flattened.
    segments: Vec<(Point, Point)>,
    /// How far the sign's stroke reaches past its path: zero for a filled outline.
    pen: f64,
}

impl Notch {
    fn new(sign: &MathBox) -> Option<Notch> {
        let [Item::Path { path, line_width, fill, .. }] = sign.items.as_slice() else { return None };
        let segments = flattened(path);
        let mut notch = Notch { peak: Point::default(), segments, pen: if *fill { 0.0 } else { line_width / 2.0 } };
        // Going up, the left edge of the sign jumps from the tail to the upstroke where the tail ends:
        // the widest jump there is.
        let mut widest = 0.0;
        for index in 0..notch.segments.len() {
            let height = notch.segments[index].1.y;
            let Some(upstroke) = notch.upstroke(height) else { continue };
            let level = notch.segments.iter().map(|&(_, end)| end).filter(|end| end.y == height && end.x < upstroke);
            let Some((left, right)) = level.fold(None, |ends: Option<(f64, f64)>, end| {
                Some(ends.map_or((end.x, end.x), |(left, right)| (left.min(end.x), right.max(end.x))))
            }) else { continue };
            if upstroke - left > widest {
                widest = upstroke - left;
                notch.peak = Point::new(right, height + notch.pen);
            }
        }
        (widest > 0.0).then_some(notch)
    }

    /// The left edge of what the sign draws above `height`.
    fn upstroke(&self, height: f64) -> Option<f64> {
        let mut left: Option<f64> = None;
        for &(a, b) in &self.segments {
            let (low, high) = if a.y <= b.y { (a, b) } else { (b, a) };
            if high.y <= height {
                continue;
            }
            let at = if low.y >= height { low.x } else { low.x + (high.x - low.x) * (height - low.y) / (high.y - low.y) };
            let x = at.min(high.x);
            left = Some(left.map_or(x, |left| left.min(x)));
        }
        left.map(|left| left - self.pen)
    }
}

/// A path's lines, with each curve as a few.
pub(crate) fn flattened(path: &Path) -> Vec<(Point, Point)> {
    const STEPS: usize = 8;
    let mut lines = Vec::new();
    let (mut start, mut current) = (Point::default(), Point::default());
    for element in &path.elements {
        let end = match *element {
            PathElement::MoveTo(p) => {
                (start, current) = (p, p);
                continue;
            }
            PathElement::LineTo(p) => p,
            PathElement::Close => start,
            PathElement::QuadTo(c, p) => {
                let from = current;
                for step in 1..STEPS {
                    let t = step as f64 / STEPS as f64;
                    let u = 1.0 - t;
                    let at = |a: f64, b: f64, c: f64| u * u * a + 2.0 * u * t * b + t * t * c;
                    let next = Point::new(at(from.x, c.x, p.x), at(from.y, c.y, p.y));
                    lines.push((current, next));
                    current = next;
                }
                p
            }
            PathElement::CurveTo(c0, c1, p) => {
                let from = current;
                for step in 1..STEPS {
                    let t = step as f64 / STEPS as f64;
                    let u = 1.0 - t;
                    let at = |a: f64, b: f64, c: f64, d: f64| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d;
                    let next = Point::new(at(from.x, c0.x, c1.x, p.x), at(from.y, c0.y, c1.y, p.y));
                    lines.push((current, next));
                    current = next;
                }
                p
            }
        };
        lines.push((current, end));
        current = end;
    }
    lines
}

/// Twice the area a path encloses, positive when it runs counterclockwise.
fn signed_area(path: &Path) -> f64 {
    flattened(path).iter().map(|(a, b)| a.x * b.y - b.x * a.y).sum()
}

impl Engine<'_> {
    /// A box's one run of glyphs as one filled outline, so that a root's bar can be part of the same shape
    /// as its sign, and the overlapping parts of an assembly are not shaded apart; the box as it is where
    /// the font has no outlines to give.
    pub(crate) fn outlined(&self, mut sign: MathBox, context: &Context) -> MathBox {
        let [Item::Glyphs(run)] = sign.items.as_slice() else { return sign };
        if !std::sync::Arc::ptr_eq(&self.fonts.faces[run.font], &self.fonts.primary) || run.glyph_transform.is_some() {
            return sign;
        }
        let scale = run.size / self.fonts.units_per_em;
        let mut path = Path::new();
        for (&glyph, at) in run.glyphs.iter().zip(&run.positions) {
            let Some(outline) = self.fonts.primary.outline(glyph) else { return sign };
            path.elements.extend(outline.transformed(&Affine { a: scale, b: 0.0, c: 0.0, d: scale, tx: at.x, ty: at.y }).elements);
        }
        if !path.is_empty() {
            sign.items = vec![Item::Path { path, line_width: 0.0, color: context.color, fill: true }].into();
        }
        sign
    }

    /// The corners of what `items` draw, with each curve as a few lines: of a glyph's ink where the
    /// font has no outline to give. A background has none.
    fn corners(&self, items: &[Item], at: Point, corners: &mut Vec<Point>) {
        let mut path_corners = |path: &Path, pen: f64, at: Point| {
            for (_, end) in flattened(path) {
                corners.extend([-pen, pen].map(|pen| Point::new(at.x + end.x + pen, at.y + end.y)));
            }
        };
        let rect_path = |rect: Rect| {
            let mut path = Path::new();
            path.add_rect(rect);
            path
        };
        for item in foreground(items) {
            match item {
                Item::Glyphs(run) => {
                    let face = &self.fonts.faces[run.font];
                    let scale = run.size / face.units_per_em();
                    let plain = run.reflection_width.is_none();
                    let sized = Affine::scale(scale, scale).then(&run.glyph_transform.as_deref().copied().unwrap_or(Affine::IDENTITY));
                    let outlines = plain.then(|| run.glyphs.iter().map(|&glyph| face.outline(glyph)).collect::<Option<Vec<_>>>()).flatten();
                    match outlines {
                        Some(outlines) => {
                            for (outline, place) in outlines.iter().zip(&run.positions) {
                                let placed = sized.then(&Affine::translation(place.x, place.y));
                                path_corners(&outline.transformed(&placed), 0.0, at);
                            }
                        }
                        None => path_corners(&rect_path(run.ink), 0.0, at),
                    }
                }
                Item::Rect(rect, _) | Item::Image { rect, .. } => path_corners(&rect_path(*rect), 0.0, at),
                Item::Path { path, line_width, fill, .. } => path_corners(path, if *fill { 0.0 } else { line_width / 2.0 }, at),
                Item::Dashes { path, line_width, .. } => path_corners(path, line_width / 2.0, at),
                Item::Group { .. } => {}
            }
        }
        for item in foreground(items) {
            if let Item::Group { items, at: inner, .. } = item {
                self.corners(items, Point::new(at.x + inner.x, at.y + inner.y), corners);
            }
        }
    }

    pub(crate) fn fraction(&mut self, node: &Node, context: &Context, embellishment: Embellishment, depth: usize) -> Result<MathBox, Error> {
        arity(node, 2)?;
        let inner = self.script_context(context, if context.display { 0 } else { 1 }, None);
        let numerator = self.layout(&node.children[0], &inner, embellishment.within(), depth + 1)?;
        let mut cramped = inner.clone();
        cramped.cramped = true;
        let denominator = self.layout(&node.children[1], &cramped, Embellishment::NONE, depth + 1)?;
        let shown = numerator.shown.clone().map(|shown| self.embellished_fraction(node, context, std::sync::Arc::unwrap_or_clone(shown), denominator.clone()));
        let mut result = self.embellished_fraction(node, context, numerator, denominator);
        result.shown = shown.map(std::sync::Arc::new);
        Ok(result)
    }

    /// A fraction, which is an operator where its numerator is one.
    fn embellished_fraction(&mut self, node: &Node, context: &Context, numerator: MathBox, denominator: MathBox) -> MathBox {
        let mut op = numerator.op.clone();
        // An operator in the numerator of an inline fraction is as small as a script, but the fraction it
        // is the core of is in no script, and is spaced as any other operator is.
        if let Some(op) = op.as_mut().filter(|_| context.script_level <= 0) {
            (op.lspace, op.rspace) = op.full_spacing;
        }
        let mut result = self.assemble_fraction(node, context, numerator, denominator);
        result.op = op;
        result
    }

    fn assemble_fraction(&mut self, node: &Node, context: &Context, numerator: MathBox, denominator: MathBox) -> MathBox {
        let standard = self.constant(|c| c.fraction_rule_thickness, context);
        let thickness = match keyword(node, "linethickness") {
            None => standard,
            Some(value) => match value.as_str() {
                "thin" => standard / 2.0,
                "medium" => standard,
                "thick" => standard * 2.0,
                _ => self.length(Some(&value), context, Some(standard)).unwrap_or(standard).max(0.0).min(context.font_size),
            },
        };
        if boolean(node, "bevelled") == Some(true) {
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
        let offset = |part: &MathBox, attribute: &str| match keyword(node, attribute).as_deref() {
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
        let has_outlines = self.has_outlines(&slash);
        if context.right_to_left {
            slash = reflected(slash);
        }
        let center = (numerator_shift + numerator.ascent - denominator_shift - denominator.descent) / 2.0;
        let dy = center - (slash.ascent - slash.descent) / 2.0;
        let slash = slash.shifted(dy);
        let mut slash_x = numerator.width + horizontal_gap / 2.0 - slash.width / 2.0;
        // The slash is centered on the height of the whole, so beside a tall part it is not between the
        // two boxes but in the wider one's. There only the slant of the letters, which a slash in a
        // left-to-right row shares and a mirrored one does not, may keep the ink apart.
        let clearance = self.constant(|c| c.fraction_rule_thickness, context) / 2.0;
        // By how much `later` has to move away from `earlier`, given where each starts in the row.
        let shortfall = |earlier: (&MathBox, f64, f64), later: (&MathBox, f64, f64)| {
            if !has_outlines {
                return 0.0;
            }
            let place = |(part, x, y): (&MathBox, f64, f64)| Point::new(schema_x(x, part.width, 0.0, context), y);
            let (earlier, later) = ((earlier.0, place(earlier)), (later.0, place(later)));
            let (left, right) = if context.right_to_left { (later, earlier) } else { (earlier, later) };
            self.shortfall(left, right, clearance, context.font_size)
        };
        slash_x += shortfall((&numerator, 0.0, numerator_shift), (&slash, slash_x, 0.0));
        let mut denominator_x = (numerator.width + horizontal_gap).max(slash_x + slash.width);
        denominator_x += shortfall((&slash, slash_x, 0.0), (&denominator, denominator_x, -denominator_shift));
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
            Some(glyph) if self.fonts.table.is_some() => {
                self.stretched_glyph(glyph, true, target, context).unwrap_or_else(|| self.glyph_box(glyph, context))
            }
            _ => self.drawn_delimiter('√', target, context).unwrap_or(natural),
        };
        sign = self.outlined(sign, context);
        let notch = index.as_ref().and_then(|_| Notch::new(&sign));
        if context.right_to_left {
            sign = reflected(sign);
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
            let mut after = self.constant(|c| c.radical_kern_after_degree, context);
            let raise = self.fonts.constants.radical_degree_bottom_raise_percent / 100.0;
            let mut index_shift = sign_shift - sign.descent + raise * sign.height() + index.descent;
            // The font's place for the index can be on the tail of a small sign, and is far from the tail
            // and the upstroke of a tall one. The index goes in the middle of the gap instead: as far from
            // the end of the tail as from the upstroke where the two are closest, whatever the shape of its
            // last character. In a gap too narrow for that it is a rule's thickness from the upstroke.
            if let Some(notch) = notch.filter(|_| index.width > 0.0) {
                index_shift = sign_shift + notch.peak.y + thickness / 2.0 + index.descent;
                let mut corners = Vec::new();
                for items in index.clearance_items() {
                    self.corners(items, Point::default(), &mut corners);
                }
                if context.right_to_left {
                    corners.iter_mut().for_each(|corner| corner.x = index.width - corner.x);
                }
                let start = corners.iter().map(|corner| corner.x).fold(f64::MAX, f64::min);
                let room = corners.iter().filter_map(|corner| {
                    notch.upstroke(corner.y + index_shift - sign_shift).map(|upstroke| upstroke - corner.x)
                });
                if let Some(room) = room.reduce(f64::min) {
                    let free = room + start - notch.peak.x;
                    after = thickness.max(free / 2.0) - room - index.width;
                }
            }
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
        let sign_x = schema_x(x, sign.width, total, context);
        x += sign.width;
        let base_x = schema_x(x, base.width, total, context);
        self.add_barred(&mut result, sign, Point::new(sign_x, sign_shift), Rect::new(base_x, top - thickness, base.width, thickness), context);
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

    /// A radical sign at `at` and the `bar` that joins its top. Where the sign is a path, the two are
    /// drawn as one shape: drawn apart, their edges are shaded apart too, and the bar seems to step
    /// where they meet.
    fn add_barred(&self, result: &mut MathBox, mut sign: MathBox, at: Point, bar: Rect, context: &Context) {
        if let [Item::Path { path, line_width, fill, .. }] = sign.items.as_mut_slice() {
            let bar = bar.offset(-at.x, -at.y);
            if *fill {
                // The rule goes the way the outline does, which TrueType and CFF do not agree on, so that
                // the nonzero rule fills where they overlap.
                let mut rule = Path::new();
                rule.add_rect(bar);
                if signed_area(path) < 0.0 {
                    rule = Path::new();
                    rule.move_to(Point::new(bar.x, bar.y));
                    rule.line_to(Point::new(bar.x, bar.max_y()));
                    rule.line_to(Point::new(bar.max_x(), bar.max_y()));
                    rule.line_to(Point::new(bar.max_x(), bar.y));
                    rule.close();
                }
                path.elements.extend(rule.elements);
            } else if bar.width > *line_width {
                // The pen goes on from the sign's last point, its round end inside the bar's.
                let end = if context.right_to_left { bar.x + *line_width / 2.0 } else { bar.max_x() - *line_width / 2.0 };
                path.line_to(Point::new(end, bar.max_y() - *line_width / 2.0));
            }
            result.add(&sign, at);
            return;
        }
        result.add(&sign, at);
        result.items.push(Item::Rect(bar, context.color));
    }
}
