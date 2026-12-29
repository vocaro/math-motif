#![cfg(feature = "latex")]

use std::sync::Arc;

use math_motif::{
    Error,
    display::{DrawCommand, Item, flatten},
    font::{Face, FontStack},
    geometry::Point,
    latex::parse,
    layout::{Style, layout},
    limits::{self, Limit},
    speech::{Catalog, read},
};

mod common;

fn stix() -> Option<FontStack> {
    let data = common::read_system_font("Supplemental/STIXTwoMath.otf")?;
    Some(FontStack::new(Arc::new(Face::new(Arc::from(data), 0, &[]).ok()?)))
}

/// The left edge, height and ink width of each run of glyphs or outline.
fn runs(fonts: &FontStack, input: &str, display: bool) -> Vec<(f64, f64, f64)> {
    let style = Style::new(100.0).with_display(display);
    let root = layout(&parse(input.as_bytes()).unwrap(), fonts, &style).unwrap().rows.remove(0);
    let mut commands: Vec<DrawCommand> = Vec::new();
    flatten(&root.items, Point::new(0.0, 0.0), &mut commands);
    commands
        .into_iter()
        .filter_map(|command| match command.item {
            Item::Glyphs(run) => {
                let ink = run.ink.offset(command.origin.x, command.origin.y);
                Some((ink.x, command.origin.y + run.positions[0].y, ink.width))
            }
            Item::Path { path, .. } => {
                let ink = path.bounds()?;
                Some((command.origin.x + ink.x, command.origin.y + ink.y, ink.width))
            }
            _ => None,
        })
        .collect()
}

fn width(fonts: &FontStack, input: &str) -> f64 {
    layout(&parse(input.as_bytes()).unwrap(), fonts, &Style::new(100.0)).unwrap().rows[0].width
}

fn spoken(input: &str) -> String {
    read(&parse(input.as_bytes()).unwrap(), "en", Catalog::standard()).text
}

#[test]
fn fixed_accents_keep_their_size_and_wide_ones_stretch() {
    let Some(fonts) = stix() else { return };
    let mark = |input: &str| runs(&fonts, input, false).last().unwrap().2;
    for command in ["hat", "check", "tilde", "bar", "vec", "dot", "ddot", "breve", "acute", "grave", "mathring"] {
        let (one, many) = (mark(&format!("\\{command}{{x}}")), mark(&format!("\\{command}{{abcd}}")));
        assert!((one - many).abs() < 0.01, "{command}: {one} and {many}");
    }
    for command in ["widehat", "widetilde", "overrightarrow", "overleftarrow", "overleftrightarrow", "overbrace", "underbrace"] {
        let (one, many) = (mark(&format!("\\{command}{{x}}")), mark(&format!("\\{command}{{abcd}}")));
        assert!(many > one * 1.5, "{command}: {one} and {many}");
    }
}

#[test]
fn labels_are_above_and_below_in_both_styles() {
    let Some(fonts) = stix() else { return };
    for display in [false, true] {
        for input in [
            r"\underbrace{x}_n^m",
            r"\underbrace{x}\limits_n^m",
            r"\overbrace{\sum}^m_n",
            r"\xrightarrow[n]{m}",
            r"\underset{n}{\overset{m}{\max}}",
        ] {
            let runs = runs(&fonts, input, display);
            let highest = runs.iter().map(|run| run.1).fold(f64::MIN, f64::max);
            let lowest = runs.iter().map(|run| run.1).fold(f64::MAX, f64::min);
            assert!(highest > 40.0 && lowest < -40.0, "{input} {display}: {runs:?}");
        }
    }
}

#[test]
fn stacks_keep_the_spacing_and_size_of_the_base() {
    let Some(fonts) = stix() else { return };
    for input in [r"x\overset{!}{=}y", r"x\underset{!}{=}y", r"x\stackrel{!}{=}y"] {
        assert!((width(&fonts, input) - width(&fonts, "x=y")).abs() < 0.01, "{input}");
    }
    // Only an extensible arrow grows to its label, and an arrow that is a label does not grow.
    let arrow = |input: &str| runs(&fonts, input, false)[0].2;
    assert!((arrow(r"\overset{abcdef}{\to}") - arrow(r"\to")).abs() < 0.01);
    assert!(arrow(r"\xrightarrow{abcdef}") > 2.0 * arrow(r"\to"));
    for input in [r"\overset{\to}{ABCDEF}", r"\xrightarrow[abcdef]{\to}", r"\overbrace{abcdef}^{\,\to}"] {
        let label = parse(input.as_bytes()).unwrap().children.remove(0).children.pop().unwrap();
        let label = label.children.last().unwrap_or(&label).clone();
        assert_eq!(label.attributes.get("stretchy").map(String::as_str), Some("false"), "{input}");
    }
}

#[test]
fn readings_name_the_accents() {
    for (input, reading) in [
        (r"\hat{x}", "x hat"),
        (r"\widehat{x}", "x hat"),
        (r"\tilde{x}", "x tilde"),
        (r"\check{x}", "x check"),
        (r"\breve{x}", "x breve"),
        (r"\dot{x}", "x dot"),
        (r"\ddot{x}", "x double dot"),
        (r"\bar{x}", "x bar"),
        (r"\overline{x}", "x bar"),
        (r"\underline{x}", "x underbar"),
        (r"\vec{v}", "v vector"),
        (r"\hat{x}^2", "x hat squared"),
        (r"\overbrace{x}^n", "x top brace with n above"),
        (r"\underbrace{x}_n", "x bottom brace with n below"),
    ] {
        assert_eq!(spoken(input), reading, "{input}");
    }
}

