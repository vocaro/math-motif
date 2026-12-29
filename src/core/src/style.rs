//! The CSS of a `style` attribute (MathML Core, 2.1.3) that has an equivalent among MathML's own
//! attributes, and the font names of `font-family` and the deprecated `fontfamily`.
//!
//! This is no CSS engine: `color`, `background` and `background-color` with a plain color,
//! `font-size`, `font-weight`, `font-style` and `font-family` are read, and nothing else. A
//! declaration that is anything else, or is malformed, is ignored by itself, as CSS ignores it.
//!
//! [`apply`] puts the declarations on the element as attributes, before layout reads the tree. In
//! MathML Core `mathcolor`, `mathbackground` and `mathsize` are presentational hints for `color`,
//! `background-color` and `font-size` (2.1.5), which a `style` overrides, so those declarations
//! take the attribute's place. `mathvariant` is a hint for `text-transform`, which none of the
//! properties sets, so the weight, the slant and the family are apart from it, under names of
//! their own, and [`Context`](crate::layout) combines them.

use std::sync::Arc;

use crate::display::Color;
use crate::length::{Length, Unit};
use crate::mathml::Node;
use crate::variant::Variant;

/// `font-weight`, `font-style` and `font-family` of an element's `style`: no XML attribute name has
/// a space.
pub(crate) const WEIGHT: &str = " font-weight";
pub(crate) const SLANT: &str = " font-style";
pub(crate) const FAMILY: &str = " font-family";

/// Bytes of a `style` attribute that are read. The declarations that end past them are ignored.
const LENGTH: usize = 4096;
/// Families of one list that are read.
const FAMILIES: usize = 16;
/// Bytes of one family's name.
const NAME_LENGTH: usize = 256;

/// Whether `node` has declarations for [`apply`] to read.
pub(crate) fn is_styled(node: &Node) -> bool {
    node.attributes.contains_key("style")
}

/// Puts what the element's `style` declares in place of the attributes that mean the same.
pub(crate) fn apply(node: &mut Node) {
    let Some(style) = node.attributes.remove("style") else { return };
    // Of two declarations of a property the last one counts, but one marked `!important` before it.
    let mut important: Vec<&str> = Vec::new();
    for declaration in declarations(&style) {
        let Some((property, value)) = declaration.split_once(':') else { continue };
        let (value, is_important) = without_priority(value.trim());
        let property = property.trim().to_ascii_lowercase();
        let Some((name, value)) = attribute(&property, value) else { continue };
        if is_important {
            important.push(name);
        } else if important.contains(&name) {
            continue;
        }
        if name == "mathbackground" {
            // The deprecated attribute would otherwise show through a background taken away.
            node.attributes.remove("background");
        }
        match value {
            Some(value) => node.attributes.insert(name.to_string(), value),
            None => node.attributes.remove(name),
        };
    }
}

/// The attribute that a declaration is read as, and its value: `None` for a background taken away.
fn attribute(property: &str, value: &str) -> Option<(&'static str, Option<String>)> {
    let keyword = value.to_ascii_lowercase();
    let word = |words: &[&str]| words.contains(&keyword.as_str()).then(|| keyword.clone());
    Some(match property {
        "color" => {
            Color::parse(value)?;
            ("mathcolor", Some(keyword))
        }
        "background" | "background-color" => {
            let clears = keyword == "transparent" || keyword == "none" && property == "background";
            if !clears {
                Color::parse(value)?;
            }
            ("mathbackground", (!clears).then_some(keyword))
        }
        "font-size" => ("mathsize", Some(font_size(&keyword)?)),
        "font-weight" => (WEIGHT, Some(word(&["normal", "bold"])?)),
        "font-style" => (SLANT, Some(word(&["normal", "italic"])?)),
        "font-family" => {
            families(value)?;
            (FAMILY, Some(value.to_string()))
        }
        _ => return None,
    })
}

/// A `font-size` as a `mathsize`: a positive length or percentage, or a step from the size around the element.
fn font_size(value: &str) -> Option<String> {
    match value {
        "smaller" => return Some("small".to_string()),
        "larger" => return Some("big".to_string()),
        _ => {}
    }
    // MathML's named spaces, pseudo-units and numbers alone are no CSS lengths.
    if value.starts_with(char::is_alphabetic) || value.contains(char::is_whitespace) {
        return None;
    }
    let length = Length::parse(value)?;
    let has_css_unit = matches!(length.unit, Unit::Points | Unit::Em | Unit::Ex | Unit::Percent);
    (has_css_unit && length.value > 0.0).then(|| value.to_string())
}

