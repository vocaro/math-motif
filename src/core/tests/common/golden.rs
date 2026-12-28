//! The golden files in `tests/fixtures/golden`, which hold what the core lays out, reads and says of
//! operators. A test compares the core with them, and writes them instead where `UPDATE_GOLDENS` is
//! set. See doc/developer-guide.md#golden-files.

use std::path::PathBuf;

use serde_json::Value;

/// How to write the golden files again.
pub const UPDATE: &str = "UPDATE_GOLDENS=1 cargo test --manifest-path src/Cargo.toml --locked --package math-motif --test layout --test speech --test operators golden";

/// Whether the golden files are to be written.
pub fn updating() -> bool {
    std::env::var_os("UPDATE_GOLDENS").is_some()
}

fn path(name: &str) -> PathBuf {
    super::repository().join("tests/fixtures/golden").join(name)
}

/// The text of the golden file `name`.
pub fn read(name: &str) -> String {
    std::fs::read_to_string(path(name)).unwrap_or_else(|error| panic!("{name}: {error}"))
}

/// Writes the golden file `name`.
pub fn write(name: &str, text: &str) {
    std::fs::write(path(name), text).unwrap();
}

/// Fails with `differences` from the golden file `name`, if there are any.
#[track_caller]
pub fn review(name: &str, differences: &[String]) {
    assert!(
        differences.is_empty(),
        "{} differences from tests/fixtures/golden/{name}:\n{}\n\nIf the change is deliberate, write the file again and review its diff:\n\n    {UPDATE}\n",
        differences.len(),
        differences.join("\n")
    );
}

/// `number` to three decimals, as a golden file has it.
pub fn rounded(number: f64) -> Value {
    let number = (number * 1000.0).round() / 1000.0;
    if number.fract() == 0.0 { Value::from(number as i64) } else { Value::from(number) }
}

/// Adds to `found` where `actual` is not `expected`, with numbers further apart than `tolerance`.
/// `at` says where in the file the two are.
pub fn compare(at: &str, actual: &Value, expected: &Value, tolerance: f64, found: &mut Vec<String>) {
    match (actual, expected) {
        (Value::Number(a), Value::Number(b)) if (a.as_f64().unwrap() - b.as_f64().unwrap()).abs() <= tolerance => {}
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (index, (a, b)) in a.iter().zip(b).enumerate() {
                compare(&format!("{at} {index}"), a, b, tolerance, found);
            }
        }
        (Value::Object(a), Value::Object(b)) if a.keys().eq(b.keys()) => {
            for (key, a) in a {
                compare(&format!("{at} {key}"), a, &b[key], tolerance, found);
            }
        }
        _ if actual == expected => {}
        _ => found.push(format!("{at}: {actual}, not {expected}")),
    }
}
