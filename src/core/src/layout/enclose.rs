//! Padding, enclosures and errors (MathML Core 3.3.6, MathML 3's `menclose` and `merror`). An
//! enclosure's content too wide for the line wraps inside it ([`super::wrap`]), and a line may
//! break inside an `mpadded` or an `merror`, which is then built again around each part.

use std::collections::BTreeSet;
use std::f64::consts::{PI, SQRT_2};

use super::fraction::{reflected, schema_x};
use super::lines::{FragmentKind, IndentAlign, error_fragment};
use super::stretch::COVER_INSET;
use super::{Context, Embellishment, Engine, MathBox};
use crate::display::Item;
use crate::error::Error;
use crate::geometry::{Path, Point, Rect};
use crate::grapheme::graphemes;
use crate::length::{Content, Length};
use crate::mathml::Node;
use crate::semantics::blank_id;

/// The notations that frame their content, and so pad it.
const FRAMED: [&str; 12] =
    ["box", "roundedbox", "circle", "left", "right", "top", "bottom", "longdiv", "actuarial", "madruwb", "radical", "phasorangle"];

/// The notations that leave their content its place.
const UNFRAMED: [&str; 5] = ["updiagonalstrike", "downdiagonalstrike", "verticalstrike", "horizontalstrike", "updiagonalarrow"];

/// The phasor angle in ems: its least height, and the widest run of its slanted side, which is 0.6
/// of its height below that.
const PHASOR_HEIGHT: f64 = 0.6;
const PHASOR_RUN: f64 = 0.75;

/// A strike in ems: its greatest thickness, and how far a diagonal one passes its content at each end.
const STRIKE_THICKNESS: f64 = 0.046;
const STRIKE_REACH: f64 = 0.2;

/// The room in ems between the content of an `merror` and the line of its frame, on every side.
const ERROR_ROOM: f64 = 0.15;

/// Whether the content is one character: a token of one, alone in any `mrow`, `mstyle` and `mphantom` around it.
fn is_character(mut nodes: &[Node]) -> bool {
    while let [node] = nodes {
        match node.name.as_str() {
            "mrow" | "mstyle" | "mphantom" => nodes = &node.children,
            "mi" | "mn" | "mo" | "mtext" => return node.children.is_empty() && graphemes(node.text.trim()).take(2).count() == 1,
            _ => return false,
        }
    }
    false
}