/// A value without its `!important`, and whether it had one.
fn without_priority(value: &str) -> (&str, bool) {
    match value.rsplit_once('!') {
        Some((rest, priority)) if priority.trim().eq_ignore_ascii_case("important") => (rest.trim_end(), true),
        _ => (value, false),
    }
}

/// The declarations of `style`, parted at the semicolons outside its strings and brackets.
fn declarations(style: &str) -> Vec<&str> {
    let mut end = style.len().min(LENGTH);
    while !style.is_char_boundary(end) {
        end -= 1;
    }
    let mut result = split(&style[..end], ';').0;
    if end < style.len() {
        // The last one is cut.
        result.pop();
    }
    result
}

/// `text` parted at each `separator` outside strings and brackets, and whether those all end.
fn split(text: &str, separator: char) -> (Vec<&str>, bool) {
    let (mut parts, mut start) = (Vec::new(), 0);
    let (mut quote, mut depth, mut is_escaped) = (None, 0usize, false);
    for (index, character) in text.char_indices() {
        if std::mem::take(&mut is_escaped) {
            continue;
        }
        match (quote, character) {
            (_, '\\') => is_escaped = true,
            (Some(open), _) if character == open => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(character),
            (None, '(' | '[' | '{') => depth += 1,
            (None, ')' | ']' | '}') => depth = depth.saturating_sub(1),
            (None, _) if character == separator && depth == 0 => {
                parts.push(&text[start..index]);
                start = index + character.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(&text[start..]);
    (parts, quote.is_none() && depth == 0 && !is_escaped)
}

/// One name of a list of font families.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Family {
    /// An installed font's name.
    Named(String),
    /// A generic family that the math font has letters of.
    Generic(Alphabet),
    /// `serif` and `math`: the math font itself.
    Math,
}

/// The families that a `font-family` or a `fontfamily` lists, in order, without those that are not
/// read: another generic family, and a name that is too long or has an escape. `None` when the
/// list is malformed, or is a keyword that takes the family from elsewhere.
pub(crate) fn families(list: &str) -> Option<Arc<[Family]>> {
    let list = list.trim();
    if ["inherit", "initial", "unset", "revert", "revert-layer"].iter().any(|word| list.eq_ignore_ascii_case(word)) {
        return None;
    }
    let (parts, is_closed) = split(list, ',');
    if !is_closed || parts.iter().any(|part| part.trim().is_empty()) {
        return None;
    }
    let mut result = Vec::new();
    for part in parts.into_iter().take(FAMILIES) {
        let part = part.trim();
        let quoted = ['"', '\''].iter().find_map(|&quote| part.strip_prefix(quote)?.strip_suffix(quote));
        // Quoted, a generic family's name is a font's.
        if quoted.is_none() {
            match part.to_ascii_lowercase().as_str() {
                "sans-serif" | "ui-sans-serif" => result.push(Family::Generic(Alphabet::SansSerif)),
                "monospace" | "ui-monospace" => result.push(Family::Generic(Alphabet::Monospace)),
                "serif" | "ui-serif" | "math" => result.push(Family::Math),
                "system-ui" | "cursive" | "fantasy" | "emoji" | "fangsong" | "ui-rounded" => {}
                _ if part.contains(['"', '\'', '(', ')', '[', ']', '{', '}', '!', '/', ';']) => return None,
                _ => result.extend(named(&part.split_whitespace().collect::<Vec<_>>().join(" "))),
            }
            continue;
        }
        result.extend(quoted.and_then(named));
    }
    Some(result.into())
}

fn named(name: &str) -> Option<Family> {
    let is_read = !name.trim().is_empty() && name.len() <= NAME_LENGTH && !name.contains(['\\', ',']) && !name.contains(char::is_control);
    is_read.then(|| Family::Named(name.trim().to_string()))
}

/// A generic family as the letters and digits that the Mathematical Alphanumeric Symbols have of it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Alphabet {
    SansSerif,
    Monospace,
}

impl Alphabet {
    /// The slanted style of the family, where it has slanted letters.
    pub(crate) fn slanted(self, bold: bool) -> Option<Variant> {
        match self {
            Alphabet::SansSerif => Some(if bold { Variant::SansSerifBoldItalic } else { Variant::SansSerifItalic }),
            Alphabet::Monospace => None,
        }
    }

    /// `character` in this family. Where the family has none in the style asked for, it is in the
    /// nearest that has: sans-serif has no slanted digits, which are
    /// drawn slanted, and monospace neither weight nor slant.
    pub(crate) fn apply(self, character: char, bold: bool, italic: bool) -> Option<char> {
        let styles: &[Variant] = match (self, bold, italic) {
            (Alphabet::Monospace, ..) => &[Variant::Monospace],
            (Alphabet::SansSerif, false, false) => &[Variant::SansSerif],
            (Alphabet::SansSerif, true, false) => &[Variant::BoldSansSerif],
            (Alphabet::SansSerif, false, true) => &[Variant::SansSerifItalic, Variant::SansSerif],
            (Alphabet::SansSerif, true, true) => &[Variant::SansSerifBoldItalic, Variant::BoldSansSerif],
        };
        styles.iter().map(|style| style.apply_char(character)).find(|&styled| styled != character)
    }
}

/// The weight and the slant of `variant`, or `None` for one that names an alphabet of its own.
pub(crate) fn weight_and_slant(variant: Option<Variant>) -> Option<(bool, bool)> {
    match variant {
        None | Some(Variant::Normal) => Some((false, false)),
        Some(Variant::Bold) => Some((true, false)),
        Some(Variant::Italic) => Some((false, true)),
        Some(Variant::BoldItalic) => Some((true, true)),
        _ => None,
    }
}

/// `variant` made bold and italic as asked, where its alphabet has such letters.
pub(crate) fn emphasized(variant: Option<Variant>, bold: bool, italic: bool) -> Option<Variant> {
    if !bold && !italic {
        return variant;
    }
    if let Some((is_bold, is_italic)) = weight_and_slant(variant) {
        return Some(match (bold || is_bold, italic || is_italic) {
            (true, true) => Variant::BoldItalic,
            (true, false) => Variant::Bold,
            _ => Variant::Italic,
        });
    }
    Some(match (variant?, bold, italic) {
        (Variant::Script, true, _) => Variant::BoldScript,
        (Variant::Fraktur, true, _) => Variant::BoldFraktur,
        (Variant::SansSerif, true, false) => Variant::BoldSansSerif,
        (Variant::SansSerif, false, true) => Variant::SansSerifItalic,
        (Variant::SansSerif | Variant::BoldSansSerif | Variant::SansSerifItalic, ..) if bold && italic => Variant::SansSerifBoldItalic,
        (Variant::BoldSansSerif, _, true) | (Variant::SansSerifItalic, true, _) => Variant::SansSerifBoldItalic,
        (variant, ..) => variant,
    })
}

/// `variant` without its weight.
pub(crate) fn unweighted(variant: Variant) -> Variant {
    match variant {
        Variant::Bold => Variant::Normal,
        Variant::BoldItalic => Variant::Italic,
        Variant::BoldScript => Variant::Script,
        Variant::BoldFraktur => Variant::Fraktur,
        Variant::BoldSansSerif => Variant::SansSerif,
        Variant::SansSerifBoldItalic => Variant::SansSerifItalic,
        variant => variant,
    }
}

/// `variant` without its slant.
pub(crate) fn upright(variant: Variant) -> Variant {
    match variant {
        Variant::Italic => Variant::Normal,
        Variant::BoldItalic => Variant::Bold,
        Variant::SansSerifItalic => Variant::SansSerif,
        Variant::SansSerifBoldItalic => Variant::BoldSansSerif,
        variant => variant,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(style: &str) -> Vec<(String, String)> {
        let mut node = Node::new("mi").with_attribute("style", style);
        apply(&mut node);
        std::mem::take(&mut node.attributes).into_iter().collect()
    }

    fn check(style: &str, expected: &[(&str, &str)]) {
        let expected: Vec<_> = expected.iter().map(|(name, value)| (name.to_string(), value.to_string())).collect();
        assert_eq!(read(style), expected, "{style:?}");
    }

    #[test]
    fn declarations_are_read_one_by_one() {
        check("color:blue", &[("mathcolor", "blue")]);
        check(" COLOR : #9933CC ; ", &[("mathcolor", "#9933cc")]);
        check("font-size:24pt; font-weight:bold", &[(WEIGHT, "bold"), ("mathsize", "24pt")]);
        check("font-style:italic;background:yellow", &[(SLANT, "italic"), ("mathbackground", "yellow")]);
        check("background-color:red", &[("mathbackground", "red")]);
        check("font-size:larger", &[("mathsize", "big")]);
        check("color:RGB(0, 0, 255) !important;background:rgba(255 0 0 / 50%)", &[("mathbackground", "rgba(255 0 0 / 50%)"), ("mathcolor", "rgb(0, 0, 255)")]);
        // What is unknown or malformed takes nothing else with it.
        check("width:40%;color:red;;:;color;x:y:z;font-size:;", &[("mathcolor", "red")]);
        check("content:';color:blue';color:red", &[("mathcolor", "red")]);
        check("background:url(a;color:blue);color:red", &[("mathcolor", "red")]);
        check("color:red;font-family:'a;font-size:2em", &[("mathcolor", "red")]);
        check("", &[]);
    }

    #[test]
    fn values_that_are_not_read_are_ignored() {
        for style in [
            "color:nocolor", "color:red blue", "color:inherit", "color:rgb(0,0)", "color:rgb(0,0,0", "background:rgb(0,0,0) red", "background:url(x) red", "background-color:none", "font-size:2", "font-size:0", "font-size:-1em",
            "font-size:thickmathspace", "font-size:2width", "font-size:2 em", "font-size:medium", "font-size:calc(1em)", "font-weight:heavy", "font-style:slanted",
            "font-family:inherit", "font-family:a,,b", "font-family:'a", "font-family:", "font-family:a(b)", "color/**/:red",
        ] {
            check(style, &[]);
        }
    }

    #[test]
    fn the_last_declaration_counts_and_an_important_one_more() {
        check("color:red;color:blue", &[("mathcolor", "blue")]);
        check("color:red;color:nocolor", &[("mathcolor", "red")]);
        check("color:red ! IMPORTANT;color:blue", &[("mathcolor", "red")]);
        check("color:red!important;color:blue!important", &[("mathcolor", "blue")]);
        check("background:red;background-color:blue", &[("mathbackground", "blue")]);
        check("background:red;background:none", &[]);
    }

    #[test]
    fn a_style_takes_the_place_of_the_attributes() {
        let mut node = Node::new("mi").with_attribute("mathcolor", "red").with_attribute("mathsize", "2em").with_attribute("mathbackground", "red").with_attribute("background", "red");
        node.attributes.insert("style".into(), "color:blue;font-size:50%;background:none".into());
        apply(&mut node);
        let attributes: Vec<(String, String)> = std::mem::take(&mut node.attributes).into_iter().collect();
        assert_eq!(attributes, [("mathcolor".into(), "blue".into()), ("mathsize".into(), "50%".into())]);
    }

    #[test]
    fn a_long_style_is_read_to_its_bound() {
        let filler = "x:y;".repeat(LENGTH / 4 - 3);
        check(&format!("{filler}color:red;color:blue"), &[("mathcolor", "red")]);
        check(&format!("color:red;{}", "\u{E9}".repeat(LENGTH)), &[("mathcolor", "red")]);
        check(&"(".repeat(LENGTH * 4), &[]);
    }

    #[test]
    fn families_are_listed_in_order() {
        let check = |list: &str, expected: &[Family]| assert_eq!(families(list).as_deref(), Some(expected), "{list:?}");
        let name = |name: &str| Family::Named(name.to_string());
        check("Helvetica", &[name("Helvetica")]);
        check(" Times  New\tRoman , 'Courier New',\"A, B\", MONOSPACE", &[name("Times New Roman"), name("Courier New"), Family::Generic(Alphabet::Monospace)]);
        check("'monospace', sans-serif", &[name("monospace"), Family::Generic(Alphabet::SansSerif)]);
        check("cursive, serif", &[Family::Math]);
        check("a\\62 c, b", &[name("b")]);
        check(&format!("{}, b", "a".repeat(NAME_LENGTH + 1)), &[name("b")]);
        assert_eq!(families(&vec!["a"; FAMILIES * 2].join(",")).unwrap().len(), FAMILIES);
        for list in ["", ",", "a,", "'a", "a'b", "a 'b'", "inherit", "a(b", "a\\"] {
            assert_eq!(families(list), None, "{list:?}");
        }
    }

    #[test]
    fn weight_and_slant_are_added_to_an_alphabet() {
        use Variant::*;
        assert_eq!(emphasized(None, true, false), Some(Bold));
        assert_eq!(emphasized(None, false, false), None);
        assert_eq!(emphasized(Some(Normal), false, true), Some(Italic));
        assert_eq!(emphasized(Some(Italic), true, false), Some(BoldItalic));
        assert_eq!(emphasized(Some(Script), true, true), Some(BoldScript));
        assert_eq!(emphasized(Some(SansSerif), true, true), Some(SansSerifBoldItalic));
        assert_eq!(emphasized(Some(BoldSansSerif), false, true), Some(SansSerifBoldItalic));
        assert_eq!(emphasized(Some(SansSerifItalic), true, false), Some(SansSerifBoldItalic));
        assert_eq!(emphasized(Some(SansSerifItalic), false, true), Some(SansSerifItalic));
        assert_eq!(emphasized(Some(Monospace), true, true), Some(Monospace));
    }
}
