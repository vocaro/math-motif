#!/usr/bin/env python3
"""Build under ordinary heavy admission; measure under exclusive admission. See README.md."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]
SOURCE = Path(__file__).with_name("ContentionProbe.swift")
BUILD = ROOT / ".build/layoutperformance"
EXPECTED_DIGEST = "b8020fb37308615f"  # The Rust core's; the Swift engine's was b30845b5518d4630.


def command(*args):
    return subprocess.check_output(args, cwd=ROOT, text=True).strip()


def identity():
    return {
        "revision": command("git", "rev-parse", "HEAD"),
        "diffSHA256": hashlib.sha256(command("git", "diff", "HEAD", "--").encode()).hexdigest(),
        "probeSHA256": hashlib.sha256(SOURCE.read_bytes()).hexdigest(),
        "runnerSHA256": hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
        "platform": platform.platform(), "machine": command("sysctl", "-n", "hw.model"),
        "xcode": command("xcodebuild", "-version"), "swift": command("swift", "--version"),
        "perflevels": command("sysctl", "hw.perflevel0.physicalcpu", "hw.perflevel1.physicalcpu"),
    }


def build():
    subprocess.run(["scripts/build-rust-core.sh", "macos"], cwd=ROOT, check=True)
    target = ROOT / "Tests/MathMLMotifTests/ZZContentionProbe.swift"
    if target.exists():
        raise RuntimeError(f"refusing to overwrite {target}")
    shutil.copyfile(SOURCE, target)
    try:
        subprocess.run(["swift", "build", "--jobs", "2", "--scratch-path", str(BUILD),
                        "-c", "release", "-Xswiftc", "-enable-testing", "--build-tests"], cwd=ROOT, check=True)
    finally:
        target.unlink()
    bundle = list(BUILD.rglob("MathMLMotifTests.xctest"))
    if len(bundle) != 1:
        raise RuntimeError(f"expected one test bundle, found {bundle}")
    binary = bundle[0] / "Contents/MacOS/MathMLMotifTests"
    metadata = identity() | {"bundle": str(bundle[0]), "built": time.time(),
        "binarySHA256": hashlib.sha256(binary.read_bytes()).hexdigest()}
    (BUILD / "identity.json").write_text(json.dumps(metadata, indent=2) + "\n")
    print(json.dumps(metadata), flush=True)


def validate(rows, total, digest=EXPECTED_DIGEST):
    """Pin the independent workload identity, not merely each cell's self-consistency."""
    if not rows or any(r["digest"] != digest for r in rows):
        raise RuntimeError("serial digest differs from the preserved workload")
    if any(r["warmupAttempts"] != 120 or r["warmupSuccesses"] != 109 for r in rows):
        raise RuntimeError("serial case identities or acceptance outcomes changed")
    if sum(r["attempts"] for r in rows) != total or any(r["mismatches"] for r in rows):
        raise RuntimeError("wrong attempt count or different layout results")
    if any(r["successes"] + r["rejected"] != r["attempts"] for r in rows):
        raise RuntimeError("inconsistent success/rejection totals")
    if total == 480 and sum(r["successes"] for r in rows) != 436:
        raise RuntimeError("the fixed workload must produce 436 layouts and 44 rejections")


