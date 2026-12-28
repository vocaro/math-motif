//! `include/math_motif_windows.h` is what cbindgen makes of the sources, and `header.abi` records which
//! version of the interface it declares. To write both again, after raising the version if a declaration changed:
//!
//!     UPDATE_HEADER=1 cargo test --package math-motif-windows --test header
//!
//! It checks the sources, which are the same wherever they are read, so it runs on any system but
//! Android.
#![cfg(not(target_os = "android"))]

#[path = "../../../../capi/tests/abi/mod.rs"]
mod abi;

#[test]
fn the_header_is_current() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut builder = cbindgen::Builder::new().with_config(cbindgen::Config::from_file(root.join("cbindgen.toml")).unwrap());
    for name in ["font_cache", "parse", "draw"] {
        builder = builder.with_src(root.join(format!("src/{name}.rs")));
    }
    let mut header = Vec::new();
    builder.generate().unwrap().write(&mut header);
    let path = root.join("include/math_motif_windows.h");
    if std::env::var_os("UPDATE_HEADER").is_some() {
        std::fs::write(&path, &header).unwrap();
    }
    let current = std::fs::read(&path).unwrap_or_default();
    assert!(current == header, "run UPDATE_HEADER=1 cargo test --package math-motif-windows --test header");
    abi::check(&header, &root.join("tests/header.abi"));
}
