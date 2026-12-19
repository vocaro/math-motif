#!/usr/bin/env python3
"""Time layouts through the Swift package, in the iOS simulator or on the Mac. See doc/performance.md."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import re
import shutil
import statistics
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]
SOURCE = Path(__file__).with_name("PackageProbe.swift")
WORKLOAD = Path(__file__).with_name("data") / "formulas.tsv"
BUILD = ROOT / ".build/layoutperformance/package-probe"
PLATFORMS = ("ios-simulator", "macos")
# The probe is the one program of a package of its own, which depends on the checkout as an app would.
MANIFEST = """// swift-tools-version: 6.2
// Written by tools/layoutperformance/package_probe.py.
import PackageDescription

let package = Package(
    name: "PackageProbe",
    platforms: [.iOS("27.0"), .macOS("27.0")],
    dependencies: [.package(name: "MathMLMotif", path: CHECKOUT)],
    targets: [
        .executableTarget(
            name: "PackageProbe", dependencies: [.product(name: "MathMLMotif", package: "MathMLMotif")],
            // An iOS app's main thread has 1 MB, where a command-line program's would have 8 MB.
            linkerSettings: [.unsafeFlags(["-Xlinker", "-stack_size", "-Xlinker", "0x100000"], .when(platforms: [.iOS]))]),
    ]
)
"""


def command(*args, cwd=ROOT):
    return subprocess.check_output(args, cwd=cwd, text=True, stderr=subprocess.DEVNULL).strip()


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def host():
    return {"machine": command("sysctl", "-n", "hw.model"), "chip": command("sysctl", "-n", "machdep.cpu.brand_string"),
            "macOS": command("sw_vers", "-productVersion") + " (" + command("sw_vers", "-buildVersion") + ")",
            "xcode": command("xcodebuild", "-version"), "swift": command("swift", "--version")}


def binary_sizes(binary, core):
    """Measure the executable and its statically linked core; strip a copy so the probe is untouched."""
    with tempfile.TemporaryDirectory() as directory:
        stripped = Path(directory) / binary.name
        shutil.copyfile(binary, stripped)
        subprocess.run(["xcrun", "strip", "-S", "-x", stripped], check=True)
        return {"executableBytes": binary.stat().st_size, "strippedExecutableBytes": stripped.stat().st_size,
                "coreArchiveBytes": core.stat().st_size, "coreArchiveSHA256": sha256(core.read_bytes())}


def build(args):
    checkout = args.checkout.resolve()
    name = args.name or command("git", "rev-parse", "--short", "HEAD", cwd=checkout)
    # Without the checkout's own core, its manifest would take a release's.
    subprocess.run([checkout / "scripts/build-rust-core.sh", args.platform], check=True)
    record = (checkout / "src/bindings/apple/generated/built-from").read_text().splitlines()
    if args.platform not in record[1].split() or not (checkout / "src/bindings/apple/generated/CMathMLMotif.xcframework").is_dir():
        raise RuntimeError(f"{checkout} has no core built for {args.platform}")
    work = BUILD / name / args.platform
    shutil.rmtree(work, ignore_errors=True)
    package = work / "package"
    (package / "Sources/PackageProbe").mkdir(parents=True)
    shutil.copyfile(SOURCE, package / "Sources/PackageProbe" / SOURCE.name)
    formulas = [line.split("\t", 1) for line in args.workload.read_text(encoding="utf-8").splitlines()]
    entries = ",\n".join(f"    (name: {json.dumps(name, ensure_ascii=False)}, markup: {json.dumps(markup, ensure_ascii=False)})"
                         for name, markup in formulas)
    (package / "Sources/PackageProbe/Workload.swift").write_text("let formulas = [\n" + entries + "\n]\n", encoding="utf-8")
    (package / "Package.swift").write_text(MANIFEST.replace("CHECKOUT", json.dumps(str(checkout))))
    if args.platform == "ios-simulator":
        # The core has no slice for an Intel Mac's simulator.
        subprocess.run(["xcodebuild", "build", "-scheme", "PackageProbe", "-configuration", "Release",
                        "-destination", "generic/platform=iOS Simulator", "-derivedDataPath", work / "derived-data",
                        "-jobs", "2", "-quiet", "ARCHS=arm64", "ONLY_ACTIVE_ARCH=NO"], cwd=package, check=True)
        binary = work / "derived-data/Build/Products/Release-iphonesimulator/PackageProbe"
    else:
        swift = ["swift", "build", "--jobs", "2", "-c", "release", "--package-path", package, "--scratch-path", work / "scratch"]
        subprocess.run(swift, check=True)
        binary = Path(command(*swift, "--show-bin-path")) / "PackageProbe"
    slice_name = {"macos": "macos-arm64", "ios-simulator": "ios-arm64-simulator"}[args.platform]
    archive = checkout / "src/bindings/apple/generated/CMathMLMotif.xcframework" / slice_name / "libmathml_motif.a"
    metadata = host() | {
        "name": name, "platform": args.platform, "checkout": str(checkout),
        "revision": command("git", "rev-parse", "HEAD", cwd=checkout),
        "diffSHA256": sha256(command("git", "diff", "HEAD", "--", cwd=checkout).encode()),
        "coreBuiltFrom": record[0], "encodingBackend": record[2] if len(record) > 2 else "native",
        "graphemeBackend": record[3] if len(record) > 3 else "rust",
        "xmlBackend": record[4] if len(record) > 4 else "rust",
        "inkBackend": record[5] if len(record) > 5 else "rust",
        "probeSHA256": sha256(SOURCE.read_bytes()),
        "workloadSHA256": sha256(args.workload.read_bytes()),
        "runnerSHA256": sha256(Path(__file__).read_bytes()),
        "binary": str(binary), "binarySHA256": sha256(binary.read_bytes()), "built": time.time(),
        "sizes": binary_sizes(binary, archive),
    }
    (work / "identity.json").write_text(json.dumps(metadata, indent=2) + "\n")
    print(json.dumps(metadata), flush=True)


def order(names, runs):
    """Every second run reversed, so that no build always follows another: a, b, b, a, a, b."""
    return [name for run in range(runs) for name in (names if run % 2 == 0 else names[::-1])]


def key(row):
    return row["thread"], row["formula"], row["work"]


def validate(reports, count, rounds, allow_result_differences=False):
    """Require stable results within each build, and normally across builds as well."""
    reference_name = next((name for name in reports if name == "rust" or name.endswith("-rust")), next(iter(reports)))
    first = reports[reference_name][0]
    differences = []
    for name, runs in reports.items():
        for report in runs:
            if (report["count"], report["rounds"]) != (count, rounds):
                raise RuntimeError(f"{name}: ran {report['count']} calls and {report['rounds']} rounds")
            if any(report[field] != first[field] for field in ("platform", "system", "simulator", "fontSize")):
                raise RuntimeError(f"{name}: ran on another system")
            if [key(row) for row in report["rows"]] != [key(row) for row in first["rows"]]:
                raise RuntimeError(f"{name}: timed other work")
            formulas = {row["formula"] for row in report["rows"]}
            throughput = report.get("concurrentLayouts", [])
            if ([(entry["workers"], entry["calls"]) for entry in throughput] != [(1, count * len(formulas)), (4, count * len(formulas))]
                    or any(entry.get("wallNanoseconds", 0) <= 0 for entry in throughput)):
                raise RuntimeError(f"{name}: incomplete concurrent measurements")
            for field in ("memoryBefore", "memoryAfter"):
                if any(report.get(field, {}).get(metric, 0) <= 0 for metric in ("residentBytes", "peakResidentBytes")):
                    raise RuntimeError(f"{name}: incomplete {field} measurements")
            for row, expected, same_build in zip(report["rows"], first["rows"], runs[0]["rows"]):
                if row["stackBytes"] != expected["stackBytes"] or row["result"] != same_build["result"] or (not allow_result_differences and row["result"] != expected["result"]):
                    raise RuntimeError(f"{name}: {' '.join(key(row))} gave {row['result']!r} on {row['stackBytes']} bytes, "
                                       f"not {expected['result']!r} on {expected['stackBytes']}")
                if allow_result_differences and row["result"] != expected["result"] and report is runs[0]:
                    differences.append({"build": name, "thread": row["thread"], "formula": row["formula"],
                                        "work": row["work"], "referenceBuild": reference_name,
                                        "reference": expected["result"], "result": row["result"]})
                if len(row["cpuMilliseconds"]) != rounds or len(row["wallMilliseconds"]) != rounds:
                    raise RuntimeError(f"{name}: {' '.join(key(row))} has not {rounds} rounds")
                if len(row.get("callNanoseconds", [])) != min(count, 1_000):
                    raise RuntimeError(f"{name}: {' '.join(key(row))} has not {min(count, 1_000)} individual call samples")
                if row.get("firstCallNanoseconds", 0) <= 0:
                    raise RuntimeError(f"{name}: {' '.join(key(row))} has no first-call measurement")

    return differences


def summarize(reports):
    """Summarize batch CPU and wall times in milliseconds, and individual wall latency in microseconds."""
    rows = []
    for index, row in enumerate(next(iter(reports.values()))[0]["rows"]):
        builds = {}
        for name, runs in reports.items():
            rounds = [report["rows"][index]["cpuMilliseconds"] for report in runs]
            everything = [value for process in rounds for value in process]
            wall = [value for report in runs for value in report["rows"][index]["wallMilliseconds"]]
            calls = sorted(value / 1_000 for report in runs for value in report["rows"][index]["callNanoseconds"])
            builds[name] = {"least": min(everything), "median": statistics.median(everything),
                            "runMedians": [statistics.median(process) for process in rounds],
                            "wallMedianMilliseconds": statistics.median(wall),
                            "callMedianMicroseconds": statistics.median(calls),
                            "callP95Microseconds": calls[math.ceil(0.95 * len(calls)) - 1],
                            "firstCallMicroseconds": [report["rows"][index]["firstCallNanoseconds"] / 1_000 for report in runs]}
        rows.append({"thread": row["thread"], "stackBytes": row["stackBytes"], "formula": row["formula"],
                     "work": row["work"], "result": row["result"], "builds": builds})
    return rows


def summarize_resources(reports):
    """Keep each run's memory measurements and fixed-work concurrency throughput."""
    return {name: [{"memoryBefore": report["memoryBefore"], "memoryAfter": report["memoryAfter"],
                    "concurrentLayouts": [entry | {"layoutsPerSecond": entry["calls"] * 1e9 / entry["wallNanoseconds"]}
                                          for entry in report["concurrentLayouts"]]} for report in runs]
            for name, runs in reports.items()}


