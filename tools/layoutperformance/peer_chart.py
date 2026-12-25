#!/usr/bin/env python3
"""Time Math Motif and its peers from markup to a finished layout, and chart the recorded results.

  peer_chart.py build                      build the program that times Math Motif and SwiftMath
  peer_chart.py measure --output NEW.json  take the measurements; run it under exclusive admission
  peer_chart.py draw RECORD.json           draw the README's chart from a record
  peer_chart.py table RECORD.json          print the record as Markdown tables

See doc/performance.md for the method and its limits.
"""
import argparse
import csv
import hashlib
import json
import math
import os
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from xml.sax.saxutils import escape

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(ROOT / 'tools/externalvalidation'))
import peers  # noqa: E402

WORKLOAD = HERE / 'data/peers.tsv'
CHART = ROOT / 'doc/renderings/peer-layout-times.svg'
SIZE = 20
NUMBERS = {4: 'four', 5: 'five', 6: 'six', 7: 'seven', 8: 'eight'}
NATIVE = ['Math Motif', 'Math Motif, MathML', 'SwiftMath']
BROWSERS = {'safari': 'Safari', 'firefox': 'Firefox', 'chrome': 'Chrome'}
LIBRARIES = {'KaTeX': ('KaTeX', None), 'MathJax SVG': ('MathJax', 'svg'), 'MathJax CHTML': ('MathJax', 'chtml')}


def workload(path=WORKLOAD):
    with path.open(newline='', encoding='utf-8') as file:
        rows = list(csv.DictReader(file, delimiter='\t', quoting=csv.QUOTE_NONE))
    return [{'id': r['id'], 'title': r['title'], 'display': r['mode'] == 'display', 'latex': r['latex'], 'mathml': r['mathml']}
            for r in rows]


def output(*command):
    return subprocess.run(command, check=True, capture_output=True, text=True).stdout.strip()


# Measuring

def native_program():
    folder = output('swift', 'build', '--package-path', str(peers.SWIFTMATH), '-c', 'release', '--show-bin-path')
    return Path(folder) / 'Compare'


def math_font():
    return peers.SWIFTMATH / '.build/checkouts/SwiftMath/Sources/SwiftMath/mathFonts.bundle/latinmodern-math.otf'


def time_native(program, formulas, engines, settings):
    with tempfile.NamedTemporaryFile('w', suffix='.json') as file:
        json.dump([{key: f[key] for key in ('id', 'display', 'latex', 'mathml')} for f in formulas], file)
        file.flush()
        report = output(str(program), 'layouts', file.name, str(math_font()), str(SIZE), str(settings['warmups']),
                        str(settings['batches']), str(settings['milliseconds']), *engines)
    return [{'renderer': r.pop('engine'), **r} for r in json.loads(report)]


def time_page(browser, engine, formulas, settings):
    """One engine in a new process of one browser: the browser's own MathML, or one of LIBRARIES."""
    import browser_page
    library, kind = LIBRARIES.get(engine, ('MathML', None))
    folders = {'tools': HERE}
    if library == 'KaTeX':
        folders['katex'] = peers.folder('katex') / 'dist'
        head = '<link rel="stylesheet" href="/katex/katex.min.css"><script src="/katex/katex.min.js"></script>'
    elif library == 'MathJax':
        folders |= {'mathjax': peers.folder('mathjax'), 'mathjax-stix2-font': peers.folder('@mathjax/mathjax-stix2-font')}
        config = {'loader': {'load': ['input/tex', f'output/{kind}'], 'paths': {'mathjax': '/mathjax'}},
                  'output': {'font': 'mathjax-stix2', 'fontPath': '/%%FONT%%-font'}, 'startup': {'typeset': False}}
        head = f'<script>MathJax={json.dumps(config)}</script><script src="/mathjax/startup.js"></script>'
    else:
        folders['font'] = math_font().parent
        head = (f'<style>@font-face{{font-family:Compared;src:url(/font/{math_font().name})}}math{{font-family:Compared}}</style>')
    options = {**settings, 'size': SIZE}
    body = (f'<script>const mathjaxOutput = {json.dumps(kind)}, formulas = {json.dumps(formulas).replace("<", chr(92) + "u003c")};</script>'
            f'<script src="/tools/peer_layouts.js"></script><script>timeLayouts("{library}", {json.dumps(options)}).then(report, fail)</script>')
    name = BROWSERS[browser] if library == 'MathML' else f'{engine} in {BROWSERS[browser]}'
    return [{'renderer': name, **r} for r in browser_page.run(browser, head, body, folders, timeout=600)]


