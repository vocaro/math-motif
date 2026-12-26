//! What keeps a defect of the library, or a host's mistake, from being undefined behavior. Every function
//! that C calls, in this crate and in `src/bindings/windows/native`, has one `guard!` for its whole body, so
//! that no panic crosses into C: `src/panics.rs` shows what each returns from one. And no enum comes from a
//! host, which may have written any number. The sources and the headers are read as text, which holds the
//! files that this system does not compile to this too.
#![cfg(not(target_os = "android"))]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// `source` with a space for every byte of a comment, of a character and of what a string holds, so that
/// each bracket that is left is one of the code, where it was.
fn code(source: &str) -> String {
    let bytes = source.as_bytes();
    let mut code = bytes.to_vec();
    let mut index = 0;
    while index < bytes.len() {
        let rest = &bytes[index..];
        // What is blank, and where the scan goes on.
        let (blank, next) = if rest.starts_with(b"//") {
            let end = index + rest.iter().position(|&byte| byte == b'\n').unwrap_or(rest.len());
            (index..end, end)
        } else if rest.starts_with(b"/*") {
            // A block comment may hold others.
            let (mut depth, mut end) = (0, 0);
            while end < rest.len() {
                let (opens, closes) = (rest[end..].starts_with(b"/*"), rest[end..].starts_with(b"*/"));
                depth += i32::from(opens) - i32::from(closes);
                end += if opens || closes { 2 } else { 1 };
                if depth == 0 {
                    break;
                }
            }
            (index..index + end, index + end)
        } else if rest[0] == b'"' {
            // A raw string, `r#"…"#`, ends at a quote with its number signs, and has no escapes.
            let marks = bytes[..index].iter().rev().take_while(|&&byte| byte == b'#').count();
            let is_raw = index > marks && bytes[index - marks - 1] == b'r';
            let mut end = 1;
            while end < rest.len() && !(rest[end] == b'"' && (!is_raw || rest[end + 1..].iter().take(marks).filter(|&&byte| byte == b'#').count() == marks)) {
                end += if rest[end] == b'\\' && !is_raw { 2 } else { 1 };
            }
            (index + 1..index + end, index + end + 1)
        } else if rest[0] == b'\'' {
            // A character has its closing quote after an escape or after one character. A lifetime has none.
            let length = if rest.get(1) == Some(&b'\\') {
                rest.iter().skip(3).position(|&byte| byte == b'\'').map(|end| end + 4)
            } else {
                let width = source[index + 1..].chars().next().map_or(1, char::len_utf8);
                (rest.get(1 + width) == Some(&b'\'')).then_some(width + 2)
            };
            match length {
                Some(length) => (index..index + length, index + length),
                None => (index..index, index + 1),
            }
        } else {
            (index..index, index + 1)
        };
        code[blank].fill(b' ');
        index = next;
    }
    String::from_utf8(code).expect("only whole characters are blank")
}

