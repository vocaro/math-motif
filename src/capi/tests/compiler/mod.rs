//! The system's C compiler, for the tests that build what a host builds. Android has none.
#![allow(dead_code)]

use std::process::{Command, Output};

pub fn run(command: &mut Command) -> Output {
    command.output().unwrap_or_else(|error| panic!("{command:?}: {error}"))
}

/// What `command` writes, which must succeed.
pub fn succeed(command: &mut Command) -> String {
    let output = run(command);
    assert!(output.status.success(), "{command:?}\n{}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout).unwrap()
}

/// MSVC's `cl`, with the environment Visual Studio gives it, for the target these tests are built for.
#[cfg(windows)]
pub fn cl() -> Command {
    let target = format!("{}-pc-windows-msvc", std::env::consts::ARCH);
    let mut command = cc::windows_registry::find(&target, "cl.exe").unwrap_or_else(|| panic!("no cl.exe for {target}"));
    command.args(["/nologo", "/W4", "/WX"]);
    command
}