def summarize(samples):
    """Per renderer and formula: every process's batches pooled, with each process's own median."""
    pooled = {}
    for sample in samples:
        pooled.setdefault((sample['renderer'], sample['formula']), []).append(sample)
    results = {}
    for (renderer, formula), runs in pooled.items():
        values = sorted(value for run in runs for value in run['microseconds'])
        rank = lambda share: values[max(0, math.ceil(share * len(values)) - 1)]
        results.setdefault(renderer, {})[formula] = {
            'medianMicroseconds': round(statistics.median(values), 3), 'p5Microseconds': round(rank(.05), 3),
            'p95Microseconds': round(rank(.95), 3), 'leastMicroseconds': round(values[0], 3), 'mostMicroseconds': round(values[-1], 3),
            'runMedians': [round(statistics.median(run['microseconds']), 3) for run in runs],
            'batches': len(values), 'callsPerBatch': [run['callsPerBatch'] for run in runs], 'width': runs[0]['width']}
    return results


def measure(args):
    import compare
    if args.output.exists():
        raise SystemExit(f'{args.output} exists')
    program = native_program()
    if not program.exists():
        raise SystemExit('run `peer_chart.py build` first')
    reason = peers.missing(list(peers.PINS))
    if reason:
        raise SystemExit(reason)
    compare.APPLICATIONS.setdefault('safari', Path('/Applications/Safari.app'))
    formulas = workload()
    settings = {'warmups': args.warmups, 'batches': args.batches, 'milliseconds': args.milliseconds}
    commit = lambda path: output('git', '-C', str(path), 'rev-parse', 'HEAD')
    record = {
        'measured': time.strftime('%Y-%m-%d'),
        'stage': 'markup to a finished layout, with nothing drawn; the mean of a batch of calls is one sample',
        'host': {'machine': output('sysctl', '-n', 'hw.model'), 'chip': output('sysctl', '-n', 'machdep.cpu.brand_string'),
                 'cores': int(output('sysctl', '-n', 'hw.ncpu')), 'memoryBytes': int(output('sysctl', '-n', 'hw.memsize')),
                 'macOS': f'{output("sw_vers", "-productVersion")} ({output("sw_vers", "-buildVersion")})',
                 'swift': output('swift', '--version').splitlines()[0], 'power': output('pmset', '-g', 'batt').splitlines()[0]},
        'admitted': 'QUEUEKEEPER_ROOT' in os.environ,
        'versions': {'Math Motif': commit(ROOT), 'Math Motif source': output('git', '-C', str(ROOT), 'rev-parse', 'HEAD:src'),
                     'SwiftMath': commit(peers.SWIFTMATH / '.build/checkouts/SwiftMath'),
                     **{name: pin['version'] for name, pin in peers.PINS.items()},
                     **{name: compare.version(browser) for browser, name in BROWSERS.items()}},
        'program': hashlib.sha256(program.read_bytes()).hexdigest(),
        'workload': {'file': WORKLOAD.name, 'sha256': hashlib.sha256(WORKLOAD.read_bytes()).hexdigest(),
                     'formulas': formulas, 'fontSize': SIZE,
                     'nativeAndMathMLFont': {'file': math_font().name, 'sha256': hashlib.sha256(math_font().read_bytes()).hexdigest()}},
        'settings': {**settings, 'runs': args.runs}, 'load': [os.getloadavg()]}
    jobs = [('native', None), *((browser, engine) for browser in BROWSERS for engine in ('MathML', *LIBRARIES))]
    samples = []
    for run in range(args.runs):
        # Every second pass is reversed, so that nothing always follows the same neighbor.
        for browser, engine in jobs if run % 2 == 0 else jobs[::-1]:
            if browser == 'native':
                samples += time_native(program, formulas, NATIVE if run % 2 == 0 else NATIVE[::-1], settings)
            else:
                samples += time_page(browser, engine, formulas, settings)
            print(f'run {run + 1}: {browser} {engine or ""}', flush=True)
        record['load'].append(os.getloadavg())
    record['results'] = summarize(samples)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(record, indent=1, ensure_ascii=False) + '\n')
    print(table(record))


# Reporting

def total(record, renderer):
    """The time for one layout of every formula: the sum of the medians, in microseconds."""
    return sum(record['results'][renderer][f['id']]['medianMicroseconds'] for f in record['workload']['formulas'])


def charted(record):
    """The bars: every renderer once, and each library in the output and browser where it is fastest."""
    results = record['results']
    bars = [('Math Motif', 'Math Motif'), ('SwiftMath', 'SwiftMath')]
    for library in ('KaTeX', 'MathJax'):
        name = min((r for r in results if r.startswith(f'{library} ')), key=lambda r: total(record, r))
        bars.append((name, name))
    bars += [(name, f'{name}, MathML') for name in BROWSERS.values()]
    return sorted(((label, total(record, name)) for name, label in bars), key=lambda bar: bar[1])


def table(record):
    formulas = record['workload']['formulas']
    lines = ['| Renderer | ' + ' | '.join(f['title'] for f in formulas) + ' | All |', '| --- |' + ' ---: |' * (len(formulas) + 1)]
    for renderer in sorted(record['results'], key=lambda r: total(record, r)):
        cells = [f'{r["medianMicroseconds"]:.1f} / {r["p95Microseconds"]:.1f}' for r in (record['results'][renderer][f['id']] for f in formulas)]
        lines.append(f'| {renderer} | {" | ".join(cells)} | {total(record, renderer):.0f} |')
    return '\n'.join(lines)


