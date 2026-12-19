#!/usr/bin/env python3
"""Collect repeated public-package probe reports and release artifact sizes on Android or Windows."""
import argparse
import hashlib
import json
from pathlib import Path
import platform
import re
import subprocess
import zipfile

from package_probe import ROOT, WORKLOAD, summarize, summarize_resources, table, validate


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def artifact(path):
    size = {"bytes": path.stat().st_size, "sha256": digest(path)}
    if path.suffix == ".aar":
        with zipfile.ZipFile(path) as archive:
            size["jni"] = {info.filename: {"bytes": info.file_size, "compressedBytes": info.compress_size}
                           for info in archive.infolist() if info.filename.startswith("jni/") and info.filename.endswith(".so")}
    return size


def extract_report(output):
    matches = re.findall(r"^(?:PROBE_JSON |INSTRUMENTATION_STATUS: PROBE_JSON=)(.+)$", output, re.M)
    if len(matches) != 1:
        raise RuntimeError(f"expected one probe report, found {len(matches)}")
    return json.loads(matches[0])


def collect(args):
    args.output.mkdir(parents=True, exist_ok=False)
    files = {}
    for item in args.artifact:
        name, path = item.split("=", 1)
        if name in files:
            raise ValueError(f"duplicate artifact name: {name}")
        files[name] = artifact(Path(path))
    identity = {"revision": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
                "workloadSHA256": digest(WORKLOAD), "fontSHA256": digest(args.font), "host": platform.platform(),
                "machine": platform.machine(), "processor": platform.processor(), "artifacts": files}
    (args.output / "identity.json").write_text(json.dumps(identity, indent=2) + "\n", encoding="utf-8")
    reports = []
    for index in range(args.runs):
        child = subprocess.run(args.command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                               encoding="utf-8", timeout=1800)
        (args.output / f"run-{index}.log").write_text(child.stdout, encoding="utf-8")
        if child.returncode:
            raise RuntimeError(f"probe exited {child.returncode}; see run-{index}.log")
        if child.stdout.startswith("INSTRUMENTATION_") and "INSTRUMENTATION_CODE: -1" not in child.stdout:
            raise RuntimeError(f"instrumentation did not finish successfully; see run-{index}.log")
        report = extract_report(child.stdout)
        (args.output / f"run-{index}.json").write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        reports.append(report)
    builds = {args.name: reports}
    validate(builds, args.count, args.rounds)
    summary = summarize(builds)
    first = reports[0]
    expected = [(name.split("\t", 1)[0], operation) for name in WORKLOAD.read_text(encoding="utf-8").splitlines()
                for operation in ("parse", "layout", "reading", "render")]
    if [(row["formula"], row["work"]) for row in summary] != expected:
        raise RuntimeError("probe measured a different workload")
    (args.output / "summary.json").write_text(json.dumps({"platform": first["platform"], "system": first["system"],
        "simulator": first["simulator"], "count": args.count, "rounds": args.rounds, "runs": args.runs,
        "sizes": files, "rows": summary, "resources": summarize_resources(builds)}, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(table(summary, [args.name], args.count))
    print(json.dumps(files, indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--name", required=True)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--font", required=True, type=Path)
    parser.add_argument("--artifact", action="append", default=[], metavar="NAME=FILE")
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--count", type=int, default=200)
    parser.add_argument("--rounds", type=int, default=5)
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    if args.command[:1] == ["--"]:
        args.command = args.command[1:]
    if not args.command or min(args.runs, args.count, args.rounds) <= 0:
        parser.error("a command and positive runs, count and rounds are required")
    collect(args)
