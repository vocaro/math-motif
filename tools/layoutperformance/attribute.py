#!/usr/bin/env python3
"""Attribute sampled layout CPU to call sites across sampled cells. See doc/performance.md."""
import argparse
from collections import defaultdict
import json
from pathlib import Path
import re
import subprocess

KINDS = ("leafImage", "boundary", "external", "leaf", "inclusive", "callers", "inside")
LIBRARY_IMAGE = "MathMLMotifTests"
LAYOUT_ENTRY = "RustCore.lines("
PROBE = re.compile(r"ZZContentionProbe|XCTest|MathMLMotifTests\.")
WAITS = re.compile(r"__ulock_wait|__psynch_|semaphore_wait|_pthread_cond_wait|mach_msg")


def demangle(names):
    swift = sorted({n for n in names if n.startswith(("$s", "_$s"))})
    if not swift:
        return {}
    output = subprocess.run(["xcrun", "swift-demangle", "--simplified", "--compact"],
        input="\n".join(swift) + "\n", capture_output=True, text=True, check=True).stdout
    return dict(zip(swift, output.splitlines()))


def load(directory, cell):
    rows = json.loads((directory / f"{cell}.json").read_text())["rows"]
    stacks = []
    for child in range(len(rows)):
        samples = json.loads((directory / f"{cell}-{child}.samples.json").read_text())
        names = [(samples["images"][image], name) for image, name in samples["symbols"]]
        for stack in samples["stacks"]:
            stacks.append(([names[i] for i in stack["frames"]], stack["samples"], stack["cpuNanoseconds"]))
        if samples["recorded"] < samples["signaled"] or samples["truncated"]:
            print(f"{cell}-{child}: {samples['signaled'] - samples['recorded']} dropped, "
                  f"{samples['truncated']} truncated")
    return rows, stacks


