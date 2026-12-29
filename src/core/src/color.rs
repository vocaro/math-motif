//! `rgb()` and `rgba()`, two names of one function in CSS Color 4 (5.1), with its numbers and white space as
//! CSS Syntax 3 has them. `calc()`, relative colors, comments and escapes are not read.

use crate::display::Color;

/// Bytes of a color that are read. A longer one names none.
pub(crate) const LENGTH: usize = 256;

/// One value between the parentheses.
#[derive(Clone, Copy)]
enum Component {
    Number(f64),
    Percentage(f64),
    /// `none`, a missing component, which is drawn as 0.
    Missing,
}

impl Component {
    /// The component as a share of 1, where `one` is the number that means all of it. One out of range is
    /// drawn as the nearest in it.
    fn share(self, one: f64) -> f64 {
        let share = match self {
            Component::Number(number) => number / one,
            Component::Percentage(number) => number / 100.0,
            Component::Missing => 0.0,
        };
        // Not `clamp`, which keeps the sign of -0.
        if share > 0.0 { share.min(1.0) } else { 0.0 }
    }
}

/// The color of `text`, which is in lower case without white space around it, or `None` where it is no
/// well-formed `rgb()` or `rgba()`.
///
/// With commas the first three components are all numbers or all percentages, and none is `none`. Without
/// them they mix, and a slash comes before the opacity.
pub(crate) fn rgb(text: &str) -> Option<Color> {
    let arguments = text.strip_prefix("rgb(").or_else(|| text.strip_prefix("rgba("))?.strip_suffix(')')?;
    let (red, rest) = component(arguments)?;
    let has_commas = rest.starts_with(',');
    let (green, rest) = following(rest, has_commas)?;
    let (blue, rest) = following(rest, has_commas)?;
    let alpha = if rest.is_empty() {
        Component::Number(1.0)
    } else {
        let (alpha, rest) = component(rest.strip_prefix(if has_commas { ',' } else { '/' })?)?;
        if !rest.is_empty() {
            return None;
        }
        alpha
    };
    if has_commas {
        use Component::{Missing, Number, Percentage};
        let is_uniform = matches!((red, green, blue), (Number(_), Number(_), Number(_)) | (Percentage(_), Percentage(_), Percentage(_)));
        if !is_uniform || matches!(alpha, Missing) {
            return None;
        }
    }
    Some(Color { red: red.share(255.0), green: green.share(255.0), blue: blue.share(255.0), alpha: alpha.share(1.0) })
}

/// The second or third component, after a comma where the values have commas.
fn following(rest: &str, has_commas: bool) -> Option<(Component, &str)> {
    component(if has_commas { rest.strip_prefix(',')? } else { rest })
}

/// The component that `text` starts with, and what follows it, without the white space around either.
fn component(text: &str) -> Option<(Component, &str)> {
    let text = trimmed(text);
    let (component, rest) = if let Some(rest) = text.strip_prefix("none") {
        (Component::Missing, rest)
    } else {
        let (number, rest) = text.split_at(number_length(text));
        let number = number.parse().ok()?;
        match rest.strip_prefix('%') {
            Some(rest) => return Some((Component::Percentage(number), trimmed(rest))),
            None => (Component::Number(number), rest),
        }
    };
    let is_cut = match component {
        // The start of a longer name.
        Component::Missing => rest.starts_with(|next: char| is_name_start(next) || next.is_ascii_digit() || next == '-'),
        // A number with a unit, which is any name after it.
        _ => rest.starts_with("--") || rest.strip_prefix('-').unwrap_or(rest).starts_with(is_name_start),
    };
    (!is_cut).then(|| (component, trimmed(rest)))
}

/// The bytes of the number that `text` starts with: `+1`, `.5` or `1.5e-3`, but not `1.`.
fn number_length(text: &str) -> usize {
    let bytes = text.as_bytes();
    let digits = |from: usize| bytes[from..].iter().take_while(|byte| byte.is_ascii_digit()).count();
    let signed = |at: usize| at + usize::from(matches!(bytes.get(at), Some(b'+' | b'-')));
    let start = signed(0);
    let mut end = start + digits(start);
    if bytes.get(end) == Some(&b'.') && digits(end + 1) > 0 {
        end += 1 + digits(end + 1);
    }
    if end > start && bytes.get(end) == Some(&b'e') {
        let exponent = signed(end + 1);
        if digits(exponent) > 0 {
            end = exponent + digits(exponent);
        }
    }
    end
}

/// Whether a CSS name can start with `character`.
fn is_name_start(character: char) -> bool {
    character.is_ascii_alphabetic() || character == '_' || character == '\\' || !character.is_ascii()
}

