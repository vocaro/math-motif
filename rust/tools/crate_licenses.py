"""Writes doc/licenses/RUST-CRATES.txt: the license texts of the crates in the Rust core as apps link it.

    python3 rust/tools/crate_licenses.py

reads them from Cargo's copies of the crates. Run it from the repository root after a change to
rust/Cargo.lock.
"""
import json, pathlib, subprocess

OUTPUT = pathlib.Path("doc/licenses/RUST-CRATES.txt")
MANIFEST = ["--manifest-path", "rust/capi/Cargo.toml", "--no-default-features", "--features", "rust-graphemes,rust-bidi", "--locked"]
TARGET = "aarch64-apple-ios"

def cargo(*arguments):
    return subprocess.run(["cargo", *arguments], capture_output=True, text=True, check=True).stdout

linked = set()
for line in cargo("tree", *MANIFEST, "-e", "normal,no-proc-macro", "--target", TARGET, "--prefix", "none", "--format", "{p}").splitlines():
    name, version = line.split()[:2]
    linked.add((name, version.removeprefix("v")))
packages = [package for package in json.loads(cargo("metadata", *MANIFEST, "--filter-platform", TARGET, "--format-version", "1"))["packages"]
            if (package["name"], package["version"]) in linked and package["source"]]
parts = ["Rust crates in MathMLMotif's compiled core, with their licenses. Written by rust/tools/crate_licenses.py."]
for package in sorted(packages, key=lambda package: package["name"]):
    directory = pathlib.Path(package["manifest_path"]).parent
    texts = sorted(path for path in directory.iterdir() if path.is_file() and path.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "COPYRIGHT", "NOTICE", "UNLICENSE")))
    # Where a crate offers a choice, MIT is taken.
    if "OR" in package["license"] and "MIT" in package["license"]:
        texts = [path for path in texts if "MIT" in path.name.upper()] or texts
    parts.append(f"{'=' * 80}\n{package['name']} {package['version']} ({package['license']})\n{package['repository'] or ''}\n{'=' * 80}")
    if not texts:
        print(f"{package['name']}: no license file in the crate")
        parts.append("The crate has no license file. Authors: " + (", ".join(package["authors"]) or "not named"))
    parts += [path.read_text().strip() for path in texts]
OUTPUT.write_text("\n\n".join(parts) + "\n")
print(f"{OUTPUT}: {len(packages)} crates")
