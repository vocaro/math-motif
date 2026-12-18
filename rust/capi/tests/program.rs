//! `examples/describe.c` built by the system's C compiler against the header and the dynamic library,
//! as a host builds it. The header also has to read as C++. Not on Android, which has no C compiler,
//! nor on Windows, where MSVC's `cl` takes none of these options and links an import library rather
//! than the DLL: the header is the same there, and `header.rs` checks it against the sources.
#![cfg(all(unix, not(target_os = "android")))]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

fn run(command: &mut Command) -> Output {
    command.output().unwrap_or_else(|error| panic!("{command:?}: {error}"))
}

fn succeed(command: &mut Command) -> String {
    let output = run(command);
    assert!(output.status.success(), "{command:?}\n{}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout).unwrap()
}

/// Where Cargo put the dynamic library for this test: beside it, or, in the newer layout of the build
/// directory, in the `out` of another of the package's units. The newest is this build's.
fn library_directory() -> PathBuf {
    let name = format!("{}mathml_motif_c{}", std::env::consts::DLL_PREFIX, std::env::consts::DLL_SUFFIX);
    let beside: PathBuf = std::env::current_exe().unwrap().parent().unwrap().into();
    let units = beside.ancestors().nth(2).and_then(|package| package.read_dir().ok()).into_iter().flatten().flatten().map(|unit| unit.path().join("out"));
    let built = |directory: &PathBuf| directory.join(&name).metadata().and_then(|file| file.modified()).ok();
    let found = std::iter::once(beside.clone()).chain(units).filter_map(|directory| Some((built(&directory)?, directory)));
    found.max().unwrap_or_else(|| panic!("no {name} near {}", beside.display())).1
}

#[test]
fn the_header_reads_as_c_and_cpp() {
    for (compiler, language, standard) in [("cc", "c", "c99"), ("cc", "c", "c17"), ("c++", "c++", "c++11")] {
        let mut command = Command::new(compiler);
        command.args(["-x", language, &format!("-std={standard}"), "-Wall", "-Wextra", "-pedantic", "-Werror", "-fsyntax-only"]);
        succeed(command.arg(Path::new(ROOT).join("tests/header_only.h")));
    }
}

#[test]
fn a_c_program_uses_the_library() {
    let libraries = library_directory();
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let program = directory.join("describe");
    let mut compile = Command::new("cc");
    compile.args(["-std=c99", "-Wall", "-Wextra", "-pedantic", "-Werror", "-I"]).arg(Path::new(ROOT).join("include"));
    compile.arg(Path::new(ROOT).join("examples/describe.c")).arg("-L").arg(&libraries).args(["-lmathml_motif_c", "-lm"]);
    succeed(compile.arg(format!("-Wl,-rpath,{}", libraries.display())).arg("-o").arg(&program));

    let font = Path::new(ROOT).join("../../Tests/MathMLMotifTests/ExternalFixtures/fonts/MathMLBidiTest.ttf");
    let formula = "<math><mi>A</mi><mo>=</mo><mfrac><mn>1</mn><mn>2</mn></mfrac><mo linebreak='newline'>+</mo><mi>B</mi></math>";
    let said = succeed(Command::new(&program).arg(&font).arg(formula));
    assert_eq!(said.matches("row at (").count(), 2, "{said}");
    assert!(said.contains("glyphs of face ") && said.contains("rectangle at ("), "{said}");
    assert!(said.contains("\"A equals 1 over 2 plus B\""), "{said}");

    let refused = run(Command::new(&program).arg(&font).arg("<math><mi>x</math>"));
    assert_eq!(refused.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&refused.stderr).starts_with("error 3: "));
}
