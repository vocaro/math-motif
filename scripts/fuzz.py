#!/usr/bin/env python3
"""Fuzzes the Rust core, and runs the C interface's tests under AddressSanitizer, on a Mac.

    qk run fuzz                                      all of it, as the scheduled run does
    qk admit -- scripts/fuzz.py --seconds 60 latex   one target, for a minute
    qk admit --here -- scripts/fuzz.py --replay FILE latex   one input again

The targets are in src/fuzz: markup as MathML and as LaTeX, and a font's outlines and its loading. libFuzzer
changes the seeds, which are the shared fixtures, and keeps each input that reaches new code. A run fails for
a crash, for a fault that AddressSanitizer reports, for an input that does not return, and for one over its
budget of memory or time (src/fuzz/src/lib.rs). Before it fuzzes, it makes each of those faults on purpose and
stops if one passes. The targets run side by side, one process each.

What a run learns stays in the folder that --work names, by default src/target/fuzz of the project's main
checkout, and the next run goes on from there: `corpus` has the inputs, `failures` those that failed, and `logs`
what each target last printed. A failing input may show a vulnerability, so follow SECURITY.md and put none in a public issue.

It exits 1 for a fault that it found, and 3 when it could not measure: a build that failed, or a fault made on
purpose that passed."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[1]
FIXTURES = ROOT / "tests/fixtures"
CRATE = ROOT / "src/fuzz"
BUILD = ROOT / "src/target/fuzz-build"
HOST = "aarch64-apple-darwin"
TARGETS = ("mathml", "latex", "ink", "font")
SANITIZER = "-Zsanitizer=address"
# What libFuzzer reads to tell that an input reached new code: the flags that cargo-fuzz passes too.
COVERAGE = ["--cfg=fuzzing", "-Cpasses=sancov-module", "-Cllvm-args=-sanitizer-coverage-level=4",
            "-Cllvm-args=-sanitizer-coverage-inline-8bit-counters", "-Cllvm-args=-sanitizer-coverage-pc-table",
            "-Cllvm-args=-sanitizer-coverage-trace-compares"]
# The longest input, in bytes. Longer fixtures are left out: the core's own tests have them.
LONGEST = 64 << 10
# Seconds on the clock after which an input counts as one that never returns. It is far over the budget of CPU
# time, so that a busy Mac does not fail an input that only waits.
HANG = 300
# What each fault made on purpose must print.
FAULTS = {"crash": "a crash made on purpose", "hang": "libFuzzer: timeout", "time": "over its budget of time",
          "memory": "over its budget of memory", "address": "AddressSanitizer: heap-buffer-overflow"}
# What must pass: more memory than the budget, but never at once.
HARMLESS = "memory-given-back"
BUILD_LIMIT, TEST_LIMIT = 1800, 1800


class Unmeasured(Exception):
    """The run could not tell whether the core has a fault."""


def environment(flags):
    """The environment of a build with the pinned Rust and compiler `flags`. Rust has AddressSanitizer behind
    a switch for unstable features, which RUSTC_BOOTSTRAP opens on a stable release."""
    pin = tomllib.loads((ROOT / "src/rust-toolchain.toml").read_text())["toolchain"]["channel"]
    found = subprocess.run(["rustup", "which", "--toolchain", pin, "cargo"], capture_output=True, text=True, timeout=60,
                           env=dict(os.environ, RUSTUP_AUTO_INSTALL="0"))
    if found.returncode:
        raise Unmeasured(f"Rust {pin} is not installed; run scripts/build-rust-core.sh --setup")
    # The pinned tools come first in PATH: Homebrew's Rust may be there too.
    return dict(os.environ, PATH=f"{Path(found.stdout.strip()).parent}:{os.environ['PATH']}", RUSTC_BOOTSTRAP="1",
                RUSTFLAGS=" ".join(flags))


def seeds():
    """The fixtures as inputs: a name and the bytes, for each target."""
    found = {name: {} for name in TARGETS}
    for line in (FIXTURES / "formulas/shared-adversarial.tsv").read_text().splitlines():
        name, form, _, prefix, repeated, suffix, count = line.split("\t")
        found["mathml" if form == "xml" else "latex"][f"adversarial-{name}"] = \
            (prefix + repeated * int(count) + suffix).encode()
    for case in json.loads((FIXTURES / "formulas/input-formats.json").read_text()):
        for form in ("mathml", "latex"):
            if case.get(form):
                found[form][f"formats-{case['name']}"] = case[form].encode()
    for line in (FIXTURES / "formulas/shared-layout.tsv").read_text().splitlines():
        name, *_, markup, _ = line.split("\t")
        found["mathml"][f"layout-{name}"] = markup.encode()
    for path in sorted((FIXTURES / "corpora").glob("*/manifest.json")):
        for case in json.loads(path.read_text())["cases"]:
            found["mathml"][case["id"]] = case["markup"].encode()
    for index, row in enumerate(json.loads((FIXTURES / "formulas/mathml3-attributes.json").read_text())["rows"]):
        markup = row["markup"].replace("@", f" {row['set']}" if isinstance(row.get("set"), str) else "")
        found["mathml"][f"attribute-{index}"] = (markup if markup.startswith("<math") else f"<math>{markup}</math>").encode()
    for case in json.loads((FIXTURES / "tex/tex-formulas.json").read_text()):
        # \\P{name}{part} names a part for TeX to measure, and is not in the core's LaTeX.
        found["latex"][f"tex-{case['id']}"] = re.sub(r"\\P\{[^}]*\}", "", case["latex"]).encode()
    for path in sorted((ROOT / "src/core/tests").glob("latex*.rs")):
        for index, text in enumerate(re.findall(r'\br"([^"\n]+)"', path.read_text())):
            found["latex"][f"{path.stem}-{index}"] = text.encode()
    for path in sorted((FIXTURES / "fonts").glob("*.[ot]tf")):
        found["ink"][path.name] = found["font"][path.name] = path.read_bytes()
    return {target: {name: data for name, data in inputs.items() if len(data) <= LONGEST}
            for target, inputs in found.items()}


def words(inputs):
    """What libFuzzer may put into an input whole, as its dictionary: the names of elements, attributes and
    commands in the seeds, which chance would hardly spell."""
    text = "\n".join(data.decode(errors="replace") for data in inputs.values())
    found = sorted({*re.findall(r"</?[a-z][a-z-]*>?|\b[a-z]+(?==[\"'])|\\[A-Za-z]+", text)})
    return "".join('"' + word.replace("\\", "\\\\") + '"\n' for word in found)


def write_seeds(folder, inputs):
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    for index, data in enumerate(inputs.values()):
        (folder / f"{index:04}").write_bytes(data)


def program(name):
    return BUILD / HOST / "release" / name


def build():
    """Builds the targets. Naming the host as the target keeps the flags from Cargo's own build tools."""
    command = ["cargo", "build", "--manifest-path", CRATE / "Cargo.toml", "--locked", "--release", "--target", HOST,
               "--target-dir", BUILD, "--bins"]
    if subprocess.run(command, env=environment([SANITIZER, *COVERAGE]), timeout=BUILD_LIMIT).returncode:
        raise Unmeasured("the fuzz targets did not build")


