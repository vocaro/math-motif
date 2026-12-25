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
    parser.add_argument('--record', type=Path, help='also write the summary as JSON, with every first render')
    args = parser.parse_args()
    samples, first, geometry = defaultdict(list), [], {}
    for path in args.reports:
        report = json.loads(path.read_text())
        print(f'{path}: font {report["font"]}, first engine {report["firstEngine"]}')
        for error in report['errors']:
            print(f'  unavailable: {error}')
        geometry |= {f'{g["formula"]}/{g["engine"]}': [round(g[k], 3) for k in ('width', 'ascent', 'descent')] for g in report['geometry']}
        first.append({'firstEngine': report['firstEngine'], 'microseconds': {
            f'{i["formula"]}/{i["engine"]}': i['nanoseconds'][0] / 1000 for i in report['samples'] if i['stage'] == 'first'}})
        for item in report['samples']:
            samples[item['formula'], item['stage'], item['engine']].extend(item['nanoseconds'])
    print('\n| Formula | Stage | Engine | Samples | p50 (µs) | p95 (µs) |')
    print('| --- | --- | --- | ---: | ---: | ---: |')
    rows = []
    for key, values in sorted(samples.items()):
        if not values:
            continue
        ordered = sorted(values)
        p95 = ordered[math.ceil(0.95 * len(ordered)) - 1]
        rows.append({'formula': key[0], 'stage': key[1], 'engine': key[2], 'samples': len(values),
                     'medianMicroseconds': statistics.median(values) / 1000, 'p95Microseconds': p95 / 1000})
        print(f'| {key[0]} | {key[1]} | {key[2]} | {len(values)} | '
              f'{statistics.median(values) / 1000:.2f} | {p95 / 1000:.2f} |')
    if args.record:
        args.record.write_text(json.dumps({'font': report['font'], 'widthAscentDescent': geometry, 'firstRenders': first,
                                           'rows': rows}, indent=1) + '\n')


if __name__ == '__main__':
    main()