def table(summary, names, count):
    lines = ["| Thread | Formula | Work | " + " | ".join(f"{name}: least | {name}: median" for name in names) + " |",
             "| --- | --- | --- | " + " | ".join("--- | ---" for _ in names) + " |"]
    for row in summary:
        times = " | ".join(f"{row['builds'][name]['least']:.2f} | {row['builds'][name]['median']:.2f}" for name in names)
        lines.append(f"| {row['thread']} | {row['formula']} | {row['work']} | {times} |")
    latency = ["| Thread | Formula | Work | " + " | ".join(f"{name}: median | {name}: p95" for name in names) + " |",
               "| --- | --- | --- | " + " | ".join("--- | ---" for _ in names) + " |"]
    for row in summary:
        times = " | ".join(f"{row['builds'][name]['callMedianMicroseconds']:.2f} | {row['builds'][name]['callP95Microseconds']:.2f}" for name in names)
        latency.append(f"| {row['thread']} | {row['formula']} | {row['work']} | {times} |")
    return (f"Thread CPU time in milliseconds for {count:,} calls:\n\n" + "\n".join(lines)
            + "\n\nIndividual warmed call wall time in microseconds:\n\n" + "\n".join(latency))


def run(args):
    if len(set(args.probe)) != len(args.probe):
        raise RuntimeError("name each build once")
    probes = {}
    for name in args.probe:
        probes[name] = json.loads((BUILD / name / args.platform / "identity.json").read_text())
        if "sizes" not in probes[name]:
            raise RuntimeError(f"{name}: rebuild the probe to capture sizes and individual call timings")
        if sha256(Path(probes[name]["binary"]).read_bytes()) != probes[name]["binarySHA256"]:
            raise RuntimeError(f"{name}: the program differs from the one that was built")
    if len({probe["workloadSHA256"] for probe in probes.values()}) != 1:
        raise RuntimeError("the probes were built with different workloads")
    if args.platform == "ios-simulator" and not args.device:
        raise RuntimeError("--device names the booted simulator to run in")
    launcher = ["xcrun", "simctl", "spawn", args.device] if args.platform == "ios-simulator" else []
    args.output.mkdir(parents=True, exist_ok=False)
    (args.output / "identity.json").write_text(json.dumps({
        "builds": probes, "host": host(), "started": time.time(), "argv": sys.argv,
        "admission": {k: os.environ[k] for k in ("QUEUEKEEPER_ROOT",) if k in os.environ}}, indent=2) + "\n")
    reports = {name: [] for name in args.probe}
    for name in order(args.probe, args.runs):
        stem = f"{name}-{len(reports[name])}"
        before = os.getloadavg()
        child = subprocess.run([*launcher, probes[name]["binary"], str(args.count), str(args.rounds)],
                               capture_output=True, text=True, timeout=1800)
        (args.output / f"{stem}.log").write_text(child.stdout + child.stderr)
        matches = re.findall(r"^PROBE_JSON (.+)$", child.stdout, re.M)
        if child.returncode or len(matches) != 1:
            raise RuntimeError(f"{stem}: exited {child.returncode} with {len(matches)} results; inspect its log")
        report = json.loads(matches[0])
        (args.output / f"{stem}.json").write_text(json.dumps(
            {"build": name, "report": report, "load": {"before": before, "after": os.getloadavg()}}, indent=2) + "\n")
        reports[name].append(report)
        print(json.dumps({"run": stem, "load": before[0], "leastCPU": {
            " ".join(key(row)): min(row["cpuMilliseconds"]) for row in report["rows"]}}), flush=True)
    differences = validate(reports, args.count, args.rounds, args.allow_result_differences)
    summary = summarize(reports)
    first = reports[args.probe[0]][0]
    (args.output / "summary.json").write_text(json.dumps({
        "platform": first["platform"], "system": first["system"], "simulator": first["simulator"],
        "count": args.count, "rounds": args.rounds, "runs": args.runs,
        "sizes": {name: info["sizes"] for name, info in probes.items()}, "rows": summary,
        "resources": summarize_resources(reports), "resultDifferences": differences}, indent=2) + "\n")
    print(table(summary, args.probe, args.count), flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["build", "run"])
    parser.add_argument("--platform", choices=PLATFORMS, default="ios-simulator")
    parser.add_argument("--checkout", type=Path, default=ROOT, help="build: the checkout of the package to time (this one)")
    parser.add_argument("--name", help="build: what to call the build (the checkout's short revision)")
    parser.add_argument("--workload", type=Path, default=WORKLOAD, help="build: formula workload TSV")
    parser.add_argument("--probe", action="append", help="run: a build's name; repeat it to compare builds")
    parser.add_argument("--device", help="run: the booted simulator's UDID")
    parser.add_argument("--runs", type=int, default=3, help="run: processes of each build")
    parser.add_argument("--rounds", type=int, default=15, help="run: timed rounds of each piece of work in a process")
    parser.add_argument("--count", type=int, default=1000, help="run: calls in a round")
    parser.add_argument("--allow-result-differences", action="store_true", help="record cross-build result differences for experimental candidates")
    parser.add_argument("--output", type=Path, help="run: a new folder for the logs and results")
    parsed = parser.parse_args()
    if parsed.action == "build":
        build(parsed)
    elif not parsed.probe or parsed.output is None:
        parser.error("run requires --probe and --output")
    else:
        run(parsed)
