//! Color, strikes, boxes, phantoms and blanks.

use super::{Parser, invalid};
use crate::{
    Error,
    limits::{EXTENT, Limit},
    mathml::Node,
};

/// The `mathcolor` for one of the colors that LaTeX's `xcolor` package always defines. A name that
/// stands for another color in MathML, as `green` does, or for none, becomes its value.
fn named_color(name: &str) -> Option<&'static str> {
    Some(match name {
        "black" => "black",
        "blue" => "blue",
        "brown" => "#BF8040",
        "cyan" => "cyan",
        "darkgray" => "#404040",
        "gray" => "gray",
        "green" => "#00FF00",
        "lightgray" => "#BFBFBF",
        "lime" => "#BFFF00",
        "magenta" => "magenta",
        "olive" => "olive",
        "orange" => "#FF8000",
        "pink" => "#FFBFBF",
        "purple" => "#BF0040",
        "red" => "red",
        "teal" => "teal",
        "violet" => "#800080",
        "white" => "white",
        "yellow" => "yellow",
        _ => return None,
    })
}

/// Exactly `N` color components separated by commas, each as a byte.
fn components<const N: usize>(
    value: &str,
    parse: impl Fn(&str) -> Option<u8>,
) -> Result<[u8; N], Error> {
    let mut result = [0; N];
    let mut parts = value.split(',');
    for component in &mut result {
        *component = parts
            .next()
            .and_then(|part| parse(part.trim()))
            .ok_or_else(|| invalid("color value"))?;
    }
    if parts.next().is_some() {
        return Err(invalid("color value"));
    }
    Ok(result)
}

/// A decimal number from 0 to 1 as a byte.
fn fraction(part: &str) -> Option<u8> {
    if !part.bytes().all(|byte| byte.is_ascii_digit() || byte == b'.') {
        return None;
    }
    let value: f64 = part.parse().ok()?;
    (value <= 1.0).then(|| (value * 255.0).round() as u8)
}

fn byte(part: &str) -> Option<u8> {
    if !part.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    part.parse().ok()
}

fn hexadecimal([red, green, blue]: [u8; 3]) -> String {
    format!("#{red:02X}{green:02X}{blue:02X}")
}

fn is_hexadecimal(value: &str) -> bool {
    value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// The length of a side of a blank as MathML has it: a number that is not negative, in a unit that LaTeX and
/// MathML share. A length in `em` or `ex` goes by the size of the font where the blank is.
fn side(text: &str) -> Result<String, Error> {
    let digits = text.bytes().take_while(|byte| byte.is_ascii_digit() || *byte == b'.').count();
    let (number, unit) = text.split_at(digits);
    let (number, unit): (f64, _) = (number.parse().map_err(|_| invalid("length"))?, unit.trim_start());
    if !matches!(unit, "em" | "ex" | "pt" | "pc" | "in" | "cm" | "mm") {
        return Err(invalid("length"));
    }
    if number > EXTENT {
        return Err(Error::LimitExceeded(Limit::Extent));
    }
    // Few enough digits for a MathML length, whatever the author writes.
    Ok(format!("{}{unit}", (number * 1e6).round() / 1e6))
}

impl<'a> Parser<'a> {
    /// The text up to `close`, which is not math.
    fn text_until(&mut self, close: char) -> Result<&'a str, Error> {
        let (text, rest) = self
            .rest
            .split_once(close)
            .ok_or_else(|| invalid("missing delimiter"))?;
        self.rest = rest;
        Ok(text.trim())
    }

    /// The color of `command`: `{name}`, `{#rgb}`, `{#rrggbb}` or a value in a model, as
    /// `[HTML]{rrggbb}`, `[rgb]{r,g,b}`, `[RGB]{r,g,b}` and `[gray]{g}`.
    fn color(&mut self, command: &str) -> Result<String, Error> {
        let model = if self.accept("[") {
            Some(self.text_until(']')?)
        } else {
            None
        };
        self.require("{")?;
        let value = self.text_until('}')?;
        match model {
            None => {
                if let Some(digits) = value.strip_prefix('#') {
                    return if matches!(digits.len(), 3 | 6) && is_hexadecimal(digits) {
                        Ok(value.into())
                    } else {
                        Err(invalid("color value"))
                    };
                }
                if value.is_empty() {
                    return Err(invalid("missing color"));
                }
                named_color(value)
                    .map(String::from)
                    .ok_or_else(|| Error::Unsupported(format!("\\{command}{{{value}}}")))
            }
            Some("HTML") if value.len() == 6 && is_hexadecimal(value) => {
                Ok(format!("#{}", value.to_ascii_uppercase()))
            }
            Some("HTML") => Err(invalid("color value")),
            Some("rgb") => components(value, fraction).map(hexadecimal),
            Some("RGB") => components(value, byte).map(hexadecimal),
            Some("gray") => components(value, fraction).map(|[gray]| hexadecimal([gray; 3])),
            Some(model) => Err(Error::Unsupported(format!("\\{command}[{model}]"))),
        }
    }

    /// `\color`, for the rest of the group, and `\textcolor`, for its argument.
    pub(super) fn colored(&mut self, command: &str, depth: usize) -> Result<Node, Error> {
        let color = self.color(command)?;
        let children = if command == "color" {
            self.rest_of_group(depth)?
        } else {
            self.continues = true;
            vec![self.atom(depth)?]
        };
        Ok(Node::new("mstyle")
            .with_attribute("mathcolor", color)
            .with_children(children))
    }

    pub(super) fn enclosed(&mut self, command: &str, depth: usize) -> Result<Node, Error> {
        let mut content = self.atom(depth)?;
        let notation = match command {
            "cancel" => "updiagonalstrike",
            "bcancel" => "downdiagonalstrike",
            "xcancel" => "updiagonalstrike downdiagonalstrike",
            _ => {
                // A box holds a displayed formula, wherever it is.
                content = Node::new("mstyle")
                    .with_attribute("displaystyle", "true")
                    .with_children(vec![content]);
                "box"
            }
        };
        Ok(Node::new("menclose")
            .with_attribute("notation", notation)
            .with_children(vec![content]))
    }

    /// `\phantom`, which takes its argument's space and draws nothing, `\hphantom`, which takes
    /// only the width, and `\vphantom`, which takes only the height and depth.
    pub(super) fn phantom(&mut self, command: &str, depth: usize) -> Result<Node, Error> {
        let phantom = Node::new("mphantom").with_children(vec![self.atom(depth)?]);
        let removed: &[&str] = match command {
            "hphantom" => &["height", "depth"],
            "vphantom" => &["width"],
            _ => return Ok(phantom),
        };
        let padded = Node::new("mpadded").with_children(vec![phantom]);
        Ok(removed
            .iter()
            .fold(padded, |node, name| node.with_attribute(*name, "0em")))
    }

    /// `\mathblank{id}{width}{height}{depth}`, a box that the host fills in itself. LaTeX has no such command.
    pub(super) fn blank(&mut self) -> Result<Node, Error> {
        self.require("{")?;
        let id = self.text_until('}')?;
        if id.is_empty() || id.contains(|c: char| c.is_whitespace() || "\\{$&#%^~".contains(c)) {
            return Err(invalid("identifier"));
        }
        let mut blank = Node::new("mpadded").with_attribute("id", id);
        for name in ["width", "height", "depth"] {
            self.require("{")?;
            blank = blank.with_attribute(name, side(self.text_until('}')?)?);
        }
        let content = self.placed_at(Node::new("mi"), self.place());
        Ok(blank.with_children(vec![content]))
    }
}