def check_faults(folder):
    """Raises unless the faults target fails for each fault, in the way that a found one would."""
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    for name, message in [*FAULTS.items(), (HARMLESS, None)]:
        path = folder / name
        path.write_text(name)
        hang = 2 if name == "hang" else HANG
        ran = subprocess.run([program("faults"), f"-timeout={hang}", f"-artifact_prefix={folder}/kept-", path],
                             capture_output=True, text=True, errors="replace", timeout=2 * HANG)
        if message is None:
            if ran.returncode:
                raise Unmeasured(f"an input within its budget failed:\n{ran.stderr[-3000:]}")
        elif ran.returncode == 0 or message not in ran.stderr:
            raise Unmeasured(f"the fault made on purpose was not found: {name}\n{ran.stderr[-3000:]}")
    print(f"Each of the {len(FAULTS)} faults made on purpose was found", flush=True)


def fuzz(name, work, seconds):
    """Fuzzes one target. Returns the inputs that failed, as the paths they are kept at."""
    corpus, failures, given = (work / kind / name for kind in ("corpus", "failures", "seeds"))
    log = work / "logs" / f"{name}.log"
    for folder in (corpus, failures, log.parent):
        folder.mkdir(parents=True, exist_ok=True)
    inputs = seeds()[name]
    write_seeds(given, inputs)
    options = []
    if name in ("mathml", "latex"):
        dictionary = work / "seeds" / f"{name}.dict"
        dictionary.write_text(words(inputs))
        options = [f"-dict={dictionary}"]
    before = set(failures.iterdir())
    with log.open("w") as output:
        ran = subprocess.run([program(name), f"-max_total_time={seconds}", f"-max_len={LONGEST}", f"-timeout={HANG}",
                              "-rss_limit_mb=4096", "-print_final_stats=1", f"-artifact_prefix={failures}/", *options, corpus, given],
                             stdout=output, stderr=output, timeout=seconds + 4 * HANG)
    lines = log.read_text(errors="replace").splitlines()
    # The last inputs before the end, and the figures or the fault after them.
    print("\n".join([f"--- {name}: exit {ran.returncode}, all of it in {log}", *lines[-40 if ran.returncode else -8:]]), flush=True)
    if ran.returncode == 0:
        return []
    return sorted(set(failures.iterdir()) - before) or [f"exit {ran.returncode}, with no input kept"]


