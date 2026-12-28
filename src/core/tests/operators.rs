//! The operator dictionary: every entry as `tests/fixtures/golden/operator-dictionary.json` has it (see
//! doc/developer-guide.md#golden-files), and how an operator finds its entry.

use math_motif::internals::operator::{self, BreakClass, Flags, Form};
use serde_json::{Value, json};

mod common;

/// Every entry as text, one to a line, in the order of their operators.
fn dictionary() -> String {
    let entries = operator::entries().map(|(text, form, entry)| {
        let member = |name: &str, value: Value| format!("\"{name}\": {value}");
        let members = [
            member("text", json!(text)),
            member("form", json!(format!("{form:?}").to_lowercase())),
            member("lspace", json!(entry.lspace)),
            member("rspace", json!(entry.rspace)),
            member("flags", json!(entry.flags.names().collect::<Vec<_>>())),
            member("breakClass", json!(format!("{:?}", entry.break_class).to_lowercase())),
            member("horizontal", json!(operator::is_horizontal(text))),
        ];
        format!(" {{{}}}", members.join(", "))
    });
    format!("[\n{}\n]\n", entries.collect::<Vec<_>>().join(",\n"))
}

#[test]
fn the_dictionary_matches_the_golden_file() {
    use common::golden;
    const FILE: &str = "operator-dictionary.json";
    let actual = dictionary();
    if golden::updating() {
        golden::write(FILE, &actual);
        return;
    }
    // By operator and form, so that an entry that is new or gone is one difference.
    let entries = |text: &str| -> std::collections::BTreeMap<String, Value> {
        let entries: Vec<Value> = serde_json::from_str(text).unwrap();
        entries.into_iter().map(|entry| (format!("{} {}", entry["text"], entry["form"]), entry)).collect()
    };
    let (actual, expected) = (entries(&actual), entries(&golden::read(FILE)));
    let names: std::collections::BTreeSet<_> = actual.keys().chain(expected.keys()).collect();
    let mut differences = Vec::new();
    for name in names {
        golden::compare(name, actual.get(name).unwrap_or(&Value::Null), expected.get(name).unwrap_or(&Value::Null), 0.0, &mut differences);
    }
    golden::review(FILE, &differences);
}

#[test]
fn arrows_and_accents_stretch_along_the_line() {
    for text in ["\u{27F6}", "\u{21C0}", "\u{2192}", "\u{23DE}", "\u{303}"] {
        assert!(operator::is_horizontal(text), "{text:?}");
    }
    // The breves do not stretch, and vertical arrows and fences do so on the block axis.
    for text in ["\u{2D8}", "\u{311}", "\u{2191}", "(", "\u{2211}", "\u{2192}\u{2192}", ""] {
        assert!(!operator::is_horizontal(text), "{text:?}");
    }
}

#[test]
fn forms_fall_back_to_a_listed_form() {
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
