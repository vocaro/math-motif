//! The operator dictionary, against the Swift engine's table (`tests/fixtures/swift-engine/swift-operator-dictionary.json`;
//! see doc/developer-guide.md#rust-core). Every difference is listed in
//! `REVIEWED` with its reason; MathML Core's values are taken where it lists the operator.

use math_motif::internals::operator::{self, BreakClass, Entry, Flags, Form};
use serde_json::Value;

fn form(name: &str) -> Form {
    match name {
        "prefix" => Form::Prefix,
        "infix" => Form::Infix,
        "postfix" => Form::Postfix,
        other => panic!("form {other}"),
    }
}

fn break_class(name: &str) -> BreakClass {
    match name {
        "none" => BreakClass::None,
        "relation" => BreakClass::Relation,
        "separator" => BreakClass::Separator,
        "additive" => BreakClass::Additive,
        "multiplicative" => BreakClass::Multiplicative,
        "glue" => BreakClass::Glue,
        other => panic!("break class {other}"),
    }
}

fn swift() -> Value {
    serde_json::from_str(include_str!("../../../tests/fixtures/swift-engine/swift-operator-dictionary.json")).unwrap()
}

fn swift_entry(value: &Value) -> (String, Form, Entry) {
    let mut flags = Flags::NONE;
    for name in value["flags"].as_array().unwrap() {
        let bit = [Flags::STRETCHY, Flags::SYMMETRIC, Flags::FENCE, Flags::SEPARATOR, Flags::LARGEOP, Flags::MOVABLELIMITS, Flags::ACCENT]
            .into_iter()
            .find(|flag| flag.names().next() == name.as_str())
            .unwrap();
        flags.insert(bit);
    }
    let entry = Entry {
        lspace: value["lspace"].as_u64().unwrap() as u8,
        rspace: value["rspace"].as_u64().unwrap() as u8,
        flags,
        break_class: break_class(value["breakClass"].as_str().unwrap()),
    };
    (value["text"].as_str().unwrap().to_string(), form(value["form"].as_str().unwrap()), entry)
}

const PRODUCT: &str = "Core spaces a product with thin spaces (3/18 em), and only a sum with medium ones";
const TRIANGLE: &str = "Core spaces the normal-subgroup triangles as relations; they still break as products";
const PUNCTUATION: &str = "Core: '∶' (ratio) is a sum, still breaking as a relation, and '.' a thin-spaced product";
const BAR: &str = "Core: a '|' between operands is spaced as a relation; it stretches all the same, and as an opening or closing fence it is unchanged";
const PREFIX: &str = "Core puts a thin space before ∂ and the radical signs";
const STRETCH: &str = "Core: the breves do not stretch, and the corner arrows ↰↱↲↳ do";

/// Where the Rust dictionary differs from the Swift table: (text, form, reason).
const REVIEWED: &[(&str, Form, &str)] = &[
    ("*", Form::Infix, PRODUCT),
    ("\u{B7}", Form::Infix, PRODUCT),
    ("\u{D7}", Form::Infix, PRODUCT),
    ("\u{2217}", Form::Infix, PRODUCT),
    ("\u{2218}", Form::Infix, PRODUCT),
    ("\u{2219}", Form::Infix, PRODUCT),
    ("\u{2240}", Form::Infix, PRODUCT),
    ("\u{2297}", Form::Infix, PRODUCT),
    ("\u{2299}", Form::Infix, PRODUCT),
    ("\u{229A}", Form::Infix, PRODUCT),
    ("\u{229B}", Form::Infix, PRODUCT),
    ("\u{22A0}", Form::Infix, PRODUCT),
    ("\u{22A1}", Form::Infix, PRODUCT),
    ("\u{22C4}", Form::Infix, PRODUCT),
    ("\u{22C5}", Form::Infix, PRODUCT),
    ("\u{22C6}", Form::Infix, PRODUCT),
    ("\u{22CB}", Form::Infix, PRODUCT),
    ("\u{22CC}", Form::Infix, PRODUCT),
    ("\u{2A2F}", Form::Infix, PRODUCT),
    ("\u{2A3F}", Form::Infix, PRODUCT),
    ("\u{22B2}", Form::Infix, TRIANGLE),
    ("\u{22B3}", Form::Infix, TRIANGLE),
    ("\u{22B4}", Form::Infix, TRIANGLE),
    ("\u{22B5}", Form::Infix, TRIANGLE),
    ("\u{2236}", Form::Infix, PUNCTUATION),
    (".", Form::Infix, PUNCTUATION),
    ("|", Form::Infix, BAR),
    ("\u{2202}", Form::Prefix, PREFIX),
    ("\u{221A}", Form::Prefix, PREFIX),
    ("\u{221B}", Form::Prefix, PREFIX),
    ("\u{221C}", Form::Prefix, PREFIX),
    ("\u{2D8}", Form::Postfix, STRETCH),
    ("\u{311}", Form::Postfix, STRETCH),
    ("\u{21B0}", Form::Infix, STRETCH),
    ("\u{21B1}", Form::Infix, STRETCH),
    ("\u{21B2}", Form::Infix, STRETCH),
    ("\u{21B3}", Form::Infix, STRETCH),
];