def test_c_interface():
    """Whether the C interface's tests pass under AddressSanitizer."""
    print("Testing the C interface under AddressSanitizer", flush=True)
    command = ["cargo", "test", "--manifest-path", ROOT / "src/Cargo.toml", "--locked", "--target", HOST,
               "--target-dir", BUILD, "--package", "math-motif-c", "--tests", "--no-fail-fast"]
    return subprocess.run(command, env=environment([SANITIZER]), timeout=TEST_LIMIT).returncode == 0


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("targets", nargs="*", metavar="TARGET",
                        help=f"what to run: {', '.join(TARGETS)} or c-interface; all of them by default")
    parser.add_argument("--seconds", type=int, default=600, help="how long to fuzz each target (default: 600)")
    parser.add_argument("--replay", type=Path, metavar="FILE", help="give the target this input, and fuzz nothing")
    main_checkout = Path(os.environ.get("QUEUEKEEPER_PROJECT_CHECKOUT") or ROOT)
    parser.add_argument("--work", type=Path, default=main_checkout / "src/target/fuzz",
                        help="where the corpus and the failing inputs are kept")
    arguments = parser.parse_args()
    known = (*TARGETS, "c-interface")
    if unknown := set(arguments.targets) - set(known):
        parser.error(f"no target {', '.join(sorted(unknown))}: the targets are {', '.join(known)}")
    chosen = [name for name in known if name in (arguments.targets or known)]
    fuzzed = [name for name in chosen if name in TARGETS]
    if arguments.replay and (len(chosen) != 1 or not fuzzed):
        parser.error("--replay needs the one target to give the input to")
    if arguments.seconds < 1:
        parser.error("--seconds must be positive")

    failed = []
    try:
        if fuzzed:
            build()
        if arguments.replay:
            return subprocess.run([program(chosen[0]), f"-timeout={HANG}", arguments.replay], timeout=4 * HANG).returncode and 1
        if fuzzed:
            check_faults(arguments.work / "faults")
            print(f"Fuzzing {', '.join(fuzzed)} for {arguments.seconds} s", flush=True)
            with ThreadPoolExecutor(len(fuzzed)) as pool:
                runs = pool.map(lambda name: fuzz(name, arguments.work, arguments.seconds), fuzzed)
                failed += [f"{name}: {found}" for name, inputs in zip(fuzzed, runs) for found in inputs]
        if "c-interface" in chosen and not test_c_interface():
            failed.append("c-interface: its tests failed")
    except (Unmeasured, subprocess.TimeoutExpired) as error:
        print("\n".join([*failed, f"UNMEASURED: {error}"]), file=sys.stderr)
        return 1 if failed else 3
    if failed:
        print("FAILED\n" + "\n".join(failed), file=sys.stderr)
        return 1
    print(f"Passed: {', '.join(chosen)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
