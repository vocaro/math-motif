//! MathML lengths: a number with a unit, a named space or an `mpadded` pseudo-unit, and the
//! boolean attributes.
//!
//! Lengths are in the caller's points, which the engine treats as CSS pixels, as Apple platforms
//! do: `1pt` is 4/3 of a point and `1in` is 96.

/// A length's unit.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Unit {
    /// Already in points.
    Points,
    /// Of the font size.
    Em,
    /// Of the font's x-height.
    Ex,
    /// Of a reference value.
    Percent,
    /// A unitless multiple of a reference value (MathML 3).
    Multiple,
    /// An `mpadded` pseudo-unit: of the content's own width.
    Width,
    /// An `mpadded` pseudo-unit: of the content's own height above the baseline.
    Height,
    /// An `mpadded` pseudo-unit: of the content's own depth below the baseline.
    Depth,
}

/// A parsed MathML length: a number with a unit, a MathML 3 named space or a pseudo-unit.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Length {
    /// How many of the unit. A percentage is held as a fraction: `50%` is 0.5.
    pub value: f64,
    /// What `value` counts.
    pub unit: Unit,
    /// A leading `+` or `-`: relative to the current value (`mpadded`).
    pub relative: bool,
}

/// The content an `mpadded` pseudo-unit refers to.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Content {
    /// Its width, in points.
    pub width: f64,
    /// Its height above the baseline, in points.
    pub height: f64,
    /// Its depth below the baseline, in points.
    pub depth: f64,
}

const NAMED_SPACES: [(&str, f64); 7] = [
    ("veryverythinmathspace", 1.0),
    ("verythinmathspace", 2.0),
    ("thinmathspace", 3.0),
    ("mediummathspace", 4.0),
    ("thickmathspace", 5.0),
    ("verythickmathspace", 6.0),
    ("veryverythickmathspace", 7.0),
];

const ABSOLUTE_UNITS: [(&str, f64); 7] = [
    ("px", 1.0),
    ("pt", 4.0 / 3.0),
    ("pc", 16.0),
    ("in", 96.0),
    ("cm", 96.0 / 2.54),
    ("mm", 9.6 / 2.54),
    ("q", 2.4 / 2.54),
];

fn named_space(text: &str) -> Option<f64> {
    NAMED_SPACES.iter().find(|&&(name, _)| name == text).map(|&(_, eighteenths)| eighteenths / 18.0)
}

impl Length {
    /// A length of `value` in `unit`, which is not relative.
    pub const fn new(value: f64, unit: Unit) -> Self {
        Length { value, unit, relative: false }
    }

    /// The length an attribute gives, or `None` when it does not parse: a number with a unit
    /// (`em`, `ex`, `px`, `pt`, `pc`, `in`, `cm`, `mm`, `q`, `%`), a number alone, a named space
    /// such as `thinmathspace` or `negativethickmathspace`, or a number with a pseudo-unit
    /// (`width`, `height`, `depth`, each also after `%`). Case and the white space around it are
    /// ignored.
    pub fn parse(attribute: &str) -> Option<Length> {
        let text = attribute.trim().to_lowercase();
        if text.is_empty() || text.chars().count() >= 64 {
            return None;
        }
        if let Some(em) = named_space(&text) {
            return Some(Length::new(em, Unit::Em));
        }
        if let Some(em) = text.strip_prefix("negative").and_then(named_space) {
            return Some(Length::new(-em, Unit::Em));
        }
        let (sign, relative, text) = match text.as_bytes()[0] {
            b'+' => (1.0, true, &text[1..]),
            b'-' => (-1.0, true, &text[1..]),
            _ => (1.0, false, text.as_str()),
        };
        let end = text.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(text.len());
        let number = parse_number(&text[..end])?;
        let rest = text[end..].trim_matches(|c: char| c.is_whitespace());
        let value = sign * number;
        let length = |value: f64, unit: Unit| Some(Length { value, unit, relative });
        match rest {
            "" => length(value, Unit::Multiple),
            "em" => length(value, Unit::Em),
            "ex" => length(value, Unit::Ex),
            "%" => length(value / 100.0, Unit::Percent),
            "width" => length(value, Unit::Width),
            "%width" => length(value / 100.0, Unit::Width),
            "height" => length(value, Unit::Height),
            "%height" => length(value / 100.0, Unit::Height),
            "depth" => length(value, Unit::Depth),
            "%depth" => length(value / 100.0, Unit::Depth),
            _ => {
                if let Some(&(_, scale)) = ABSOLUTE_UNITS.iter().find(|&&(name, _)| name == rest) {
                    return length(value * scale, Unit::Points);
                }
                // "% width", with space after the percent sign, is read as "%width".
                let pseudo = Length::parse(&format!("{value}{}", rest.strip_prefix('%')?))?;
                length(pseudo.value / 100.0, pseudo.unit)
            }
        }
    }

    /// The length in points. `reference` resolves percentages and unitless multiples, and
    /// `content` resolves pseudo-units; without them those are `None`. A unitless zero is zero
    /// whatever it would multiply, as in CSS. The result is bounded to ±1000 em, so a hostile
    /// length cannot make an enormous drawing.
    pub fn resolve(&self, em: f64, ex: f64, reference: Option<f64>, content: Option<Content>) -> Option<f64> {
        let points = match self.unit {
            Unit::Points => Some(self.value),
            Unit::Em => Some(self.value * em),
            Unit::Ex => Some(self.value * ex),
            Unit::Percent => reference.map(|reference| self.value * reference),
            Unit::Multiple if self.value == 0.0 => Some(0.0),
            Unit::Multiple => reference.map(|reference| self.value * reference),
            Unit::Width => content.map(|content| self.value * content.width),
            Unit::Height => content.map(|content| self.value * content.height),
            Unit::Depth => content.map(|content| self.value * content.depth),
        }?;
        Some(points.clamp(-1000.0 * em.abs(), 1000.0 * em.abs()))
    }
}

/// The decimal number that the digits and dots `parse` collects spell: at most one dot, and at
/// least one digit.
fn parse_number(text: &str) -> Option<f64> {
    if text.is_empty() || text == "." || text.matches('.').count() > 1 {
        return None;
    }
    text.parse::<f64>().ok().filter(|number| number.is_finite())
}

/// A MathML boolean attribute: `true` or `false`, ignoring case and surrounding white space.
pub fn flag(value: Option<&str>) -> Option<bool> {
    match value?.trim().to_ascii_lowercase().as_str() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}
