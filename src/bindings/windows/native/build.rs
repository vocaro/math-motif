//! Gives `math_motif_windows.dll` the version resource that Windows shows in the file's properties. Its
//! version is the crate's, which `scripts/release.py` sets. The C# tests read it back from the DLL.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-env-changed=RC_PATH");
    let target = |name: &str| std::env::var(format!("CARGO_CFG_TARGET_{name}")).unwrap_or_default();
    if target("OS") != "windows" || target("ENV") != "msvc" {
        return;
    }
    // Another system checks the crate for Windows without linking it, which needs no resource compiler.
    // One that has llvm-rc makes the resource too when RC_PATH names it.
    if !cfg!(windows) && std::env::var_os("RC_PATH").is_none() {
        return;
    }
    // The file and product versions are CARGO_PKG_VERSION unless they are set.
    winresource::WindowsResource::new()
        .set_language(0x0409)
        .set_version_info(winresource::VersionInfo::FILETYPE, 2) // VFT_DLL
        .set("ProductName", "Math Motif")
        .set("FileDescription", "Math Motif for Windows")
        .set("CompanyName", "Vocaro Technologies LLC")
        .set("LegalCopyright", "Copyright (c) 2026 Vocaro Technologies LLC") // As in LICENSE, which the test compares.
        .set("InternalName", "math_motif_windows")
        .set("OriginalFilename", "math_motif_windows.dll")
        .compile()
        .expect("the resource compiler of the Windows SDK makes the version resource");
}
