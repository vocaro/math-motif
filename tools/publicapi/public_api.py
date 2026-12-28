#!/usr/bin/env python3
"""The public API of the Rust crate and of the Swift package, against the recorded one.

    public_api.py check rust|swift     compares, and exits 1 with the difference when the two differ
    public_api.py update rust|swift    records the API as it is now

Each record has a line for every public declaration, with its signature, so that a change to the API is a
change to a reviewed file. A check exits 0 only after it compared, and 2 when it could not read the API.
Neither command uses the network. The Kotlin package's record is Gradle's: see its build.gradle.kts.

Rust: rustdoc's JSON, which the tool in this folder prints. Swift: the symbol graph that the compiler writes
of the package's sources, which needs the C interface's header and not the built core.
"""
import argparse
import difflib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[2]
RECORDS = {"rust": ROOT / "src/core/public-api.txt", "swift": ROOT / "src/bindings/apple/public-api.txt"}
TARGET = ROOT / "src/target/public-api"
SWIFT_SOURCES = ROOT / "src/bindings/apple/Sources/MathMotif"
# The bound of one command in seconds, far above what any takes.
BOUND = 600


class Unavailable(Exception):
    """The API could not be read. The message says why."""


def output(command, env=None):
    """What a command prints. Its messages go to this program's error output."""
    command = [str(part) for part in command]
    try:
        result = subprocess.run(command, cwd=ROOT, env={**os.environ, **(env or {})}, stdout=subprocess.PIPE,
                                text=True, timeout=BOUND)
    except (OSError, subprocess.TimeoutExpired) as error:
        raise Unavailable(f"{command[0]} gave no result: {error}")
    if result.returncode:
        raise Unavailable(f"`{' '.join(command[:4])} ...` exited {result.returncode}")
    return result.stdout


def rust_api():
    pinned = tomllib.loads((ROOT / "src/rust-toolchain.toml").read_text())["toolchain"]["channel"]
    tools = {name: output(["rustup", "which", "--toolchain", pinned, name]).strip()
             for name in ("cargo", "rustc", "rustdoc")}
    # RUSTC_BOOTSTRAP lets the pinned Rust write JSON, which rustdoc otherwise does in a nightly build alone.
    # It names the one crate, so that no dependency's build script takes this Rust for a nightly.
    env = {"RUSTC": tools["rustc"], "RUSTDOC": tools["rustdoc"], "CARGO_NET_OFFLINE": "true",
           "CARGO_TARGET_DIR": str(TARGET), "RUSTUP_AUTO_INSTALL": "0"}
    output([tools["cargo"], "rustdoc", "--manifest-path", ROOT / "src/core/Cargo.toml", "--locked", "--lib",
            "--", "-Z", "unstable-options", "--output-format", "json"], {**env, "RUSTC_BOOTSTRAP": "math_motif"})
    return output([tools["cargo"], "run", "--quiet", "--manifest-path", ROOT / "tools/publicapi/Cargo.toml", "--locked",
                   "--", TARGET / "doc/math_motif.json"], env)


def swift_api():
    sources = sorted(SWIFT_SOURCES.rglob("*.swift"))
    # The oldest macOS that the package takes, as its manifest says it.
    macos = re.search(r"\.macOS\(\.v(\d+)\)", (ROOT / "Package.swift").read_text())[1]
    with tempfile.TemporaryDirectory() as directory:
        scratch = Path(directory)
        header = ROOT / "src/capi/include/math_motif.h"
        (scratch / "module.modulemap").write_text(f'module CMathMotif {{\n    header "{header}"\n    export *\n}}\n')
        output(["xcrun", "--sdk", "macosx", "swiftc", "-emit-module", "-wmo", "-swift-version", "6",
                "-module-name", "MathMotif", "-target", f"arm64-apple-macosx{macos}.0", "-I", scratch,
                "-emit-module-path", scratch / "MathMotif.swiftmodule", "-emit-symbol-graph",
                "-emit-symbol-graph-dir", scratch, "-symbol-graph-minimum-access-level", "public", *sources])
        graphs = [json.loads(path.read_text()) for path in sorted(scratch.glob("*.symbols.json"))]
    return swift_lines(graphs)


def swift_lines(graphs):
    """A line for each symbol of the graphs and for each relationship that a declaration does not show."""
    lines = set()
    symbols = [symbol for graph in graphs for symbol in graph["symbols"]]
    names = {symbol["identifier"]["precise"]: ".".join(symbol["pathComponents"]) for symbol in symbols}
    for symbol in symbols:
        # What a type has from a protocol of another module, as `!=` from Equatable, follows from its conformance.
        if "::SYNTHESIZED::" in symbol["identifier"]["precise"]:
            continue
        declaration = " ".join("".join(part["spelling"] for part in symbol["declarationFragments"]).split())
        lines.add(f"{names[symbol['identifier']['precise']]}: {symbol['accessLevel']} {declaration}")
    for relationship in (each for graph in graphs for each in graph["relationships"]):
        if relationship["kind"] in ("conformsTo", "inheritsFrom", "requirementOf", "optionalRequirementOf",
                                    "defaultImplementationOf") and "::SYNTHESIZED::" not in relationship["source"]:
            source = names.get(relationship["source"], relationship["source"])
            target = names.get(relationship["target"]) or relationship.get("targetFallback", relationship["target"])
            lines.add(f"{source}: {relationship['kind']} {target}")
    return "".join(f"{line}\n" for line in sorted(lines))


def compare(package, recorded, current):
    """The difference between the recorded API and the current one, with what to do about it, or None."""
    if recorded == current:
        return None
    difference = difflib.unified_diff(recorded.splitlines(), current.splitlines(), "recorded", "current", lineterm="", n=0)
    return "\n".join([*difference, f"The public API of the {package} package differs from "
                      f"{RECORDS[package].relative_to(ROOT)}. If the change is deliberate, record it with "
                      f"`qk admit -- python3 tools/publicapi/public_api.py update {package}`, and see "
                      "doc/developer-guide.md#public-api-records for what else it needs."])


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("action", choices=("check", "update"))
    parser.add_argument("package", choices=sorted(RECORDS))
    arguments = parser.parse_args()
    record = RECORDS[arguments.package]
    try:
        current = {"rust": rust_api, "swift": swift_api}[arguments.package]()
        if not current.strip():
            raise Unavailable(f"the {arguments.package} package showed no public API")
        if arguments.action == "update":
            record.write_text(current, encoding="utf-8")
            return 0
        recorded = record.read_text(encoding="utf-8")
    except (Unavailable, OSError) as error:
        print(error, file=sys.stderr)
        return 2
    difference = compare(arguments.package, recorded, current)
    print(difference or f"{len(current.splitlines())} public declarations of the {arguments.package} package "
                        "are as recorded")
    return 1 if difference else 0


if __name__ == "__main__":
    raise SystemExit(main())
