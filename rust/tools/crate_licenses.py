"""Writes doc/licenses/RUST-CRATES.txt: the license texts of the crates in the Rust core as apps link it.

    python3 rust/tools/crate_licenses.py

reads them from Cargo's copies of the crates. Run it from the repository root after a change to
rust/Cargo.lock.
"""
import argparse, json, pathlib, subprocess

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--manifest", type=pathlib.Path, default=pathlib.Path("rust/capi/Cargo.toml"))
parser.add_argument("--target", default="aarch64-apple-ios")
parser.add_argument("--features", action="append", help="Cargo features for the distributed build; may be repeated")
parser.add_argument("--output", type=pathlib.Path, default=pathlib.Path("doc/licenses/RUST-CRATES.txt"))
args = parser.parse_args()
OUTPUT = args.output
MANIFEST = ["--manifest-path", str(args.manifest), "--no-default-features", "--locked"]
for feature in args.features or ["encodings,rust-graphemes,rust-bidi,rust-xml"]:
    MANIFEST.extend(("--features", feature))
TARGET = args.target

def cargo(*arguments):
    return subprocess.run(["cargo", *arguments], capture_output=True, encoding="utf-8", check=True).stdout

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
    parts += [path.read_text(encoding="utf-8").strip() for path in texts]
OUTPUT.write_text("\n\n".join(parts) + "\n", encoding="utf-8")
print(f"{OUTPUT}: {len(packages)} crates")
