//! Holds each version of the interface to one set of declarations. A header's record, `header.abi`
//! beside its test, has the number of the interface and a hash of what the header declares.

use std::path::Path;

use math_motif_c::version::MML_ABI_VERSION;

const RAISE: &str = "raise MML_ABI_VERSION in src/capi/src/version.rs, then run from src/:\n\n\
    \x20   UPDATE_HEADER=1 cargo test --package math-motif-c --package math-motif-windows --test header\n\n\
    and write the new number in the bindings that state it:\n\n\
    \x20   src/bindings/apple/Sources/MathMotif/RustCore/RustCore.swift\n\
    \x20   src/bindings/android/src/main/kotlin/com/vocaro/mathmotif/Native.kt\n\
    \x20   src/bindings/windows/dotnet/MathMotif/Native.cs";
const RECORD: &str = "run from src/:\n\n\
    \x20   UPDATE_HEADER=1 cargo test --package math-motif-c --package math-motif-windows --test header";

/// What a C compiler reads of `header`: no comments, and one space for any run of them. The headers have
/// only `//` comments, and no string that holds one.
fn declarations(header: &str) -> String {
    header.lines().flat_map(|line| line.split("//").next().unwrap().split_whitespace()).collect::<Vec<_>>().join(" ")
}

/// FNV-1a.
fn hash(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}

/// What to do about `header` with the interface's `number`, where `record` is what was written of it: nothing,
/// write the record that is returned, or what the error says.
fn compare(record: &str, number: u32, header: &str) -> Result<Option<String>, &'static str> {
    let current = format!("{number} {:016x}\n", hash(&declarations(header)));
    if record == current {
        return Ok(None);
    }
    let mut parts = record.split_whitespace();
    let recorded: u32 = parts.next().and_then(|number| number.parse().ok()).unwrap_or(0);
    let is_same = parts.next() == current.split_whitespace().nth(1);
    if number > recorded || (number == recorded && is_same) { Ok(Some(current)) } else { Err(RAISE) }
}

/// Fails if `header` declares something else than `record` says that this version of the interface does.
pub fn check(header: &[u8], record: &Path) {
    let recorded = std::fs::read_to_string(record).unwrap_or_default();
    match compare(&recorded, MML_ABI_VERSION, std::str::from_utf8(header).unwrap()) {
        Ok(None) => {}
        Ok(Some(current)) if std::env::var_os("UPDATE_HEADER").is_some() => std::fs::write(record, current).unwrap(),
        Ok(Some(_)) => panic!("{} is not of interface version {MML_ABI_VERSION}: {RECORD}", record.display()),
        Err(instructions) => panic!("the header's declarations changed and the interface version, {MML_ABI_VERSION}, did not: {instructions}"),
    }
}

#[test]
fn a_change_of_the_declarations_needs_a_new_number() {
    let header = "// One.\nint one(void);\n";
    let record = compare("", 1, header).unwrap().unwrap();
    assert_eq!(compare(&record, 1, header), Ok(None));
    assert_eq!(compare(&record, 1, "// Another comment.\nint  one(void);  // One.\n"), Ok(None));
    let changed = "int one(int);\n";
    assert_eq!(compare(&record, 1, changed), Err(RAISE));
    let raised = compare(&record, 2, changed).unwrap().unwrap();
    assert_eq!(compare(&raised, 2, changed), Ok(None));
    assert_eq!(compare(&raised, 1, header), Err(RAISE));
}