/// Where the bracket at `open` of `code` closes.
fn closing(code: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (index, byte) in code.bytes().enumerate().skip(open) {
        match byte {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}

fn is_of_a_name(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

/// The functions that `source` defines with a calling convention that is not Rust's: the name of each, and
/// the code between its braces. A type of such a function has no name, and a declaration has no body.
fn foreign_functions(source: &str) -> Vec<(String, String)> {
    let code = code(source);
    let mut functions = Vec::new();
    let mut start = 0;
    while let Some(found) = code[start..].find("extern") {
        let word = start + found;
        start = word + "extern".len();
        if code[..word].ends_with(is_of_a_name) {
            continue;
        }
        // The convention, where one is named: `code` has left the quotes of `"C"`.
        let mut after = code[start..].trim_start();
        if let Some(convention) = after.strip_prefix('"') {
            after = convention.trim_start().strip_prefix('"').expect("a calling convention is a short string").trim_start();
        }
        let Some(after) = after.strip_prefix("fn").filter(|after| after.starts_with(char::is_whitespace)) else { continue };
        let after = after.trim_start();
        let name: String = after.chars().take_while(|&character| is_of_a_name(character)).collect();
        let parameters = code.len() - after.len() + after.find('(').expect("a function has parameters");
        // What it returns may have brackets of its own, as `[u8; 4]` has, before the body's brace.
        let mut end = closing(&code, parameters).expect("the parameters end");
        let body = loop {
            end += 1 + code[end + 1..].find(['(', '[', '{', ';']).expect("a function has a body or ends");
            match code.as_bytes()[end] {
                b'{' => break Some(end),
                b';' => break None,
                _ => end = closing(&code, end).expect("a type ends"),
            }
        };
        if let Some(open) = body {
            let close = closing(&code, open).expect("the body ends");
            functions.push((name, code[open + 1..close].to_string()));
        }
    }
    functions
}

/// Whether `body`, the code between a function's braces, is one `guard!` and nothing else.
fn is_guarded(body: &str) -> bool {
    let body = body.trim();
    body.starts_with("guard!(") && closing(body, "guard!".len()) == Some(body.len() - 1)
}

#[test]
fn the_scan_reads_rust() {
    let source = r##"
        //! Not a function: extern "C" fn in_a_comment() { }
        use std::ffi::c_void;

        unsafe extern "C" {
            fn declared(context: *mut c_void) -> [u8; 4];
        }

        type Visit = unsafe extern "C" fn(context: *mut c_void);
        fn rust(visit: Option<unsafe extern "C" fn(*mut c_void)>, text: &str) -> &'static str { "extern \"C\" fn in_a_string() {" }

        /// Guarded.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn whole(text: *const u8, pair: [u8; 2]) -> [u8; 2] {
            // A comment with a brace } and a parenthesis ).
            guard!([0; 2], {
                let (open, quote, lifetime): (char, char, &'static str) = ('{', '\'', r#"a "raw" ) string"#);
                if text.is_null() {
                    return pair; /* a block } comment /* in another */ ) */
                }
                [b')', b'\\']
            })
        }

        pub extern "system" fn bare(count: usize) -> usize {
            count + 1
        }

        extern fn before(count: usize) -> usize {
            let more = count + 1;
            guard!(0, more)
        }

        pub(crate) unsafe extern "C" fn after(count: usize) -> usize {
            guard!(0, count + 1) + 1
        }

        pub unsafe extern "C" fn twice() {
            guard!((), ());
            guard!((), ())
        }

        pub unsafe extern "C" fn outer() {
            guard!((), {
                unsafe extern "C" fn inner_bare() {}
                extern "C" fn inner_whole() {
                    guard!((), ())
                }
            })
        }
    "##;
    let functions = foreign_functions(source);
    let found: Vec<(&str, bool)> = functions.iter().map(|(name, body)| (name.as_str(), is_guarded(body))).collect();
    let expected =
        [("whole", true), ("bare", false), ("before", false), ("after", false), ("twice", false), ("outer", true), ("inner_bare", false), ("inner_whole", true)];
    assert_eq!(found, expected);
}

/// The Rust files of `directory` and of the directories in it.
fn sources(directory: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(directory).unwrap_or_else(|error| panic!("{}: {error}", directory.display())) {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(sources(&path));
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

fn workspace() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("the workspace")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// The functions that `header` declares, by the start of this interface's names.
fn declared(header: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for line in header.lines() {
        let declaration = line.split("//").next().unwrap();
        for (start, _) in declaration.match_indices("mml") {
            let name: String = declaration[start..].chars().take_while(|&character| is_of_a_name(character)).collect();
            if !declaration[..start].ends_with(is_of_a_name) && declaration[start + name.len()..].starts_with('(') {
                names.insert(name);
            }
        }
    }
    names
}

/// What `header` has an `enum` for that a host supplies: a parameter of a function, a field of a
/// structure, or what a host's function returns. What the library returns, writes or passes to a host's
/// function is its own to choose.
fn enums_of_a_host(header: &str) -> Vec<String> {
    let code: Vec<&str> = header.lines().map(|line| line.split("//").next().unwrap()).collect();
    let code = code.join("\n");
    // The parts of `list` between `separator`s that are in no brackets.
    let parts = |list: &str, separator: char| {
        let (mut parts, mut part, mut depth) = (Vec::new(), String::new(), 0);
        for character in list.chars() {
            depth += i32::from(character == '(') - i32::from(character == ')');
            if character == separator && depth == 0 {
                parts.push(std::mem::take(&mut part));
            } else {
                part.push(character);
            }
        }
        parts.push(part);
        parts
    };
    let is_enum = |declaration: &str| declaration.trim_start().starts_with("enum ");
    let mut found = Vec::new();
    for definition in code.split("typedef ").skip(1) {
        let Some((name, body)) = definition.split_once(" {") else { continue };
        let Some(name) = name.strip_prefix("struct ").or_else(|| name.strip_prefix("union ")).filter(|name| name.chars().all(is_of_a_name)) else { continue };
        let body = body.split('}').next().unwrap();
        found.extend(parts(body, ';').into_iter().filter(|field| is_enum(field)).map(|field| format!("{name}: {}", field.trim())));
    }
    for name in declared(header) {
        let start = code.find(&format!("{name}(")).expect("a declared function") + name.len();
        let end = closing(&code, start).expect("the parameters end");
        found.extend(parts(&code[start + 1..end], ',').into_iter().filter(|parameter| is_enum(parameter)).map(|parameter| format!("{name}: {}", parameter.trim())));
    }
    found
}

#[test]
fn no_enum_comes_from_a_host() {
    let invented = "
        typedef struct Filled {
            enum Kind kind; // Written by either.
            void (*tell)(void *context, enum Kind kind);
            enum Kind (*ask)(void *context);
            uint32_t number;
        } Filled;
        enum Kind mml_returns(const struct Filled *filled, uint32_t number);
        void mml_takes(void (*visit)(enum Kind kind),
                       enum Kind kind);
    ";
    assert_eq!(enums_of_a_host(invented), ["Filled: enum Kind kind", "Filled: enum Kind (*ask)(void *context)", "mml_takes: enum Kind kind"]);

    // A command, which only the library writes, says by its kind which content it has.
    assert_eq!(enums_of_a_host(&read(&workspace().join("capi/include/math_motif.h"))), ["MMLCommand: enum MMLCommandKind kind"]);
    assert_eq!(enums_of_a_host(&read(&workspace().join("bindings/windows/native/include/math_motif_windows.h"))), [""; 0]);
}

/// The files that are compiled only for the crate's own tests, and call back as a host does.
const TESTS: [&str; 1] = ["capi/src/panics.rs"];

#[test]
fn every_function_that_c_calls_is_guarded() {
    let mut found = BTreeSet::new();
    let mut bare = Vec::new();
    for directory in ["capi/src", "bindings/windows/native/src"] {
        for path in sources(&workspace().join(directory)) {
            let relative = path.strip_prefix(workspace()).unwrap().to_string_lossy().replace('\\', "/");
            let source = read(&path);
            // One guard, this crate's, is what the functions of both have.
            assert_eq!(source.contains("macro_rules! guard"), relative == "capi/src/common.rs", "{relative}");
            if TESTS.contains(&relative.as_str()) {
                continue;
            }
            for (name, body) in foreign_functions(&source) {
                if !is_guarded(&body) {
                    bare.push(format!("{name} in src/{relative}"));
                }
                assert!(found.insert(name.clone()), "two functions are named {name}");
            }
        }
    }
    assert!(bare.is_empty(), "the whole body of a function that C calls is `guard!(…)`, in src/capi/src/common.rs. These have something else:\n  {}", bare.join("\n  "));

    // The scan saw every function that the headers declare, those that only Android has, and the callbacks.
    let mut expected = declared(&read(&workspace().join("capi/include/math_motif.h")));
    let windows = declared(&read(&workspace().join("bindings/windows/native/include/math_motif_windows.h")));
    assert!(expected.len() > 50 && windows.len() == 7, "{expected:?} {windows:?}");
    expected.extend(windows);
    expected.extend(["mml_markup_decode", "mml_tree_bytes", "mml_layout_bytes", "add_elements", "measure_ink", "read_outline", "release_kept", "source_face_for", "source_face_named", "source_release"].map(String::from));
    let missed: Vec<_> = expected.difference(&found).collect();
    assert!(missed.is_empty(), "the scan did not find {missed:?}");
    let exported: Vec<_> = found.iter().filter(|name| name.starts_with("mml") && !expected.contains(*name)).collect();
    assert!(exported.is_empty(), "no header declares {exported:?}");
}

#[test]
fn every_function_of_the_header_has_a_test_of_its_panic() {
    let tests = code(&read(&workspace().join("capi/src/panics.rs")));
    for name in declared(&read(&workspace().join("capi/include/math_motif.h"))) {
        assert!(tests.contains(&format!("tripped!({name}(")), "src/capi/src/panics.rs has no `tripped!({name}(…))`");
    }
    let library = read(&workspace().join("capi/src/lib.rs"));
    assert!(library.replace("\r\n", "\n").contains("#[cfg(test)]\nmod panics;"), "src/capi/src/panics.rs is for the tests only");
}

/// With `panic = "abort"` the guard would catch nothing. Cargo's own default is no statement of it.
#[test]
fn a_release_build_unwinds() {
    let manifest = read(&workspace().join("Cargo.toml"));
    let profile = manifest.split("[profile.release]").nth(1).expect("a release profile");
    let profile = profile.split("\n[").next().unwrap();
    assert!(profile.lines().any(|line| line.trim() == r#"panic = "unwind""#), "src/Cargo.toml: [profile.release] states panic = \"unwind\"");
    assert_eq!(manifest.lines().filter(|line| line.trim_start().starts_with("panic")).count(), 1, "src/Cargo.toml: no other profile sets `panic`");
}