def scale(greatest):
    """A round step and the end of an axis from zero that holds the greatest value."""
    raw = greatest / 5
    power = 10 ** math.floor(math.log10(raw))
    step = next(power * factor for factor in (1, 2, 2.5, 5, 10) if power * factor >= raw)
    return step, step * math.ceil(greatest / step)


def chart(record):
    """Horizontal bars from zero, shortest first, each with its value: an SVG on a white ground."""
    bars, count = charted(record), len(record['workload']['formulas'])
    width, left, right, top, row, thick = 860, 210, 90, 92, 36, 20
    step, end = scale(bars[-1][1] / 1000)
    x = lambda value: left + (width - left - right) * value / end
    bottom = top + row * len(bars)
    title = f'Time from markup to finished layout, {NUMBERS.get(count, count)} formulas'
    summary = '; '.join(f'{label} {value / 1000:.2f} ms' for label, value in bars)
    parts = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {bottom + 56}" width="{width}" height="{bottom + 56}" '
             f'role="img" font-family="-apple-system, BlinkMacSystemFont, \'Segoe UI\', Helvetica, Arial, sans-serif">',
             f'<title>{escape(title)}: {escape(summary)}</title>', f'<rect width="{width}" height="{bottom + 56}" fill="#ffffff"/>',
             f'<text x="24" y="34" font-size="18" font-weight="600" fill="#191919">{escape(title)}</text>',
             f'<text x="24" y="58" font-size="13" fill="#666666">Milliseconds to lay out all {NUMBERS.get(count, count)} once, nothing drawn; shorter is faster. '
             f'{escape(record["host"]["chip"])}, macOS {escape(record["host"]["macOS"].split(" ")[0])}.</text>']
    for index in range(round(end / step) + 1):
        value = index * step
        parts += [f'<line x1="{x(value):.1f}" y1="{top}" x2="{x(value):.1f}" y2="{bottom}" stroke="{"#c3c2b7" if index == 0 else "#e1e0d9"}"/>',
                  f'<text x="{x(value):.1f}" y="{bottom + 20}" font-size="12" fill="#666666" text-anchor="middle">{value:g}</text>']
    parts.append(f'<text x="{(left + width - right) / 2}" y="{bottom + 42}" font-size="12" fill="#666666" text-anchor="middle">milliseconds</text>')
    for index, (label, value) in enumerate(bars):
        y, length = top + row * index + (row - thick) / 2, x(value / 1000) - left
        own, radius = label == 'Math Motif', min(4, length / 2)
        parts += [f'<text x="{left - 12}" y="{y + 15}" font-size="14" fill="#191919" text-anchor="end"{" font-weight=" + chr(34) + "600" + chr(34) if own else ""}>{escape(label)}</text>',
                  # Rounded at the data end, square on the axis.
                  f'<path d="M{left} {y}h{length - radius:.2f}a{radius:.2f} {radius:.2f} 0 0 1 {radius:.2f} {radius:.2f}v{thick - 2 * radius:.2f}'
                  f'a{radius:.2f} {radius:.2f} 0 0 1 -{radius:.2f} {radius:.2f}h-{length - radius:.2f}z" fill="{"#257de0" if own else "#898781"}"/>',
                  f'<text x="{left + length + 8:.1f}" y="{y + 15}" font-size="14" fill="#191919">{value / 1000:.2f}</text>']
    return '\n'.join([*parts, '</svg>', ''])


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    actions = parser.add_subparsers(dest='action', required=True)
    actions.add_parser('build')
    measuring = actions.add_parser('measure')
    measuring.add_argument('--output', type=Path, required=True, help='a new file for the record')
    measuring.add_argument('--runs', type=int, default=4, help='processes of each renderer')
    measuring.add_argument('--batches', type=int, default=30, help='timed batches of a formula in a process')
    measuring.add_argument('--milliseconds', type=float, default=5, help='least length of a batch')
    measuring.add_argument('--warmups', type=int, default=300, help='calls of a formula before its first batch')
    for name in ('draw', 'table'):
        actions.add_parser(name).add_argument('record', type=Path)
    actions.choices['draw'].add_argument('--output', type=Path, default=CHART)
    args = parser.parse_args(argv)
    if args.action == 'build':
        subprocess.run(['swift', 'build', '--package-path', str(peers.SWIFTMATH), '-c', 'release', '--jobs', '2', '--product', 'Compare'], check=True)
    elif args.action == 'measure':
        measure(args)
    elif args.action == 'table':
        print(table(json.loads(args.record.read_text())))
    else:
        args.output.write_text(chart(json.loads(args.record.read_text())))
        print(args.output)


if __name__ == '__main__':
    main()