def run(args):
    metadata = json.loads((BUILD / "identity.json").read_text())
    execution = identity()
    if any(metadata[k] != execution[k] for k in ("revision", "diffSHA256", "probeSHA256", "platform", "machine", "xcode", "swift")):
        raise RuntimeError("source identity differs from the built probe")
    binary = Path(metadata["bundle"]) / "Contents/MacOS/MathMLMotifTests"
    execution["binarySHA256"] = hashlib.sha256(binary.read_bytes()).hexdigest()
    if "binarySHA256" in metadata and metadata["binarySHA256"] != execution["binarySHA256"]:
        raise RuntimeError("the executable differs from the built probe")
    args.output.mkdir(parents=True, exist_ok=False)
    (args.output / "identity.json").write_text(json.dumps({"build": metadata, "execution": execution, "started": time.time(),
        "argv": sys.argv, "admission": {k: os.environ[k] for k in ("QUEUEKEEPER_ROOT",) if k in os.environ}}, indent=2) + "\n")
    counts = [int(n) for n in args.counts.split(",")]
    for repeat in range(args.repeats):
        # Reverse each second pass to reduce systematic order and thermal bias.
        for count in counts if repeat % 2 == 0 else counts[::-1]:
            name = f"{args.mode}-{count}-{repeat}"
            logs, children = [], []
            before = {"load": os.getloadavg(), "vm": command("vm_stat")}
            with tempfile.TemporaryDirectory(prefix="mathml-barrier-") as barrier:
                processes = count if args.mode == "processes" else 1
                try:
                    for child in range(processes):
                        log = (args.output / f"{name}-{child}.log").open("w")
                        logs.append(log)
                        environment = os.environ | {
                            "MATHML_PROBE_THREADS": str(1 if args.mode == "processes" else count),
                            "MATHML_PROBE_LAYOUTS": str(args.layouts),
                            "MATHML_PROBE_OFFSET": str(child),
                            "MATHML_PROBE_STRIDE": str(processes),
                            "MATHML_PROBE_PRIVATE_INPUTS": str(int(args.mode == "private-inputs")),
                            "MATHML_PROBE_BARRIER": barrier, "MATHML_PROBE_ID": str(child),
                        }
                        if environment.get("MATHML_PROBE_SAMPLE") == "1":
                            environment["MATHML_PROBE_SAMPLE_FILE"] = str(args.output / f"{name}-{child}.samples.json")
                        children.append(subprocess.Popen(["xcrun", "xctest", "-XCTest",
                            "MathMLMotifTests.ZZContentionProbe/testProbe", metadata["bundle"]],
                            cwd=ROOT, env=environment, stdout=log, stderr=subprocess.STDOUT))
                    deadline = time.monotonic() + 120
                    while len(list(Path(barrier).glob("ready-*"))) != processes:
                        if any(c.poll() is not None for c in children) or time.monotonic() > deadline:
                            raise RuntimeError(f"{name}: warmup/barrier failed; inspect logs")
                        time.sleep(.025)
                    Path(barrier, "start").touch()
                    for child in children:
                        if child.wait(timeout=180) != 0:
                            raise RuntimeError(f"{name}: child failed; inspect logs")
                finally:
                    for child in children:
                        if child.poll() is None:
                            child.terminate()
                            try:
                                child.wait(timeout=10)
                            except subprocess.TimeoutExpired:
                                child.kill()
                                child.wait()
                    for log in logs:
                        log.close()
            rows = []
            for child in range(processes):
                contents = (args.output / f"{name}-{child}.log").read_text()
                matches = re.findall(r"^PROBE_JSON (.+)$", contents, re.M)
                if len(matches) != 1:
                    raise RuntimeError(f"{name}: no unique result; inspect logs")
                rows.append(json.loads(matches[0]))
            validate(rows, args.layouts)
            result = {"mode": args.mode, "count": count, "repeat": repeat, "rows": rows,
                "before": before, "after": {"load": os.getloadavg(), "vm": command("vm_stat")}}
            (args.output / f"{name}.json").write_text(json.dumps(result, indent=2) + "\n")
            print(json.dumps({"run": name, "wall": max(r["wall"] for r in rows),
                "user": sum(r["user"] for r in rows), "system": sum(r["system"] for r in rows),
                "workerCPU": sum(sum(r["workerCPU"]) for r in rows), "digest": rows[0]["digest"],
                "layoutCPU": sum(sum(r["layoutCPU"]) for r in rows),
                "attempts": sum(r["attempts"] for r in rows),
                "successes": sum(r["successes"] for r in rows)}), flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["build", "run"])
    parser.add_argument("--mode", choices=["threads", "processes", "private-inputs"], default="threads")
    parser.add_argument("--counts", default="1,2,4,6,8,12,18")
    parser.add_argument("--repeats", type=int, default=3)
    parser.add_argument("--layouts", type=int, default=480)
    parser.add_argument("--output", type=Path)
    parsed = parser.parse_args()
    if parsed.action == "build":
        build()
    elif parsed.output is None:
        parser.error("run requires --output")
    else:
        run(parsed)
