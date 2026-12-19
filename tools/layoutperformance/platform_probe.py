#!/usr/bin/env python3
"""Collect repeated public-package probe reports and release artifact sizes on Android or Windows."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import zipfile

from package_probe import ROOT, WORKLOAD, order, summarize, summarize_resources, table, validate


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
    artifacts = dict(item.split("=", 1) for item in args.artifact)
    if len(artifacts) != len(args.artifact):
        raise ValueError("duplicate artifact name")
    configs = (json.loads(args.compare.read_text(encoding="utf-8")) if args.compare else
               [{"name": args.name, "command": args.command, "artifacts": artifacts}])
    names = [config["name"] for config in configs]
    if not names or len(set(names)) != len(names) or any(not re.fullmatch(r"[A-Za-z0-9_-]+", name) for name in names):
        raise ValueError("each build must have a distinct name containing letters, numbers, hyphens or underscores")
    by_name = {config["name"]: config for config in configs}
    measured_sizes = {name: {artifact_name: artifact(Path(path)) for artifact_name, path in by_name[name]["artifacts"].items()} for name in names}
    files = measured_sizes if args.compare else measured_sizes[args.name]
    identity = {"revision": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
                "workloadSHA256": digest(args.workload), "fontSHA256": digest(args.font), "host": platform.platform(),
                "machine": platform.machine(), "processor": platform.processor(), "artifacts": files}
    (args.output / "identity.json").write_text(json.dumps(identity, indent=2) + "\n", encoding="utf-8")
    reports = {name: [] for name in names}
    for name in order(names, args.runs):
        index = len(reports[name])
        stem = f"{name}-{index}" if args.compare else f"run-{index}"
        child = subprocess.run(by_name[name]["command"], stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                               env=os.environ | by_name[name].get("env", {}), encoding="utf-8", timeout=1800)
        (args.output / f"{stem}.log").write_text(child.stdout, encoding="utf-8")
        if child.returncode:
            raise RuntimeError(f"probe exited {child.returncode}; see {stem}.log")
        if "INSTRUMENTATION_STATUS:" in child.stdout and "INSTRUMENTATION_CODE: -1" not in child.stdout:
            raise RuntimeError(f"instrumentation did not finish successfully; see {stem}.log")
        report = extract_report(child.stdout)
        (args.output / f"{stem}.json").write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        reports[name].append(report)
    differences = validate(reports, args.count, args.rounds, args.allow_result_differences)
    summary = summarize(reports)
    first = reports[names[0]][0]
    expected = [(name.split("\t", 1)[0], operation) for name in args.workload.read_text(encoding="utf-8").splitlines()
                for operation in ("parse", "layout", "reading", "render")]
    if [(row["formula"], row["work"]) for row in summary] != expected:
        raise RuntimeError("probe measured a different workload")
    (args.output / "summary.json").write_text(json.dumps({"platform": first["platform"], "system": first["system"],
        "simulator": first["simulator"], "count": args.count, "rounds": args.rounds, "runs": args.runs,
        "sizes": files, "rows": summary, "resources": summarize_resources(reports), "resultDifferences": differences}, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(table(summary, names, args.count))
    print(json.dumps(files, indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--name")
    parser.add_argument("--compare", type=Path, help="JSON array of builds, each with name, command and artifacts")
    parser.add_argument("--allow-result-differences", action="store_true", help="record cross-build result differences for experimental candidates")
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--font", required=True, type=Path)
    parser.add_argument("--workload", type=Path, default=WORKLOAD)
    parser.add_argument("--artifact", action="append", default=[], metavar="NAME=FILE")
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--count", type=int, default=200)
    parser.add_argument("--rounds", type=int, default=5)
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    if args.command[:1] == ["--"]:
        args.command = args.command[1:]
    if ((not args.compare and (not args.command or not args.name)) or (args.compare and (args.command or args.name or args.artifact))
            or min(args.runs, args.count, args.rounds) <= 0):
        parser.error("a command and positive runs, count and rounds are required")
    collect(args)