def attribute(rows, stacks, names, leaf_pattern=None, up=3, inside_pattern=None):
    """Per category: [CPU seconds, samples], over stacks that are inside RustCore.lines."""
    def label(frame):
        image, name = frame
        return image + "`" + names.get(name, name)
    def library(frame):
        return frame[0] == LIBRARY_IMAGE and not PROBE.search(names.get(frame[1], frame[1]))
    tables = {key: defaultdict(lambda: [0.0, 0]) for key in KINDS}
    totals = {"cpu": 0.0, "samples": 0, "waitSamples": 0, "allSamples": 0}
    for frames, count, cpu in stacks:
        totals["allSamples"] += count
        if not any(LAYOUT_ENTRY in names.get(f[1], f[1]) and library(f) for f in frames):
            continue
        seconds = cpu / 1e9
        totals["cpu"] += seconds
        totals["samples"] += count
        leaf = frames[0]
        if WAITS.search(leaf[1]):
            totals["waitSamples"] += count
        # frames run leaf first; the boundary is the innermost library frame and its callee.
        inner = next(i for i, f in enumerate(frames) if library(f))
        callee = label(frames[inner - 1]) if inner else "(library code)"
        keys = {"leafImage": "MathMLMotif" if library(leaf) else leaf[0],
                "boundary": label(frames[inner]) + "  ->  " + callee,
                "external": callee, "leaf": label(leaf)}
        labels = [label(f) for f in frames]
        # Who reaches a matching leaf, such as a lock or an atomic count: its nearest callers.
        if leaf_pattern and leaf_pattern.search(labels[0]):
            callers = [l for l in labels if not leaf_pattern.search(l)][:up]
            keys["callers"] = "  <-  ".join([labels[0]] + callers)
        # What runs inside a matching frame: the leaf, and the frame the matching one called.
        if inside_pattern:
            match = next((i for i, l in enumerate(labels) if inside_pattern.search(l)), None)
            if match is not None:
                keys["inside"] = labels[0] + ("" if match == 0 else "  <-  " + labels[match - 1])
        for table, key in keys.items():
            tables[table][key][0] += seconds
            tables[table][key][1] += count
        # Each library function once per stack, however deeply it recurses.
        for key in {labels[i] for i, f in enumerate(frames) if library(f)}:
            tables["inclusive"][key][0] += seconds
            tables["inclusive"][key][1] += count
    totals["layoutCPU"] = sum(sum(r["layoutCPU"]) for r in rows)
    return {"totals": totals, **{k: dict(v) for k, v in tables.items()}}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directories", type=Path, nargs="+", help="run output directories")
    parser.add_argument("--cells", required=True, help="comma-separated cell groups, such as threads-1,threads-18")
    parser.add_argument("--compare", nargs=2, metavar=("WITH", "WITHOUT"),
        help="rank rows by the CPU difference between two cell groups")
    parser.add_argument("--rows", type=int, default=25)
    parser.add_argument("--leaf", type=re.compile, help="also group stacks whose leaf matches by their nearest callers")
    parser.add_argument("--up", type=int, default=3, help="callers to show with --leaf")
    parser.add_argument("--inside", type=re.compile, help="also group stacks inside a matching frame by leaf")
    parser.add_argument("--tables", default="leafImage,external,boundary,leaf,inclusive,callers,inside")
    parser.add_argument("--json", type=Path)
    args = parser.parse_args()
    groups = args.cells.split(",")
    loaded = {}
    for group in groups:
        cells = sorted((p.parent, p.stem) for d in args.directories for p in d.glob(f"{group}-*.json")
                       if re.fullmatch(re.escape(group) + r"-\d+", p.stem))
        if not cells:
            raise SystemExit(f"no cells for {group}")
        loaded[group] = [load(directory, cell) for directory, cell in cells]
    names = demangle({name for runs in loaded.values() for _, stacks in runs
                      for frames, _, _ in stacks for _, name in frames})
    result = {}
    for group, runs in loaded.items():
        # Average repetitions so each column is one run's worth of the fixed workload.
        merged = None
        for rows, stacks in runs:
            table = attribute(rows, stacks, names, args.leaf, args.up, args.inside)
            if merged is None:
                merged = {k: (dict(v) if k == "totals" else {kk: list(vv) for kk, vv in v.items()}) for k, v in table.items()}
                continue
            for key, value in table["totals"].items():
                merged["totals"][key] += value
            for kind in KINDS:
                for key, (cpu, samples) in table[kind].items():
                    entry = merged[kind].setdefault(key, [0.0, 0])
                    entry[0] += cpu
                    entry[1] += samples
        scale = 1 / len(runs)
        merged["totals"] = {k: v * scale for k, v in merged["totals"].items()} | {"runs": len(runs)}
        for kind in KINDS:
            merged[kind] = {k: [cpu * scale, samples * scale] for k, (cpu, samples) in merged[kind].items()}
        result[group] = merged
    for group in groups:
        t = result[group]["totals"]
        print(f"{group}: runs {t['runs']}, sampled layout CPU {t['cpu']:.3f} s of measured {t['layoutCPU']:.3f} s, "
              f"{t['samples']:.0f} layout samples ({t['waitSamples']:.0f} in waits) of {t['allSamples']:.0f}")
    for kind in args.tables.split(","):
        keys = set().union(*(result[g][kind] for g in groups))
        if not keys:
            continue
        def cpu(group, key):
            return result[group][kind].get(key, [0.0, 0])[0]
        if args.compare:
            order = sorted(keys, key=lambda k: cpu(args.compare[0], k) - cpu(args.compare[1], k), reverse=True)
        else:
            order = sorted(keys, key=lambda k: cpu(groups[-1], k), reverse=True)
        header = " | ".join(groups) + (" | difference" if args.compare else "")
        print(f"\n## {kind} (CPU seconds)\n\n| {kind} | {header} |\n|---|" + "---:|" * (len(groups) + bool(args.compare)))
        for key in order[:args.rows]:
            cells = " | ".join(f"{cpu(g, key):.3f}" for g in groups)
            if args.compare:
                cells += f" | {cpu(args.compare[0], key) - cpu(args.compare[1], key):+.3f}"
            print(f"| `{key}` | {cells} |")
    if args.json:
        args.json.write_text(json.dumps(result, indent=1, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
