//! `include/mathml_motif.h` is what cbindgen makes of the sources. To write it again:
//!
//!     UPDATE_HEADER=1 cargo test --package mathml-motif-c --test header
//!
//! It checks the sources, which are the same for every platform, so it does not run on Android.
#![cfg(not(target_os = "android"))]

#[test]
fn the_header_is_current() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut builder = cbindgen::Builder::new().with_config(cbindgen::Config::from_file(root.join("cbindgen.toml")).unwrap());
    for name in ["common", "node", "font", "layout", "speech"] {
        builder = builder.with_src(root.join(format!("src/{name}.rs")));
    }
    let mut header = Vec::new();
    builder.generate().unwrap().write(&mut header);
    let path = root.join("include/mathml_motif.h");
    if std::env::var_os("UPDATE_HEADER").is_some() {
        std::fs::write(&path, &header).unwrap();
    }
    let current = std::fs::read(&path).unwrap_or_default();
    assert!(current == header, "run UPDATE_HEADER=1 cargo test --package mathml-motif-c --test header");
}