#[test]
fn differences_from_the_swift_table_are_reviewed() {
    let mut unreviewed = Vec::new();
    let mut reviewed_seen = Vec::new();
    for value in swift()["entries"].as_array().unwrap() {
        let (text, form, expected) = swift_entry(value);
        let actual = operator::entry(&text, form);
        assert_eq!(operator::listed_form(&text, form), Some(form), "{text:?} {form:?} is no longer listed");
        if actual == expected {
            continue;
        }
        match REVIEWED.iter().find(|&&(listed, listed_form, _)| listed == text && listed_form == form) {
            Some(review) => reviewed_seen.push(*review),
            None => unreviewed.push(format!("{text:?} {form:?}: Swift {expected:?}, Rust {actual:?}")),
        }
    }
    assert!(unreviewed.is_empty(), "{} unreviewed differences:\n{}", unreviewed.len(), unreviewed.join("\n"));
    let stale: Vec<_> = REVIEWED.iter().filter(|review| !reviewed_seen.contains(review)).collect();
    assert!(stale.is_empty(), "reviewed differences that no longer differ: {stale:?}");
}

#[test]
fn stretch_axis_matches_the_swift_engine_but_for_the_breves() {
    let swift = swift();
    for character in swift["horizontal"].as_str().unwrap().chars() {
        let text = character.to_string();
        assert_eq!(operator::is_horizontal(&text), !"\u{2D8}\u{311}".contains(character), "{text:?}");
    }
    // Core adds the long and harpoon arrows; vertical arrows and fences stay on the block axis.
    for text in ["\u{27F6}", "\u{21C0}", "\u{2192}", "\u{23DE}", "\u{303}"] {
        assert!(operator::is_horizontal(text), "{text:?}");
    }
    for text in ["\u{2191}", "(", "\u{2211}", "\u{2192}\u{2192}", ""] {
        assert!(!operator::is_horizontal(text), "{text:?}");
    }
}

#[test]
fn forms_fall_back_as_the_swift_engine_does() {
    // "(" is listed only as a prefix: in the middle of a row it is still an opening fence.
    assert_eq!(operator::listed_form("(", Form::Infix), Some(Form::Prefix));
    assert!(operator::entry("(", Form::Infix).flags.contains(Flags::FENCE));
    // "=" is listed only as infix, so a leading "=" is still a relation.
    assert_eq!(operator::listed_form("=", Form::Prefix), Some(Form::Infix));
    assert_eq!(operator::entry("=", Form::Prefix).break_class, BreakClass::Relation);
    // A minus has its own prefix form, unspaced.
    assert_eq!((operator::entry("\u{2212}", Form::Prefix).lspace, operator::entry("\u{2212}", Form::Prefix).rspace), (0, 0));
    assert_eq!(operator::entry("\u{2212}", Form::Infix).break_class, BreakClass::Additive);
    // Not listed: thick spaces, and a relation's break only in infix form.
    assert_eq!(operator::listed_form("foo", Form::Infix), None);
    assert_eq!(operator::entry("foo", Form::Infix), operator::UNKNOWN);
    assert_eq!(operator::entry("foo", Form::Prefix).break_class, BreakClass::None);
    assert_eq!(operator::entry("foo", Form::Prefix).lspace, 5);
}

#[test]
fn core_entries_and_overlay_additions() {
    let all: Vec<_> = operator::entries().collect();
    assert_eq!(all.len(), 1177 + 56);
    // Core's two-character operators.
    assert_eq!(operator::entry("->", Form::Infix).break_class, BreakClass::Relation);
    assert_eq!(operator::listed_form("++", Form::Postfix), Some(Form::Postfix));
    // Core-only operators take a break class from their spacing.
    let union = operator::entry("\u{2A41}", Form::Infix);
    assert_eq!((union.lspace, union.break_class), (4, BreakClass::Additive));
    // Large operators, fences, separators and accents.
    let sum = operator::entry("\u{2211}", Form::Prefix);
    assert!(sum.flags.contains(Flags::LARGEOP | Flags::MOVABLELIMITS | Flags::SYMMETRIC));
    assert!(!operator::entry("\u{222B}", Form::Prefix).flags.contains(Flags::MOVABLELIMITS));
    assert!(operator::entry(")", Form::Postfix).flags.contains(Flags::STRETCHY | Flags::SYMMETRIC | Flags::FENCE));
    let comma = operator::entry(",", Form::Infix);
    assert_eq!((comma.lspace, comma.rspace, comma.break_class), (0, 3, BreakClass::Separator));
    assert!(comma.flags.contains(Flags::SEPARATOR));
    assert!(operator::entry("^", Form::Postfix).flags.contains(Flags::ACCENT | Flags::STRETCHY));
    assert!(operator::entry("\u{A8}", Form::Postfix).flags.contains(Flags::ACCENT));
    assert!(!operator::entry("!", Form::Postfix).flags.contains(Flags::ACCENT));
    // Function names, and the invisible operators' break rules.
    assert_eq!(operator::entry("lim", Form::Prefix).flags, Flags::MOVABLELIMITS);
    assert_eq!(operator::entry("\u{2061}", Form::Infix).break_class, BreakClass::Glue);
    assert_eq!(operator::entry("\u{2062}", Form::Infix).break_class, BreakClass::Multiplicative);
}

#[test]
fn the_generated_table_has_every_core_row() {
    // The generator's output is checked in; regenerate with tools/rust/operator_dictionary.py.
    let source = include_str!("../src/operator/core.rs");
    assert!(source.starts_with("// Generated by tools/rust/operator_dictionary.py from w3c/mathml-core"));
    let rows = source.lines().filter(|line| line.starts_with("    (\"")).count();
    assert_eq!(rows, 1177);
}