impl Engine<'_> {
    /// The thickness of a line that crosses content out: the font's own for lines, or
    /// less where that would hide the content.
    pub(crate) fn strike_thickness(&self, em: f64) -> f64 {
        self.constant_at(|c| c.overbar_rule_thickness, em).min(em * STRIKE_THICKNESS)
    }

    /// `mpadded` with MathML 3's relative values and pseudo-units (`+0.5width`). A width, height
    /// or depth decremented past zero is zero (MathML 3, 3.3.6.2), so what follows the box is
    /// never placed before where it began. `lspace` and `voffset` may be negative.
    pub(crate) fn padded(&mut self, node: &Node, context: &Context, embellishment: Embellishment, depth: usize) -> Result<MathBox, Error> {
        if !["width", "height", "depth", "lspace", "voffset"].iter().any(|name| node.attributes.contains_key(*name)) {
            return self.row(&node.children, context, embellishment, depth);
        }
        let content = self.row(&node.children, context, embellishment.within(), depth)?;
        let mut result = self.padded_fragment(&content, node, context);
        result.shown = content.shown.as_ref().map(|shown| std::sync::Arc::new(self.padded_fragment(shown, node, context)));
        // `lspace`, relative or not, is from where the content would be without it.
        let dimensions = Content { width: content.width, height: content.ascent, depth: content.descent };
        let leading = node
            .attributes
            .get("lspace")
            .and_then(|value| Length::parse(value))
            .and_then(|length| length.resolve(context.font_size, self.x_height(context), Some(content.width), Some(dimensions)))
            .unwrap_or(0.0);
        self.retain_fragments(&mut result, &content, leading, context, FragmentKind::Padded { node: node.clone(), context: context.clone() });
        Ok(result)
    }

    /// `mpadded`'s box around `content`, its lengths resolved against that content.
    pub(crate) fn padded_fragment(&self, content: &MathBox, node: &Node, context: &Context) -> MathBox {
        let dimensions = Content { width: content.width, height: content.ascent, depth: content.descent };
        let (em, ex) = (context.font_size, self.x_height(context));
        let resolve = |name: &str, current: f64, reference: f64, non_negative: bool| {
            let Some(length) = node.attributes.get(name).and_then(|value| Length::parse(value)) else { return current };
            let Some(value) = length.resolve(em, ex, Some(reference), Some(dimensions)) else { return current };
            let resolved = if length.relative { current + value } else { value };
            if non_negative { resolved.max(0.0) } else { resolved }
        };
        let mut result = MathBox::new(
            resolve("width", content.width, content.width, true),
            resolve("height", content.ascent, content.ascent, true),
            resolve("depth", content.descent, content.descent, true),
        );
        let x = schema_x(resolve("lspace", 0.0, content.width, false), content.width, result.width, context);
        result.add(content, Point::new(x, resolve("voffset", 0.0, content.ascent, false)));
        result.op = content.op.clone();
        if blank_id(node).is_some() {
            // What the host puts there is to be on the line and covered as anything drawn is.
            result.hidden_ink = Some(Rect::new(0.0, -result.descent, result.width, result.height()));
        }
        result
    }

    /// `menclose` notations: box, roundedbox, circle, the four sides, strikes, longdiv,
    /// actuarial, madruwb, radical, updiagonalarrow (also named northeastarrow) and phasorangle.
    /// Unknown notations are ignored, as MathML Core asks.
    ///
    /// `top` or `bottom` alone is the bar of a `mover` or a `munder`. With other notations it is a
    /// side of a frame, which is closed at a corner where an upright side meets it. At an end where
    /// none does, it stops as far short as a bar does, so that it does not run into a neighbor's.
    ///
    /// MathML 3 (3.3.9.2) draws a diagonal strike from corner to corner of the element. That hides it
    /// along the strokes of a letter such as x, so it passes its content at both ends. On one
    /// character it extends only up and down, which makes it steeper than the letter's own diagonal.
    /// On wider content it keeps the slope of the corners, which keeps it clear of a fraction bar.
    /// The box makes room for it above and below but not at the sides, so that striking a factor
    /// does not move its neighbors. In a frame, or along an arrow, it ends at the corners, and so
    /// does the strike of wider content with scripts, which would otherwise run into them.
    pub(crate) fn enclose(&mut self, node: &Node, context: &Context, scripted: bool, depth: usize) -> Result<MathBox, Error> {
        // A set, so that an arrow given under both of its names is drawn once.
        let notations: BTreeSet<&str> = node
            .attributes
            .get("notation")
            .map_or("longdiv", String::as_str)
            .split_whitespace()
            .map(|notation| if notation == "northeastarrow" { "updiagonalarrow" } else { notation })
            .filter(|notation| FRAMED.contains(notation) || UNFRAMED.contains(notation))
            .collect();
        let barred = notations.contains("top") || notations.contains("bottom");
        if barred && notations.len() == 1 {
            return self.barred(&node.children, notations.contains("top"), context, depth);
        }
        let mut content = self.row(&node.children, context, Embellishment::NONE, depth)?;
        if notations.len() == 1 && notations.contains("radical") {
            return Ok(self.radical(content, None, context));
        }
        let stroke = self.constant(|c| c.overbar_rule_thickness, context);
        let em = context.font_size;
        let rtl = context.right_to_left;
        let pad = if notations.iter().any(|notation| FRAMED.contains(notation)) { (stroke * 3.0).max(em * 0.12) } else { 0.0 };
        let (mut left, mut right, mut top, mut bottom) = (pad, pad, pad, pad);
        let leading = if notations.contains("longdiv") { em * 0.3 } else { 0.0 } + if notations.contains("radical") { em * 0.6 } else { 0.0 };
        // The phasor angle's slanted side stays within its run of the leading edge, so content that
        // starts the padding past the run clears it at any height. The run depends on the height,
        // which wrapping sets, so wrapping allows for the widest.
        let phasor = notations.contains("phasorangle");
        let phasor_room = if phasor { em * PHASOR_RUN } else { 0.0 };
        if rtl { right += leading + phasor_room } else { left += leading + phasor_room }
        // Content too wide for the line stacks in rows inside the one enclosure. A circle is √2 times
        // as wide as its padded content, so it leaves that share of the line.
        let diagonal = notations.contains("updiagonalstrike") || notations.contains("downdiagonalstrike");
        let steep = is_character(&node.children);
        let reaching = diagonal && pad == 0.0 && !notations.contains("updiagonalarrow") && (steep || !scripted);
        let overhang = if reaching && !steep { 2.0 * em * STRIKE_REACH } else { 0.0 };
        let budget = self.next_wrap_width();
        let bulge = if notations.contains("circle") && budget.is_finite() { (budget - left - right + 2.0 * pad) * (1.0 - 0.5f64.sqrt()) } else { 0.0 };
        if let Some(stacked) = self.wrapped(&content, left + right + bulge + overhang, if rtl { IndentAlign::Right } else { IndentAlign::Left }) {
            content = stacked;
        }
        let mut run = 0.0;
        if phasor {
            // Content with little or no height still gets an angle that reads as one.
            top = top.max(em * PHASOR_HEIGHT - content.height() - bottom);
            run = ((content.height() + top + bottom) * 0.6).min(phasor_room);
            if rtl { right -= phasor_room - run } else { left -= phasor_room - run }
        }
        if notations.contains("circle") {
            // An ellipse through the padded box's corners.
            let (width, height) = (content.width + 2.0 * pad, content.height() + 2.0 * pad);
            let (dx, dy) = (width * (SQRT_2 - 1.0) / 2.0, height * (SQRT_2 - 1.0) / 2.0);
            left += dx;
            right += dx;
            top += dy;
            bottom += dy;
        }
        let mut reach = 0.0;
        if reaching {
            let slant = content.width.hypot(content.height());
            let (dx, dy) = if steep { (0.0, 1.0) } else if slant > 0.0 { (content.width / slant, content.height() / slant) } else { (0.0, 0.0) };
            reach = em * STRIKE_REACH * dx;
            top += em * STRIKE_REACH * dy;
            bottom += em * STRIKE_REACH * dy;
        }
        let width = left + content.width + right;
        let (ascent, descent) = (content.ascent + top, content.descent + bottom);
        let mut inner = Rect::new(stroke / 2.0, -descent + stroke / 2.0, width - stroke, ascent + descent - stroke);
        // An arrow's head is two barbs back from its tip, each 27° off the shaft. The box grows by
        // what the head needs past the padded box, as Gecko and MathJax make room for theirs.
        let mut barbs = Vec::new();
        let (mut room_left, mut room_right, mut room_top, mut room_bottom) = (0f64, 0f64, 0f64, 0f64);
        if notations.contains("updiagonalarrow") {
            let (head, angle) = (em * 0.25, inner.height.atan2(inner.width));
            for turn in [PI * 0.85, -PI * 0.85] {
                let barb = Point::new(head * (angle + turn).cos(), head * (angle + turn).sin());
                barbs.push(barb);
                room_left = room_left.max(-barb.x - inner.width);
                room_right = room_right.max(barb.x);
                room_top = room_top.max(barb.y);
                room_bottom = room_bottom.max(-barb.y - inner.height);
            }
            inner = inner.offset(room_left, 0.0);
        }
        let mut result = MathBox::new(room_left + width + room_right, ascent + room_top, descent + room_bottom);
        result.add(&content, Point::new(room_left + left, 0.0));
        let (min_x, max_x, min_y, max_y) = (inner.x, inner.max_x(), inner.y, inner.max_y());
        let (mid_x, mid_y) = (inner.x + inner.width / 2.0, inner.y + inner.height / 2.0);
        let (mut path, mut strikes) = (Path::new(), Path::new());
        let line = |path: &mut Path, from: (f64, f64), to: (f64, f64)| {
            path.move_to(Point::new(from.0, from.1));
            path.line_to(Point::new(to.0, to.1));
        };
        // The ends of the lines over and under the content. The stroke's round cap is inside the box.
        let inset = if barred { (em * COVER_INSET).min(inner.width / 6.0) } else { 0.0 };
        let meets = |left: bool| {
            notations.iter().any(|&notation| match notation {
                "box" => true,
                "left" => left,
                "right" => !left,
                "actuarial" | "madruwb" => left == rtl,
                "longdiv" => left != rtl,
                _ => false,
            })
        };
        let line_left = if meets(true) { min_x } else { min_x + inset };
        let line_right = if meets(false) { max_x } else { max_x - inset };
        let mut decorations = Vec::new();
        for &notation in &notations {
            match notation {
                "box" => path.add_rect(inner),
                "roundedbox" => path.add_rounded_rect(inner, (em * 0.3).min(inner.width / 2.0).min(inner.height / 2.0)),
                "circle" => path.add_ellipse(inner),
                "left" => line(&mut path, (min_x, min_y), (min_x, max_y)),
                "right" | "actuarial" | "madruwb" => {
                    let side = if notation != "right" && rtl { min_x } else { max_x };
                    line(&mut path, (side, min_y), (side, max_y));
                    if notation == "actuarial" {
                        line(&mut path, (line_left, max_y), (line_right, max_y));
                    }
                    if notation == "madruwb" {
                        line(&mut path, (line_left, min_y), (line_right, min_y));
                    }
                }
                "top" => line(&mut path, (line_left, max_y), (line_right, max_y)),
                "bottom" => line(&mut path, (line_left, min_y), (line_right, min_y)),
                "horizontalstrike" => {
                    let y = (content.ascent - content.descent) / 2.0;
                    line(&mut strikes, (min_x, y), (max_x, y));
                }
                "verticalstrike" => line(&mut strikes, (mid_x, min_y), (mid_x, max_y)),
                "updiagonalstrike" => line(&mut strikes, (min_x - reach, min_y), (max_x + reach, max_y)),
                "downdiagonalstrike" => line(&mut strikes, (min_x - reach, max_y), (max_x + reach, min_y)),
                "updiagonalarrow" => {
                    line(&mut path, (min_x, min_y), (max_x, max_y));
                    for barb in &barbs {
                        line(&mut path, (max_x, max_y), (max_x + barb.x, max_y + barb.y));
                    }
                }
                "phasorangle" => {
                    let (vertex, end, side) = if rtl { (max_x, line_left, -1.0) } else { (min_x, line_right, 1.0) };
                    path.move_to(Point::new(vertex + side * run, max_y));
                    path.line_to(Point::new(vertex, min_y));
                    path.line_to(Point::new(end, min_y));
                }
                "longdiv" => {
                    line(&mut path, (line_left, max_y), (line_right, max_y));
                    let side = if rtl { max_x } else { min_x };
                    path.move_to(Point::new(side, max_y));
                    path.quad_to(Point::new(side + if rtl { -1.0 } else { 1.0 } * em * 0.35, mid_y), Point::new(side, min_y));
                }
                "radical" => {
                    if let Some(mut sign) = self.drawn_delimiter('√', inner.height, context) {
                        if rtl {
                            sign = reflected(sign);
                        }
                        let sign_x = if rtl { max_x - sign.width } else { min_x };
                        let (bar_left, bar_right) = if rtl { (min_x, sign_x) } else { (min_x + sign.width, max_x) };
                        line(&mut path, (bar_left, max_y), (bar_right, max_y));
                        decorations.push((sign, Point::new(sign_x, min_y)));
                    }
                }
                _ => {}
            }
        }
        for (sign, at) in &decorations {
            result.add(sign, *at);
        }
        for (path, line_width) in [(path, stroke), (strikes, self.strike_thickness(em))] {
            if !path.is_empty() {
                result.items.push(Item::Path { path, line_width, color: context.color, fill: false });
            }
        }
        Ok(result)
    }

    /// `merror`: its content in a red frame. MathML Core's style sheet gives it a border and no padding,
    /// which would touch the ink, so this departs from it: see the user guide.
    pub(crate) fn error_box(&mut self, node: &Node, context: &Context, depth: usize) -> Result<MathBox, Error> {
        let content = self.row(&node.children, context, Embellishment::NONE, depth)?;
        let stroke = self.constant(|c| c.overbar_rule_thickness, context).max(0.5);
        let pad = stroke + context.font_size * ERROR_ROOM;
        let mut result = error_fragment(&content, stroke, pad);
        self.retain_fragments(&mut result, &content, pad, context, FragmentKind::Error { stroke, pad });
        Ok(result)
    }
}
