//! The inherited state of layout at one element, and the attributes that change it.

use std::sync::Arc;

use super::lines::LineStyle;
use super::{Engine, Style};
use crate::display::Color;
use crate::length::{Length, flag};
use crate::mathml::Node;
use crate::text::BaseDirection;
use crate::variant::Variant;

/// MathML's `displaystyle`, `scriptlevel`, `math-shift` (cramped), `mathvariant`, `mathcolor`,
/// `dir` and the font size they produce.
#[derive(Clone, PartialEq, Debug)]
pub struct Context {
    /// Points.
    pub font_size: f64,
    /// The size script-level changes compute before the minimum applies.
    pub unclamped_size: f64,
    /// `scriptminsize`: script-level changes never shrink text below it.
    pub min_size: f64,
    /// `scriptsizemultiplier`; `None` uses the font's MATH percentages.
    pub size_multiplier: Option<f64>,
    /// `scriptlevel`: how deep in scripts the element is, zero outside any.
    pub script_level: i32,
    /// `displaystyle`: display style, in which large operators are larger and limits go above and below.
    pub display: bool,
    /// TeX's cramped style: superscripts sit lower.
    pub cramped: bool,
    /// An inherited `mathvariant`; `None` leaves each token its default.
    pub variant: Option<Variant>,
    /// `mathcolor`: what glyphs and rules are drawn in.
    pub color: Color,
    /// The text paragraph direction, apart from the direction rows progress in.
    pub direction: BaseDirection,
    /// Rows progress right to left.
    pub right_to_left: bool,
    /// An enclosing `mstyle`'s or `math`'s `rowalign`, for tables that have none.
    pub table_row_align: Option<String>,
    /// An enclosing `mstyle`'s or `math`'s `groupalign`, for tables that have none.
    pub table_group_align: Option<String>,
    /// `decimalpoint`: what `groupalign="decimalpoint"` looks for in a number; `None` is ".".
    pub decimal_point: Option<String>,
    /// Within a table cell that may have alignment groups.
    pub track_alignment: bool,
    /// On the cell's baseline, rather than in a script or a part of a fraction.
    pub alignment_baseline: bool,
    /// The line-breaking and indentation attributes in effect.
    pub lines: Arc<LineStyle>,
}