#[test]
fn arguments_and_errors() {
    // An argument is one token or one group, and an inner alphabet reaches under the accent.
    assert_eq!(parse(br"\hat xy").unwrap(), parse(br"\hat{x}y").unwrap());
    assert_eq!(parse(br"\overset ab").unwrap(), parse(br"\overset{a}{b}").unwrap());
    assert_eq!(parse(br"\underbrace{x}^a_b").unwrap(), parse(br"\underbrace{x}_b^a").unwrap());
    let bold = parse(br"\mathbf{\hat{x}}").unwrap();
    assert_eq!(bold.children[0].children[0].attributes["mathvariant"], "bold");
    for input in [
        r"\hat",
        r"{\hat}",
        r"\hat^2",
        r"\overline{x",
        r"\overset{a}",
        r"\underbrace{x}_",
        r"\underbrace{x}_a_b",
        r"\overbrace{x}^a_b^c",
        r"\xrightarrow",
        r"\xrightarrow[a]",
        r"\xrightarrow[a",
    ] {
        assert!(matches!(parse(input.as_bytes()), Err(Error::InvalidMarkup(_))), "{input}");
    }
    for name in ["\\widecheck", "\\hats", "\\xleftrightarrow"] {
        assert_eq!(parse(format!("{name}{{x}}").as_bytes()), Err(Error::Unsupported(name.into())));
    }
}

#[test]
fn hostile_input_is_bounded() {
    for command in [r"\hat ", r"\overset x", r"\overset", r"\underbrace ", r"\xrightarrow[", r"\xrightarrow ", r"\underbrace x_"] {
        let deep = format!("{}x", command.repeat(limits::DEPTH * 100));
        assert!(matches!(parse(deep.as_bytes()), Err(Error::LimitExceeded(Limit::Depth))), "{command}");
    }
    let wide = r"\hat x".repeat(limits::NODES);
    assert_eq!(parse(wide.as_bytes()), Err(Error::LimitExceeded(Limit::Nodes)));
    // Each accent looks through the spaces for an operator, which counts as work.
    let mut spaces = r"\,".repeat(5000);
    for _ in 0..20 {
        spaces = format!(r"\hat{{{{{spaces}}}\,}}");
    }
    assert_eq!(parse(spaces.as_bytes()), Err(Error::LimitExceeded(Limit::Nodes)));
}

/// Every built-in reading of `input` with its language. Each is made of words, so nothing in it is a
/// character without a name.
fn named_everywhere(input: &str) {
    let node = parse(input.as_bytes()).unwrap();
    for language in Catalog::standard().languages() {
        let text = read(&node, language, Catalog::standard()).text;
        assert!(text.split([' ', '\'', '-']).all(|word| !word.is_empty() && word.chars().all(char::is_alphabetic)), "{input} in {language}: {text}");
        assert!(text.split(' ').count() > 2, "{input} in {language}: {text}");
    }
}

#[test]
fn every_accent_command_has_a_name_in_every_language() {
    // The commands of `latex/accents.rs`.
    for (command, name) in [
        ("hat", "hat"),
        ("check", "check"),
        ("tilde", "tilde"),
        ("acute", "acute"),
        ("grave", "grave"),
        ("dot", "dot"),
        ("ddot", "double dot"),
        ("breve", "breve"),
        ("bar", "bar"),
        ("vec", "vector"),
        ("mathring", "ring"),
        ("widehat", "hat"),
        ("widetilde", "tilde"),
        ("overline", "bar"),
        ("overrightarrow", "vector"),
        ("overleftarrow", "with left arrow above"),
        ("overleftrightarrow", "with left right arrow above"),
    ] {
        let input = format!("\\{command}{{AB}}");
        assert_eq!(spoken(&input), format!("A B {name}"), "{command}");
        named_everywhere(&input);
    }
    // A brace spans what is said to be one quantity.
    for (command, name) in [("overbrace", "top brace"), ("underbrace", "bottom brace")] {
        let input = format!("\\{command}{{AB}}");
        assert_eq!(spoken(&input), format!("quantity A B end quantity {name}"), "{command}");
        named_everywhere(&input);
    }
}

#[test]
fn common_symbol_commands_have_names_in_every_language() {
    for command in [
        "parallel", "perp", "bot", "top", "cong", "simeq", "ll", "gg", "mapsto", "longmapsto", "leftrightarrow",
        "longleftrightarrow", "uparrow", "downarrow", "emptyset", "varnothing", "setminus", "supset", "supseteq",
        "subsetneq", "oplus", "otimes", "circ", "bigcup", "bigcap", "bigoplus", "coprod", "iint", "iiint", "hbar",
        "ell", "Re", "Im", "aleph", "angle", "lfloor", "rfloor", "lceil", "rceil", "vdash", "models", "vDash",
        "therefore", "because", "dagger", "prec", "succ", "vdots", "ddots", "mid", "to", "longrightarrow",
        "longleftarrow", "Longrightarrow", "Longleftrightarrow", "implies", "iff",
    ] {
        named_everywhere(&format!("a \\{command} b"));
    }
}

#[test]
fn primes_and_degrees_are_read_as_latex_writes_them() {
    for (input, reading) in [
        ("f'", "f prime"),
        ("f_1'", "f prime sub 1"),
        ("f'_1", "f prime sub 1"),
        ("f_1''", "f prime prime sub 1"),
        ("f_1'''", "f prime prime prime sub 1"),
        ("f'^2", "f prime squared"),
        ("f_1'^2", "f prime sub 1 to the power of 2"),
        ("{f_1}'", "f prime sub 1"),
        ("{f'}_1", "f prime sub 1"),
        ("\\sum_i'^n", "the sum prime from i to n"),
        ("90^\\circ", "90 degrees"),
    ] {
        assert_eq!(spoken(input), reading, "{input}");
    }
}
