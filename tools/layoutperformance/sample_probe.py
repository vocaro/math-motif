#!/usr/bin/env python3
"""Rank where a macOS package probe spends its time, from call stacks that `sample` takes. See doc/performance.md."""
import argparse
from collections import Counter
import json
from pathlib import Path
import re
import subprocess

from package_probe import BUILD

# A line of the call graph: its depth in columns, the samples below it, the function and its image.
LINE = re.compile(r"^(?P<indent>[ +!:|]*)(?P<count>\d+) (?P<name>.+?)  \(in (?P<image>[^)]+)\)")
# Where the package's public interface is entered, by a part of the frame's name.
STAGES = {"parse": "MathMLNode.parse(", "layout": "MathLayout.init(", "draw": "MathLayout.draw(", "reading": ".accessibilityDescription"}


def stacks(report):
    """Each stack of the report's call graph, as its (function, image) frames from the outermost, with its samples."""
    graph = report.split("Call graph:\n", 1)[1].split("\nTotal number in stack", 1)[0]
    result, open_frames = [], []

    def close(depth):
        while open_frames and open_frames[-1][0] >= depth:
            _, frame, left = open_frames.pop()
            if left > 0:
                result.append(([known for _, known, _ in open_frames] + [frame], left))

    for line in graph.splitlines():
        found = LINE.match(line)
        if not found:
            continue
        depth, count = len(found["indent"]), int(found["count"])
        close(depth)
        if open_frames:
            open_frames[-1][2] -= count
        # Each instance of a generic Rust function has a hash of its own.
        open_frames.append([depth, (re.sub(r"::h[0-9a-f]{16}$", "", found["name"]), found["image"]), count])
    close(0)
    return result


def rank(found, binary):
    """Samples by stage, inclusively by the probe's own functions, and by the innermost of those with what it called."""
    stages, inclusive, innermost, leaves = Counter(), Counter(), Counter(), Counter()
    for frames, count in found:
        stage = next((stage for stage, part in STAGES.items() if any(part in name for name, _ in frames)), None)
        if stage is None:
            continue
        stages[stage] += count
        inclusive.update({name: count for name, image in set(frames) if image == binary})
        own = max(index for index, (_, image) in enumerate(frames) if image == binary)
        called = frames[own + 1][0] if own + 1 < len(frames) else "itself"
        innermost[f"{frames[own][0]} > {called}"] += count
        leaves[f"{frames[-1][0]} ({frames[-1][1]})"] += count
    return {"samples": sum(stages.values()), "stages": stages, "inclusive": inclusive, "innermost": innermost, "leaves": leaves}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--probe", required=True, help="the name of a macOS build that package_probe.py made")
    parser.add_argument("--work", choices=["pipeline", "font"], default="pipeline")
    parser.add_argument("--seconds", type=int, default=10)
    parser.add_argument("--top", type=int, default=40, help="lines of each ranking to print")
    parser.add_argument("--output", type=Path, required=True, help="a new folder for the call graph and the rankings")
    args = parser.parse_args()
    binary = json.loads((BUILD / args.probe / "macos/identity.json").read_text())["binary"]
    args.output.mkdir(parents=True)
    report = args.output / "call-graph.txt"
    with subprocess.Popen([binary, "loop", args.work, str(args.seconds + 3)]) as probe:
        try:
            subprocess.run(["sample", str(probe.pid), str(args.seconds), "1", "-mayDie", "-file", report],
                           check=True, stdout=subprocess.DEVNULL, timeout=args.seconds + 120)
        finally:
            probe.terminate()
    # `sample` names Rust functions as the linker does.
    text = subprocess.run(["xcrun", "c++filt", "-n"], input=report.read_text(), capture_output=True, text=True, check=True).stdout
    ranking = rank(stacks(text), Path(binary).name)
    (args.output / "ranking.json").write_text(json.dumps(ranking, indent=2) + "\n")
    print(f"{ranking['samples']} samples")
    for kind in ("stages", "inclusive", "innermost", "leaves"):
        print(f"\n{kind}")
        for name, count in ranking[kind].most_common(args.top):
            print(f"{100 * count / max(ranking['samples'], 1):6.1f}%  {name[:200]}")


if __name__ == "__main__":
    main()