impl Engine<'_> {
    /// The host's style, before the root applies its own attributes.
    pub(crate) fn root_context(&self, root: &Node, style: &Style) -> Context {
        let size = if style.font_size.is_nan() { 1.0 } else { style.font_size.clamp(1.0, 1000.0) };
        // `mode="display"` is the deprecated spelling of `display="block"` (MathML 3, 2.2.2).
        let is = |name: &str, block: &str| root.attributes.get(name).map(|value| value.trim().eq_ignore_ascii_case(block));
        let block = is("display", "block").or_else(|| is("mode", "display")).unwrap_or(false);
        Context {
            font_size: size,
            unclamped_size: size,
            min_size: size.min((size * 0.6).max(8.0)),
            size_multiplier: None,
            script_level: 0,
            display: style.display || block,
            cramped: false,
            variant: None,
            color: style.color,
            direction: BaseDirection::Natural,
            right_to_left: false,
            table_row_align: None,
            table_group_align: None,
            decimal_point: None,
            track_alignment: false,
            alignment_baseline: true,
            lines: Arc::new(LineStyle::default()),
        }
    }

    /// The x-height in points at the context's size, or half an em when the font has none.
    pub(crate) fn x_height(&self, context: &Context) -> f64 {
        let height = self.fonts.primary.x_height() / self.fonts.units_per_em * context.font_size;
        if height > 0.0 { height } else { context.font_size / 2.0 }
    }

    /// An attribute's length in points; `reference` resolves percentages and unitless multiples.
    pub(crate) fn length(&self, attribute: Option<&String>, context: &Context, reference: Option<f64>) -> Option<f64> {
        Length::parse(attribute?)?.resolve(context.font_size, self.x_height(context), reference, None)
    }

    /// The size factor of a script level relative to level 0: the MATH table's percentages for
    /// levels 1 and 2, then 0.71 a level (MathML Core's `math-depth`).
    fn scale(&self, level: i32, context: &Context) -> f64 {
        if let Some(multiplier) = context.size_multiplier {
            return multiplier.powi(level);
        }
        match level {
            ..=0 => 0.71f64.powi(level),
            1 => self.fonts.constants.script_percent_scale_down / 100.0,
            _ => self.fonts.constants.script_script_percent_scale_down / 100.0 * 0.71f64.powi(level - 2),
        }
    }

    pub(crate) fn set_script_level(&self, context: &mut Context, level: i32) {
        let level = level.clamp(-8, 16);
        if level == context.script_level {
            return;
        }
        context.unclamped_size *= self.scale(level, context) / self.scale(context.script_level, context);
        context.font_size = context.unclamped_size.max(context.font_size.min(context.min_size));
        context.script_level = level;
    }

    /// Context for scripts, limits, fraction parts and radical indexes: not display style,
    /// `levels` script levels deeper.
    pub(crate) fn script_context(&self, context: &Context, levels: i32, cramped: Option<bool>) -> Context {
        let mut result = context.clone();
        result.display = false;
        result.alignment_baseline = false;
        if levels != 0 {
            self.set_script_level(&mut result, context.script_level + levels);
        }
        if let Some(cramped) = cramped {
            result.cramped = cramped;
        }
        result
    }

    /// MathML's attributes that every element may carry and its descendants inherit.
    pub(crate) fn inherit(&self, node: &Node, outer: &Context) -> Context {
        let attributes = &node.attributes;
        if attributes.is_empty() {
            return outer.clone();
        }
        let mut context = outer.clone();
        // A malformed value leaves both text and row direction inherited.
        match attributes.get("dir").map(|value| value.trim().to_ascii_lowercase()).as_deref() {
            Some("ltr") => {
                context.direction = BaseDirection::LeftToRight;
                context.right_to_left = false;
            }
            Some("rtl") => {
                context.direction = BaseDirection::RightToLeft;
                context.right_to_left = true;
            }
            _ => {}
        }
        // `math` takes what `mstyle` does (MathML 3, 2.2.1).
        if node.name == "mstyle" || node.name == "math" {
            if let Some(row_align) = attributes.get("rowalign") {
                context.table_row_align = Some(row_align.clone());
            }
            if let Some(group_align) = attributes.get("groupalign") {
                context.table_group_align = Some(group_align.clone());
            }
            if let Some(multiplier) = attributes.get("scriptsizemultiplier").and_then(|value| value.trim().parse::<f64>().ok()) {
                if multiplier > 0.1 && multiplier <= 10.0 {
                    context.size_multiplier = Some(multiplier);
                }
            }
            if let Some(minimum) = self.length(attributes.get("scriptminsize"), &context, Some(context.font_size)) {
                context.min_size = minimum.max(1.0);
            }
            if let Some(point) = attributes.get("decimalpoint").map(|value| value.trim()).filter(|point| !point.is_empty()) {
                context.decimal_point = Some(point.to_string());
            }
        }
        if let Some(display) = flag(attributes.get("displaystyle").map(String::as_str)) {
            context.display = display;
        }
        if let Some(level) = attributes.get("scriptlevel").map(|value| value.trim()) {
            if let Ok(parsed) = level.parse::<i64>() {
                // Levels stay within -8 through 16, so a change of 24 reaches either end from the other.
                let number = parsed.clamp(-24, 24) as i32;
                let relative = level.starts_with('+') || level.starts_with('-');
                let target = if relative { context.script_level + number } else { number };
                self.set_script_level(&mut context, target);
            }
        }
        if let Some(size) = attributes.get("mathsize").or_else(|| attributes.get("fontsize")) {
            let resolved = match size.trim().to_lowercase().as_str() {
                "small" => Some(context.font_size / 1.2),
                "normal" => Some(context.font_size),
                "big" => Some(context.font_size * 1.2),
                _ => self.length(Some(size), &context, Some(context.font_size)),
            };
            if let Some(resolved) = resolved.filter(|&resolved| resolved > 0.0) {
                context.font_size = resolved.min(1000.0);
                context.unclamped_size = context.font_size;
            }
        }
        if let Some(color) = attributes.get("mathcolor").or_else(|| attributes.get("color")).and_then(|value| Color::parse(value)) {
            context.color = color;
        }
        if let Some(variant) = attributes.get("mathvariant").and_then(|value| Variant::from_attribute(value)) {
            context.variant = Some(variant);
        } else if attributes.contains_key("fontweight") || attributes.contains_key("fontstyle") {
            let bold = attributes.get("fontweight").is_some_and(|value| value == "bold");
            let italic = attributes.get("fontstyle").is_some_and(|value| value == "italic");
            context.variant = Some(match (bold, italic) {
                (true, true) => Variant::BoldItalic,
                (true, false) => Variant::Bold,
                (false, true) => Variant::Italic,
                (false, false) => Variant::Normal,
            });
        }
        self.inherit_line_style(node, &mut context);
        context
    }
}
