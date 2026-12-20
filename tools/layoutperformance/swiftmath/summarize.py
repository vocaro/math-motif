#!/usr/bin/env python3
"""Summarize the comparison's raw nanosecond samples without mixing formula cases."""
import argparse
import json
import math
import statistics
from collections import defaultdict
from pathlib import Path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('reports', nargs='+', type=Path)
    args = parser.parse_args()
    samples = defaultdict(list)
    for path in args.reports:
        report = json.loads(path.read_text())
        print(f'{path}: font {report["font"]}, first engine {report["firstEngine"]}')
        for error in report['errors']:
            print(f'  unavailable: {error}')
        for item in report['samples']:
            samples[item['formula'], item['stage'], item['engine']].extend(item['nanoseconds'])
    print('\n| Formula | Stage | Engine | Samples | p50 (µs) | p95 (µs) |')
    print('| --- | --- | --- | ---: | ---: | ---: |')
    for key, values in sorted(samples.items()):
        if not values:
            continue
        ordered = sorted(values)
        p95 = ordered[math.ceil(0.95 * len(ordered)) - 1]
        print(f'| {key[0]} | {key[1]} | {key[2]} | {len(values)} | '
              f'{statistics.median(values) / 1000:.2f} | {p95 / 1000:.2f} |')


if __name__ == '__main__':
    main()
