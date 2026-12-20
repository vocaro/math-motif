#!/usr/bin/env python3
"""Summarize raw physical-device samples without silently including mismatched formulas."""
import argparse
import json
import statistics
from pathlib import Path

STAGES = ("parseNs", "layoutNs", "drawNs", "endToEndNs", "viewUpdateMeasureNs", "viewRedrawNs", "viewEndToEndNs")


def percentile(values, p):
    sorted_values = sorted(values)
    return sorted_values[round((len(sorted_values) - 1) * p)]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path, nargs="+")
    args = parser.parse_args()
    reports = [json.loads(path.read_text()) for path in args.report]
    fields = ("fingerprint", "model", "abi", "densityDpi", "fontSizePixels", "androidMathRevision",
              "motifRevision", "motifAarSha256", "acceptedCases")
    for report in reports:
        if not report["physicalDeviceLikely"] or not report["acceptedCases"]:
            parser.error("only timed, visually accepted physical-device results can be summarized")
        if any(report[field] != reports[0][field] for field in fields):
            parser.error("reports have different device, dependencies, or accepted cases")
    print("case\tengine\tstage\tsamples\tp50_us\tp90_us\tp99_us")
    for case in reports[0]["acceptedCases"]:
        for engine in ("motif", "androidMath"):
            rows = [next(row[engine] for row in report["rows"] if row["id"] == case) for report in reports]
            if any(row["status"] != "rendered" for row in rows):
                parser.error(f"accepted case failed: {case}, {engine}")
            for stage in STAGES:
                samples = [sample for row in rows for sample in row[stage]]
                print(f"{case}\t{engine}\t{stage}\t{len(samples)}\t{statistics.median(samples)/1000:.3f}"
                      f"\t{percentile(samples, .9)/1000:.3f}\t{percentile(samples, .99)/1000:.3f}")


if __name__ == "__main__":
    main()
