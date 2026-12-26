"""Writes doc/licenses/RUST-CRATES.txt: the license texts of the crates in the Rust core as apps link it.

    python3 tools/rust/crate_licenses.py
        reads them from Cargo's copies of the crates. Run it from the repository root after a change to
        src/Cargo.lock.
    python3 tools/rust/crate_licenses.py --check
        writes nothing, and fails if the file differs from what would be written. It runs Cargo offline, so
        Cargo must have the crates already, as after `scripts/build-rust-core.sh --setup`.

CARGO names the cargo to run, if it is not the one in PATH.
"""
import json, os, pathlib, subprocess

import generated_file

# The features of the report in the repository: every crate that a distributed core can link.
FEATURES = "encodings,rust-graphemes,rust-bidi,rust-xml"

def cargo(*arguments):
    command = [os.environ.get("CARGO", "cargo"), *arguments]
    try:
        return subprocess.run(command, capture_output=True, encoding="utf-8", check=True).stdout
    except FileNotFoundError:
        raise generated_file.Unavailable(f"{command[0]} is not installed, or is not in PATH; CARGO may name another")
    except subprocess.CalledProcessError as error:
        raise generated_file.Unavailable(f"`{' '.join(command)}` exited {error.returncode}:\n{error.stderr.rstrip()}")

def generate(manifest, target, features, offline):
    """The report's text, with the number of its crates."""
    selection = ["--manifest-path", str(manifest), "--no-default-features", "--locked", *(["--offline"] if offline else [])]
    for feature in features:
        selection.extend(("--features", feature))
    linked = set()
    for line in cargo("tree", *selection, "-e", "normal,no-proc-macro", "--target", target, "--prefix", "none", "--format", "{p}").splitlines():
        name, version = line.split()[:2]
        linked.add((name, version.removeprefix("v")))
    packages = [package for package in json.loads(cargo("metadata", *selection, "--filter-platform", target, "--format-version", "1"))["packages"]
                if (package["name"], package["version"]) in linked and package["source"]]
    parts = ["Rust crates in MathMotif's compiled core, with their licenses. Written by tools/rust/crate_licenses.py."]
    for package in sorted(packages, key=lambda package: package["name"]):
        directory = pathlib.Path(package["manifest_path"]).parent
        try:
            texts = sorted(path for path in directory.iterdir() if path.is_file() and path.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "COPYRIGHT", "NOTICE", "UNLICENSE")))
        except OSError as error:
            raise generated_file.Unavailable(f"Cargo's copy of {package['name']} {package['version']} could not be read: {error}")
        # Where a crate offers a choice, MIT is taken.
        if "OR" in package["license"] and "MIT" in package["license"]:
            texts = [path for path in texts if "MIT" in path.name.upper()] or texts
        parts.append(f"{'=' * 80}\n{package['name']} {package['version']} ({package['license']})\n{package['repository'] or ''}\n{'=' * 80}")
        if not texts:
            print(f"{package['name']}: no license file in the crate")
            parts.append("The crate has no license file. Authors: " + (", ".join(package["authors"]) or "not named"))
        parts += [path.read_text(encoding="utf-8").strip() for path in texts]
    return "\n\n".join(parts) + "\n", len(packages)

def main():
    parser = generated_file.options(__doc__, "doc/licenses/RUST-CRATES.txt")
    parser.add_argument("--manifest", type=pathlib.Path, default=pathlib.Path("src/capi/Cargo.toml"))
    parser.add_argument("--target", default="aarch64-apple-ios")
    parser.add_argument("--features", action="append", help="Cargo features for the distributed build; may be repeated")
    arguments = parser.parse_args()
    features = arguments.features or [FEATURES]
    text, count = generate(arguments.manifest, arguments.target, features, offline=arguments.check)
    generated_file.settle(arguments.output, text, arguments.check, "python3 tools/rust/crate_licenses.py")
    if not arguments.check:
        print(f"{arguments.output}: {count} crates")

if __name__ == "__main__":
    generated_file.run(main)