/// `text` without the white space that CSS knows at either end.
fn trimmed(text: &str) -> &str {
    text.trim_matches([' ', '\t', '\n', '\r', '\x0C'])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The color of `value` as `[red, green, blue, alpha]`.
    fn read(value: &str) -> Option<[f64; 4]> {
        Color::parse(value).map(|color| [color.red, color.green, color.blue, color.alpha])
    }

    #[track_caller]
    fn check(value: &str, expected: [f64; 4]) {
        let read = read(value).unwrap_or_else(|| panic!("{value:?} names no color"));
        assert!(read.iter().zip(expected).all(|(a, b)| (a - b).abs() < 1e-12), "{value:?}: {read:?}, not {expected:?}");
    }

    #[test]
    fn the_forms_with_commas_and_with_spaces() {
        const BLUE: [f64; 4] = [0.0, 0.0, 1.0, 1.0];
        const ORANGE: [f64; 4] = [1.0, 0.6, 0.2, 0.5];
        for value in [
            "rgb(0,0,255)", "rgba(0,0,255)", "rgb(0 0 255)", "rgba(0 0 255)", " RGB( 0 , 0\t,\n255 ) ", "rgb(0%,0%,100%)", "rgb(0% 0% 100%)", "Rgb(0 0% 255)", "rgb(0,0,255,1)",
            "rgb(0 0 255/100%)", "rgb(\r0\x0C0 255 )",
        ] {
            check(value, BLUE);
            assert_eq!(read(value), read("#0000ff"), "{value:?}");
        }
        for value in [
            "rgb(255,153,51,0.5)", "rgba(255,153,51,.5)", "rgba(255, 153, 51, 50%)", "rgb(100%,60%,20%,0.5)", "rgb(255 153 51 / 0.5)", "rgba(255 153 51/50%)", "rgb(100% 153 20% / 5e-1)",
        ] {
            check(value, ORANGE);
        }
        check("rgb(none 153 none / none)", [0.0, 0.6, 0.0, 0.0]);
        check("rgb(127.5 0 0)", [0.5, 0.0, 0.0, 1.0]);
        // Tokens need no space between them where none could be read as a part of the other.
        check("rgb(100%60%20%/.5)", ORANGE);
        check("rgb(+51+51-51)", [0.2, 0.2, 0.0, 1.0]);
        check("rgb(.0.51e2.0)", [0.0, 0.2, 0.0, 1.0]);
    }

    #[test]
    fn what_is_out_of_range_is_the_nearest_in_it() {
        check("rgb(300,-20,1e9)", [1.0, 0.0, 1.0, 1.0]);
        check("rgb(120% -5% 0% / 2)", [1.0, 0.0, 0.0, 1.0]);
        check("rgb(0 0 0 / -1)", [0.0; 4]);
        check("rgb(1e999 -1e999 1e-999)", [1.0, 0.0, 0.0, 1.0]);
        assert!(read("rgb(-0 -0% -1)").unwrap()[..3].iter().all(|share| share.is_sign_positive()));
    }

    #[test]
    fn a_malformed_one_names_no_color() {
        for value in [
            // The number of components, and what is between them.
            "rgb", "rgb()", "rgb(0)", "rgb(0,0)", "rgb(0 0)", "rgb(0,0,0,0,0)", "rgb(0 0 0 0)", "rgb(0 0 0 / 1 / 1)", "rgb(0,0,0,)", "rgb(,0,0,0)", "rgb(0,,0,0)", "rgb(0 0 0 /)",
            "rgb(0,0 0)", "rgb(0 0,0)", "rgb(0,0,0/1)", "rgb(0 0 0,1)", "rgb(0/0/0)", "rgb(0;0;0)",
            // Numbers mixed with percentages, and `none`, are for the form without commas.
            "rgb(0,0%,0)", "rgb(0%,0,0%)", "rgb(none,0,0)", "rgb(0,0,0,none)",
            // What is no number.
            "rgb(1.,0,0)", "rgb(1. 0 0)", "rgb(--1 0 0)", "rgb(+ 1 0 0)", "rgb(0 % 0 0)", "rgb(0px 0 0)", "rgb(0-a 0 0)", "rgb(0--1 0 0)", "rgb(1e 0 0)", "rgb(#f 0 0)", "rgb(inf 0 0)", "rgb(nan 0 0)",
            "rgb(infinity,0,0)", "rgb(0x1 0 0)", "rgb(1_0 0 0)", "rgb(\u{661} 0 0)", "rgb(nonesuch 0 0)", "rgb(none0 0 0)", "rgb(none-0 0 0)", "rgb(red 0 0)", "rgb(calc(1) 0 0)",
            // The parentheses and what is around them.
            "rgb (0,0,0)", "rgb(0,0,0", "rgb0,0,0)", "rgb(0,0,0))", "rgb((0,0,0)", "rgb(0,0,0) red", "rgb(0,0,0);", "rgbx(0,0,0)", "(0,0,0)", "rgb(0/**/0 0)", "rgb(0\u{A0}0\u{A0}0)",
        ] {
            assert_eq!(read(value), None, "{value:?}");
        }
    }

    #[test]
    fn a_long_value_names_no_color() {
        let padded = |length: usize| format!("rgb(0 0 {}255)", " ".repeat(length - "rgb(0 0 255)".len()));
        check(&padded(LENGTH), [0.0, 0.0, 1.0, 1.0]);
        assert_eq!(read(&padded(LENGTH + 1)), None);
    }
}
